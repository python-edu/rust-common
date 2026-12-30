//! Jawne wyrażenia regularne Rust na całym tekście kandydata.
use regex::{Regex,RegexBuilder};
use std::ops::Range;

/// Skompilowane wyrażenie regularne dla pełnego kandydata; można je klonować do wykonania równoległego.
#[derive(Clone)]
pub struct Query(Regex);
impl Query {
    /// Kompiluje pattern ze wskazaną wielkością liter (flagi regex mogą ją nadpisać). Zwraca Query lub opis błędu składni/limitów wzorca; maksymalnie 4096 bajtów.
    pub fn new(pattern:&str,case_sensitive:bool)->Result<Self,String>{
        if pattern.len()>4096{return Err("Regex exceeds 4096 bytes".into());}
        RegexBuilder::new(pattern)
            .case_insensitive(!case_sensitive)
            .size_limit(1024*1024)
            .dfa_size_limit(2*1024*1024)
            .nest_limit(64)
            .build().map(Self).map_err(|e|e.to_string())
    }
    /// Sprawdza istnienie dopasowania w value. Zwraca Some(0) dla trafienia, None dla braku; brak rankingu fuzzy i ścieżkowego.
    pub fn rank(&self,value:&str)->Option<u8>{self.0.is_match(value).then_some(0)}
    /// Zwraca przedziały oryginalnych bajtów UTF-8 dla pierwszego dopasowania, rozszerzone do granic grafemów. Pusty match ma pustą listę; None oznacza brak trafienia.
    pub fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        let m=self.0.find(value)?;
        Some(crate::evidence::original(value,true,if m.is_empty(){vec![]}else{vec![m.range()]}))
    }
}


// Smart case ignores syntax-only uppercase letters (\D, \P{...}, (?U),
// named groups). Explicit inline (?i) and (?-i) still override the default.
/// Sprawdza, czy pattern zawiera literalną wielką literę (pomija typowe znaczniki składni). Używane do wyboru Smart Case, a nie do walidacji regex.
pub fn has_uppercase_literal(pattern:&str)->bool {
    let mut chars=pattern.chars().peekable();
    while let Some(c)=chars.next(){
        if c=='\\' {
            if let Some(escape)=chars.next(){
                if matches!(escape,'p'|'P'|'x'|'u'|'U') && chars.peek()==Some(&'{'){
                    chars.next();
                    for c in chars.by_ref(){if c=='}'{break;}}
                }else if matches!(escape,'p'|'P'){chars.next();}
                else if matches!(escape,'x'|'u'|'U'){
                    let n=if escape=='x'{2}else if escape=='u'{4}else{8};
                    for _ in 0..n{chars.next();}
                }
            }
        }else if c=='(' && chars.peek()==Some(&'?'){
            chars.next();
            if chars.peek()==Some(&'P'){chars.next();}
            if chars.peek()==Some(&'<'){
                chars.next();
                for c in chars.by_ref(){if c=='>'{break;}}
            }else{
                while chars.peek().is_some_and(|c|matches!(*c,'i'|'m'|'s'|'R'|'U'|'u'|'x'|'-')){chars.next();}
            }
        }else if c.is_uppercase(){return true;}
    }
    false
}
