//! Podstawowy Smart i jawny Fuzzy. Oceny niższe są lepsze; fuzzy używa ograniczonych przerw, bez gwarancji globalnie optymalnego dopasowania.
use crate::{fold, path_terms, evidence};
use std::{collections::HashMap, ops::Range};

/// Rzeczywista polityka fuzzy. Nie dobiera liczby wątków ani wielkości zbioru.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quality {
    /// Szersze dopuszczalne przerwy między znakami.
    Broad,
    /// Domyślny kompromis.
    Balanced,
    /// Krótsze dopuszczalne przerwy i mniej szerokich trafień.
    Strict,
}

impl Quality {
    fn budget(self, length:usize)->(usize,usize) {
        match self {
            Self::Broad => (8, (length*3).clamp(8,24)),
            Self::Balanced => (4, (length*2).clamp(4,14)),
            Self::Strict => (3, length.clamp(3,10)),
        }
    }
}

/// Skompilowane podstawowe zapytanie Smart (bez szerokiej logiki hybrid).
pub struct Query {
    quality: Quality,
    text: String,
    case_sensitive: bool,
    literal_terms: Option<path_terms::Query>,
    terms: Vec<String>,
    prefer_leaf: bool,
    allow_short: bool,
    special: bool,
    clauses: Vec<Clause>,
    directory: bool,
}

/// Bounded, per-execution memoization. Keys are complete folded strings;
/// never a lossy hash or a previous result set. No evidence is cached.
struct Memo<T> {
    entries: HashMap<Box<str>, T>,
    bytes: usize,
    max_bytes: usize,
    max_entries: usize,
}
impl<T: Copy> Memo<T> {
    fn new(max_bytes:usize,max_entries:usize)->Self{
        Self{entries:HashMap::new(),bytes:0,max_bytes,max_entries}
    }
    fn get_or_compute(&mut self,key:&str,compute:impl FnOnce()->T)->T{
        if let Some(&answer)=self.entries.get(key){return answer;}
        let answer=compute();
        if key.len()<=512&&self.entries.len()<self.max_entries&&
            self.bytes.saturating_add(key.len())<=self.max_bytes{
            self.bytes+=key.len();
            self.entries.insert(key.into(),answer);
        }
        answer
    }
}
struct TermMemo {
    literal_parent:Memo<Option<u8>>,
    fuzzy_parent:Memo<Option<u8>>,
    fuzzy_component:Memo<Option<u8>>,
}
impl TermMemo {
    fn new()->Self{
        Self{literal_parent:Memo::new(1024*1024,16384),
            fuzzy_parent:Memo::new(1024*1024,16384),
            fuzzy_component:Memo::new(512*1024,8192)}
    }
}
/// Used only within one hybrid query (same quality and case policy). A
/// plain clause shares its memo with the corresponding multi-term query.
pub(crate) struct Cache {
    terms:HashMap<Box<str>,TermMemo>,
    coherent:Memo<Option<(u8,usize,usize)>>,
}
impl Cache {
    pub(crate) fn new()->Self{
        Self{terms:HashMap::new(),coherent:Memo::new(1024*1024,16384)}
    }
    fn term(&mut self,term:&str)->Option<&mut TermMemo>{
        if self.terms.contains_key(term){return self.terms.get_mut(term);}
        if self.terms.len()>=8||term.len()>512{return None;}
        Some(self.terms.entry(term.into()).or_insert_with(TermMemo::new))
    }
}

/// A probe distinguishes "not evaluated" from "evaluated and no match".
/// At most eight ordinary path clauses are retained for the correction pass.
pub(crate) type Probes=[Option<Option<u8>>;8];

struct Clause {
    text: String,
    pattern: Option<Pattern>,
    path: Option<PathClause>,
}
struct PathClause {
    parts: Vec<String>,
    trailing: bool,
    leading: bool,
}
impl PathClause {
    fn parse(text: &str) -> Option<Self> {
        if !text.contains(['/', '\\']) { return None; }
        let parts: Vec<_> = text.split(['/', '\\']).filter(|p| !p.is_empty()).map(str::to_owned).collect();
        if parts.is_empty() { return None; }
        Some(Self { parts, trailing:text.ends_with(['/', '\\']), leading:text.starts_with(['/', '\\']) })
    }
    fn score(&self,value:&str, directory:bool, quality:Quality, trace:&mut evidence::Trace<'_>)->Option<u8> {
        let mut start=0_usize;
        let mut best:Option<(u8,usize)>=None;
        loop {
            let mut probe=value[start..].split(['/', '\\']).peekable();
            let mut cost=0_u8;
            let mut yes=true;
            for (i,term) in self.parts.iter().enumerate() {
                let Some(component)=probe.next() else {yes=false;break;};
                if self.trailing && i+1==self.parts.len() && probe.peek().is_none() && !directory {
                    yes=false;break;
                }
                let Some(rank)=component_rank(term,component,0,quality,&mut None) else {yes=false;break;};
                cost=cost.saturating_add(rank).min(63);
            }
            if yes && best.map_or(true,|(old,_)|cost<old) {best=Some((cost,start));}
            if yes && cost==0 {break;}
            if self.leading {break;}
            let Some(offset)=value[start..].find(['/', '\\']) else {break;};
            start+=offset+1;
        }
        let (cost,start)=best?;
        if trace.is_some() {
            let mut offset=start;
            for (i,(term,component)) in self.parts.iter().zip(value[start..].split(['/', '\\'])).enumerate() {
                component_rank(term,component,offset,quality,trace)?;
                offset+=component.len();
                if (i+1<self.parts.len() || self.trailing) && offset<value.len() {
                    evidence::record(trace,offset..offset+1);
                }
                offset+=1;
            }
        }
        Some(cost)
    }
}

fn component_rank(term:&str,component:&str,offset:usize,quality:Quality,trace:&mut evidence::Trace<'_>)->Option<u8> {
    let keep=|c:&char| !matches!(*c,'_'|'-')&&!c.is_whitespace();
    if component==term {
        evidence::record(trace,offset..offset+component.len());
        Some(0)
    } else if term.chars().all(|c|c.is_ascii_digit()) {
        if !component.ends_with(term) {return None;}
        let start=component.len()-term.len();
        let longer_number=component[..start].chars().next_back().is_some_and(|c|c.is_ascii_digit());
        evidence::record(trace,offset+start..offset+component.len());
        // A trailing slash requests a component ending in this string.
        // Prefer a complete trailing number, without hiding longer suffixes.
        Some(if longer_number{5}else{1})
    } else if component.chars().filter(keep).eq(term.chars().filter(keep)) {
        if trace.is_some() {
            for (i,c) in component.char_indices().filter(|(_,c)|keep(c)) {
                evidence::record(trace,offset+i..offset+i+c.len_utf8());
            }
        }
        Some(1)
    } else if let Some(rank)=evidence::literal(term,component,true,offset,trace) {Some(2+rank)}
    else if term.chars().count()<3 {None}
    else {subsequence(term,component,offset,quality,trace).filter(|gap|*gap<=8).map(|gap|8+gap)}
}

/// A deliberately small pattern language, not regular expressions.
/// A star is a wildcard; ^ and $ at the ends are anchors.
/// Glob patterns are full-field matches; lone anchors are prefix/suffix.
struct Pattern {
    segments: Vec<String>,
    starts: bool,
    ends: bool,
    has_star: bool,
    full_path: bool,
}

impl Pattern {
    fn parse(text: &str) -> Option<Self> {
        let start = text.starts_with('^');
        let end = text.ends_with('$');
        let has_star = text.contains('*');
        if !start && !end && !has_star { return None; }
        let body = text.strip_prefix('^').unwrap_or(text);
        let body = body.strip_suffix('$').unwrap_or(body);
        Some(Self {
            segments: body.split('*').map(str::to_owned).collect(),
            starts: start || has_star, ends: end || has_star, has_star,
            full_path: body.contains('/') || body.contains('\\'),
        })
    }

    fn matches(&self, value: &str, offset:usize, trace:&mut evidence::Trace<'_>) -> bool {
        if !self.has_star {
            let text = self.segments[0].as_str();
            let matched = match (self.starts, self.ends) {
                (true, true) => value == text,
                (true, false) => value.starts_with(text),
                (false, true) => value.ends_with(text),
                (false, false) => unreachable!(),
            };
            if matched {
                let start=if self.starts {0}else{value.len()-text.len()};
                evidence::record(trace,offset+start..offset+start+text.len());
            }
            return matched;
        }
        // First/last segments are anchors (potentially empty). Match every
        // interior segment in order, without reusing the reserved suffix.
        let first = self.segments[0].as_str();
        let last = self.segments.last().unwrap().as_str();
        let Some(rest) = value.strip_prefix(first) else { return false; };
        let Some(mut middle) = rest.strip_suffix(last) else { return false; };
        evidence::record(trace,offset..offset+first.len());
        evidence::record(trace,offset+value.len()-last.len()..offset+value.len());
        for segment in &self.segments[1..self.segments.len()-1] {
            let Some(pos) = middle.find(segment.as_str()) else { return false; };
            let start=value.len()-last.len()-middle.len()+pos;
            evidence::record(trace,offset+start..offset+start+segment.len());
            middle = &middle[pos + segment.len()..];
        }
        true
    }
}

fn leaf(value: &str) -> &str { value.rsplit(['/', '\\']).next().unwrap_or(value) }

impl Query {
    /// Tworzy Balanced Query z text; case_sensitive wybiera wielkość liter, prefer_leaf włącza kontekst ścieżek plików.
    pub fn new(text: &str, case_sensitive: bool, prefer_leaf: bool) -> Self {
        Self::compile(text, case_sensitive, prefer_leaf, false, false, Quality::Balanced)
    }

    /// Jak new, z directory=true dla nazw katalogów zamiast plików. Zwraca Query.
    pub fn for_profile(text:&str,case_sensitive:bool,prefer_leaf:bool,directory:bool)->Self {
        Self::with_quality(text,case_sensitive,prefer_leaf,directory,Quality::Balanced)
    }

    /// Tworzy Query z jawną polityką quality, flagą case_sensitive, prefer_leaf dla ścieżek i directory dla katalogów.
    pub fn with_quality(text:&str,case_sensitive:bool,prefer_leaf:bool,directory:bool,quality:Quality)->Self {
        Self::compile(text,case_sensitive,prefer_leaf,false,directory,quality)
    }

    fn compile(text: &str, case_sensitive: bool, prefer_leaf: bool, allow_short: bool, directory:bool, quality:Quality) -> Self {
        let text = text.trim();
        let folded = fold(text, case_sensitive).into_owned();
        let terms: Vec<String> = folded.split_whitespace().map(str::to_owned).collect();
        let mut clauses:Vec<_>=terms.iter().map(|term|{
            let pattern=if allow_short{None}else{Pattern::parse(term)};
            let path=if prefer_leaf&&pattern.is_none(){PathClause::parse(term)}else{None};
            Clause{text:term.clone(),pattern,path}
        }).collect();
        if prefer_leaf {
            // AND terms are order independent. Check cheap numeric terms
            // before running fuzzy windows for longer terms.
            clauses.sort_by_key(|c|(!c.text.bytes().all(|b|b.is_ascii_digit()),std::cmp::Reverse(c.text.len())));
        }
        let special=clauses.iter().any(|c|c.pattern.is_some()||c.path.is_some());
        Self {
            literal_terms: (terms.len() > 1 && !special).then(|| path_terms::Query::new(text, case_sensitive)),
            special, clauses, directory, quality,
            text: folded, terms, case_sensitive, prefer_leaf, allow_short,
        }
    }

    /// Zwraca ocenę candidate (mniej = lepiej) lub None, gdy nie pasuje.
    pub fn rank(&self, candidate: &str) -> Option<u8> {
        if self.text.is_empty() { return Some(0); }
        let folded = fold(candidate, self.case_sensitive);
        self.rank_with(&folded,candidate,&mut None)
    }

    /// Score using the exact same pre-folded spelling while retaining the
    /// original for CamelCase initials.
    pub(crate) fn rank_folded(&self,value:&str,original:&str)->Option<u8>{
        self.rank_with(value,original,&mut None)
    }

    pub(crate) fn rank_folded_cached(&self,value:&str,original:&str,cache:&mut Cache)->Option<u8>{
        if self.text.is_empty(){return Some(0);}
        if !self.prefer_leaf{return self.rank_folded(value,original);}
        let name=leaf(value);
        self.rank_path(value,name,value.len()-name.len(),&mut None,Some(cache),None)
    }

    pub(crate) fn probe_index(&self,term:&str)->Option<usize>{
        if !self.prefer_leaf||self.special||!(2..=8).contains(&self.clauses.len()){return None;}
        let folded=fold(term,self.case_sensitive);
        self.clauses.iter().position(|clause|clause.text.as_str()==&*folded)
    }

    pub(crate) fn rank_folded_probed(&self,value:&str,original:&str,cache:Option<&mut Cache>,probes:&mut Probes)->Option<u8>{
        if !self.prefer_leaf||self.special||!(2..=8).contains(&self.clauses.len()){
            return if let Some(cache)=cache{self.rank_folded_cached(value,original,cache)}else{self.rank_folded(value,original)};
        }
        let name=leaf(value);
        self.rank_path(value,name,value.len()-name.len(),&mut None,cache,Some(probes))
    }

    /// Zwraca wybrany dowód w oryginalnych bajtach UTF-8 candidate lub None.
    pub fn match_ranges(&self,candidate:&str)->Option<Vec<Range<usize>>> {
        let folded=fold(candidate,self.case_sensitive);
        let mut spans=Vec::new();
        self.rank_with(&folded,candidate,&mut Some(&mut spans))?;
        Some(evidence::original(candidate,self.case_sensitive,spans))
    }

    fn rank_with(&self,value:&str,original:&str,trace:&mut evidence::Trace<'_>)->Option<u8> {
        if self.text.is_empty() { return Some(0); }
        let name = if self.prefer_leaf { leaf(value) } else { value };
        let name_offset=value.len()-name.len();
        if self.prefer_leaf {
            return self.rank_path(value,name,name_offset,trace,None,None);
        }
        if self.special {
            // Strict wildcard and structural clauses first. They cannot
            // silently fall back to fuzzy matching across path boundaries.
            let mut score=0_u8;
            for clause in &self.clauses {
                if let Some(pattern)=&clause.pattern {
                    let field=if pattern.full_path{value}else{name};
                    if !pattern.matches(field,if pattern.full_path{0}else{name_offset},trace){return None;}
                } else if let Some(path)=&clause.path {
                    score=score.saturating_add(path.score(value,self.directory,self.quality,trace)?).min(63);
                }
            }
            for clause in &self.clauses {
                if clause.pattern.is_some()||clause.path.is_some(){continue;}
                let term=clause.text.as_str();
                let cost=if let Some(rank)=evidence::literal(term,name,true,name_offset,trace){rank}
                    else if let Some(rank)=evidence::literal(term,value,true,0,trace){8+rank}
                    else if self.can_fuzz(term){24+subsequence(term,value,0,self.quality,trace)?}
                    else{return None;};
                score=score.saturating_add(cost).min(63);
            }
            return Some(score);
        }
        if let Some(rank)=evidence::literal(&self.text,value,true,0,trace){return Some(rank);}
        if let Some(terms) = &self.literal_terms {
            if let Some(rank) = terms.rank_with(value,trace) { return Some(16 + rank); }
            // AND across the complete path, regardless of component order.
            // Every term must match. Structural/numeric predicates remain
            // literal; their characters cannot be spread across a path.
            let mut fuzzy_cost = 0_u8;
            for term in &self.terms {
                if let Some(start)=value.find(term.as_str()) {
                    evidence::record(trace,start..start+term.len());
                    continue;
                }
                if !self.can_fuzz(term) { return None; }
                let cost = if let Some(gap) = subsequence(term,name,name_offset,self.quality,trace) { gap }
                    else { subsequence(term,value,0,self.quality,trace)?.saturating_add(16) };
                fuzzy_cost = fuzzy_cost.saturating_add(1 + cost).min(63);
            }
            return Some(40 + fuzzy_cost);
        }
        // Whole-word / CamelCase initials are a separate semantic match,
        // not an excuse to increase the general fuzzy gap budget.
        if acronym(&self.text,value,original,self.case_sensitive,trace){
            return Some(8);
        }
        if !self.can_fuzz(&self.text) { return None; }
        if let Some(gaps) = subsequence(&self.text,name,name_offset,self.quality,trace) { return Some(40 + gaps); }
        None
    }

    // Necessary leaf constraints for reusable, lossless prefiltering.
    // Not all matching clauses can safely narrow the next query.
    /// Wewnętrzne API search: zwraca opcjonalne konieczne dosłowne ograniczenia (prefiks, sufiks) końcowej nazwy. Są to warunki wstępne, nie kompletne dopasowanie.
    pub fn leaf_constraints(&self)->(Option<&str>,Option<&str>) {
        let mut prefix=None;
        let mut suffix=None;
        if !self.prefer_leaf {return (prefix,suffix);}
        for clause in &self.clauses {
            if let Some(p)=&clause.pattern {
                if p.full_path {continue;}
                let first=p.segments.first().map(String::as_str).unwrap_or("");
                let last=p.segments.last().map(String::as_str).unwrap_or("");
                if p.starts && !first.is_empty() && prefix.map_or(true,|old:&str|first.len()>old.len()) {prefix=Some(first);}
                if p.ends && !last.is_empty() && suffix.map_or(true,|old:&str|last.len()>old.len()) {suffix=Some(last);}
            }
        }
        (prefix,suffix)
    }

    fn rank_path(&self,value:&str,name:&str,name_offset:usize,trace:&mut evidence::Trace<'_>,mut cache:Option<&mut Cache>,mut probes:Option<&mut Probes>)->Option<u8> {
        // Check hard constraints before expensive fuzzy matching.
        let mut score=0_u8;
        for clause in &self.clauses {
            if let Some(pattern)=&clause.pattern {
                let (field,offset)=if pattern.full_path {(value,0)}else{(name,name_offset)};
                if !pattern.matches(field,offset,trace){return None;}
            } else if let Some(path)=&clause.path {
                score=score.saturating_add(path.score(value,self.directory,self.quality,trace)?);
            }
        }
        // Preserve exact names and stems, including names with spaces. Never
        // bypass a hard pattern or structural predicate.
        if !self.special && name==self.text.as_str() {
            evidence::record(trace,name_offset..value.len());
            return Some(0);
        }
        if !self.special && !self.directory && name.rsplit_once('.').is_some_and(|(stem,_)|!stem.is_empty()&&stem==self.text.as_str()) {
            evidence::record(trace,name_offset..name_offset+self.text.len());
            return Some(1);
        }
        // A path with both terms in one parent component is more coherent
        // than one where the terms are scattered. Never displace a strong
        // leaf-name match; only compare parent-heavy ordinary queries.
        let coherent_eligible=!self.special&&self.clauses.len()>1;
        if coherent_eligible {
            for (i,clause) in self.clauses.iter().enumerate(){
                let raw=self.path_term_with_cache(&clause.text,value,name,name_offset,&mut None,cache.as_deref_mut());
                if let Some(probes)=probes.as_deref_mut(){
                    // A standalone clause has exact-name/stem bonuses
                    // that do not apply to a multi-term sum.
                    let standalone=if name==clause.text.as_str(){Some(0)}
                        else if !self.directory&&name.rsplit_once('.').is_some_and(|(stem,_)|!stem.is_empty()&&stem==clause.text.as_str()){Some(1)}
                        else{raw};
                    probes[i]=Some(standalone);
                }
                score=score.saturating_add(raw?);
            }
            if score>=24 {
                let parent=&value[..name_offset];
                let best=if parent.len()>=24{
                    if let Some(cache)=cache.as_deref_mut(){
                        cache.coherent.get_or_compute(parent,||self.coherent_rank(parent))
                    }else{self.coherent_rank(parent)}
                }else{self.coherent_rank(parent)};
                let best=best.filter(|(rank,_,_)|*rank<score);
                if let Some((rank,offset,len))=best{
                    if trace.is_some(){
                        let part=&value[offset..offset+len];
                        for clause in &self.clauses{
                            if clause.text.bytes().all(|b|b.is_ascii_digit()){numeric_rank(&clause.text,part,offset,trace)?;}
                            else{evidence::literal(&clause.text,part,true,offset,trace)?;}
                        }
                    }
                    return Some(rank);
                }
            }
            if trace.is_some(){
                for clause in &self.clauses{self.path_term(&clause.text,value,name,name_offset,trace)?;}
            }
            return Some(score);
        }
        for clause in &self.clauses {
            if clause.pattern.is_some()||clause.path.is_some(){continue;}
            let term=clause.text.as_str();
            let cost=self.path_term_with_cache(term,value,name,name_offset,trace,cache.as_deref_mut())?;
            score=score.saturating_add(cost);
        }
        Some(score)
    }

    fn coherent_rank(&self,parent:&str)->Option<(u8,usize,usize)>{
        let mut best:Option<(u8,usize,usize)>=None;
        let mut offset=0;
        for component in parent.split(['/', '\\']){
            let mut sum=0u8;
            let mut matches=true;
            for clause in &self.clauses{
                let term=&clause.text;
                let rank=if term.bytes().all(|b|b.is_ascii_digit()){numeric_rank(term,component,0,&mut None)}
                    else{evidence::literal(term,component,true,0,&mut None)};
                if let Some(rank)=rank{sum=sum.saturating_add(12+rank);}else{matches=false;break;}
            }
            if matches{
                let adjusted=sum.saturating_sub(3);
                if best.is_none_or(|(old,_,_)|adjusted<old){best=Some((adjusted,offset,component.len()));}
            }
            offset+=component.len()+1;
        }
        best
    }

    fn path_term_with_cache(&self,term:&str,value:&str,name:&str,name_offset:usize,
        trace:&mut evidence::Trace<'_>,cache:Option<&mut Cache>)->Option<u8>{
        if trace.is_some()||cache.is_none(){return self.path_term(term,value,name,name_offset,trace);}
        let parent=&value[..name_offset];
        // Repeated short parents are cheap to scan; hash-map lookups and
        // allocation can cost more than the literal/fuzzy probe.
        if !parent.is_empty()&&parent.len()<24{
            return self.path_term(term,value,name,name_offset,trace);
        }
        let numeric=term.bytes().all(|b|b.is_ascii_digit());
        let leaf_rank=if numeric{numeric_rank(term,name,0,&mut None)}
            else{evidence::literal(term,name,true,0,&mut None)};
        if let Some(rank)=leaf_rank{return Some(1+rank);}
        if parent.is_empty(){
            return (!numeric&&self.can_fuzz(term)).then(||subsequence(term,name,0,self.quality,&mut None)).flatten().map(|r|32+r);
        }
        let Some(memo)=cache.and_then(|c|c.term(term)) else{
            return self.path_term(term,value,name,name_offset,trace);
        };
        if numeric{
            return memo.literal_parent.get_or_compute(parent,||numeric_rank(term,parent,0,&mut None)).map(|r|12+r);
        }
        if let Some(rank)=memo.literal_parent.get_or_compute(parent,||evidence::literal(term,parent,true,0,&mut None)){
            return Some(12+rank);
        }
        if !self.can_fuzz(term){return None;}
        let fuzzy=|field:&str|subsequence(term,field,0,self.quality,&mut None);
        if let Some(cost)=fuzzy(name){return Some(32+cost);}
        if self.quality==Quality::Strict&&term.chars().count()<4{return None;}
        // Borrow the two distinct memo tables separately. Both successful
        // and failed parent/component probes are reusable.
        let components=&mut memo.fuzzy_component;
        memo.fuzzy_parent.get_or_compute(parent,||{
            let mut best=None;
            for component in parent.split(['/', '\\']){
                if let Some(gap)=components.get_or_compute(component,||fuzzy(component)){
                    best=Some(best.map_or(gap,|old:u8|old.min(gap)));
                    if gap==0{break;}
                }
            }
            best
        }).map(|gap|64+gap)
    }

    fn path_term(&self,term:&str,value:&str,name:&str,name_offset:usize,trace:&mut evidence::Trace<'_>)->Option<u8>{
        // Bare numeric terms may also match a contiguous part of a longer run.
        // Explicit path suffix constraints retain their own semantics.
        if term.bytes().all(|b|b.is_ascii_digit()){
            if let Some(rank)=numeric_rank(term,name,name_offset,trace){return Some(1+rank);}
            return numeric_rank(term,&value[..name_offset],0,trace).map(|rank|12+rank);
        }
        // Literal name > literal parent > fuzzy name > fuzzy parent.
        if let Some(rank)=evidence::literal(term,name,true,name_offset,trace){return Some(1+rank);}
        let parent=&value[..name_offset];
        if let Some(rank)=evidence::literal(term,parent,true,0,trace){return Some(12+rank);}
        if !self.can_fuzz(term){return None;}
        if let Some(cost)=subsequence(term,name,name_offset,self.quality,trace){return Some(32+cost);}
        // Very short fuzzy guesses in parent folders are particularly noisy
        // in a large corpus. Explicit Fuzzy remains available.
        if self.quality==Quality::Strict && term.chars().count()<4{return None;}
        // Never assemble a fuzzy word from unrelated path components.
        let mut best:Option<(u8,usize,usize)>=None;
        let mut offset=0;
        for part in parent.split(['/', '\\']){
            if let Some(gap)=subsequence(term,part,offset,self.quality,&mut None){
                if best.map_or(true,|(old,_,_)|gap<old){best=Some((gap,offset,part.len()));}
                if gap==0{break;}
            }
            offset+=part.len()+1;
        }
        let (gap,offset,len)=best?;
        if trace.is_some(){subsequence(term,&value[offset..offset+len],offset,self.quality,trace)?;}
        Some(64+gap)
    }

    fn can_fuzz(&self, term: &str) -> bool {
        (self.allow_short || !term.starts_with('.')) &&
            (!self.prefer_leaf || !term.contains(['/', '\\']) && !term.starts_with('.') && !term.chars().all(|c| c.is_ascii_digit()))
            && (self.allow_short || term.chars().count() >= 3)
    }
}

/// Match consecutive word initials, including CamelCase / acronym boundaries.
/// Work in folded byte positions for evidence while detecting boundaries in
/// the original text. The fixed eight-element window avoids allocation.
fn acronym(term:&str,folded:&str,original:&str,sensitive:bool,trace:&mut evidence::Trace<'_>)->bool{
    let n=term.chars().count();
    if !(2..=8).contains(&n)||!term.chars().all(char::is_alphabetic){return false;}
    if original.is_ascii()&&term.is_ascii(){
        let bytes=original.as_bytes();
        let wanted=term.as_bytes();
        if bytes.iter().filter(|b|b.is_ascii_alphabetic()).take(n+1).count()<=n{return false;}
        if bytes.iter().skip(1).all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()){return false;}
        let mut initials=[0usize;8];
        let mut used=0;
        for (i,&c) in bytes.iter().enumerate(){
            if !c.is_ascii_alphabetic(){continue;}
            let boundary=i==0||!bytes[i-1].is_ascii_alphanumeric()||
                (bytes[i-1].is_ascii_lowercase()&&c.is_ascii_uppercase())||
                (bytes[i-1].is_ascii_uppercase()&&c.is_ascii_uppercase()&&bytes.get(i+1).is_some_and(u8::is_ascii_lowercase));
            if !boundary{continue;}
            if used<n{initials[used]=i;used+=1;}else{initials[..n].rotate_left(1);initials[n-1]=i;}
            if used==n&&initials[..n].iter().zip(wanted).all(|(&j,&w)|folded.as_bytes()[j]==w){
                for &j in &initials[..n]{evidence::record(trace,j..j+1);}
                return true;
            }
        }
        return false;
    }
    // Single-letter chains (c-f-g) remain ordinary fuzzy matches.
    if original.chars().filter(|c|c.is_alphabetic()).take(n+1).count()<=n{return false;}
    let mut initials=[(0usize,0usize);8];
    let mut used=0;
    let mut offset=0;
    let mut previous:Option<char>=None;
    let mut chars=original.chars().peekable();
    while let Some(c)=chars.next(){
        let len=if sensitive{c.len_utf8()}else{c.to_lowercase().map(char::len_utf8).sum()};
        let end=offset+len;
        let boundary=c.is_alphabetic()&&(previous.map_or(true,|p|!p.is_alphanumeric()||
            (p.is_lowercase()&&c.is_uppercase())||
            (p.is_uppercase()&&c.is_uppercase()&&chars.peek().is_some_and(|next|next.is_lowercase()))));
        if boundary {
            if used<n{initials[used]=(offset,end);used+=1;}
            else{initials[..n].rotate_left(1);initials[n-1]=(offset,end);}
            if used==n{
                let mut rest=term;
                let mut matched=true;
                for &(a,b) in &initials[..n]{
                    let Some(part)=folded.get(a..b) else{matched=false;break;};
                    let Some(tail)=rest.strip_prefix(part) else{matched=false;break;};
                    rest=tail;
                }
                if matched&&rest.is_empty(){
                    for &(a,b) in &initials[..n]{evidence::record(trace,a..b);}
                    return true;
                }
            }
        }
        previous=Some(c);
        offset=end;
    }
    false
}

fn numeric_rank(term:&str,value:&str,offset:usize,trace:&mut evidence::Trace<'_>)->Option<u8>{
    fn normalized(s:&str)->&str{s.trim_start_matches('0')}
    // Match any contiguous occurrence inside a digit run. Prefer complete
    // spelling, then equal numeric value (zero padding), then partial runs.
    let mut best:Option<(u8,usize,usize)>=None;
    let bytes=value.as_bytes();
    let mut i=0;
    while i<bytes.len(){
        if !bytes[i].is_ascii_digit(){i+=1;continue;}
        let start=i;
        while i<bytes.len()&&bytes[i].is_ascii_digit(){i+=1;}
        let run=&value[start..i];
        let boundary=if start==0{1}else if value[..start].chars().next_back().is_some_and(|c|!c.is_alphanumeric()){2}else{3};
        let matched=if run==term{Some((if value==term{0}else{boundary},start,i))}
            else if normalized(run)==normalized(term){Some((4,start,i))}
            else if let Some(pos)=run.find(term){Some((6,start+pos,start+pos+term.len()))}
            else if !normalized(term).is_empty() {
                run.find(normalized(term)).map(|pos|(7,start+pos,start+pos+normalized(term).len()))
            }else{None};
        if let Some(item)=matched{
            if best.is_none_or(|old|item<old){best=Some(item);}
            if item.0==0{break;}
        }
    }
    let (rank,start,end)=best?;
    evidence::record(trace,offset+start..offset+end);
    Some(rank)
}

/// Try bounded windows starting at each occurrence of the first scalar.
/// An early poor alignment must not hide a later compact one. Ranking and
/// evidence use the same winning window. No heap allocation in score-only mode.
fn subsequence(query:&str,candidate:&str,offset:usize,quality:Quality,trace:&mut evidence::Trace<'_>)->Option<u8>{
    let Some(first)=query.chars().next() else{return Some(0);};
    if candidate.len()<query.len(){return None;}
    let (max_gap,max_total)=quality.budget(query.chars().count());
    if !candidate.contains(query.chars().next_back()?){return None;}
    fn ascii_window(query:&[u8],candidate:&[u8],max_gap:usize,max_total:usize)->Option<u8>{
        let mut wanted=0;
        let mut gap=0;
        let mut gaps=0;
        for &c in candidate{
            if c==query[wanted]{
                wanted+=1;gap=0;
                if wanted==query.len(){return Some(gaps as u8);}
            }else{
                gap+=1;gaps+=1;
                if gap>max_gap||gaps>max_total{return None;}
            }
        }
        None
    }
    fn window(query:&str,candidate:&str,offset:usize,max_gap:usize,max_total:usize,trace:&mut evidence::Trace<'_>)->Option<u8>{
        let mut want=query.chars();
        let mut next=want.next()?;
        let mut gaps=0;
        let mut gap=0;
        for (i,c) in candidate.char_indices(){
            if c==next{
                evidence::record(trace,offset+i..offset+i+c.len_utf8());
                gap=0;
                match want.next(){Some(ch)=>next=ch,None=>return Some(gaps as u8)}
            }else{
                gap+=1;gaps+=1;
                if gap>max_gap||gaps>max_total{return None;}
            }
        }
        None
    }
    let mut best:Option<(u8,usize)>=None;
    let ascii=query.is_ascii()&&candidate.is_ascii();
    for (start,_) in candidate.match_indices(first){
        let cost=if ascii{ascii_window(query.as_bytes(),&candidate.as_bytes()[start..],max_gap,max_total)}
            else{window(query,&candidate[start..],0,max_gap,max_total,&mut None)};
        if let Some(cost)=cost{
            if best.map_or(true,|(old,_)|cost<old){best=Some((cost,start));}
            if cost==0{break;}
        }
    }
    let (cost,start)=best?;
    if trace.is_some(){window(query,&candidate[start..],offset+start,max_gap,max_total,trace)?;}
    Some(cost)
}

/// Jawne dopasowanie nieciągłe, dopuszcza krótkie zapytania i używa Broad.
pub struct FuzzyQuery(Query);
impl FuzzyQuery {
    /// Tworzy FuzzyQuery dla zwykłego tekstu, z wybraną wielkością liter.
    pub fn new(text: &str, case_sensitive: bool) -> Self {
        Self::for_profile(text, case_sensitive, false)
    }
    /// Tworzy FuzzyQuery; prefer_leaf włącza profil ścieżek plików.
    pub fn for_profile(text: &str, case_sensitive: bool, prefer_leaf: bool) -> Self {
        Self(Query::compile(text, case_sensitive, prefer_leaf, true, false, Quality::Broad))
    }
    /// Tworzy Broad FuzzyQuery; prefer_leaf włącza ścieżki, directory wybiera katalogi zamiast plików.
    pub fn for_path_profile(text:&str,case_sensitive:bool,prefer_leaf:bool,directory:bool)->Self { Self(Query::compile(text,case_sensitive,prefer_leaf,true,directory,Quality::Broad)) }
    /// Zwraca ocenę candidate (mniej = lepiej) lub None.
    pub fn rank(&self, candidate: &str) -> Option<u8> { self.0.rank(candidate) }
    /// Zwraca wybrany dowód dopasowania jako przedziały bajtów UTF-8 candidate albo None.
    pub fn match_ranges(&self,candidate:&str)->Option<Vec<Range<usize>>> { self.0.match_ranges(candidate) }
}

#[cfg(test)]
mod memo_tests {
    use super::*;
    #[test]
    fn memo_bounds_do_not_change_answers_or_store_long_keys(){
        let mut memo=Memo::new(4,2);
        assert_eq!(memo.get_or_compute("ab",||Some(2u8)),Some(2));
        assert_eq!(memo.get_or_compute("cd",||None),None);
        assert_eq!(memo.get_or_compute("ab",||panic!("cached success")),Some(2));
        assert_eq!(memo.get_or_compute("cd",||panic!("cached failure")),None);
        assert_eq!(memo.get_or_compute("ef",||Some(3)),Some(3));
        assert_eq!(memo.entries.len(),2);
        assert_eq!(memo.bytes,4);
        let mut empty=Memo::new(4096,10);
        let long="a".repeat(513);
        assert_eq!(empty.get_or_compute(&long,||Some(1u8)),Some(1));
        assert!(empty.entries.is_empty());
    }
}
