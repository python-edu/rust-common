//! Ograniczona odległość edycyjna słów i ich początków, bez globów i dowolnych podciągów.
use crate::{evidence, fold};
use std::{collections::HashMap, ops::Range};
const MAX_WORD:usize=64;
const WIDTH:usize=MAX_WORD+3;

/// Zwraca budżet korekt dla alfabetowego text: od minimum jedna, od two_at dwie, ograniczone cap. Niedozwolone lub zbyt długie słowo daje 0.
pub fn budget(text:&str, minimum:usize, two_at:usize, cap:u8)->u8 {
    if !text.chars().all(char::is_alphabetic){return 0;}
    let n=text.chars().count();
    if n<minimum||n>MAX_WORD {0}else if n>=two_at {cap.min(2)}else{cap.min(1)}
}

struct Term { text:String, chars:Vec<char>, max:u8, mask:u32, sensitive:bool, smart:bool }
/// Wielokrotnego użytku ograniczona korekta odległości edycyjnej słów lub ich początków.
pub struct Query { terms:Vec<Term>, sensitive:bool, paths:bool }
type Distances=HashMap<Box<str>,Option<(u8,usize)>>;
#[derive(Default)]
struct TermCache{
    words:Distances,
    parents:HashMap<Box<str>,Option<u8>>,
}
/// Wewnętrzne API: ograniczona pamięć wyników korekty dla jednego wykonania tej samej Query.
pub struct Cache{terms:Vec<TermCache>}
const WORD_CACHE_LIMIT:usize=8192;
const PARENT_CACHE_LIMIT:usize=4096;
const MAX_PARENT_BYTES:usize=512;

impl Query {
    /// Tworzy Query z 1–8 słów alfabetowych o długości do 64 znaków skalarnych, flagą sensitive, paths, progiem minimum/two_at i budżetem cap. Zwraca None dla niedozwolonych słów lub rozmiarów, nie kompiluje glob ani regex.
    pub fn new(text:&str,sensitive:bool,paths:bool,minimum:usize,two_at:usize,cap:u8)->Option<Self>{
        let terms:Vec<_>=text.split_whitespace().map(|word|{
            let max=budget(word,minimum,two_at,cap);
            let text=fold(word,sensitive).into_owned();
            let chars=text.chars().collect::<Vec<_>>();
            if !word.chars().all(char::is_alphabetic)||chars.len()>MAX_WORD{return None;}
            let mask=ascii_mask(text.as_bytes());
            Some(Term{text,chars,max,mask,sensitive,smart:false})
        }).collect::<Option<_>>()?;
        if terms.is_empty()||terms.len()>8{return None;}
        Some(Self{terms,sensitive,paths})
    }
    /// Smart does not recover an unrelated word by deleting two leading
    /// letters. Explicit Typo retains its full edit-distance semantics.
    pub(crate) fn new_smart(text:&str,sensitive:bool,paths:bool,minimum:usize,two_at:usize,cap:u8)->Option<Self>{
        let mut query=Self::new(text,sensitive,paths,minimum,two_at,cap)?;
        for term in &mut query.terms{term.smart=true;}
        Some(query)
    }
    /// Whole alphabetic stem, not a prefix. Used only when Smart also
    /// verifies an adjacent literal dotted suffix.
    pub(crate) fn whole_rank_folded(&self,word:&str)->Option<u8>{
        if self.terms.len()!=1{return None;}
        self.terms[0].whole_distance(word)
    }
    /// Zwraca sumę budżetów korekty wszystkich członów. Nie oznacza faktycznej liczby zmian w konkretnym trafieniu.
    pub fn total_budget(&self)->u8 {self.terms.iter().map(|t|t.max).sum()}
    /// Zwraca ocenę odległości edycyjnej value (mniej = lepiej) lub None. W profilu ścieżek uwzględnia preferencję końcowej nazwy.
    pub fn rank(&self,value:&str)->Option<u8>{
        let folded=fold(value,self.sensitive);
        self.evaluate(&folded,&mut None)
    }
    pub(crate) fn rank_folded(&self,value:&str)->Option<u8>{
        self.evaluate(value,&mut None)
    }
    /// Wewnętrzne API: tworzy pustą pamięć korekt do wielokrotnego użycia w jednym wykonaniu tej samej Query.
    pub fn cache(&self)->Cache{Cache{terms:(0..self.terms.len()).map(|_|TermCache::default()).collect()}}
    /// Same scoring as evaluate(), with caches for repeated word prefixes
    /// and parent paths. Scores only; evidence is recovered independently.
    pub(crate) fn rank_folded_cached(&self,value:&str,cache:&mut Cache)->Option<u8>{
        let leaf_start=if self.paths{value.rfind(['/', '\\']).map_or(0,|i|i+1)}else{0};
        let mut score=0u8;
        for (term,cache) in self.terms.iter().zip(&mut cache.terms){
            let mut best=None;
            scan_words(term,&value[leaf_start..],leaf_start,0,&mut best,Some(&mut cache.words));
            let mut cost=best.map(|(cost,_,_)|cost);
            if leaf_start>0&&cost.is_none_or(|c|c>4){
                let parent=&value[..leaf_start];
                let parent_cost=if let Some(&known)=cache.parents.get(parent){known}
                else{
                    let mut found=None;
                    scan_words(term,parent,0,4,&mut found,Some(&mut cache.words));
                    let rank=found.map(|(r,_,_)|r);
                    if parent.len()<=MAX_PARENT_BYTES&&cache.parents.len()<PARENT_CACHE_LIMIT{
                        cache.parents.insert(parent.into(),rank);
                    }
                    rank
                };
                if let Some(parent_cost)=parent_cost{
                    cost=Some(cost.map_or(parent_cost,|leaf|leaf.min(parent_cost)));
                }
            }
            score=score.saturating_add(cost?);
        }
        Some(score)
    }
    /// Zwraca wybrane zakresy skorygowanych słów/początków w oryginalnych bajtach UTF-8 value lub None.
    pub fn match_ranges(&self,value:&str)->Option<Vec<Range<usize>>>{
        let folded=fold(value,self.sensitive);
        let mut spans=Vec::new();
        self.evaluate(&folded,&mut Some(&mut spans))?;
        Some(evidence::original(value,self.sensitive,spans))
    }
    fn evaluate(&self,value:&str,trace:&mut evidence::Trace<'_>)->Option<u8>{
        let leaf_start=if self.paths{value.rfind(['/', '\\']).map_or(0,|i|i+1)}else{0};
        let mut score=0u8;
        for term in &self.terms {
            let mut best:Option<(u8,usize,usize)>=None;
            // Leaf first; a strong leaf match cannot be improved by a
            // parent, whose minimum penalty is four. Avoid rescanning the
            // entire path in this case.
            scan_words(term,&value[leaf_start..],leaf_start,0,&mut best,None);
            if leaf_start>0&&best.is_none_or(|(cost,_,_)|cost>4){
                scan_words(term,&value[..leaf_start],0,4,&mut best,None);
            }
            let (cost,start,end)=best?;
            score=score.saturating_add(cost);
            // Highlight the corrected word or prefix, including substituted
            // letters. No fictional character is inserted into the display.
            evidence::record(trace,start..end);
        }
        Some(score)
    }
}
fn scan_words(term:&Term,field:&str,offset:usize,penalty:u8,best:&mut Option<(u8,usize,usize)>,mut cache:Option<&mut Distances>){
    let mut visit=|word:&str,start:usize|{
        let Some((distance,consumed))=term.distance(word,cache.as_deref_mut()) else{return false;};
        if !term.accepts(word,distance,consumed){return false;}
        let cost=penalty+2*distance+u8::from(consumed<word.len());
        let start=offset+start;
        if best.is_none_or(|(old,_,_)|cost<old){*best=Some((cost,start,start+consumed));}
        cost==penalty
    };
    if field.is_ascii(){
        // Avoid Unicode alphabetic classification for ordinary paths.
        // Byte boundaries are UTF-8 boundaries because the field is ASCII.
        let bytes=field.as_bytes();
        let mut i=0;
        while i<bytes.len(){
            while i<bytes.len()&&!bytes[i].is_ascii_alphabetic(){i+=1;}
            let start=i;
            while i<bytes.len()&&bytes[i].is_ascii_alphabetic(){i+=1;}
            if start<i&&visit(&field[start..i],start){break;}
        }
    }else{
        for word in field.split(|c:char|!c.is_alphabetic()).filter(|w|!w.is_empty()){
            let start=word.as_ptr() as usize-field.as_ptr() as usize;
            if visit(word,start){break;}
        }
    }
}
fn ascii_mask(bytes:&[u8])->u32{
    bytes.iter().fold(0,|mask,&b|{
        let b=b.to_ascii_lowercase();
        if b.is_ascii_lowercase(){mask|1u32<<(b-b'a')}else{mask}
    })
}
impl Term {
    fn accepts(&self,word:&str,distance:u8,consumed:usize)->bool{
        let prefix=&word[..consumed];
        if self.smart&&distance>0{
            // A leading deletion is credible for a complete word, but
            // not an arbitrary shorter prefix of another word (hanow /
            // Anowa). Preserve ordinary substitutions and transpositions.
            if distance==1&&consumed<word.len()&&self.text.char_indices().nth(1)
                .is_some_and(|(i,_)|&self.text[i..]==prefix){return false;}
            if distance==2{
                // Two edits need evidence at the beginning of the token.
                // Keep a leading adjacent transposition as an anchor.
                let mut c=prefix.chars();
                let first=c.next();let second=c.next();
                let anchored=first==self.chars.first().copied()||
                    (first==self.chars.get(1).copied()&&second==self.chars.first().copied());
                if !anchored{return false;}
                // Reject two adjacent replacements in otherwise equal
                // words (hanower/handler); two separated edits or an
                // insertion + substitution (hanower/Hannover) survive.
                let mut mismatch=0;
                let mut last=None;
                let mut count=0;
                let mut adjacent=false;
                for (i,(a,b)) in self.chars.iter().copied().zip(prefix.chars()).enumerate(){
                    count=i+1;
                    if a!=b{
                        mismatch+=1;
                        adjacent|=last.is_some_and(|j|j+1==i);
                        last=Some(i);
                    }
                }
                if count==self.chars.len()&&prefix.chars().count()==count&&mismatch==2&&adjacent{return false;}
                if self.text.char_indices().nth(2).is_some_and(|(i,_)|&self.text[i..]==prefix){return false;}
            }
        }
        if self.sensitive&&distance>0{
            if self.text.to_lowercase()==prefix.to_lowercase(){return false;}
            let mut upper=prefix.chars().filter(|c|c.is_uppercase()).collect::<Vec<_>>();
            if self.chars.iter().filter(|c|c.is_uppercase()).any(|c|{
                if let Some(i)=upper.iter().position(|v|v==c){upper.swap_remove(i);false}else{true}
            }){return false;}
        }
        true
    }

    fn whole_distance(&self,word:&str)->Option<u8>{
        let distance=if self.text.is_ascii()&&word.is_ascii(){
            if self.text.len().abs_diff(word.len())>usize::from(self.max){return None;}
            let a=self.text.as_bytes();let b=word.as_bytes();
            if let Some(d)=one_edit(a,b){d}
            else if self.max==2{osa_row(a,b,2)?[b.len()]}
            else{return None;}
        }else{
            let mut chars=['\0';WIDTH];let mut len=0;
            for c in word.chars(){if len>=WIDTH-1{return None;}chars[len]=c;len+=1;}
            let a=&self.chars;let b=&chars[..len];
            if a.len().abs_diff(b.len())>usize::from(self.max){return None;}
            if let Some(d)=one_edit(a,b){d}
            else if self.max==2{osa_row(a,b,2)?[b.len()]}
            else{return None;}
        };
        (distance<=self.max&&self.accepts(word,distance,word.len())).then_some(distance)
    }
    fn distance(&self,word:&str,cache:Option<&mut Distances>)->Option<(u8,usize)>{
        if self.text==word{return Some((0,word.len()));}
        if self.max==0{return None;}
        let n=self.chars.len();
        let d=self.max as usize;
        if self.text.is_ascii()&&word.is_ascii(){
            if word.len()<n.saturating_sub(d){return None;}
            if word.starts_with(self.text.as_str()){return Some((0,self.text.len()));}
            let prefix=&word.as_bytes()[..word.len().min(n+d)];
            if (self.mask & !ascii_mask(prefix)).count_ones()>u32::from(self.max){return None;}
            // best_prefix never examines beyond n+d. Cache the exact
            // prefix rather than unique numeric/long suffixes of filenames.
            if let Some(cache)=cache{
                let key=&word[..prefix.len()];
                if let Some(&known)=cache.get(key){return known;}
                let answer=best_prefix(self.text.as_bytes(),prefix,self.max);
                if cache.len()<WORD_CACHE_LIMIT{cache.insert(key.into(),answer);}
                return answer;
            }
            return best_prefix(self.text.as_bytes(),prefix,self.max);
        }
        let mut chars=['\0';WIDTH];
        let mut ends=[0usize;WIDTH];
        let mut len=0;
        for (i,c) in word.char_indices(){
            if len>=n+d||len+1==WIDTH{break;}
            chars[len]=c;len+=1;ends[len]=i+c.len_utf8();
        }
        best_prefix(&self.chars,&chars[..len],self.max).map(|(dist,count)|(dist,ends[count]))
    }
}

/// Zero or one insertion, deletion, substitution or adjacent transposition.
/// A tight common-prefix/suffix check avoids the DP in the common case.
fn one_edit<T:Eq>(a:&[T],b:&[T])->Option<u8>{
    if a.len().abs_diff(b.len())>1{return None;}
    let i=a.iter().zip(b).take_while(|(x,y)|x==y).count();
    if a.len()==b.len(){
        if i==a.len(){return Some(0);}
        if a[i+1..]==b[i+1..]{return Some(1);}
        if i+1<a.len()&&a[i]==b[i+1]&&a[i+1]==b[i]&&a[i+2..]==b[i+2..]{return Some(1);}
    }else if a.len()>b.len(){
        if a[i+1..]==b[i..]{return Some(1);}
    }else if a[i..]==b[i+1..]{return Some(1);}
    None
}
fn best_prefix<T:Eq>(a:&[T],b:&[T],limit:u8)->Option<(u8,usize)>{
    let n=a.len();
    let d=limit as usize;
    if b.len()<n.saturating_sub(d){return None;}
    let mut best:Option<(u8,usize,usize)>=None;
    fn record(best:&mut Option<(u8,usize,usize)>,n:usize,dist:u8,len:usize){
        let key=(dist,n.abs_diff(len),len);
        if best.is_none_or(|old|key<old){*best=Some(key);}
    }
    for len in n.saturating_sub(1).max(1)..=(n+1).min(b.len()){
        if let Some(dist)=one_edit(a,&b[..len]){if dist<=limit{record(&mut best,n,dist,len);}}
    }
    if best.is_some()||limit<2{return best.map(|(dist,_,len)|(dist,len));}
    // Compute the band once for all feasible prefix lengths, rather than
    // running a separate dynamic program for each possible prefix.
    let cap=(n+d).min(b.len());
    let row=osa_row(a,&b[..cap],limit)?;
    for len in n.saturating_sub(d).max(1)..=cap{
        if row[len]<=limit{record(&mut best,n,row[len],len);}
    }
    best.map(|(dist,_,len)|(dist,len))
}

#[cfg(test)]
fn osa<T:Eq>(a:&[T],b:&[T],limit:u8)->Option<u8>{
    let row=osa_row(a,b,limit)?;
    (row[b.len()]<=limit).then_some(row[b.len()])
}
fn osa_row<T:Eq>(a:&[T],b:&[T],limit:u8)->Option<[u8;WIDTH]>{
    let d=limit as usize;
    if a.len().abs_diff(b.len())>d||b.len()>=WIDTH{return None;}
    let inf=limit+1;
    let mut prevprev=[inf;WIDTH];
    let mut prev=[inf;WIDTH];
    let mut curr=[inf;WIDTH];
    for j in 0..=b.len().min(d){prev[j]=j as u8;}
    for i in 1..=a.len(){
        let lo=i.saturating_sub(d).max(1);
        let hi=(i+d).min(b.len());
        curr[0]=if i<=d{i as u8}else{inf};
        if lo>1{curr[lo-1]=inf;}
        if hi<b.len(){curr[hi+1]=inf;}
        for j in lo..=hi{
            let mut cost=(prev[j]+1).min(curr[j-1]+1).min(prev[j-1]+u8::from(a[i-1]!=b[j-1]));
            if i>=2&&j>=2&&a[i-1]==b[j-2]&&a[i-2]==b[j-1]{cost=cost.min(prevprev[j-2]+1);}
            curr[j]=cost.min(inf);
        }
        std::mem::swap(&mut prevprev,&mut prev);
        std::mem::swap(&mut prev,&mut curr);
    }
    Some(prev)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn prefix_and_one_edit(){
        for (a,b,dist,len) in [("walixd","walidacja",1,5),("hanow","hanover",1,5),("honover","hanover",1,7),("hanower","hannover",2,8),("pyhton","python",1,6)]{
            assert_eq!(best_prefix(a.as_bytes(),b.as_bytes(),2),Some((dist,len)));
        }
        assert_eq!(one_edit(b"abcd",b"abdc"),Some(1));
        assert_eq!(one_edit(b"abcd",b"abcd"),Some(0));
        assert_eq!(one_edit(b"abcd",b"acd"),Some(1));
        assert_eq!(one_edit(b"abcd",b"xbyd"),None);
    }
    #[test] fn edits(){
        for (a,b,n) in [("hanower","hanover",1),("hanower","hannover",2),("pyhton","python",1),("confg","config",1),("conffig","config",1)]{
            assert_eq!(osa(a.as_bytes(),b.as_bytes(),2),Some(n));
        }
        assert_eq!(osa(b"hanower",b"worker",2),None);
    }
    #[test] fn band_matches_full_reference(){
        fn reference(a:&[u8],b:&[u8])->u8{
            let mut m=vec![vec![0u8;b.len()+1];a.len()+1];
            for i in 0..=a.len(){m[i][0]=i as u8;}
            for j in 0..=b.len(){m[0][j]=j as u8;}
            for i in 1..=a.len(){for j in 1..=b.len(){
                let mut v=(m[i-1][j]+1).min(m[i][j-1]+1).min(m[i-1][j-1]+u8::from(a[i-1]!=b[j-1]));
                if i>=2&&j>=2&&a[i-1]==b[j-2]&&a[i-2]==b[j-1]{v=v.min(m[i-2][j-2]+1);}
                m[i][j]=v;
            }}m[a.len()][b.len()]
        }
        let words:Vec<Vec<u8>>=(0..63).map(|i|format!("{:b}",i+1).into_bytes()).collect();
        for a in &words{for b in &words{for k in 0..=2{
            let n=reference(a,b);assert_eq!(osa(a,b,k),(n<=k).then_some(n),"{a:?} {b:?} {k}");
            let expected=(1..=b.len()).filter_map(|len|{
                let dist=reference(a,&b[..len]);
                (dist<=k).then_some((dist,a.len().abs_diff(len),len))
            }).min().map(|(dist,_,len)|(dist,len));
            assert_eq!(best_prefix(a,b,k),expected,"prefix {a:?} {b:?} {k}");
        }}}
    }
}
