//! Połączenie Smart, ścisłych członów Regex oraz ograniczonych korekt literówek, akcentów i separatorów. Wewnętrzne połączenie z rust-common-search.
use crate::{accent, fold, regex_query, smart, typo};
use std::ops::Range;

struct Part {
    text:String,
    probe:Option<usize>,
    normal:smart::Query,
    correction:Option<typo::Query>,
    stem:Option<StemCorrection>,
    accents:Option<accent::Query>,
    separator:Option<Separator>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Method { Normal, Separator, Accent, Typo, Stem }
/// Informacja o metodach zwycięskiego dopasowania Smart, bez wyniku sortowania.
#[derive(Clone, Copy, Default)]
pub struct Diagnostics {
    /// Zwycięskie dopasowanie skorzystało z korekty literówki.
    pub used_typo:bool,
    /// Zwycięskie dopasowanie skorzystało z korekty akcentów.
    pub used_accent:bool,
}
/// Wewnętrzne API search: stan po pierwszym etapie dopasowania.
pub enum FirstPass {
    /// Kandydat odrzucony; nie wymaga korekty.
    Reject,
    /// Końcowa ocena już znana.
    Final(
        /// Końcowa ocena dopasowania.
        u8
    ),
    /// Stan do rozpatrzenia w korekcie; należy użyć tej samej Query i tego samego kandydata.
    Deferred(
        /// Zachowany stan korekty.
        Deferred
    ),
}
/// Wewnętrzne API search: przechowywany stan pierwszego etapu, tylko dla jednego kandydata tej samej Query.
#[derive(Clone,Copy)]
pub struct Deferred{normal:Option<u8>,probes:smart::Probes}
/// Wewnętrzne API search: ograniczone cache dla jednego wykonania tej samej Query. Nie współdziel między różnymi zapytaniami.
pub struct Cache{parts:Vec<Option<typo::Cache>>,normal:Option<smart::Cache>}
/// Wewnętrzne API search: skompilowane połączenie Smart, Regex, korekt literówek, akcentów i separatorów. Zwykły klient używa Query z rust-common-search.
pub struct Query {
    paths:bool,
    sensitive:bool,
    hard_literals:Vec<String>,
    dot_keys:Vec<usize>,
    normal:smart::Query,
    regexes:Vec<regex_query::Query>,
    parts:Vec<Part>,
    has_approx:bool,
    regex_only:bool,
}
impl Query{
    /// Kompiluje text, z flagami sensitive, paths, directory, jakością quality, budżetem cap i flagą accents. Regex dziedziczy sensitive. Zwraca Query lub opis błędnego wzorca.
    pub fn new(text:&str,sensitive:bool,paths:bool,directory:bool,quality:smart::Quality,cap:u8,accents:bool)->Result<Self,String>{
        Self::new_with_regex_case(text,sensitive,paths,directory,quality,cap,accents,false)
    }
    /// Jak new, ale smart_regex_case=true pozwala każdemu członowi Regex ustalić własną wielkość liter. Zwraca Query lub opis błędu.
    pub fn new_with_regex_case(text:&str,sensitive:bool,paths:bool,directory:bool,quality:smart::Quality,cap:u8,accents:bool,smart_regex_case:bool)->Result<Self,String>{
        let (words,patterns)=parse(text)?;
        let regexes=patterns.iter().map(|p|regex_query::Query::new(p,
            if smart_regex_case{regex_query::has_uppercase_literal(p)}else{sensitive})).collect::<Result<Vec<_>,_>>()?;
        let (minimum,two_at)=match quality{
            smart::Quality::Broad=>(4,7),
            smart::Quality::Balanced=>(4,7),
            smart::Quality::Strict=>(4,8),
        };
        let plain=if regexes.is_empty(){text.to_owned()}else{words.join(" ")};
        let normal=smart::Query::with_quality(&plain,sensitive,paths,directory,quality);
        // Dot literals in path profiles are strict whole-path substrings,
        // never fuzzy or typo. Test these before any expensive approximation.
        let hard_literals=if paths{
            words.iter().filter(|w|w.starts_with('.')&&!w.contains(['*','^','$','/','\\']))
                .map(|w|fold(w,sensitive).into_owned())
                .chain(words.iter().filter_map(|w|filename_parts(w).map(|(_,suffix)|fold(suffix,sensitive).into_owned())))
                .collect()
        }else{Vec::new()};
        // Every literal dot+two ASCII alphanumeric characters in a strict
        // pattern must occur in the candidate. This is a necessary, never
        // sufficient condition; even case-sensitive queries use a lowercase
        // superset key. No keys are inferred from fuzzy words or regex.
        let mut dot_keys=Vec::new();
        if paths{
            for word in &words{
                if let Some((_,suffix))=filename_parts(word){
                    let lower=suffix.to_lowercase();
                    dot_keys.extend(lower.as_bytes().windows(3).filter_map(dot_key));
                }
                if word.starts_with('^')||word.ends_with('$')||word.contains('*')||
                    (word.starts_with('.')&&!word.contains(['/', '\\'])){
                    let lower=word.to_lowercase();
                    dot_keys.extend(lower.as_bytes().windows(3).filter_map(dot_key));
                }
            }
        }
        dot_keys.sort_unstable();dot_keys.dedup();
        let mut parts:Vec<_>=words.into_iter().map(|text|{
            let correction=if typo::budget(&text,minimum,two_at,cap)>0{
                typo::Query::new_smart(&text,sensitive,paths,minimum,two_at,cap)
            }else{None};
            let stem=if paths{
                filename_parts(&text).and_then(|(name,suffix)|StemCorrection::new(name,suffix,sensitive,minimum,two_at,cap))
            }else{None};
            let accents=(accents&&accent::plain_word(&text)).then(||accent::Query::new(&text,sensitive,paths));
            let probe=normal.probe_index(&text);
            let normal=smart::Query::with_quality(&text,sensitive,paths,directory,quality);
            let separator=Separator::new(&text,sensitive,paths);
            Part{text,probe,normal,correction,stem,accents,separator}
        }).collect();
        // Hard structural/numeric clauses first. Among equally expensive
        // terms, longer terms usually reject more candidates. Scores are
        // nonnegative and commutative; this is evaluation order only.
        parts.sort_by_key(|p|(p.correction.is_some()||p.stem.is_some(),p.accents.is_some(),std::cmp::Reverse(p.text.chars().count())));
        let regex_only=parts.is_empty()&&!regexes.is_empty();
        let has_approx=parts.iter().any(|p|p.correction.is_some()||p.stem.is_some()||p.accents.is_some()||p.separator.is_some());
        Ok(Self{paths,sensitive,hard_literals,dot_keys,normal,regexes,parts,has_approx,regex_only})
    }
    /// Wewnętrzne API: zwraca indeksy koniecznych fragmentów ASCII po kropce, bez gwarancji kompletnego dopasowania.
    pub fn dot_keys(&self)->&[usize]{&self.dot_keys}
    /// Wewnętrzne API: true, gdy dokładne ograniczenie końcówki nazwy jest wystarczającym pełnym predykatem.
    pub fn pure_suffix(&self)->bool{
        if !self.paths||!self.regexes.is_empty()||self.parts.len()!=1{return false;}
        let text=&self.parts[0].text;
        let literal=text.strip_prefix('*').or_else(||text.strip_suffix('$'));
        literal.is_some_and(|s|!s.is_empty()&&!s.contains(['*','^','$','/','\\']))&&
            self.leaf_constraints().1.is_some()
    }
    /// Wewnętrzne API: true, gdy zapytanie składa się wyłącznie z jawnych członów Regex.
    pub fn regex_only(&self)->bool{self.regex_only}
    /// Wewnętrzne API: klonuje skompilowane predykaty dla zapytania wyłącznie Regex, w przeciwnym razie None.
    pub fn regex_predicates(&self)->Option<Vec<regex_query::Query>>{
        self.regex_only.then(||self.regexes.clone())
    }
    /// Zwraca liczbę jawnych członów Regex.
    pub fn regex_count(&self)->usize{self.regexes.len()}
    /// Wewnętrzne API: opcjonalny konieczny prefiks i sufiks końcowej nazwy. Nie oznacza automatycznie dopasowania całości.
    pub fn leaf_constraints(&self)->(Option<&str>,Option<&str>){self.normal.leaf_constraints()}
    /// Wewnętrzne API: iterator dosłownych członów i budżetów brakujących znaków; Regex nie tworzy własnej sygnatury.
    pub fn signature_terms(&self)->impl Iterator<Item=(&str,u8)>{
        self.parts.iter().map(|p|(p.text.as_str(),p.correction.as_ref().map_or_else(||p.stem.as_ref().map_or(0,|s|s.query.total_budget()),typo::Query::total_budget)))
    }
    /// Wewnętrzne API: tworzy cache dla przygotowanego wykonania tej samej Query.
    pub fn cache(&self)->Cache{self.cache_for_execution(true)}
    /// Wewnętrzne API: tworzy cache dopasowany do ścieżki prepared (przygotowane dane lub bezpośredni iterator).
    pub fn cache_for_execution(&self,prepared:bool)->Cache{
        let mut count=0;
        Cache{normal:(prepared&&self.normal_cache_worthwhile()).then(smart::Cache::new),parts:self.parts.iter().map(|p|{
            if count>=8{return None;}
            p.correction.as_ref().map(|q|{count+=1;q.cache()})
        }).collect()}
    }
    fn normal_cache_worthwhile(&self)->bool{
        self.paths&&(self.parts.len()>1||self.parts.iter().any(|p|p.text.chars().count()>=4))
    }
    /// Wewnętrzne API: wskazuje, czy warto utworzyć cache dla przygotowanego wykonania.
    pub fn benefits_from_cache(&self)->bool{
        self.benefits_from_cache_for_execution(true)
    }
    /// Wewnętrzne API: wskazuje, czy warto utworzyć cache przy danej ścieżce prepared.
    pub fn benefits_from_cache_for_execution(&self,prepared:bool)->bool{
        (prepared&&self.normal_cache_worthwhile())||self.parts.iter().any(|p|p.correction.is_some())
    }
    fn hard_match(&self,folded:&str)->bool{
        self.hard_literals.iter().all(|term|folded.contains(term.as_str()))
    }
    /// Zwraca ocenę value (mniej = lepiej) lub None.
    pub fn rank(&self,value:&str)->Option<u8>{
        if self.regex_only{return self.regexes.iter().all(|r|r.rank(value).is_some()).then_some(0);}
        self.evaluate(value,None).map(|(r,_)|r)
    }
    /// Wewnętrzne API: ocenia value, używając folded (oryginał dla sensitive, lowercase dla pozostałych) i opcjonalnego cache tej samej Query. Zwraca ocenę lub None.
    pub fn rank_prepared(&self,value:&str,folded:&str,mut cache:Option<&mut Cache>)->Option<u8>{
        match self.first_pass_cached(value,folded,cache.as_deref_mut()){
            FirstPass::Reject=>None,
            FirstPass::Final(rank)=>Some(rank),
            FirstPass::Deferred(normal)=>self.finish_pass_prepared(value,folded,normal,cache),
        }
    }
    /// Zwraca flagi korekty value; dla braku trafienia obie są false.
    pub fn diagnostics(&self,value:&str)->Diagnostics{
        self.evaluate(value,None).map_or(Diagnostics::default(),|(_,d)|d)
    }
    /// Zwraca wybrane zakresy oryginalnych bajtów UTF-8 value lub None.
    pub fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        self.explain(value).map(|(spans,_)|spans)
    }
    /// Zwraca zakresy oryginalnych bajtów UTF-8 i Diagnostics w jednym przebiegu, albo None gdy value nie pasuje.
    pub fn explain(&self,value:&str)->Option<(Vec<Range<usize>>,Diagnostics)>{
        let mut spans=Vec::new();
        let (_,diagnostics)=self.evaluate(value,Some(&mut spans))?;
        spans.sort_by_key(|r|(r.start,r.end));
        let mut merged=Vec::new();
        for r in spans{crate::push_range(&mut merged,r);}
        Some((merged,diagnostics))
    }
    /// Wewnętrzne API: normalizuje value i zwraca stan pierwszego etapu. Deferred trzeba dokończyć z tym samym kandydatem.
    pub fn first_pass(&self,value:&str)->FirstPass{
        let folded=fold(value,self.sensitive);
        self.first_pass_prepared(value,&folded)
    }
    /// Wewnętrzne API: pierwszy etap z wcześniej przygotowanym folded zgodnym z polityką case.
    pub fn first_pass_prepared(&self,value:&str,folded:&str)->FirstPass{self.first_pass_cached(value,folded,None)}
    /// Wewnętrzne API: pierwszy etap z folded i opcjonalnym cache tej samej Query. Zwraca FirstPass.
    pub fn first_pass_cached(&self,value:&str,folded:&str,cache:Option<&mut Cache>)->FirstPass{
        if !self.hard_match(folded)||self.regexes.iter().any(|r|r.rank(value).is_none()){return FirstPass::Reject;}
        let mut probes=[None;8];
        let normal=self.normal.rank_folded_probed(folded,value,cache.and_then(|c|c.normal.as_mut()),&mut probes);
        if self.has_approx&&normal.is_none_or(|r|r>=24){FirstPass::Deferred(Deferred{normal,probes})}
        else{normal.map_or(FirstPass::Reject,FirstPass::Final)}
    }
    /// Wewnętrzne API: dokańcza Deferred dla tego samego value i Query. Zwraca ocenę końcową lub None.
    pub fn finish_pass(&self,value:&str,deferred:Deferred)->Option<u8>{
        let folded=fold(value,self.sensitive);
        self.finish_pass_prepared(value,&folded,deferred,None)
    }
    /// Wewnętrzne API: dokańcza Deferred z tym samym value, folded i opcjonalnym cache tej samej Query; zwraca ocenę lub None.
    pub fn finish_pass_prepared(&self,value:&str,folded:&str,deferred:Deferred,cache:Option<&mut Cache>)->Option<u8>{
        self.finish(value,folded,deferred,None,cache).map(|(r,_)|r)
    }
    fn evaluate(&self,value:&str,mut spans:Option<&mut Vec<Range<usize>>>)->Option<(u8,Diagnostics)>{
        let folded=fold(value,self.sensitive);
        if !self.hard_match(&folded){return None;}
        for regex in &self.regexes{
            if let Some(out)=spans.as_deref_mut(){out.extend(regex.match_ranges(value)?);}
            else{regex.rank(value)?;}
        }
        let mut probes=[None;8];
        let normal=self.normal.rank_folded_probed(&folded,value,None,&mut probes);
        self.finish(value,&folded,Deferred{normal,probes},spans,None)
    }
    fn finish(&self,value:&str,folded:&str,deferred:Deferred,mut spans:Option<&mut Vec<Range<usize>>>,mut cache:Option<&mut Cache>)->Option<(u8,Diagnostics)>{
        let Deferred{normal,probes}=deferred;
        let mut corrected_rank=0u8;
        let mut diag=Diagnostics::default();
        let mut used_separator=false;
        let mut possible=self.has_approx&&normal.is_none_or(|rank|rank>=24);
        if possible{
            for (i,p) in self.parts.iter().enumerate() {
                let base=if self.parts.len()==1{normal}else if let Some(saved)=p.probe.and_then(|i|probes[i]){saved}else if let Some(memo)=cache.as_deref_mut().and_then(|c|c.normal.as_mut()){p.normal.rank_folded_cached(folded,value,memo)}else{p.normal.rank_folded(folded,value)};
                let part_cache=cache.as_deref_mut().and_then(|c|c.parts[i].as_mut());
                let Some((rank,method))=p.best(value,folded,base,part_cache) else{possible=false;break;};
                corrected_rank=corrected_rank.saturating_add(rank);
                // All remaining costs are nonnegative. Once a correction
                // cannot beat the normal result, avoid further edit distances.
                if normal.is_some_and(|r|corrected_rank>=r){possible=false;break;}
                used_separator|=method==Method::Separator;
                diag.used_typo|=matches!(method,Method::Typo|Method::Stem);
                diag.used_accent|=method==Method::Accent;
            }
        }
        if possible&&(used_separator||diag.used_typo||diag.used_accent)&&normal.is_none_or(|r|corrected_rank<r){
            if let Some(out)=spans.as_deref_mut(){
                for p in &self.parts{
                    let base=if self.parts.len()==1{normal}else{p.normal.rank_folded(folded,value)};
                    let (_,method)=p.best(value,folded,base,None)?;
                    out.extend(match method{
                        Method::Normal=>p.normal.match_ranges(value)?,
                        Method::Separator=>p.separator.as_ref()?.match_ranges(value)?,
                        Method::Accent=>p.accents.as_ref()?.match_ranges(value)?,
                        Method::Typo=>p.correction.as_ref()?.match_ranges(value)?,
                        Method::Stem=>p.stem.as_ref()?.match_ranges(value)?,
                    });
                }
            }
            return Some((corrected_rank,diag));
        }
        let rank=normal?;
        if let Some(out)=spans.as_deref_mut(){out.extend(self.normal.match_ranges(value)?);}
        Some((rank,Diagnostics::default()))
    }
}
impl Part {
    fn best(&self,value:&str,folded:&str,base:Option<u8>,cache:Option<&mut typo::Cache>)->Option<(u8,Method)>{
        if base.is_some_and(|rank|rank<24){return base.map(|r|(r,Method::Normal));}
        let mut best=base.map(|r|(r,Method::Normal));
        if let Some((r,_))=self.separator.as_ref().and_then(|q|q.find(folded)){
            if best.is_none_or(|(old,_)|r<old){best=Some((r,Method::Separator));}
        }
        // Accent recovery may be stronger than a separator variant.
        if let Some(r)=self.accents.as_ref().and_then(|q|q.rank_folded(value,folded)){
            if best.is_none_or(|(old,_)|r<old){best=Some((r,Method::Accent));}
        }
        if best.is_some_and(|(r,_)|r<24){return best;}
        if let Some((r,_))=self.stem.as_ref().and_then(|q|q.find(folded)){
            if best.is_none_or(|(old,_)|r<old){best=Some((r,Method::Stem));}
        }
        if let Some(r)=self.correction.as_ref().and_then(|q|if let Some(cache)=cache{q.rank_folded_cached(folded,cache)}else{q.rank_folded(folded)}).map(|r|24+r){
            if best.is_none_or(|(old,_)|r<old){best=Some((r,Method::Typo));}
        }
        best
    }
}

/// A plain alphabetic filename stem plus one or several literal dotted
/// fragments. Do not reinterpret a bare .ext, wildcard, anchor or path.
fn filename_parts(text:&str)->Option<(&str,&str)>{
    let (stem,rest)=text.split_once('.')?;
    let core=rest.strip_suffix('.').unwrap_or(rest);
    if !(4..=64).contains(&stem.chars().count())||!stem.chars().all(char::is_alphabetic)||
        (!rest.is_empty()&&(core.is_empty()||!core.split('.').all(|segment|!segment.is_empty()&&segment.bytes().all(|b|b.is_ascii_alphanumeric())))){
        return None;
    }
    Some((stem,&text[stem.len()..]))
}
struct StemCorrection{query:typo::Query,suffix:String,sensitive:bool}
impl StemCorrection{
    fn new(name:&str,suffix:&str,sensitive:bool,minimum:usize,two_at:usize,cap:u8)->Option<Self>{
        if typo::budget(name,minimum,two_at,cap)==0{return None;}
        Some(Self{query:typo::Query::new_smart(name,sensitive,false,minimum,two_at,cap)?,
            suffix:fold(suffix,sensitive).into_owned(),sensitive})
    }
    fn find(&self,field:&str)->Option<(u8,Range<usize>)>{
        let leaf=field.rfind(['/', '\\']).map_or(0,|i|i+1);
        let mut best=None;
        // The entire alphabetic word immediately before the literal
        // suffix is the stem. Never correct a word in another component.
        for (start,_) in field.match_indices(self.suffix.as_str()){
            let mut begin=start;
            for c in field[..start].chars().rev(){
                if !c.is_alphabetic(){break;}
                begin-=c.len_utf8();
            }
            if begin==start{continue;}
            if let Some(distance)=self.query.whole_rank_folded(&field[begin..start]){
                let end=start+self.suffix.len();
                let rank=24+distance*2+if start<leaf{4}else{0};
                if best.as_ref().is_none_or(|(old,_)|rank<*old){best=Some((rank,begin..end));}
            }
        }
        best
    }
    fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        let (_,range)=self.find(&fold(value,self.sensitive))?;
        Some(crate::evidence::original(value,self.sensitive,vec![range]))
    }
}

// A small ordinary-word equivalence, not a second fuzzy matcher.
// Only join adjacent letters/digits through a short separator run.
struct Separator{chars:Vec<char>,explicit:bool,sensitive:bool,paths:bool}
impl Separator{
    fn new(text:&str,sensitive:bool,paths:bool)->Option<Self>{
        let sep=|c|matches!(c,'_'|'-'|' ');
        if !text.chars().any(char::is_alphabetic)||!text.chars().all(|c|c.is_alphanumeric()||sep(c))||
            text.starts_with(sep)||text.ends_with(sep){return None;}
        let explicit=text.contains(sep);
        let chars:Vec<_>=fold(text,sensitive).chars().filter(|&c|!sep(c)).collect();
        if !(4..=64).contains(&chars.len()){return None;}
        Some(Self{chars,explicit,sensitive,paths})
    }
    fn find(&self,field:&str)->Option<(u8,Range<usize>)>{
        let leaf=if self.paths{field.rfind(['/', '\\']).map_or(0,|i|i+1)}else{0};
        // Most ordinary names do not need a separator recovery at all.
        // In filesystem profiles, both literal leaf and literal parent
        // matches outrank a separator variant. Keep recovery below typo
        // correction (24+) and distinguish the leaf from a parent.
        let leaf_rank=if self.paths{22}else{12};
        self.scan(&field[leaf..]).map(|r|(leaf_rank,leaf+r.start..leaf+r.end))
            .or_else(||self.scan(&field[..leaf]).map(|r|(23,r)))
    }
    fn scan(&self,field:&str)->Option<Range<usize>>{
        if !self.explicit&&!field.contains(['_', '-', ' ']){return None;}
        let first=self.chars[0];
        for (start,_) in field.match_indices(first){
            let mut end=start+first.len_utf8();
            let mut changed=self.explicit;
            let mut iter=field[end..].chars();
            let mut matched=true;
            for expected in &self.chars[1..]{
                let mut next=iter.next();
                let mut skipped=0;
                while next.is_some_and(|c|matches!(c,'_'|'-'|' '))&&skipped<4{
                    let c=next.unwrap();end+=c.len_utf8();skipped+=1;changed=true;next=iter.next();
                }
                if next!=Some(*expected){matched=false;break;}
                end+=expected.len_utf8();
            }
            if matched&&changed{return Some(start..end);}
        }
        None
    }
    fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        let (_,range)=self.find(&fold(value,self.sensitive))?;
        Some(crate::evidence::original(value,self.sensitive,vec![range]))
    }
}

/// Sprawdza, czy text po składniowym rozdzieleniu zawiera człon r:. Zwraca bool lub błąd składni członów, nie waliduje samych wyrażeń regularnych.
pub fn has_inline_regex(text:&str)->Result<bool,String>{
    Ok(!parse(text)?.1.is_empty())
}

/// Wykrywa wielkie litery w słowach i literałach Regex, pomijając typowe znaczniki składni. Zwraca bool lub błąd rozdzielenia członów.
pub fn has_uppercase(text:&str)->Result<bool,String>{
    let (words,patterns)=parse(text)?;
    Ok(words.iter().any(|w|w.chars().any(char::is_uppercase)) ||
       patterns.iter().any(|p|regex_query::has_uppercase_literal(p)))
}

fn parse(text:&str)->Result<(Vec<String>,Vec<String>),String>{
    let mut rest=text.trim_start();
    let mut words=Vec::new();
    let mut patterns=Vec::new();
    let mut total_pattern_bytes=0;
    while !rest.is_empty(){
        if let Some(body)=rest.strip_prefix("r:"){
            if body.is_empty(){return Err("r: requires a regular expression".into());}
            let (pattern,tail)=if let Some(quoted)=body.strip_prefix('"'){
                let mut pattern=String::new();
                let mut chars=quoted.char_indices();
                let end=loop{
                    let Some((i,c))=chars.next() else{return Err("Unclosed quoted r: expression".into());};
                    if c=='"'{break i+1;}
                    if c=='\\'{
                        if let Some((_,next))=chars.next(){
                            if next!='"'{pattern.push('\\');}
                            pattern.push(next);
                        }else{return Err("Unclosed quoted r: expression".into());}
                    }else{pattern.push(c);}
                };
                let tail=&quoted[end..];
                if !tail.is_empty()&&!tail.starts_with(char::is_whitespace){
                    return Err("Separate r: expressions with whitespace".into());
                }
                (pattern,tail)
            }else{
                let end=body.find(char::is_whitespace).unwrap_or(body.len());
                (body[..end].to_owned(),&body[end..])
            };
            if pattern.is_empty(){return Err("r: requires a regular expression".into());}
            total_pattern_bytes+=pattern.len();
            if patterns.len()>=8||total_pattern_bytes>4096{return Err("At most 8 inline regex clauses and 4096 combined bytes".into());}
            patterns.push(pattern);
            rest=tail.trim_start();
        }else{
            let end=rest.find(char::is_whitespace).unwrap_or(rest.len());
            words.push(rest[..end].to_owned());
            rest=rest[end..].trim_start();
        }
    }
    Ok((words,patterns))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn first_pass_probes_preserve_scalar_correction_scores(){
        for directory in [false,true]{
            for text in ["13 wali","numpy docs","hanower numpy","myshare config","config config",
                "foo bar baz qux one two three four five","r:^project config","^my config","07 foto","łodź config"]{
                let q=Query::new(text,false,true,directory,smart::Quality::Balanced,2,true).unwrap();
                let mut cache=q.cache();
                for parent in ["projects/13_walidacja","project7/docs/numpy","Hanover/my_share","Łódź/07_foto","config","project/config config"]{
                    for name in ["config.py","numpy.html","my-share.rs","walidacja","foo","config config.py","07_foto","hanower"]{
                        let value=format!("{parent}/{name}");
                        let folded=fold(&value,false);
                        let expected=if q.hard_match(&folded)&&q.regexes.iter().all(|r|r.rank(&value).is_some()){
                            let normal=q.normal.rank_folded(&folded,&value);
                            q.finish(&value,&folded,Deferred{normal,probes:[None;8]},None,None).map(|(rank,_)|rank)
                        }else{None};
                        assert_eq!(q.rank(&value),expected,"{text}: {value}");
                        assert_eq!(q.rank_prepared(&value,&folded,Some(&mut cache)),expected,"cached {text}: {value}");
                    }
                }
            }
        }
    }
    #[test] fn parser(){
        assert_eq!(parse(r#"r:^\d{2} Adam r:"Adam Kowalski" *.pdf"#).unwrap(),
            (vec!["Adam".to_owned(),"*.pdf".to_owned()],vec![r"^\d{2}".to_owned(),"Adam Kowalski".to_owned()]));
        assert_eq!(parse(r#"r:"a\"b" r:"x\\y""#).unwrap().1,vec!["a\"b",r"x\\y"]);
        for bad in ["r:","r: x","r:\"unfinished","r:\"x\"y","r:\"\""]{assert!(parse(bad).is_err(),"{bad}");}
    }
}

/// Wewnętrzne API: liczba kluczy indeksu dosłownych fragmentów kropka + dwa znaki ASCII.
pub const DOT_KEY_COUNT:usize=36*36;
/// Wewnętrzne API: zwraca klucz dla dokładnie trzech bajtów: kropki i dwóch znaków ASCII alfanumerycznych, niezależnie od wielkości liter; inaczej None.
pub fn dot_key(bytes:&[u8])->Option<usize>{
    fn digit(b:u8)->Option<usize>{
        match b.to_ascii_lowercase(){
            a @ b'a'..=b'z'=>Some((a-b'a') as usize),
            n @ b'0'..=b'9'=>Some(26+(n-b'0') as usize),
            _=>None,
        }
    }
    if bytes.len()!=3||bytes[0]!=b'.'{return None;}
    Some(digit(bytes[1])?*36+digit(bytes[2])?)
}
