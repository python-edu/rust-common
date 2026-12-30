//! Dosłowne dopasowanie bez akcentów z zachowaniem oryginalnych pozycji grafemów.
use crate::{evidence, fold};
use std::{borrow::Cow, ops::Range};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use unicode_segmentation::UnicodeSegmentation;

fn stroke(c:char)->char{
    match c{
        'ł'=>'l','Ł'=>'L','ø'=>'o','Ø'=>'O','đ'=>'d','Đ'=>'D','ħ'=>'h','Ħ'=>'H',
        _=>c,
    }
}
/// Zwraca iterator znaków z rozłożonego Unicode value, bez znaków łączących i z mapowaniem wybranych liter z kreską. Nie zmienia oryginału.
pub fn stripped_chars(value:&str)->impl Iterator<Item=char>+'_{
    value.nfd().filter(|&c|!is_combining_mark(c)).map(stroke)
}
/// Zwraca true dla tekstu z co najmniej jedną literą i wyłącznie literami lub znakami łączącymi.
pub fn plain_word(text:&str)->bool{
    text.chars().any(char::is_alphabetic)&&text.chars().all(|c|c.is_alphabetic()||is_combining_mark(c))
}
fn normalized(value:&str,sensitive:bool)->Cow<'_,str>{
    if value.is_ascii(){return fold(value,sensitive);}
    let folded=fold(value,sensitive);
    Cow::Owned(stripped_chars(&folded).collect())
}
/// Skompilowane dopasowanie dosłowne bez akcentów, używane jako korekta. Nie jest samodzielnym pełnym dopasowaniem Smart.
pub struct Query{ text:String, sensitive:bool, paths:bool, ascii:bool }
impl Query{
    /// Tworzy Query z text; sensitive wybiera wielkość liter, paths włącza preferencję końcowej nazwy ścieżki.
    pub fn new(text:&str,sensitive:bool,paths:bool)->Self{
        Self{text:normalized(text,sensitive).into_owned(),sensitive,paths,ascii:text.is_ascii()}
    }
    fn evaluate(&self,value:&str,trace:&mut evidence::Trace<'_>)->Option<u8>{
        if self.ascii&&value.is_ascii(){return None;}
        let folded=normalized(value,self.sensitive);
        self.evaluate_normalized(&folded,trace)
    }
    pub(crate) fn rank_folded(&self,value:&str,folded:&str)->Option<u8>{
        if self.ascii&&value.is_ascii(){return None;}
        if value.is_ascii(){self.evaluate_normalized(folded,&mut None)}
        else{
            let normalized:String=stripped_chars(folded).collect();
            self.evaluate_normalized(&normalized,&mut None)
        }
    }
    fn evaluate_normalized(&self,folded:&str,trace:&mut evidence::Trace<'_>)->Option<u8>{
        let offset=if self.paths{folded.rfind(['/', '\\']).map_or(0,|i|i+1)}else{0};
        if let Some(rank)=evidence::literal(&self.text,&folded[offset..],true,offset,trace){
            return Some(8+rank);
        }
        if offset>0{
            return evidence::literal(&self.text,&folded[..offset],true,0,trace).map(|rank|18+rank);
        }
        None
    }
    /// Zwraca ocenę korekty akcentów value lub None; oba napisy ASCII są pomijane, bo korekta nie jest wtedy potrzebna.
    pub fn rank(&self,value:&str)->Option<u8>{self.evaluate(value,&mut None)}
    /// Zwraca wybrane przedziały oryginalnych bajtów UTF-8 value na granicach grafemów lub None.
    pub fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        let mut spans=Vec::new();
        self.evaluate(value,&mut Some(&mut spans))?;
        let mut offset=0;
        let mut result=Vec::new();
        for (start,g) in value.grapheme_indices(true){
            let end=offset+normalized(g,self.sensitive).len();
            if spans.iter().any(|r|r.start<end&&offset<r.end){
                crate::push_range(&mut result,start..start+g.len());
            }
            offset=end;
        }
        Some(result)
    }
}
