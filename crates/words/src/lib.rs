//! Indeksuje słowa i identyfikatory z tekstów dostarczanych przez hosta.
//! Nie otwiera plików, nie zna edytora ani LSP. Host wybiera identyfikatory
//! źródeł, zakres, rewizje, moment odświeżenia i wstawienie podpowiedzi.
//!
//! # Przykład
//! ```
//! use rust_common_words::{Index, SourceKind};
//! let mut index = Index::default();
//! assert!(index.replace("main.py", 1, SourceKind::CurrentBuffer, "x = x + value"));
//! assert!(index.words().any(|(word, meta)| word == "x" && meta.frequency == 2));
//! ```
//! Po zmianie źródła można przekazać words do rust-common-search jako
//! nowy CandidateCorpus z metadanymi.

#![deny(missing_docs)]

use std::collections::{BTreeMap, HashMap};

/// Rodzaj źródła słów, definiuje priorytet w podpowiedziach.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SourceKind {
    /// Bieżący bufor (najwyższy priorytet).
    CurrentBuffer,
    /// Inny otwarty bufor.
    OpenBuffer,
    /// Plik projektu.
    Project,
    /// Słownik lub inne dane referencyjne.
    Dictionary,
}
impl SourceKind {
    /// Zwraca liczbowy priorytet: 0 bieżący bufor, 1 otwarty, 2 projekt, 3 słownik.
    pub fn priority(self)->u8 {match self{Self::CurrentBuffer=>0,Self::OpenBuffer=>1,Self::Project=>2,Self::Dictionary=>3}}
}

/// Zagregowane metadane jednego słowa we wszystkich zarejestrowanych źródłach.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WordMeta {
    /// Najlepszy (najmniejszy) priorytet spośród źródeł zawierających słowo.
    pub priority:u8,
    /// Suma wystąpień, ograniczona do u32::MAX.
    pub frequency:u32,
    /// Liczba źródeł zawierających słowo, ograniczona do u32::MAX.
    pub sources:u32,
}

/// Własność oryginalnego słowa wraz z metadanymi, zwracana w snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Word {
    /// Oryginalna pisownia: zachowuje wielkość liter i znaki.
    pub value:String,
    /// Scalona informacja o wystąpieniach i źródłach.
    pub meta:WordMeta,
}

/// Informacja o najlepszym źródle dokładnie zapisanego słowa.
/// Identyfikator jest pożyczony z indeksu; host sam nadaje mu nazwę do wyświetlenia.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceInfo<'a> {
    /// Oryginalny identyfikator przekazany do Index::replace.
    pub best_source_id: &'a str,
    /// Rodzaj najlepszego źródła.
    pub kind: SourceKind,
    /// Liczba wystąpień słowa w najlepszym źródle (nie we wszystkich).
    pub frequency: u32,
    /// Liczba innych różnych źródeł zawierających słowo, ograniczona do u32::MAX.
    pub other_sources: u32,
}

struct Source { revision:u64, kind:SourceKind, counts:HashMap<String,u32> }
#[derive(Default)]
struct Aggregate { frequency:u64, by_priority:[u64;4] }
impl Aggregate{
    fn meta(&self)->WordMeta{
        WordMeta{
            priority:self.by_priority.iter().position(|&n|n>0).expect("nonempty aggregate") as u8,
            frequency:self.frequency.min(u64::from(u32::MAX)) as u32,
            sources:self.by_priority.iter().sum::<u64>().min(u64::from(u32::MAX)) as u32,
        }
    }
}
/// Aktualizowany indeks słów ze źródeł. Default tworzy pusty indeks. Scalona lista nie wymaga ponownego złożenia wszystkich źródeł na każde zapytanie.
#[derive(Default)]
pub struct Index {
    sources:HashMap<String,Source>,
    // Maintain merged word counts when one source changes; do not walk
    // every project source again on each buffer revision.
    merged:BTreeMap<String,Aggregate>,
}

fn combining(c:char)->bool {
    matches!(c as u32,0x0300..=0x036f|0x1ab0..=0x1aff|0x1dc0..=0x1dff|0x20d0..=0x20ff|0xfe20..=0xfe2f)
}
fn token_char(c:char)->bool {c.is_alphanumeric()||c=='_'||combining(c)}
/// Zwraca iterator po tokenach oryginalnego text. Dopuszcza litery, cyfry,
/// podkreślenia i obsługiwane znaki łączące; token zaczyna się literą lub
/// podkreśleniem, ma znak alfanumeryczny i nie przekracza 128 znaków skalarnych.
/// Nie wykonuje parsowania składni.
pub fn tokens(text:&str)->impl Iterator<Item=&str> {
    text.split(|c:char|!token_char(c)).filter(|word|{
        word.chars().next().is_some_and(|c|c.is_alphabetic()||c=='_')
            &&word.chars().any(char::is_alphanumeric)&&word.chars().count()<=128
    })
}
impl Index {
    /// Zastępuje źródło o identyfikatorze `id` tekstem `text`, rodzajem `kind`
    /// i rosnącą `revision`. Zwraca true, jeśli źródło przyjęto; false dla
    /// rewizji równej lub starszej od aktualnie zapisanej. Bufor może zastąpić
    /// plik o tym samym ID. Host zapewnia aktualność nawet po remove (nie ma tombstone).
    pub fn replace(&mut self,id:&str,revision:u64,kind:SourceKind,text:&str)->bool {
        if self.sources.get(id).is_some_and(|s|s.revision>=revision){return false;}
        let mut counts=HashMap::<String,u32>::new();
        for word in tokens(text){
            let count=counts.entry(word.to_owned()).or_default();
            *count=count.saturating_add(1);
        }
        let source=Source{revision,kind,counts};
        if let Some(old)=self.sources.remove(id){self.subtract(&old);}
        let priority=usize::from(kind.priority());
        for (word,count) in &source.counts{
            let aggregate=self.merged.entry(word.clone()).or_default();
            aggregate.frequency+=u64::from(*count);
            aggregate.by_priority[priority]+=1;
        }
        self.sources.insert(id.to_owned(),source);
        true
    }
    fn subtract(&mut self,source:&Source){
        let priority=usize::from(source.kind.priority());
        for (word,count) in &source.counts{
            let empty={
                let aggregate=self.merged.get_mut(word).expect("source has aggregate");
                aggregate.frequency-=u64::from(*count);
                aggregate.by_priority[priority]-=1;
                aggregate.frequency==0
            };
            if empty{self.merged.remove(word);}
        }
    }
    /// Usuwa źródło o id i odejmuje jego wystąpienia. Zwraca true, jeśli istniało, false w przeciwnym razie.
    pub fn remove(&mut self,id:&str)->bool {
        let Some(old)=self.sources.remove(id) else{return false;};
        self.subtract(&old);
        true
    }
    /// Zwraca liczbę aktualnie zarejestrowanych źródeł.
    pub fn source_count(&self)->usize {self.sources.len()}
    /// Pożycza deterministyczną, scaloną listę (słowo, WordMeta) w kolejności pisowni. Nie tworzy kopii napisów ani nie przelicza całego projektu.
    pub fn words(&self)->impl Iterator<Item=(&str,WordMeta)> {
        self.merged.iter().map(|(value,aggregate)|(value.as_str(),aggregate.meta()))
    }
    /// Zwraca najlepsze źródło dokładnej pisowni słowa lub None, gdy go nie ma.
    /// Kolejność: najmniejszy priorytet, największa liczba wystąpień w źródle,
    /// następnie leksykograficznie najmniejszy ID (porządek Rust str, bez locale).
    /// Nie normalizuje pisowni, nie wykonuje I/O ani alokacji; sprawdza istniejące
    /// mapy źródeł, najwyżej raz na źródło. Wywołuj tylko dla końcowych wyników,
    /// z tego samego stanu indeksu, nie dla każdego kandydata.
    ///
    /// ```
    /// use rust_common_words::{Index, SourceKind};
    /// let mut index = Index::default();
    /// index.replace("main.py", 1, SourceKind::CurrentBuffer, "print");
    /// index.replace("util.py", 1, SourceKind::Project, "print print");
    /// let info = index.source_info("print").unwrap();
    /// assert_eq!(info.best_source_id, "main.py");
    /// assert_eq!(info.frequency, 1);
    /// assert_eq!(info.other_sources, 1);
    /// assert!(index.source_info("Print").is_none());
    /// ```
    pub fn source_info(&self, word: &str) -> Option<SourceInfo<'_>> {
        let aggregate = self.merged.get(word)?;
        let priority = aggregate.by_priority.iter().position(|&n| n > 0)?;
        let mut remaining = aggregate.by_priority[priority];
        let mut best: Option<(&str, SourceKind, u32)> = None;
        for (id, source) in &self.sources {
            if usize::from(source.kind.priority()) != priority {
                continue;
            }
            let Some(&frequency) = source.counts.get(word) else {
                continue;
            };
            let id = id.as_str();
            if best.map_or(true, |(best_id, _, best_frequency)| {
                frequency > best_frequency || (frequency == best_frequency && id < best_id)
            }) {
                best = Some((id, source.kind, frequency));
            }
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
        let other_sources = aggregate.by_priority.iter().sum::<u64>()
            .saturating_sub(1).min(u64::from(u32::MAX)) as u32;
        best.map(|(best_source_id, kind, frequency)| SourceInfo {
            best_source_id, kind, frequency, other_sources,
        })
    }

    /// Zwraca wektor Word z własnymi napisami i metadanymi, np. do przekazania innemu zadaniu.
    pub fn snapshot(&self)->Vec<Word> {
        self.words().map(|(value,meta)|Word{value:value.to_owned(),meta}).collect()
    }
}
