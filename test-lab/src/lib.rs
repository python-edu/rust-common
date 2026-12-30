pub mod comparison;
pub mod datasets;
pub mod session;
pub mod word_data;

use datasets::{Kind, CORPUS_VERSION};
use rust_common_search::{CandidateCorpus, Mode, Query, SearchReuse, Settings};
use serde::Serialize;
use std::{fs::OpenOptions, io, path::{Path, PathBuf}, sync::atomic::AtomicBool, time::{Instant, SystemTime, UNIX_EPOCH}};

pub const BASELINE_MODES: [Mode; 6] = [Mode::Smart, Mode::Exact, Mode::Prefix, Mode::Substring, Mode::Fuzzy, Mode::Terms];
pub const MODES: [Mode; 8] = [Mode::Smart, Mode::Exact, Mode::Prefix, Mode::Substring, Mode::Fuzzy, Mode::Terms, Mode::Regex, Mode::Typo];
pub const REPORT_TOP: usize = 50;
pub const STANDARD_REPEATS: usize = 5;

/// Ordinary suffix glob/anchor with no other syntax. Used by independent
/// test oracle and equivalent CLI comparisons, never by the engine.
pub fn simple_suffix(text:&str)->Option<&str>{
    let text=text.trim();
    let suffix=text.strip_prefix('*').or_else(||text.strip_suffix('$'))?;
    (suffix.starts_with('.')&&suffix.len()>1&&suffix.bytes().all(|b|b==b'.'||b.is_ascii_lowercase()||b.is_ascii_digit())).then_some(suffix)
}
fn suffix_count(values:&[String],suffix:&str,sensitive:bool)->usize{
    values.iter().filter(|value|{
        let leaf=value.rsplit(['/', '\\']).next().unwrap_or(value);
        let b=leaf.as_bytes();
        if sensitive{return leaf.ends_with(suffix);}
        if !leaf.is_ascii(){return leaf.to_lowercase().ends_with(suffix);}
        b.len()>=suffix.len()&&b[b.len()-suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
    }).count()
}


// Stable non-cryptographic identity of the compiled matching/search sources,
// including uncommitted changes. This is not a security checksum.
fn engine_fingerprint() -> String {
    let parts: &[&[u8]] = &[
        include_bytes!("../../crates/matching/Cargo.toml"),
        include_bytes!("../../crates/matching/src/lib.rs"),
        include_bytes!("../../crates/matching/src/evidence.rs"),
        include_bytes!("../../crates/matching/src/literal.rs"),
        include_bytes!("../../crates/matching/src/contiguous.rs"),
        include_bytes!("../../crates/matching/src/path_terms.rs"),
        include_bytes!("../../crates/matching/src/smart.rs"),
        include_bytes!("../../crates/matching/src/regex_query.rs"),
        include_bytes!("../../crates/matching/src/typo.rs"),
        include_bytes!("../../crates/matching/src/accent.rs"),
        include_bytes!("../../crates/matching/src/hybrid.rs"),
        include_bytes!("../../crates/catalog/src/lib.rs"),
        include_bytes!("../../crates/search/Cargo.toml"),
        include_bytes!("../../crates/search/src/lib.rs"),
        include_bytes!("../../crates/search/src/corpus.rs"),
        include_bytes!("../../crates/search/src/config.rs"),
        include_bytes!("../../crates/filesystem/src/lib.rs"),
        include_bytes!("../../crates/filesystem/src/config.rs"),
        include_bytes!("../../crates/words/src/lib.rs"),
        include_bytes!("word_data.rs"),
        include_bytes!("comparison.rs"),
        include_bytes!("comparison/legacy.rs"),
    ];
    let mut hash = 0xcbf29ce484222325_u64;
    for part in parts {
        for byte in part.iter().copied().chain([0xff]) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    format!("fnv1a64:{hash:016x}")
}

pub fn mode_name(mode: Mode) -> &'static str { match mode {
    Mode::Smart => "smart", Mode::Exact => "exact", Mode::Prefix => "prefix",
    Mode::Substring => "substring", Mode::Fuzzy => "fuzzy", Mode::Terms => "terms", Mode::Regex => "regex", Mode::Typo => "typo",
} }

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub position: usize,
    pub candidate_index: usize,
    pub value: String,
    pub rank: u8,
    pub text_rank: u8,
    pub path_depth: usize,
    pub case_penalty:u8,
    pub used_typo: bool,
    pub used_accent: bool,
    pub match_spans: Option<Vec<[usize;2]>>,
    pub source_priority: Option<u8>,
    pub frequency: Option<u32>,
    pub sources: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Run {
    pub request_id: u64,
    pub timestamp_unix_ms: u128,
    pub kind: &'static str,
    pub profile: String,
    pub mode: &'static str,
    pub query: String,
    pub standard: bool,
    pub candidate_count: usize,
    pub candidate_bytes: usize,
    pub dataset_build_ms: Option<f64>,
    pub plan: String,
    pub limit: usize,
    pub case: String,
    pub sort: String,
    pub strategy: String,
    pub resolved_quality: String,
    pub path_depth_weight: u8,
    pub typo_max_edits: u8,
    pub typo_edit_budget: u8,
    pub ignore_diacritics: bool,
    pub inline_regex_count: usize,
    pub considered_candidates: usize,
    pub reused_filter: bool,
    pub workers:usize,
    pub requested_threads:u8,
    pub query_compile_ms: f64,
    pub samples_ms: Vec<f64>,
    pub min_ms: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub total_matches: usize,
    pub returned_count: usize,
    pub page_start: usize,
    pub intended_target: Option<String>,
    /// Rank in the actual returned top-k, not in the full corpus.
    pub intended_target_position: Option<usize>,
    pub top_hits: Vec<Hit>,
    /// Full prepared top-k for the current interactive view, not serialized.
    #[serde(skip)]
    pub display_hits: Vec<Hit>,
    #[serde(skip)]
    pub display_settings: Option<Settings>,
    pub suffix_oracle_count: Option<usize>,
    pub presentation_ms: f64,
    pub comparisons: Vec<comparison::ExternalRun>,
    pub first_preview_ms: Option<f64>,
}

pub struct RunInput<'a> {
    pub settings:Option<Settings>,
    pub request_id: u64,
    pub kind: Kind,
    pub mode: Mode,
    pub query: &'a str,
    pub target: Option<&'a str>,
    pub standard: bool,
    pub candidates: &'a [String],
    pub candidate_bytes: usize,
    pub dataset_build_ms: Option<f64>,
    pub repeats: usize,
    pub cancel: &'a AtomicBool,
}

pub fn now_ms() -> u128 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() }

#[derive(Debug)]
pub enum RunError { Cancelled, InvalidQuery(String) }
impl std::fmt::Display for RunError {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        match self { Self::Cancelled=>f.write_str("search cancelled"), Self::InvalidQuery(message)=>f.write_str(message) }
    }
}
impl std::error::Error for RunError {}
impl From<rust_common_search::Cancelled> for RunError {
    fn from(_:rust_common_search::Cancelled)->Self{Self::Cancelled}
}
pub fn run(input: RunInput<'_>) -> Result<Run, RunError> {
    run_with_words(input,None)
}
pub fn run_with_words(input:RunInput<'_>,meta:Option<&[rust_common_words::WordMeta]>)->Result<Run,RunError>{
    run_inner(input,meta,None,None,None)
}

/// Only interactive searches reuse a filter. Automatic timings remain cold
/// with respect to the filter, so comparisons are reproducible.
pub fn run_with_corpus(input:RunInput<'_>,meta:Option<&[rust_common_words::WordMeta]>,corpus:&CandidateCorpus)->Result<Run,RunError>{
    assert!(std::ptr::eq(input.candidates,corpus.values()));
    let cache=if input.standard||(meta.is_some()&&!corpus.has_metadata()){None}else{Some(corpus)};
    run_inner(input,meta,cache,None,None)
}

pub fn run_with_preview<'a>(input:RunInput<'a>,meta:Option<&[rust_common_words::WordMeta]>,corpus:&'a CandidateCorpus,preview:&mut dyn FnMut(&rust_common_search::Results<'a>))->Result<Run,RunError>{
    assert!(std::ptr::eq(input.candidates,corpus.values()));
    let cache=if input.standard||(meta.is_some()&&!corpus.has_metadata()){None}else{Some(corpus)};
    run_inner(input,meta,cache,Some(preview),None)
}

/// Page through the identical prepared corpus, without enlarging top-k.
pub fn run_next_page(input:RunInput<'_>,meta:Option<&[rust_common_words::WordMeta]>,corpus:&CandidateCorpus,after:usize,offset:usize)->Result<Run,RunError>{
    assert!(std::ptr::eq(input.candidates,corpus.values()));
    run_inner(input,meta,Some(corpus),None,Some((after,offset)))
}

fn run_inner<'a>(input:RunInput<'a>,meta:Option<&[rust_common_words::WordMeta]>,corpus:Option<&'a CandidateCorpus>,mut preview:Option<&mut dyn FnMut(&rust_common_search::Results<'a>)>,page:Option<(usize,usize)>)->Result<Run,RunError>{
    if let Some(meta)=meta{assert_eq!(meta.len(),input.candidates.len());}
    let defaults=Settings::preset(input.kind.profile());
    let configured=if input.standard{defaults}else{input.settings.unwrap_or(defaults)};
    if configured.profile!=input.kind.profile(){
        return Err(RunError::InvalidQuery("Test Lab: the selected category determines the profile".into()));
    }
    let settings=Settings{mode:input.mode,..configured};
    let start = Instant::now();
    let query = Query::for_size(input.query, settings, Some(input.candidates.len())).map_err(RunError::InvalidQuery)?;
    let query_compile_ms = start.elapsed().as_secs_f64()*1000.0;
    let mut reuse=SearchReuse{considered:input.candidates.len(),reused:false,workers:1};
    let mut samples_ms = Vec::new();
    let mut last = None;
    let mut first_preview_ms=None;
    let progressive=preview.is_some()&&input.mode==Mode::Smart;
    for _ in 0..input.repeats.max(1) {
        let start = Instant::now();
        let results = if let Some((after,_))=page{
            let (results,stats)=corpus.expect("prepared page").search_page_after(&query,input.cancel,after)?
                .ok_or_else(||RunError::InvalidQuery("Invalid page cursor; repeat the search".into()))?;
            reuse=stats;
            results
        }else if let Some(preview)=preview.as_deref_mut(){
            let mut callback=|results:&rust_common_search::Results<'a>|{
                if first_preview_ms.is_none(){first_preview_ms=Some(start.elapsed().as_secs_f64()*1000.0);}
                preview(results);
            };
            if let Some(corpus)=corpus{
                let (results,stats)=corpus.search_progressive(&query,input.cancel,&mut callback)?;
                reuse=stats;
                results
            }else{
                let candidates=input.candidates.iter().enumerate().map(|(i,value)|rust_common_search::Candidate{
                    value,priority:meta.map_or(0,|m|m[i].priority),frequency:meta.map_or(0,|m|m[i].frequency)});
                query.search_candidates_progressive(candidates,input.cancel,&mut callback)?
            }
        }else if let Some(corpus)=corpus{
            let (results,stats)=corpus.search(&query,input.cancel)?;
            reuse=stats;
            results
        }else if let Some(meta)=meta {
            query.search_candidates(input.candidates.iter().zip(meta).map(|(value,m)|rust_common_search::Candidate{value,priority:m.priority,frequency:m.frequency}),input.cancel)?
        }else{query.search(input.candidates.iter().map(String::as_str), input.cancel)?};
        samples_ms.push(start.elapsed().as_secs_f64()*1000.0);
        last = Some(results);
    }
    let results = last.expect("at least one search");
    let plan=if progressive{rust_common_search::Plan::TopK}else{query.plan(Some(reuse.considered))};
    let mut sorted = samples_ms.clone();
    sorted.sort_by(f64::total_cmp);
    let median_ms = if sorted.len() % 2 == 0 {
        (sorted[sorted.len()/2-1] + sorted[sorted.len()/2])/2.0
    } else { sorted[sorted.len()/2] };
    let p95 = (sorted.len()*95).div_ceil(100).saturating_sub(1);
    let intended_target_position = input.target.and_then(|target| results.hits.iter().position(|hit| hit.value == target)).map(|p| page.map_or(0,|(_,offset)|offset)+p+1);
    let page_start=page.map_or(0,|(_,offset)|offset);
    let presentation_start=Instant::now();
    let convert=|(position,hit):(usize,&rust_common_search::Hit<'_>)|{
        let explanation=if position<REPORT_TOP{query.explain(hit.value)}else{None};
        let (used_typo,used_accent)=explanation.as_ref().map_or((false,false),|(_,t,a)|(*t,*a));
        Hit{
            position:page_start+position+1,candidate_index:hit.index,value:hit.value.to_owned(),rank:hit.rank,
            text_rank:hit.text_rank,path_depth:hit.path_depth,case_penalty:hit.case_penalty,used_typo,used_accent,
            match_spans:explanation.map(|(ranges,_,_)|ranges.into_iter().map(|r|[r.start,r.end]).collect()),
            source_priority:meta.map(|m|m[hit.index].priority),frequency:meta.map(|m|m[hit.index].frequency),sources:meta.map(|m|m[hit.index].sources),
        }
    };
    let mut display_hits=Vec::new();
    let top_hits=if !input.standard{
        for (position,hit) in results.hits.iter().enumerate(){
            if input.cancel.load(std::sync::atomic::Ordering::Relaxed){return Err(RunError::Cancelled);}
            display_hits.push(convert((position,hit)));
        }
        display_hits.iter().take(REPORT_TOP).cloned().collect()
    }else{results.hits.iter().take(REPORT_TOP).enumerate().map(convert).collect()};
    let presentation_ms=presentation_start.elapsed().as_secs_f64()*1000.0;
    let suffix_oracle_count=if input.mode==Mode::Smart&&matches!(input.kind,Kind::Files|Kind::Directories){
        simple_suffix(input.query).map(|suffix|suffix_count(input.candidates,suffix,settings.case==rust_common_search::Case::Sensitive))
    }else{None};
    Ok(Run {
        request_id: input.request_id, timestamp_unix_ms: now_ms(), kind: input.kind.id(),
        profile: format!("{:?}", settings.profile), mode: mode_name(input.mode), query: input.query.to_owned(),
        standard: input.standard, candidate_count: input.candidates.len(), candidate_bytes: input.candidate_bytes,
        dataset_build_ms: input.dataset_build_ms, plan: format!("{plan:?}"), limit: settings.limit,
        case: format!("{:?}", settings.case), sort: format!("{:?}", settings.sort),
        path_depth_weight:settings.path_depth_weight, typo_max_edits:settings.typo_max_edits, typo_edit_budget:query.typo_edit_budget(), ignore_diacritics:settings.ignore_diacritics, inline_regex_count:query.inline_regex_count(), strategy: format!("{:?}", settings.strategy), resolved_quality:format!("{:?}",query.resolved_quality()),
        considered_candidates:reuse.considered,reused_filter:reuse.reused, workers:reuse.workers,requested_threads:settings.threads,query_compile_ms, min_ms: sorted[0],
        median_ms, p95_ms: sorted[p95], samples_ms, total_matches: results.total_matches,
        returned_count: results.hits.len(), page_start, intended_target: input.target.map(str::to_owned),
        intended_target_position, top_hits, display_hits, display_settings:(!input.standard).then_some(settings), suffix_oracle_count,presentation_ms, comparisons:Vec::new(),first_preview_ms,
    })
}

#[derive(Serialize)]
pub struct QualitySummary {
    pub kind: &'static str,
    pub candidate_count: usize,
    pub mode: &'static str,
    pub queries: usize,
    pub target_top1: usize,
    pub target_top5: usize,
    pub target_top10: usize,
    pub target_in_returned: usize,
    /// Mean reciprocal rank within returned results. Missing targets are 0.
    /// This is a human-intent metric, not a correctness verdict on exact mode.
    pub mrr_returned: f64,
}

pub fn summarize(runs: &[Run]) -> Vec<QualitySummary> {
    let mut groups = std::collections::BTreeMap::new();
    for r in runs.iter().filter(|r| r.standard && r.intended_target.is_some()) {
        let q = groups.entry((r.kind, r.candidate_count, r.mode)).or_insert(QualitySummary {
            kind: r.kind, candidate_count: r.candidate_count, mode: r.mode, queries: 0,
            target_top1: 0, target_top5: 0, target_top10: 0, target_in_returned: 0,
            mrr_returned: 0.0,
        });
        q.queries += 1;
        if let Some(position) = r.intended_target_position {
            q.target_in_returned += 1;
            q.target_top1 += (position == 1) as usize;
            q.target_top5 += (position <= 5) as usize;
            q.target_top10 += (position <= 10) as usize;
            q.mrr_returned += 1.0 / position as f64;
        }
    }
    groups.into_values().map(|mut q| {
        q.mrr_returned /= q.queries as f64;
        q
    }).collect()
}

#[derive(Serialize)]
pub struct ComparisonSummary {
    pub kind:&'static str,
    pub candidate_count:usize,
    pub engine:&'static str,
    pub ranked:bool,
    pub queries:usize,
    pub completed:usize,
    pub target_found:usize,
    pub target_top1:Option<usize>,
    pub target_top5:Option<usize>,
    pub target_top10:Option<usize>,
    pub median_elapsed_ms:Option<f64>,
}
pub fn summarize_comparisons(runs:&[Run])->Vec<ComparisonSummary>{
    let mut groups=std::collections::BTreeMap::new();
    for run in runs.iter().filter(|r|r.standard&&r.intended_target.is_some()){
        for c in &run.comparisons{
            let (summary,times)=groups.entry((run.kind,run.candidate_count,c.engine)).or_insert_with(||(
                ComparisonSummary{kind:run.kind,candidate_count:run.candidate_count,engine:c.engine,ranked:c.ranked,queries:0,
                    completed:0,target_found:0,target_top1:c.ranked.then_some(0),target_top5:c.ranked.then_some(0),
                    target_top10:c.ranked.then_some(0),median_elapsed_ms:None},Vec::<f64>::new()));
            summary.queries+=1;
            if c.status!="ok"{continue;}
            summary.completed+=1;
            if let Some(t)=c.elapsed_ms{times.push(t);}
            if let Some(position)=c.target_position{
                summary.target_found+=1;
                if let Some(n)=&mut summary.target_top1{*n+=(position==1) as usize;}
                if let Some(n)=&mut summary.target_top5{*n+=(position<=5) as usize;}
                if let Some(n)=&mut summary.target_top10{*n+=(position<=10) as usize;}
            }
        }
    }
    groups.into_values().map(|(mut s,mut times)|{
        times.sort_by(f64::total_cmp);
        s.median_elapsed_ms=times.get(times.len()/2).copied();
        s
    }).collect()
}

#[derive(Serialize)]
pub struct Report<'a> {
    pub schema_version: u32,
    pub lab_version: &'static str,
    pub engine_manifest: &'static str,
    pub engine_source_fingerprint: String,
    pub corpus_version: &'static str,
    pub generated_unix_ms: u128,
    pub os: &'static str,
    pub arch: &'static str,
    pub logical_cpus: Option<usize>,
    pub report_top_limit: usize,
    pub notes: &'a str,
    pub quality_summary: Vec<QualitySummary>,
    pub comparison_summary:Vec<ComparisonSummary>,
    pub runs: &'a [Run],
}

impl<'a> Report<'a> {
    pub fn new(runs: &'a [Run], notes: &'a str) -> Self {
        Self {
            schema_version: 11, lab_version: env!("CARGO_PKG_VERSION"),
            engine_manifest: include_str!("../../crates/search/Cargo.toml"),
            engine_source_fingerprint: engine_fingerprint(),
            corpus_version: CORPUS_VERSION, generated_unix_ms: now_ms(),
            os: std::env::consts::OS, arch: std::env::consts::ARCH,
            logical_cpus: std::thread::available_parallelism().ok().map(|n| n.get()),
            report_top_limit: REPORT_TOP, notes, quality_summary: summarize(runs),comparison_summary:summarize_comparisons(runs), runs,
        }
    }

    /// Never overwrite a previous report or create unexpected directories.
    pub fn save(&self, directory: &Path) -> io::Result<PathBuf> {
        use io::Write;
        let path = directory.join(format!("search-test-report-{}.json", self.generated_unix_ms));
        let data = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        file.write_all(&data)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        Ok(path)
    }
}

pub fn default_report_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(path) = windows_downloads() { return path; }
        rust_common_filesystem::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("Downloads")
    }
    #[cfg(not(windows))]
    {
        rust_common_filesystem::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("Pobrane")
    }
}

// Use the actual Windows Known Folder, including a redirected Downloads
// folder. Fall back to USERPROFILE/Downloads if the shell API fails.
#[cfg(windows)]
fn windows_downloads() -> Option<PathBuf> {
    use std::{ffi::{c_void, OsString}, os::windows::ffi::OsStringExt, ptr};
    #[repr(C)]
    struct Guid { a: u32, b: u16, c: u16, d: [u8; 8] }
    const DOWNLOADS: Guid = Guid { a: 0x374de290, b: 0x123f, c: 0x4565, d: [0x91,0x64,0x39,0xc4,0x92,0x5e,0x46,0x7b] };
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" { fn CoTaskMemFree(ptr: *mut c_void); }
    let mut raw = ptr::null_mut();
    // The shell allocates a NUL-terminated UTF-16 string on success.
    let result = unsafe { SHGetKnownFolderPath(&DOWNLOADS, 0, ptr::null_mut(), &mut raw) };
    if result < 0 || raw.is_null() {
        if !raw.is_null() { unsafe { CoTaskMemFree(raw.cast()) }; }
        return None;
    }
    let mut len = 0;
    unsafe {
        while *raw.add(len) != 0 { len += 1; }
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(raw, len)));
        CoTaskMemFree(raw.cast());
        Some(path)
    }
}

/// Optional Test Lab settings file; nothing is written automatically.
/// The same filesystem section can be used by other hosts.
pub fn filesystem_config_path()->Option<PathBuf>{
    let base=if cfg!(windows){
        std::env::var_os("APPDATA").filter(|p|!p.is_empty()).map(PathBuf::from)
            .or_else(||rust_common_filesystem::home_dir().map(|p|p.join("AppData/Roaming")))
    }else if cfg!(target_os="macos"){
        rust_common_filesystem::home_dir().map(|p|p.join("Library/Application Support"))
    }else{
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p|p.is_absolute())
            .or_else(||rust_common_filesystem::home_dir().map(|p|p.join(".config")))
    }?;
    Some(base.join("rust-common").join("test-lab.toml"))
}

pub fn load_filesystem_options()->(rust_common_filesystem::ScanOptions,Option<PathBuf>,Option<String>){
    let Some(path)=filesystem_config_path() else{return (Default::default(),None,None);};
    let (options,error)=read_filesystem_options(&path);
    (options,Some(path),error)
}

fn read_filesystem_options(path:&Path)->(rust_common_filesystem::ScanOptions,Option<String>){
    match std::fs::read_to_string(path){
        Ok(text)=>match rust_common_filesystem::ScanOptions::from_toml(&text){
            Ok(options)=>(options,None),
            Err(error)=>(Default::default(),Some(error.to_string())),
        },
        Err(error) if error.kind()==io::ErrorKind::NotFound=>(Default::default(),None),
        Err(error)=>(Default::default(),Some(error.to_string())),
    }
}

#[cfg(test)]
mod fs_config_tests{
    use super::*;
    #[test]
    fn actual_file_config(){
        let path=std::env::temp_dir().join(format!("rust-common-fs-config-{}-{}.toml",std::process::id(),now_ms()));
        let (defaults,error)=read_filesystem_options(&path);
        assert!(defaults.skip_technical_dirs&&error.is_none());
        std::fs::write(&path,"[filesystem]\ninclude_technical_dirs=['target']").unwrap();
        let (config,error)=read_filesystem_options(&path);
        assert!(error.is_none());
        assert_eq!(config.include_technical_dirs,["target"]);
        std::fs::write(&path,"[filesystem]\nunknown=true").unwrap();
        let (defaults,error)=read_filesystem_options(&path);
        assert!(defaults.skip_technical_dirs&&error.is_some());
        std::fs::remove_file(path).unwrap();
    }
}
