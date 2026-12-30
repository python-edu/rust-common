//! Wyszukuje i porządkuje listy tekstów dostarczonych przez aplikację.
//! To główne API dla Selio, Edutora i innych klientów. Nie czyta dysku ani
//! konfiguracji samodzielnie i nie uruchamia interfejsu.
//!
//! Typowy cykl: wybierz [Profile], utwórz [Settings], przygotuj
//! [CandidateCorpus], kompiluj [Query] po zmianie wzorca i uruchom wyszukiwanie.
//! Wyniki odnoszą się do konkretnego zbioru; licznik obejmuje wszystkie trafienia.
//! Operacje są synchroniczne dla wywołującego. UI powinien zlecać je w tle.
//!
//! # Przykład
//!
//! ```
//! use rust_common_search::{Profile, Query, Settings};
//! use std::sync::atomic::AtomicBool;
//!
//! let q = Query::new("config", Settings::preset(Profile::Files)).unwrap();
//! let result = q.search(["config.toml", "readme.md"], &AtomicBool::new(false)).unwrap();
//! assert_eq!(result.total_matches, 1);
//! assert_eq!(result.hits[0].value, "config.toml");
//! ```
//!
//! # Kontrakt wersji
//!
//! Typy, ustawienia, wyszukiwanie i wyniki to API aplikacyjne 0.1.x.
//! Surowe znaczenie punktów i szczegóły planu wykonania są diagnostyką;
//! nie koduj progów rankingu ani rozmiarów indeksów w aplikacji.

#![deny(missing_docs)]

use rust_common_matching::{contiguous, literal, path_terms, smart, typo, hybrid};
mod corpus;
pub use corpus::{CandidateCorpus, CandidateMeta, SearchReuse};
pub use smart::Quality as ResolvedQuality;
use std::{
    cmp::Ordering,
    collections::BinaryHeap,
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
};

#[cfg(feature = "toml")]
mod config;
#[cfg(feature = "toml")]
pub use config::ConfigError;

/// Kontekst wyszukiwania. Wybiera domyślne ustawienia oraz sposób rankingu.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Profile {
    /// Dowolna lista opisów, np. aplikacje, komendy i wiersze.
    Selector,
    /// Ścieżki plików; preferuje trafienia w nazwie i blisko korzenia.
    Files,
    /// Ścieżki folderów; silniej preferuje bliskość korzenia.
    Directories,
    /// Słowa i identyfikatory; uwzględnia priorytet oraz częstotliwość źródła.
    Completion,
}

/// Sposób interpretowania zapytania. Smart jest domyślny.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Mode {
    /// Łączy dopasowanie dosłowne, fuzzy, korekty i ścisłe wzorce.
    Smart,
    /// Wymaga zgodności całego kandydata (pusty wzorzec pasuje do wszystkich).
    Exact,
    /// Wymaga początku kandydata.
    Prefix,
    /// Wymaga ciągłego fragmentu kandydata.
    Substring,
    /// Wymaga wszystkich członów oddzielonych białymi znakami.
    Terms,
    /// Dopuszcza brakujące znaki w tej samej kolejności.
    Fuzzy,
    /// Wyrażenie regularne na pełnym tekście kandydata.
    Regex,
    /// Ograniczona odległość edycyjna słów lub ich początków.
    Typo,
}

/// Preferencja planu wykonania; nie zmienia zbioru wyników.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Strategy {
    /// Pozostawia decyzję bibliotece.
    Auto,
    /// Preferuje ograniczony zbiór najlepszych trafień.
    TopK,
}

/// Diagnostyczna kategoria planu. Nie gwarantuje konkretnego algorytmu wewnętrznego.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Plan {
    /// Mały znany zbiór w trybie Auto.
    Direct,
    /// Ograniczone wybieranie najlepszych wyników dla większego lub nieznanego zbioru.
    TopK,
}

const DIRECT_MAX: usize = 256;

/// Zasady wielkości liter. Ustawienie może być interpretowane odrębnie przez Regex.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Case {
    /// Rozróżnia małe i wielkie litery.
    Sensitive,
    /// Nie rozróżnia wielkości liter.
    Insensitive,
    /// Wielka litera we wzorcu włącza ścisłe rozróżnianie.
    Smart,
    /// Nie odrzuca zwykłych trafień za wielkość liter; preferuje właściwą pisownię. Regex ma własną regułę Smart Case.
    Adaptive,
}

/// Budżet dopasowań Smart. Nie jest limitem czasu ani liczbą wyników.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quality {
    /// Obecnie wybiera Balanced niezależnie od wielkości zbioru.
    Adaptive,
    /// Szersza tolerancja dopasowań.
    Broad,
    /// Domyślny kompromis trafności i szerokości.
    Balanced,
    /// Ostrożniejsze dopasowania, krótsze dopuszczalne przerwy.
    Strict,
}

impl Quality {
    /// Zwraca rzeczywistą politykę jakości. Parametr `_size` to opcjonalna
    /// liczba kandydatów; obecnie nie zmienia jakości.
    pub fn resolve(self, _size:Option<usize>)->ResolvedQuality {
        match self {
            Self::Adaptive|Self::Balanced=>ResolvedQuality::Balanced,
            Self::Broad=>ResolvedQuality::Broad,
            Self::Strict=>ResolvedQuality::Strict,
        }
    }
}

/// Kolejność zwracanych trafień, także w obrębie strony.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Sort {
    /// Najlepsze dopasowanie, z deterministycznym rozstrzyganiem remisów.
    Rank,
    /// Naturalne sortowanie nazw, z uwzględnieniem liczbowych fragmentów.
    Natural,
    /// Oryginalna kolejność dostarczonych kandydatów.
    Input,
}

/// Konfiguracja jednego kontekstu wyszukiwania. Zacznij od [Settings::preset]; Default oznacza Selector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    /// Kontekst, z którego wynikają reguły rankingu.
    pub profile: Profile,
    /// Interpretacja wzorca.
    pub mode: Mode,
    /// Polityka wielkości liter.
    pub case: Case,
    /// Kolejność wyników.
    pub sort: Sort,
    /// Preferencja planu, niezależna od jakości.
    pub strategy: Strategy,
    /// Tolerancja dopasowania Smart.
    pub quality: Quality,
    /// Waga bliskości korzenia (0–8); 0 wyłącza ją. Dotyczy rankingu Smart/Fuzzy Files/Directories.
    pub path_depth_weight: u8,
    /// Maksymalny budżet korekt pojedynczego słowa (0–2).
    pub typo_max_edits: u8,
    /// Dopuszcza dosłowne dopasowanie bez akcentów w Smart.
    pub ignore_diacritics: bool,
    /// Liczba trafień zwracanych na stronę (1–10 000), nie liczba wszystkich dopasowań.
    pub limit: usize,
    /// 0 = automatycznie; 1 = szeregowo; 2–8 = maksimum pracowników przygotowanego Smart/Regex.
    pub threads:u8,
}

impl Default for Settings {
    fn default() -> Self { Self::preset(Profile::Selector) }
}

impl Settings {
    /// Największa dozwolona liczba zwracanych trafień na stronę (10 000).
    pub const MAX_LIMIT: usize = 10_000;

    /// Zwraca ustawienia domyślne wybranego `profile`: Smart, Adaptive Case,
    /// Adaptive Quality, rank i automatyczną liczbę wątków. Limity: 100 dla Selector,
    /// 1000 dla Files/Directories, 20 dla Completion.
    pub fn preset(profile: Profile) -> Self {
        let limit = match profile {
            Profile::Selector => 100,
            Profile::Files | Profile::Directories => 1000,
            Profile::Completion => 20,
        };
        Self { profile, mode: Mode::Smart, case: Case::Adaptive, sort: Sort::Rank, strategy: Strategy::Auto, quality:Quality::Adaptive,
            path_depth_weight:match profile{Profile::Directories=>4,Profile::Files=>1,_=>0},typo_max_edits:2,ignore_diacritics:true,limit,threads:0 }
    }

    /// Sprawdza zakresy limitu, wagi ścieżki, liczby wątków i budżetu literówek.
    /// Zwraca tę samą konfigurację lub opis błędu; niczego nie poprawia po cichu.
    pub fn validate(self) -> Result<Self, &'static str> {
        if self.limit == 0 || self.limit > Self::MAX_LIMIT {
            Err("limit must be between 1 and 10000")
        } else if self.path_depth_weight>8 {
            Err("path_depth_weight must be between 0 and 8")
        } else if self.threads>8 {
            Err("threads must be between 0 and 8")
        } else if self.typo_max_edits>2 {
            Err("typo_max_edits must be between 0 and 2")
        } else {
            Ok(self)
        }
    }
}

enum Matcher { Literal(literal::Query), Terms(path_terms::Query), Smart(hybrid::Query), Fuzzy(smart::FuzzyQuery), Regex(rust_common_matching::regex_query::Query), Typo(typo::Query) }

/// Skompilowany, wielokrotnego użytku wzorzec i jego ustawienia. Nie zawiera danych kandydatów ani stanu UI.
pub struct Query {
    matcher: Matcher,
    settings: Settings,
    sensitive: bool,
    resolved_quality: ResolvedQuality,
    required_chars: u64,
    allowed_missing: u8,
    signature_rules: Vec<(u64,u8)>,
    compact_ties:bool,
    case_preference:Option<CasePreference>,
}

struct CasePreference {
    terms:Vec<(String,String)>,
    lower_ascii:bool,
    explicit_uppercase:bool,
}

/// Pożyczony kandydat z opcjonalnymi metadanymi rankingu Completion.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    /// Oryginalny tekst kandydata.
    pub value:&'a str,
    /// Priorytet źródła: mniejsza liczba jest lepsza w Completion.
    pub priority:u8,
    /// Liczba wystąpień; większa jest lepsza przy remisie Completion.
    pub frequency:u32,
}

/// Jedno trafienie. Tekst jest pożyczony z wejścia, a indeks dotyczy tylko danego zbioru.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hit<'a> {
    /// Indeks od zera w oryginalnym zbiorze/iteratorze.
    pub index: usize,
    /// Oryginalny napis, nie wersja po normalizacji.
    pub value: &'a str,
    /// Efektywna ocena rankingu (mniej = lepiej), może uwzględniać głębokość i pisownię.
    pub rank: u8,
    /// Surowa ocena samego dopasowania tekstu.
    pub text_rank: u8,
    /// Liczba separatorów ścieżki w profilach plików/katalogów, inaczej 0.
    pub path_depth: usize,
    /// Kara za pisownię; składnik oceny dla jawnych wielkich liter lub rozstrzygnięcie remisu.
    pub case_penalty:u8,
}

/// Wynik końcowy lub cząstkowy z callbacku; limit dotyczy listy, nie całkowitego licznika.
#[derive(Debug, Eq, PartialEq)]
pub struct Results<'a> {
    /// Uporządkowana lista trafień, ograniczona przez Settings::limit.
    pub hits: Vec<Hit<'a>>,
    /// Wszystkie trafienia w pełnym wykonaniu; w podglądzie liczba dotąd znalezionych.
    pub total_matches: usize,
}

/// Operacja została anulowana. Wywołujący nie powinien użyć jej częściowego wyniku jak wyniku końcowego.
#[derive(Debug, Eq, PartialEq)]
pub struct Cancelled;

// Every entry in one heap has the same policy. Include it in comparisons to
// make Ord/Eq consistent even if entries from different heaps are compared.
#[derive(Clone, Copy)]
struct Ranked<'a> { hit: Hit<'a>, sort: Sort, profile: Profile, mode: Mode, priority:u8, frequency:u32, depth_weight:u8, compact_ties:bool, label_len:usize, leaf:&'a str }

impl Ord for Ranked<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (self.hit, other.hit);
        let policy = self.sort.cmp(&other.sort).then(self.profile.cmp(&other.profile)).then(self.mode.cmp(&other.mode)).then(self.depth_weight.cmp(&other.depth_weight)).then(self.compact_ties.cmp(&other.compact_ties));
        if policy != Ordering::Equal { return policy; }
        let natural = || match self.profile {
            Profile::Files | Profile::Directories if self.sort == Sort::Rank && matches!(self.mode, Mode::Smart | Mode::Fuzzy) => {
                path_terms::natural_cmp(self.leaf,other.leaf).then_with(|| path_terms::natural_cmp(a.value, b.value))
            }
            Profile::Files | Profile::Directories => path_terms::natural_cmp(a.value, b.value),
            _ => contiguous::natural_cmp(a.value, b.value),
        };
        let order = match self.sort {
            Sort::Rank => a.rank.cmp(&b.rank).then_with(||{
                if self.depth_weight>0 {
                    a.text_rank.cmp(&b.text_rank).then(a.path_depth.cmp(&b.path_depth))
                } else if self.profile==Profile::Completion {
                    self.priority.cmp(&other.priority).then(other.frequency.cmp(&self.frequency))
                } else if self.compact_ties {
                    self.label_len.cmp(&other.label_len)
                } else {Ordering::Equal}
            }).then(a.case_penalty.cmp(&b.case_penalty)).then_with(natural),
            Sort::Natural => natural().then(a.rank.cmp(&b.rank)),
            Sort::Input => Ordering::Equal,
        };
        order.then(a.index.cmp(&b.index))
    }
}
impl PartialOrd for Ranked<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}
impl PartialEq for Ranked<'_> {
    fn eq(&self, other: &Self) -> bool { self.cmp(other) == Ordering::Equal }
}
impl Eq for Ranked<'_> {}

impl Query {
    /// Kompiluje `text` z `settings`, bez informacji o rozmiarze zbioru.
    /// Zwraca Query lub opis błędu, np. niepoprawnego wzorca Regex lub ustawień.
    pub fn new(text: &str, settings: Settings) -> Result<Self, String> {
        Self::for_size(text,settings,None)
    }

    /// Jak [Query::new], z opcjonalną liczbą wszystkich kandydatów w `size`.
    /// Obecna polityka Adaptive nie zmienia trafień z powodu rozmiaru.
    /// Zwraca skompilowane zapytanie lub zrozumiały opis błędu.
    pub fn for_size(text:&str,settings:Settings,size:Option<usize>)->Result<Self,String>{
        let settings = settings.validate().map_err(str::to_owned)?;
        let resolved_quality=if settings.mode==Mode::Fuzzy {ResolvedQuality::Broad}else{settings.quality.resolve(size)};
        // Ordinary terms are insensitive with a soft spelling preference.
        // Explicit regex remains independent (including mixed queries).
        let adaptive=settings.case==Case::Adaptive&&settings.mode!=Mode::Regex;
        let sensitive = match settings.case {
            Case::Sensitive => true,
            Case::Insensitive => false,
            Case::Adaptive if adaptive=>false,
            Case::Smart|Case::Adaptive => match settings.mode {
                Mode::Smart => hybrid::has_uppercase(text)?,
                Mode::Regex => rust_common_matching::regex_query::has_uppercase_literal(text),
                _ => text.chars().any(char::is_uppercase),
            },
        };
        let paths=matches!(settings.profile,Profile::Files|Profile::Directories);
        let mut allowed_missing=0;
        let matcher = match settings.mode {
            Mode::Smart => Matcher::Smart(hybrid::Query::new_with_regex_case(text,sensitive,paths,settings.profile==Profile::Directories,
                resolved_quality,settings.typo_max_edits,settings.ignore_diacritics,adaptive)?),
            Mode::Fuzzy => Matcher::Fuzzy(smart::FuzzyQuery::for_path_profile(text, sensitive, paths, settings.profile == Profile::Directories)),
            Mode::Terms => Matcher::Terms(path_terms::Query::new(text, sensitive)),
            Mode::Regex => Matcher::Regex(rust_common_matching::regex_query::Query::new(text,sensitive)?),
            Mode::Typo => {
                let q=typo::Query::new(text,sensitive,paths,3,7,settings.typo_max_edits)
                    .ok_or("Typo: enter 1–8 alphabetic words (max 64 characters each)")?;
                allowed_missing=q.total_budget();
                Matcher::Typo(q)
            }
            mode => {
                let mode = match mode {
                    Mode::Exact => literal::Mode::Exact,
                    Mode::Prefix => literal::Mode::Prefix,
                    Mode::Substring => literal::Mode::Substring,
                    Mode::Terms | Mode::Smart | Mode::Fuzzy | Mode::Regex | Mode::Typo => unreachable!(),
                };
                Matcher::Literal(literal::Query::new(text, sensitive, mode))
            }
        };
        let term_mask=|term:&str|{
            // Bare numeric terms accept zero-padded and unpadded spellings.
            if paths&&term.bytes().all(|b|b.is_ascii_digit()){
                let n=term.trim_start_matches('0');
                corpus::signature(if n.is_empty(){"0"}else{n})
            }else{corpus::signature(term)}
        };
        let mut signature_rules=Vec::new();
        let required_chars=match &matcher{
            Matcher::Regex(_)=>0,
            Matcher::Smart(q)=>{
                signature_rules=q.signature_terms().map(|(term,edits)|(term_mask(term),edits))
                    .filter(|(mask,_)|*mask!=0).collect();
                allowed_missing=q.signature_terms().fold(0u8,|total,(_,edits)|total.saturating_add(edits));
                signature_rules.iter().fold(0,|mask,(term,_)|mask|*term)
            }
            Matcher::Fuzzy(_) if paths=>text.split_whitespace().map(term_mask).fold(0,|mask,part|mask|part),
            _=>corpus::signature(text),
        };
        let compact_ties=settings.profile==Profile::Selector&&settings.mode==Mode::Smart&&!text.trim().is_empty()
            &&!matches!(&matcher,Matcher::Smart(q) if q.regex_only());
        let case_preference=if adaptive {
            let terms:Vec<&str>=match &matcher {
                Matcher::Smart(q)=>q.signature_terms().map(|(term,_)|term).collect(),
                _=>text.split_whitespace().collect(),
            };
            let terms:Vec<_>=terms.into_iter().flat_map(|term|term.split(['*','^','$','/','\\']))
                .filter(|term|term.chars().any(char::is_alphabetic))
                .map(|term|(term.to_owned(),term.to_lowercase())).collect();
            let lower_ascii=terms.iter().all(|(term,lower)|term.is_ascii()&&term==lower);
            let explicit_uppercase=terms.iter().any(|(term,_)|term.chars().any(char::is_uppercase));
            (!terms.is_empty()).then_some(CasePreference{terms,lower_ascii,explicit_uppercase})
        }else{None};
        Ok(Self { matcher, settings, sensitive, resolved_quality, required_chars,allowed_missing,signature_rules,compact_ties,case_preference })
    }

    /// Diagnostyka: zwraca rzeczywisty wariant jakości używany przez zapytanie.
    pub fn resolved_quality(&self)->ResolvedQuality {self.resolved_quality}
    /// Diagnostyka: łączna dozwolona liczba brakujących znaków sygnatury członów, nie odległość konkretnego trafienia.
    pub fn typo_edit_budget(&self)->u8{self.allowed_missing}

    // Cheap spelling preference, not a second invocation of the matcher.
    // A literal with different case is penalized; for fuzzy/typo hits only
    // missing requested uppercase letters are evidence of a case mismatch.
    // Eligibility and raw text score are never changed.
    fn case_penalty(&self,index:usize,value:&str,prepared:Option<&CandidateCorpus>)->u8{
        let Some(p)=&self.case_preference else{return 0;};
        if p.lower_ascii&&value.is_ascii()&&!value.bytes().any(|b|b.is_ascii_uppercase()){
            return 0;
        }
        if p.terms.iter().all(|(term,_)|value.contains(term.as_str())){return 0;}
        let folded=prepared.map_or_else(||rust_common_matching::fold_for_search(value),|c|c.folded_value(index,false));
        for (term,lower) in &p.terms{
            if value.contains(term.as_str()){continue;}
            if folded.contains(lower.as_str())||
                term.chars().filter(|c|c.is_uppercase()).any(|c|!value.contains(c)){
                return 3;
            }
        }
        0
    }

    /// Ocena dowodu dla jednego `value` z oryginalnego zbioru.
    /// Zwraca `Some((przedziały_bajtów_UTF8, użyto_typo, użyto_akcentów))`
    /// lub None dla niedopasowania. W jawnym Typo flaga oznacza użycie trybu.
    /// Wywołuj tylko dla widocznych trafień; jest to dodatkowa praca.
    pub fn explain(&self,value:&str)->Option<(Vec<std::ops::Range<usize>>,bool,bool)>{
        match &self.matcher{
            Matcher::Smart(q)=>q.explain(value).map(|(ranges,d)|(ranges,d.used_typo,d.used_accent)),
            Matcher::Typo(q)=>q.match_ranges(value).map(|ranges|(ranges,true,false)),
            _=>self.match_ranges(value).map(|ranges|(ranges,false,false)),
        }
    }

    /// Zwraca true, gdy value w Smart wygrało przez korektę lub pasuje w trybie Typo. Nie jest licznikiem literówek.
    pub fn used_typo(&self,value:&str)->bool{
        match &self.matcher{
            Matcher::Typo(q)=>q.rank(value).is_some(),
            Matcher::Smart(q)=>q.diagnostics(value).used_typo,
            _=>false,
        }
    }
    /// Zwraca true, gdy zwycięskie dopasowanie Smart value wykorzystało korektę akcentów.
    pub fn used_accent(&self,value:&str)->bool{
        match &self.matcher{
            Matcher::Smart(q)=>q.diagnostics(value).used_accent,
            _=>false,
        }
    }
    /// Zwraca liczbę członów r: w Smart; w pozostałych trybach 0.
    pub fn inline_regex_count(&self)->usize{
        match &self.matcher{Matcher::Smart(q)=>q.regex_count(),_=>0}
    }
    fn effective_mode(&self)->Mode{
        match &self.matcher{Matcher::Smart(q) if q.regex_only()=>Mode::Regex,_=>self.settings.mode}
    }
    fn accepts_signature(&self,signature:u64)->bool{
        (self.required_chars & !signature).count_ones()<=u32::from(self.allowed_missing) &&
            self.signature_rules.iter().all(|&(mask,missing)|(mask & !signature).count_ones()<=u32::from(missing))
    }

    fn dot_keys(&self)->&[usize]{
        match &self.matcher{Matcher::Smart(q)=>q.dot_keys(),_=>&[]}
    }

    fn leaf_constraints(&self)->(Option<&str>,Option<&str>){
        match &self.matcher {
            Matcher::Smart(q)=>q.leaf_constraints(),
            _=>(None,None),
        }
    }

    /// Ocenia tekst `value` bez metadanych i kary za głębokość ścieżki.
    /// Zwraca Some z surową oceną (mniej = lepiej) lub None, gdy nie pasuje.
    /// Do posortowania całej listy użyj search; nie zakładaj stałych progów oceny.
    pub fn rank(&self, value: &str) -> Option<u8> {
        match &self.matcher {
            Matcher::Literal(query) => query.rank(value),
            Matcher::Terms(query) => query.rank(value),
            Matcher::Smart(query) => query.rank(value),
            Matcher::Fuzzy(query) => query.rank(value),
            Matcher::Regex(query) => query.rank(value),
            Matcher::Typo(query) => query.rank(value),
        }
    }

    /// Zwraca przedziały bajtów UTF-8 oryginalnego `value`, uporządkowane
    /// i scalone na granicach grafemów. None oznacza brak dopasowania;
    /// Some(pusta lista) jest prawidłowe np. dla pustego wzorca lub samej gwiazdki.
    pub fn match_ranges(&self, value: &str) -> Option<Vec<std::ops::Range<usize>>> {
        match &self.matcher {
            Matcher::Literal(query) => query.match_ranges(value),
            Matcher::Terms(query) => query.match_ranges(value),
            Matcher::Smart(query) => query.match_ranges(value),
            Matcher::Fuzzy(query) => query.match_ranges(value),
            Matcher::Regex(query) => query.match_ranges(value),
            Matcher::Typo(query) => query.match_ranges(value),
        }
    }

    fn depth_weight(&self)->u8{
        if self.settings.sort==Sort::Rank&&matches!(self.effective_mode(),Mode::Smart|Mode::Fuzzy)&&matches!(self.settings.profile,Profile::Files|Profile::Directories){
            self.settings.path_depth_weight
        }else{0}
    }

    /// The public rank() reports text quality. The hit rank includes the
    /// optional root-relative proximity penalty, bounded within score bands.
    /// No candidate is excluded by depth. A poor fuzzy leaf cannot overtake
    /// a good literal leaf merely because it is close to the root.
    fn sort_rank(&self,text_rank:u8,depth:usize)->u8{
        let weight=self.depth_weight();
        // Do not let the depth penalty promote separator recovery above
        // literal matching, or promote typo correction above recovery.
        let ceiling=match text_rank{
            0..=11=>11,
            12..=21 if self.settings.mode==Mode::Smart=>21,
            22..=23 if self.settings.mode==Mode::Smart=>23,
            12..=31=>31,32..=63=>63,_=>u8::MAX,
        };
        text_rank.saturating_add((depth.min(6) as u8).saturating_mul(weight)).min(ceiling)
    }

    /// Diagnostyka: przewidywana kategoria wykonania dla górnego ograniczenia
    /// liczby kandydatów `upper_bound`; None oznacza nieznany rozmiar.
    /// Nie jest obietnicą użycia danego algorytmu ani ustawieniem jakości.
    pub fn plan(&self, upper_bound: Option<usize>) -> Plan {
        if self.settings.strategy == Strategy::Auto && upper_bound.is_some_and(|n| n <= DIRECT_MAX) {
            Plan::Direct
        } else {
            Plan::TopK
        }
    }

    /// Wyszukuje w dowolnym iteratorze pożyczonych napisów `candidates`.
    /// Zwraca posortowane Results z dokładnym licznikiem i ograniczoną listą.
    /// Indeksem jest pozycja w iteratorze przed filtrowaniem. Ustawienie `cancel`
    /// na true powoduje Err(Cancelled); nie zwraca częściowego wyniku końcowego.
    pub fn search<'a>(
        &self,
        candidates: impl IntoIterator<Item = &'a str>,
        cancel: &AtomicBool,
    ) -> Result<Results<'a>, Cancelled> {
        self.search_candidates(candidates.into_iter().map(|value|Candidate{value,priority:0,frequency:0}),cancel)
    }

    /// Jak Query::search, ale przyjmuje Candidate wraz z priorytetem i częstotliwością. Zwraca Results lub Cancelled.
    pub fn search_candidates<'a>(&self,candidates:impl IntoIterator<Item=Candidate<'a>>,cancel:&AtomicBool)->Result<Results<'a>,Cancelled> {
        self.search_indexed(candidates.into_iter().enumerate(),cancel,false,None)
    }

    fn ranked<'a>(&self,index:usize,candidate:Candidate<'a>,text_rank:u8,prepared:Option<&CandidateCorpus>)->Ranked<'a>{
        let value=candidate.value;
        let path_depth=if matches!(self.settings.profile,Profile::Files|Profile::Directories){
            prepared.map_or_else(||value.bytes().filter(|b|matches!(*b,b'/'|b'\\')).count(),|p|p.depth(index))
        }else{0};
        let case_penalty=self.case_penalty(index,value,prepared);
        // Lowercase search is not an explicit spelling constraint. Keep
        // text quality, proximity, compact labels and provider context
        // ahead of its case preference. Explicit uppercase retains a
        // small additive preference, without excluding recovered hits.
        let case_cost=if self.case_preference.as_ref().is_some_and(|p|p.explicit_uppercase){
            case_penalty
        }else{0};
        let rank=self.sort_rank(text_rank,path_depth).saturating_add(case_cost);
        self.ranked_hit(Hit{index,value,rank,text_rank,path_depth,case_penalty},candidate.priority,candidate.frequency)
    }
    fn ranked_hit<'a>(&self,hit:Hit<'a>,priority:u8,frequency:u32)->Ranked<'a>{
        let value=hit.value;
        let leaf=if self.settings.sort==Sort::Rank&&matches!(self.settings.profile,Profile::Files|Profile::Directories)
            &&matches!(self.effective_mode(),Mode::Smart|Mode::Fuzzy){
            value.rsplit(['/', '\\']).next().unwrap_or(value)
        }else{value};
        Ranked{hit,sort:self.settings.sort,profile:self.settings.profile,mode:self.effective_mode(),
            priority,frequency,depth_weight:self.depth_weight(),compact_ties:self.compact_ties,
            label_len:if self.compact_ties{value.chars().count()}else{0},leaf}
    }

    // A lower bound on effective rank; proximity and case penalties are
    // nonnegative. Count every match but avoid constructing an expensive
    // ranking entry when it cannot possibly enter the existing top-k.
    fn cannot_enter(&self,heap:&BinaryHeap<Ranked<'_>>,index:usize,text_rank:u8)->bool{
        if heap.len()<self.settings.limit{return false;}
        heap.peek().is_some_and(|worst|match self.settings.sort{
            Sort::Rank=>text_rank>worst.hit.rank,
            Sort::Input=>index>worst.hit.index,
            Sort::Natural=>false,
        })
    }

    fn retain_candidate<'a>(&self,heap:&mut BinaryHeap<Ranked<'a>>,index:usize,candidate:Candidate<'a>,
        text_rank:u8,prepared:Option<&CandidateCorpus>){
        if !self.cannot_enter(heap,index,text_rank){
            retain(heap,self.ranked(index,candidate,text_rank,prepared),self.settings.limit);
        }
    }

    fn execution_fold<'a>(&self,index:usize,value:&'a str,prepared:Option<&'a CandidateCorpus>)->std::borrow::Cow<'a,str>{
        if let Some(corpus)=prepared{return corpus.folded_value(index,self.sensitive);}
        if self.sensitive {std::borrow::Cow::Borrowed(value)}
        else{rust_common_matching::fold_for_search(value)}
    }

    /// Przeszukuje iterator Candidate i może wywoływać `preview` z niepełnym
    /// wynikiem; nie każdy tryb gwarantuje podgląd. Końcowy Result jest autorytatywny.
    /// Callback działa synchronicznie w wywołującym wątku; gospodarz pilnuje rewizji
    /// i nie stosuje przestarzałych podglądów po anulowaniu.
    pub fn search_candidates_progressive<'a>(&self,candidates:impl IntoIterator<Item=Candidate<'a>>,cancel:&AtomicBool,preview:&mut dyn FnMut(&Results<'a>))->Result<Results<'a>,Cancelled>{
        self.search_indexed_progressive(candidates.into_iter().enumerate(),cancel,false,None,preview)
    }
    fn regex_predicates(&self)->Option<Vec<rust_common_matching::regex_query::Query>>{
        match &self.matcher{
            Matcher::Regex(q)=>Some(vec![q.clone()]),
            Matcher::Smart(q)=>q.regex_predicates(),
            _=>None,
        }
    }

    /// Regex-only hits all have text rank zero. Batch-select the best k
    /// under the existing total comparator, retaining at most 2*k entries.
    /// This avoids heap maintenance on large groups of equal-ranked hits.
    fn search_regex_indexed<'a>(&self,candidates:impl Iterator<Item=(usize,Candidate<'a>)>,
        cancel:&AtomicBool,prepared:Option<&'a CandidateCorpus>,after:Option<Ranked<'a>>,
        mut preview:Option<&mut dyn FnMut(&Results<'a>)>,
        regexes:Vec<rust_common_matching::regex_query::Query>)->Result<Results<'a>,Cancelled>{
        use std::time::{Duration,Instant};
        let limit=self.settings.limit;
        let mut rows=Vec::<Ranked<'a>>::new();
        let mut total_matches=0usize;
        let mut last=Instant::now();
        let mut published=false;
        for (index,candidate) in candidates{
            if cancel.load(AtomicOrdering::Relaxed){return Err(Cancelled);}
            if !regexes.iter().all(|q|q.rank(candidate.value).is_some()){continue;}
            total_matches+=1;
            let entry=self.ranked(index,candidate,0,prepared);
            if after.is_some_and(|cursor|entry<=cursor){continue;}
            rows.push(entry);
            if rows.len()>=2*limit{prune(&mut rows,limit);}
            if let Some(callback)=preview.as_deref_mut(){
                if !published||(total_matches%256==0&&last.elapsed()>=Duration::from_millis(100)){
                    prune(&mut rows,limit);
                    let mut view=rows.clone();
                    view.sort_unstable();
                    callback(&Results{hits:view.into_iter().map(|r|r.hit).collect(),total_matches});
                    last=Instant::now();published=true;
                }
            }
        }
        prune(&mut rows,limit);
        rows.sort_unstable();
        if cancel.load(AtomicOrdering::Relaxed){return Err(Cancelled);}
        Ok(Results{hits:rows.into_iter().map(|r|r.hit).collect(),total_matches})
    }

    fn search_indexed_progressive<'a>(&self,candidates:impl Iterator<Item=(usize,Candidate<'a>)>,cancel:&AtomicBool,prefiltered:bool,prepared:Option<&'a CandidateCorpus>,preview:&mut dyn FnMut(&Results<'a>))->Result<Results<'a>,Cancelled>{
        if let Some(regexes)=self.regex_predicates(){
            return self.search_regex_indexed(candidates,cancel,prepared,None,Some(preview),regexes);
        }
        let Matcher::Smart(matcher)=&self.matcher else{return self.search_indexed(candidates,cancel,prefiltered,prepared);};
        let use_signature=!prefiltered&&(self.allowed_missing>0||
            (self.required_chars!=0&&candidates.size_hint().1.unwrap_or(4096)>=1024));
        let pure_suffix=prefiltered&&matcher.pure_suffix();
        let mut correction_cache=(!pure_suffix&&matcher.benefits_from_cache_for_execution(prepared.is_some())&&candidates.size_hint().1.unwrap_or(4096)>=1024).then(||matcher.cache_for_execution(prepared.is_some()));
        use std::time::{Duration,Instant};
        let mut heap=BinaryHeap::<Ranked<'a>>::new();
        let mut count=0usize;
        let mut deferred=Vec::new();
        let mut last=Instant::now();
        let mut published=false;
        let publish=|heap:&BinaryHeap<Ranked<'a>>,count,preview:&mut dyn FnMut(&Results<'a>)|{
            let mut rows:Vec<_>=heap.iter().copied().collect();
            rows.sort_unstable();
            preview(&Results{hits:rows.into_iter().map(|r|r.hit).collect(),total_matches:count});
        };
        // A global first pass can delay the first typo-only hit by the
        // time needed to visit the entire corpus. Use bounded batches
        // instead: high-confidence hits in each batch precede correction,
        // and every candidate contributes exactly once to the final heap.
        const BATCH:usize=4096;
        let mut candidates=candidates;
        loop {
            let mut processed=false;
            for (i,(index,candidate)) in candidates.by_ref().take(BATCH).enumerate(){
                processed=true;
                if cancel.load(AtomicOrdering::Relaxed){return Err(Cancelled);}
                if use_signature&&!self.accepts_signature(corpus::signature(candidate.value)){continue;}
                let pass=if pure_suffix{hybrid::FirstPass::Final(0)}else{
                    let folded=self.execution_fold(index,candidate.value,prepared);
                    matcher.first_pass_cached(candidate.value,&folded,correction_cache.as_mut())
                };
                match pass{
                    hybrid::FirstPass::Reject=>{},
                    hybrid::FirstPass::Final(rank)=>{count+=1;self.retain_candidate(&mut heap,index,candidate,rank,prepared);}
                    hybrid::FirstPass::Deferred(normal)=>deferred.push((index,candidate,normal)),
                }
                if count>0&&(!published||(i%1024==0&&last.elapsed()>=Duration::from_millis(50))){
                    publish(&heap,count,preview);last=Instant::now();published=true;
                }
            }
            if !processed{break;}
            for (i,(index,candidate,normal)) in deferred.drain(..).enumerate(){
                if cancel.load(AtomicOrdering::Relaxed){return Err(Cancelled);}
                let folded=self.execution_fold(index,candidate.value,prepared);
                if let Some(rank)=matcher.finish_pass_prepared(candidate.value,&folded,normal,correction_cache.as_mut()){
                    count+=1;self.retain_candidate(&mut heap,index,candidate,rank,prepared);
                }
                if count>0&&(!published||(i%1024==0&&last.elapsed()>=Duration::from_millis(50))){
                    publish(&heap,count,preview);last=Instant::now();published=true;
                }
            }
            if count>0&&last.elapsed()>=Duration::from_millis(50){
                publish(&heap,count,preview);last=Instant::now();published=true;
            }
        }
        if cancel.load(AtomicOrdering::Relaxed){return Err(Cancelled);}
        Ok(Results{hits:heap.into_sorted_vec().into_iter().map(|r|r.hit).collect(),total_matches:count})
    }

    fn search_indexed<'a>(&self,candidates:impl Iterator<Item=(usize,Candidate<'a>)>,cancel:&AtomicBool,prefiltered:bool,prepared:Option<&'a CandidateCorpus>)->Result<Results<'a>,Cancelled>{
        self.search_indexed_after(candidates,cancel,prefiltered,prepared,None)
    }
    fn search_indexed_after<'a>(&self,candidates:impl Iterator<Item=(usize,Candidate<'a>)>,cancel:&AtomicBool,prefiltered:bool,prepared:Option<&'a CandidateCorpus>,after:Option<Ranked<'a>>)->Result<Results<'a>,Cancelled>{
        if let Some(regexes)=self.regex_predicates(){
            return self.search_regex_indexed(candidates,cancel,prepared,after,None,regexes);
        }
        let pure_suffix=prefiltered&&matches!(&self.matcher,Matcher::Smart(matcher) if matcher.pure_suffix());
        let use_signature=!prefiltered&&(self.allowed_missing>0||
            (self.required_chars!=0&&candidates.size_hint().1.unwrap_or(4096)>=1024));
        let mut correction_cache=match &self.matcher{
            Matcher::Smart(q) if !pure_suffix&&q.benefits_from_cache_for_execution(prepared.is_some())&&candidates.size_hint().1.unwrap_or(4096)>=1024=>Some(q.cache_for_execution(prepared.is_some())),
            _=>None,
        };
        let limit = self.settings.limit;
        let mut direct = (self.plan(candidates.size_hint().1) == Plan::Direct)
            .then(Vec::<Ranked<'a>>::new);
        let mut heap = BinaryHeap::<Ranked<'a>>::new();
        let mut total_matches = 0;
        for (index, candidate) in candidates {
            let value=candidate.value;
            if cancel.load(AtomicOrdering::Relaxed) { return Err(Cancelled); }
            if use_signature&&!self.accepts_signature(corpus::signature(value)){continue;}
            let text_rank=if pure_suffix{Some(0)}else if let Matcher::Smart(matcher)=&self.matcher{
                let folded=self.execution_fold(index,value,prepared);
                matcher.rank_prepared(value,&folded,correction_cache.as_mut())
            }else{self.rank(value)};
            if let Some(text_rank) = text_rank {
                total_matches += 1;
                if direct.is_none()&&self.cannot_enter(&heap,index,text_rank){continue;}
                let entry = self.ranked(index,candidate,text_rank,prepared);
                if after.is_some_and(|cursor|entry<=cursor){continue;}
                if let Some(entries) = &mut direct {
                    if entries.len() < DIRECT_MAX {
                        entries.push(entry);
                        continue;
                    }
                }
                // Defensive fallback if an iterator understates its size.
                if let Some(entries) = direct.take() {
                    for old in entries { retain(&mut heap, old, limit); }
                }
                retain(&mut heap, entry, limit);
            }
        }
        if cancel.load(AtomicOrdering::Relaxed) { return Err(Cancelled); }
        let ranked = if let Some(mut entries) = direct {
            entries.sort_unstable();
            entries.truncate(limit);
            entries
        } else { heap.into_sorted_vec() };
        Ok(Results { hits: ranked.into_iter().map(|r| r.hit).collect(), total_matches })
    }
}

fn prune<T:Ord>(rows:&mut Vec<T>,limit:usize){
    if rows.len()>limit{
        rows.select_nth_unstable(limit);
        rows.truncate(limit);
    }
}

fn retain<'a>(heap: &mut BinaryHeap<Ranked<'a>>, entry: Ranked<'a>, limit: usize) {
    if heap.len() < limit {
        heap.push(entry);
    } else if heap.peek().is_some_and(|worst| entry < *worst) {
        // Replace the root in one sift-down instead of pop + push.
        *heap.peek_mut().expect("nonempty bounded heap")=entry;
    }
}
