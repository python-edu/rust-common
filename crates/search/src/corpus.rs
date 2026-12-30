//! Immutable candidate source with a reusable, lossless leaf prefilter.
//! Never narrow using a previous top-k, which is not the full match set.
use super::{Candidate, Cancelled, Query, Results, Ranked, Mode};
use std::{borrow::Cow,cmp::Reverse,collections::BinaryHeap,sync::{Arc,Mutex,mpsc,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};

/// Metadane jednego kandydata, w tej samej kolejności co teksty w CandidateCorpus.
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq)]
pub struct CandidateMeta{
    /// Mniej = wyższy priorytet źródła w Completion.
    pub priority:u8,
    /// Więcej = częstsze występowanie, rozstrzyga remis w Completion.
    pub frequency:u32,
}

/// Statystyki przygotowanego wyszukiwania. Służą do pomiarów, nie do ustalania trafności.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchReuse {
    /// Candidates passed to the actual ranked search.
    pub considered: usize,
    /// Reused a complete necessary-condition filter from an earlier query.
    pub reused: bool,
    /// Number of independent ranking workers (filter preparation is serial).
    pub workers:usize,
}
struct Filter {
    prefix: Option<String>,
    suffix: Option<String>,
    sensitive: bool,
    mask:u64,
    allowed_missing:u8,
    rules:Vec<(u64,u8)>,
    dot_key:Option<usize>,
    indices: Arc<Vec<usize>>,
}
impl Filter {
    fn can_refine(&self,prefix:Option<&str>,suffix:Option<&str>,sensitive:bool,mask:u64,allowed_missing:u8,rules:&[(u64,u8)],dot_keys:&[usize])->bool{
        self.dot_key.is_none_or(|key|dot_keys.contains(&key))&&self.sensitive==sensitive && (mask&self.mask)==self.mask && allowed_missing<=self.allowed_missing &&
        self.rules.iter().all(|&(old,edits)|{
            ((mask&old)==old&&allowed_missing<=edits)||rules.iter().any(|&(new,budget)|(new&old)==old&&budget<=edits)
        }) &&
        self.prefix.as_deref().map_or(true,|old|prefix.is_some_and(|p|p.starts_with(old))) &&
        self.suffix.as_deref().map_or(true,|old|suffix.is_some_and(|s|s.ends_with(old)))
    }
}

/// Ownership guarantees that an index cannot accidentally outlive a corpus
/// revision. Replace the corpus when files or buffers are refreshed.
const FOLD_BYTES_LIMIT:usize=64*1024*1024;
enum Folded{Original, Stored(Box<str>), OnDemand}
/// Niezmienny zbiór napisów i opcjonalnych metadanych z indeksami pomocniczymi. Utwórz ponownie po zmianie danych, nie po zmianie zapytania.
pub struct CandidateCorpus {
    values: Vec<String>,
    metadata:Option<Vec<CandidateMeta>>,
    cache: Mutex<Option<Filter>>,
    signatures:Vec<u64>,
    depths:Vec<u16>,
    folded:Vec<Folded>,
    /// Stable shallow-first traversal, independent of final sort/index.
    order:Vec<usize>,
    folded_bytes:usize,
    /// Optional bounded inverted index for strict dotted literals in paths.
    dot_postings:Option<Vec<Vec<u32>>>,
}
impl CandidateCorpus {
    /// Przyjmuje wartości na własność, buduje indeksy i zwraca nowy zbiór. Dla kosztownego przygotowania użyj new_cancellable.
    pub fn new(values:Vec<String>)->Self{
        Self::new_cancellable(values,&AtomicBool::new(false)).expect("uncancelled preparation")
    }
    /// Jak new, ale sprawdza flagę cancel w czasie budowy. Zwraca zbiór lub Err(Cancelled).
    pub fn new_cancellable(values:Vec<String>,cancel:&AtomicBool)->Result<Self,Cancelled>{
        Self::prepare(values,None,cancel)
    }
    /// Przyjmuje wartości i metadane w tej samej kolejności, z możliwością
    /// anulowania przygotowania. Zwraca zbiór lub Cancelled.
    /// # Panics
    /// Panikuje, gdy liczba metadanych nie odpowiada liczbie wartości.
    pub fn new_with_metadata(values:Vec<String>,metadata:Vec<CandidateMeta>,cancel:&AtomicBool)->Result<Self,Cancelled>{
        assert_eq!(values.len(),metadata.len(),"candidate metadata length");
        Self::prepare(values,Some(metadata),cancel)
    }
    fn prepare(values:Vec<String>,metadata:Option<Vec<CandidateMeta>>,cancel:&AtomicBool)->Result<Self,Cancelled>{
        let mut signatures=Vec::with_capacity(values.len());
        let mut folded=Vec::with_capacity(values.len());
        let mut path_depths=Vec::with_capacity(values.len());
        let mut folded_bytes=0usize;
        let mut depths:[Vec<usize>;17]=std::array::from_fn(|_|Vec::new());
        for (index,value) in values.iter().enumerate(){
            if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
            signatures.push(signature(value));
            let depth=value.bytes().filter(|b|matches!(*b,b'/'|b'\\')).count();
            path_depths.push(depth.min(u16::MAX as usize) as u16);
            depths[depth.min(16)].push(index);
            let lower=if value.is_ascii()&&!value.bytes().any(|b|b.is_ascii_uppercase()){
                Folded::Original
            }else if folded_bytes>=FOLD_BYTES_LIMIT{
                Folded::OnDemand
            }else{
                let lower=value.to_lowercase();
                if lower.as_str()==value.as_str(){Folded::Original}
                else if folded_bytes.saturating_add(lower.len())<=FOLD_BYTES_LIMIT{
                    folded_bytes+=lower.len();
                    Folded::Stored(lower.into_boxed_str())
                }else{Folded::OnDemand}
            };
            folded.push(lower);
        }
        let mut order=Vec::with_capacity(values.len());
        for mut bucket in depths{order.append(&mut bucket);}
        if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
        let mut corpus=Self{values,metadata,signatures,depths:path_depths,folded,order,folded_bytes,dot_postings:None,cache:Mutex::new(None)};
        corpus.dot_postings=corpus.build_dot_index(cancel)?;
        Ok(corpus)
    }
    /// Pożycza oryginalne napisy w kolejności dostarczonej przez hosta.
    pub fn values(&self)->&[String]{&self.values}
    /// Zwraca true, jeśli podczas budowy przekazano metadane.
    pub fn has_metadata(&self)->bool{self.metadata.is_some()}
    fn meta(&self,index:usize)->CandidateMeta{
        self.metadata.as_ref().map_or_else(CandidateMeta::default,|m|m[index])
    }
    pub(super) fn depth(&self,index:usize)->usize{
        let d=self.depths[index];
        if d==u16::MAX{self.values[index].bytes().filter(|b|matches!(*b,b'/'|b'\\')).count()}else{d as usize}
    }
    /// Przybliżony rozmiar przechowywanych indeksów w bajtach; bez oryginalnych napisów i tymczasowych cache zapytań.
    pub fn index_bytes(&self)->usize{
        self.metadata.as_ref().map_or(0,|m|m.capacity()*std::mem::size_of::<CandidateMeta>())+self.folded_bytes+self.folded.capacity()*std::mem::size_of::<Folded>()+
        self.signatures.capacity()*std::mem::size_of::<u64>()+self.depths.capacity()*std::mem::size_of::<u16>()+self.order.capacity()*std::mem::size_of::<usize>()+
        self.dot_postings.as_ref().map_or(0,|p|p.capacity()*std::mem::size_of::<Vec<u32>>()+
            p.iter().map(|v|v.capacity()*std::mem::size_of::<u32>()).sum::<usize>())
    }
    fn build_dot_index(&self,cancel:&AtomicBool)->Result<Option<Vec<Vec<u32>>>,Cancelled>{
        // Keep tiny selectors cheap. Use u32 postings, capped at 32 MiB
        // of allocated payload. Disable the entire optional index on overflow.
        if self.values.len()<1024||self.values.len()>u32::MAX as usize{return Ok(None);}
        const POSTING_CAPACITY_LIMIT:usize=32*1024*1024/4;
        let mut postings:Vec<Vec<u32>>=(0..rust_common_matching::hybrid::DOT_KEY_COUNT).map(|_|Vec::new()).collect();
        let mut capacity=0usize;
        for &index in &self.order{
            if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
            let value=self.folded_value(index,false);
            for key in value.match_indices('.').filter_map(|(i,_)|value.as_bytes().get(i..i+3)).filter_map(rust_common_matching::hybrid::dot_key){
                let row=&mut postings[key];
                if row.last()==Some(&(index as u32)){continue;}
                let old=row.capacity();
                row.push(index as u32);
                capacity+=row.capacity()-old;
                if capacity>POSTING_CAPACITY_LIMIT{return Ok(None);}
            }
        }
        Ok(Some(postings))
    }
    pub(super) fn folded_value(&self,index:usize,sensitive:bool)->Cow<'_,str>{
        let value=self.values[index].as_str();
        if sensitive{return Cow::Borrowed(value);}
        match &self.folded[index]{
            Folded::Original=>Cow::Borrowed(value),
            Folded::Stored(text)=>Cow::Borrowed(text),
            Folded::OnDemand=>Cow::Owned(value.to_lowercase()),
        }
    }
    /// Przeszukuje ten zbiór z query i flagą cancel. Zwraca parę (Results, SearchReuse) lub Cancelled.
    pub fn search<'a>(&'a self,query:&Query,cancel:&AtomicBool)->Result<(Results<'a>,SearchReuse),Cancelled>{
        self.search_inner(query,cancel,None,None)
    }
    /// Jak search, z callbackiem preview dla niepełnych wyników.
    /// Końcowy Result jest autorytatywny. Nie każdy tryb daje podglądy; host pilnuje
    /// aktualności rewizji i pracy na właściwym wątku.
    pub fn search_progressive<'a>(&'a self,query:&Query,cancel:&AtomicBool,preview:&mut dyn FnMut(&Results<'a>))->Result<(Results<'a>,SearchReuse),Cancelled>{
        self.search_inner(query,cancel,Some(preview),None)
    }
    /// Zwraca kolejną stronę za trafieniem o indeksie last_index, wyłącznie
    /// dla identycznego zbioru, zapytania i ustawień. Licznik nadal dotyczy wszystkich trafień.
    /// Ok(None) oznacza zły indeks lub niedopasowanego kandydata; Ok(Some(pusta strona))
    /// oznacza brak dalszych trafień. Err(Cancelled) oznacza przerwanie pracy.
    pub fn search_page_after<'a>(&'a self,query:&Query,cancel:&AtomicBool,last_index:usize)->Result<Option<(Results<'a>,SearchReuse)>,Cancelled>{
        if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
        let Some(value)=self.values.get(last_index)else{return Ok(None);};
        let Some(rank)=query.rank(value)else{return Ok(None);};
        let meta=self.meta(last_index);
        let cursor=query.ranked(last_index,Candidate{value,priority:meta.priority,frequency:meta.frequency},rank,Some(self));
        self.search_inner(query,cancel,None,Some(cursor)).map(Some)
    }
    fn search_inner<'a>(&'a self,query:&Query,cancel:&AtomicBool,preview:Option<&mut dyn FnMut(&Results<'a>)>,after:Option<Ranked<'a>>)->Result<(Results<'a>,SearchReuse),Cancelled>{
        let (prefix,suffix)=query.leaf_constraints();
        let mask=query.required_chars;
        let allowed_missing=query.allowed_missing;
        let rules=&query.signature_rules;
        let dot_keys=query.dot_keys();
        let dot_key=self.dot_postings.as_ref().and_then(|p|dot_keys.iter().copied().min_by_key(|&key|p[key].len()));

        // Unconstrained searches must consider the complete corpus. Retain the
        // prior filter for possible backtracking to an anchored query.
        if prefix.is_none()&&suffix.is_none()&&mask==0&&dot_key.is_none(){
            let (result,workers)=self.search_selected(query,&self.order,cancel,preview,after)?;
            return Ok((result,SearchReuse{considered:self.values.len(),reused:false,workers}));
        }
        let mut cache=self.cache.lock().expect("filter cache poisoned");
        let reuse=cache.as_ref().is_some_and(|old|old.can_refine(prefix,suffix,query.sensitive,mask,allowed_missing,rules,dot_keys)&&
            dot_key.is_none_or(|key|old.dot_key==Some(key)||old.indices.len()<=self.dot_postings.as_ref().unwrap()[key].len().saturating_mul(2)));
        let same=reuse&&cache.as_ref().is_some_and(|old|old.prefix.as_deref()==prefix&&old.suffix.as_deref()==suffix&&old.mask==mask&&old.allowed_missing==allowed_missing&&old.rules==*rules&&old.dot_key==dot_key);
        if !same{
            let mut indices=Vec::new();
            let candidates:Box<dyn Iterator<Item=usize>+'_>=if reuse{
                Box::new(cache.as_ref().unwrap().indices.iter().copied())
            }else if let Some(key)=dot_key{
                Box::new(self.dot_postings.as_ref().unwrap()[key].iter().map(|&i|i as usize))
            }else{Box::new(self.order.iter().copied())};
            // Reused filters may have been built for another key: enforce
            // the new condition before recording the narrower complete set.
            let check_dot=reuse&&dot_key.is_some()&&cache.as_ref().unwrap().dot_key!=dot_key;
            for index in candidates{
                if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
                if !query.accepts_signature(self.signatures[index]){continue;}
                if check_dot{
                    let folded=self.folded_value(index,false);
                    if !folded.match_indices('.').filter_map(|(i,_)|folded.as_bytes().get(i..i+3)).filter_map(rust_common_matching::hybrid::dot_key).any(|key|Some(key)==dot_key){continue;}
                }
                if prefix.is_none()&&suffix.is_none(){indices.push(index);continue;}
                let folded=self.folded_value(index,query.sensitive);
                let name=folded.rsplit(['/', '\\']).next().unwrap_or(&folded);
                if prefix.map_or(true,|p|name.starts_with(p))&&suffix.map_or(true,|s|name.ends_with(s)){
                    indices.push(index);
                }
            }
            if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
            *cache=Some(Filter{prefix:prefix.map(str::to_owned),suffix:suffix.map(str::to_owned),sensitive:query.sensitive,mask,allowed_missing,rules:rules.to_vec(),dot_key,indices:Arc::new(indices)});
        }
        let indices=Arc::clone(&cache.as_ref().unwrap().indices);
        drop(cache); // immutable snapshot survives concurrent filter refresh
        let (result,workers)=self.search_selected(query,&indices,cancel,preview,after)?;
        Ok((result,SearchReuse{considered:indices.len(),reused:reuse,workers}))
    }

    fn worker_count(query:&Query,n:usize)->usize{
        if !matches!(query.settings.mode,Mode::Smart|Mode::Regex)||query.settings.threads==1{return 1;}
        if query.settings.threads>1{
            return usize::from(query.settings.threads).min((n/2048).max(1));
        }
        // Keep small interactive lists serial. Leave cores for the host
        // and native comparison programs. Automatic mode uses at most four.
        if n<100_000{return 1;}
        let cpus=thread::available_parallelism().map_or(1,|n|n.get());
        if cpus<4{return 1;}
        (cpus/2).min(4).min((n/50_000).max(1))
    }

    fn search_slice<'a>(&'a self,query:&Query,indices:&[usize],cancel:&AtomicBool,
        preview:Option<&mut dyn FnMut(&Results<'a>)>,after:Option<Ranked<'a>>)->Result<Results<'a>,Cancelled>{
        let iter=indices.iter().copied().map(|index|{
            let meta=self.meta(index);
            (index,Candidate{value:self.values[index].as_str(),priority:meta.priority,frequency:meta.frequency})
        });
        if let Some(preview)=preview{
            query.search_indexed_progressive(iter,cancel,true,Some(self),preview)
        }else{query.search_indexed_after(iter,cancel,true,Some(self),after)}
    }

    fn search_selected<'a>(&'a self,query:&Query,indices:&[usize],cancel:&AtomicBool,
        preview:Option<&mut dyn FnMut(&Results<'a>)>,after:Option<Ranked<'a>>)->Result<(Results<'a>,usize),Cancelled>{
        if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
        let requested=Self::worker_count(query,indices.len());
        if requested<=1{return Ok((self.search_slice(query,indices,cancel,preview,after)?,1));}
        let chunk_size=indices.len().div_ceil(requested);
        let chunks=indices.chunks(chunk_size);
        let workers=chunks.len();

        // Each candidate belongs to exactly one worker. Top-k of a union
        // is contained in the union of each local top-k under the same
        // total comparator. Merge exact counts independently of truncation.
        let result=thread::scope(|scope|{
            if let Some(preview)=preview{
                enum Message<'a>{Preview(usize,Results<'a>),Done(usize,Result<Results<'a>,Cancelled>)}
                let (tx,rx)=mpsc::channel();
                for (id,chunk) in chunks.enumerate(){
                    let tx=tx.clone();
                    scope.spawn(move||{
                        let mut send=|r:&Results<'a>|{let _=tx.send(Message::Preview(id,Results{
                            hits:r.hits.clone(),total_matches:r.total_matches}));};
                        let result=self.search_slice(query,chunk,cancel,Some(&mut send),after);
                        let _=tx.send(Message::Done(id,result));
                    });
                }
                drop(tx);
                let mut slots:Vec<Option<Results<'a>>>=(0..workers).map(|_|None).collect();
                let mut completed=0;
                let mut last=Instant::now();
                let mut published=false;
                while completed<workers{
                    if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
                    match rx.recv().map_err(|_|Cancelled)?{
                        Message::Preview(id,rows)=>slots[id]=Some(rows),
                        Message::Done(id,rows)=>{slots[id]=Some(rows?);completed+=1;}
                    }
                    if completed<workers&&(!published||last.elapsed()>=Duration::from_millis(100)){
                        let merged=merge(self,query,slots.iter().filter_map(Option::as_ref));
                        if merged.total_matches>0{
                            preview(&merged);last=Instant::now();published=true;
                        }
                    }
                }
                Ok(merge(self,query,slots.iter().filter_map(Option::as_ref)))
            }else{
                let jobs:Vec<_>=chunks.map(|chunk|scope.spawn(move||self.search_slice(query,chunk,cancel,None,after))).collect();
                let rows:Vec<_>=jobs.into_iter().map(|job|job.join().expect("search worker panicked")).collect::<Result<_,_>>()?;
                Ok(merge(self,query,rows.iter()))
            }
        })?;
        if cancel.load(Ordering::Relaxed){return Err(Cancelled);}
        Ok((result,workers))
    }
}

fn merge<'a,'r>(corpus:&CandidateCorpus,query:&Query,rows:impl Iterator<Item=&'r Results<'a>>)->Results<'a> where 'a:'r{
    // Every worker already returns sorted local top-k. A k-way merge
    // needs only one pending row per worker, not a second k-sized heap.
    let rows:Vec<_>=rows.collect();
    let total_matches=rows.iter().map(|row|row.total_matches).sum();
    let mut heap=BinaryHeap::<Reverse<(Ranked<'a>,usize,usize)>>::new();
    let entry=|hit:super::Hit<'a>|{
        let meta=corpus.meta(hit.index);
        query.ranked_hit(hit,meta.priority,meta.frequency)
    };
    for (worker,row) in rows.iter().enumerate(){
        if let Some(&hit)=row.hits.first(){heap.push(Reverse((entry(hit),worker,0)));}
    }
    let mut hits=Vec::new();
    while hits.len()<query.settings.limit{
        let Some(Reverse((ranked,worker,i)))=heap.pop()else{break;};
        hits.push(ranked.hit);
        if let Some(&hit)=rows[worker].hits.get(i+1){heap.push(Reverse((entry(hit),worker,i+1)));}
    }
    Results{hits,total_matches}
}

/// Necessary ASCII alphanumeric presence, deliberately ignores ordering,
/// multiplicity, punctuation and non-ASCII letters. Unicode lowercasing
/// is included so e.g. the Kelvin sign cannot cause a false rejection.
/// This is only a superset filter; ranking always checks the real query.
pub(super) fn signature(value:&str)->u64{
    fn bit(b:u8)->u64{
        match b.to_ascii_lowercase(){
            c @ b'a'..=b'z'=>1_u64<<(c-b'a'),
            c @ b'0'..=b'9'=>1_u64<<(26+c-b'0'),
            _=>0,
        }
    }
    if value.is_ascii(){value.bytes().fold(0,|mask,b|mask|bit(b))}
    else{
        let original=value.chars().flat_map(char::to_lowercase).filter(|c|c.is_ascii()).fold(0,|mask,c|mask|bit(c as u8));
        rust_common_matching::accent::stripped_chars(value).filter(|c|c.is_ascii()).fold(original,|mask,c|mask|bit(c as u8))
    }
}
