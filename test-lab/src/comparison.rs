//! Optional native search comparisons. Never invoke a shell or translate the
//! query. fd sees an isolated name-only mirror, not the user's real filesystem.
mod legacy;
use crate::{datasets::Kind, REPORT_TOP};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions}, io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf}, process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering}, time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize)]
pub struct ExternalRun {
    pub engine: &'static str,
    pub executable: Option<String>,
    pub version: Option<String>,
    pub syntax: &'static str,
    pub status: &'static str,
    pub detail: Option<String>,
    pub candidate_count: usize,
    pub fixture_ms: Option<f64>,
    pub elapsed_ms: Option<f64>,
    pub first_result_ms: Option<f64>,
    pub target_first_seen_ms: Option<f64>,
    pub total_matches: Option<usize>,
    pub native_matches: Option<usize>,
    pub outside_corpus: usize,
    pub target_position: Option<usize>,
    pub top_hits: Vec<String>,
    pub ranked: bool,
}

#[derive(Clone)]
struct Tool { name: &'static str, path:PathBuf, version: String }
pub struct Tools { fzf: Option<Tool>, fd: Option<Tool> }
impl Tools {
    pub fn detect()->Self{
        Self{fzf:detect(&["fzf"]),fd:detect(&["fdfind","fd"])}
    }

    pub fn versions(&self)->serde_json::Value{
        serde_json::json!({
            "fzf":self.fzf.as_ref().map(|t|(&t.name,&t.version)),
            "fd":self.fd.as_ref().map(|t|(&t.name,&t.version))
        })
    }

    pub fn prepare(&self,kind:Kind,values:&[String],cancel:&AtomicBool)->ComparisonCorpus{
        let start=Instant::now();
        let fixture=if self.fd.is_some(){Fixture::create(kind,values,cancel).map_err(|e|e.to_string())}
            else{Err("fdfind/fd not found in PATH".into())};
        ComparisonCorpus{
            fixture,fixture_ms:self.fd.as_ref().map(|_|ms(start)),
            fzf:self.fzf.clone(),fd:self.fd.clone(),
        }
    }
}

fn command(name:impl AsRef<std::ffi::OsStr>)->Command{
    let mut command=Command::new(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    // A personal fzf configuration must not change the baseline or launch
    // external commands. Do not execute user-shell snippets.
    for name in ["FZF_DEFAULT_OPTS","FZF_DEFAULT_OPTS_FILE","FZF_DEFAULT_COMMAND"]{command.env_remove(name);}
    command
}
fn detect(names:&[&'static str])->Option<Tool>{
    let path=std::env::var_os("PATH")?;
    names.iter().find_map(|&name|{
        let filename=if cfg!(windows){format!("{name}.exe")}else{name.to_owned()};
        for dir in std::env::split_paths(&path).filter(|p|p.is_absolute()){
            let candidate=dir.join(&filename);
            if !candidate.is_file(){continue;}
            let Ok(output)=command(&candidate).arg("--version").stdin(Stdio::null()).output() else{continue;};
            if output.status.success(){return Some(Tool{name,path:candidate,version:String::from_utf8_lossy(&output.stdout).trim().to_owned()});}
        }
        None
    })
}
fn ms(start:Instant)->f64{start.elapsed().as_secs_f64()*1000.0}

struct Fixture { root:PathBuf, sorted:Vec<usize>, directory:bool }
impl Drop for Fixture{
    fn drop(&mut self){let _=fs::remove_dir_all(&self.root);}
}
impl Fixture{
    fn create(kind:Kind,values:&[String],cancel:&AtomicBool)->io::Result<Self>{
        let directory=kind==Kind::Directories;
        let paths=matches!(kind,Kind::Files|Kind::Directories);
        // Reject unrepresentable names, rather than silently dropping,
        // encoding, or changing the comparison corpus.
        for value in values{
            if cancel.load(Ordering::Relaxed){return Err(io::Error::other("cancelled"));}
            if !safe_name(value,paths){return Err(io::Error::other("candidate list cannot be represented literally as filenames on this OS"));}
        }
        let mut builder=fs::DirBuilder::new();
        #[cfg(unix)]
        {use std::os::unix::fs::DirBuilderExt;builder.mode(0o700);}
        let base=std::env::temp_dir();
        let mut suffix=0u32;
        let root=loop{
            let path=base.join(format!("rust-common-fd-{}-{}-{suffix}",std::process::id(),crate::now_ms()));
            match builder.create(&path){
                Ok(())=>break path,
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists && suffix<100=>suffix+=1,
                Err(e)=>return Err(e),
            }
        };
        let mut fixture=Self{root,sorted:(0..values.len()).collect(),directory};
        fixture.sorted.sort_unstable_by(|&a,&b|values[a].cmp(&values[b]).then(a.cmp(&b)));
        let mut previous:Option<&str>=None;
        for &idx in &fixture.sorted{
            if cancel.load(Ordering::Relaxed){return Err(io::Error::other("cancelled"));}
            let value=values[idx].as_str();
            if previous==Some(value){continue;}
            previous=Some(value);
            let path=fixture.root.join(value);
            if directory{fs::create_dir_all(&path)?;}
            else{
                fs::create_dir_all(path.parent().expect("within fixture"))?;
                OpenOptions::new().write(true).create_new(true).open(&path)?;
            }
        }
        // Verify the exact UTF-8 spellings in the actual directory entries.
        // Filesystem normalization/case folding can otherwise change names.
        let mut found=0usize;
        let mut todo=vec![fixture.root.clone()];
        while let Some(dir)=todo.pop(){
            for entry in fs::read_dir(dir)?{
                if cancel.load(Ordering::Relaxed){return Err(io::Error::other("cancelled"));}
                let entry=entry?;
                let typ=entry.file_type()?;
                let path=entry.path();
                if typ.is_dir(){todo.push(path.clone());}
                if (directory&&typ.is_dir())||(!directory&&typ.is_file()){
                    let value=path.strip_prefix(&fixture.root).expect("fixture child");
                    let value=value.to_str().ok_or_else(||io::Error::other("non-UTF-8 mirror name"))?;
                    let value=normalize_fd(value);
                    let count=fixture.multiplicity(values,&value);
                    if !directory&&count==0{return Err(io::Error::other("mirror changed a filename"));}
                    found+=count;
                }
            }
        }
        if found!=values.len(){return Err(io::Error::other("filesystem changed or merged candidate names"));}
        Ok(fixture)
    }
    fn multiplicity(&self,values:&[String],value:&str)->usize{
        let lo=self.sorted.partition_point(|&i|values[i].as_str()<value);
        let hi=self.sorted.partition_point(|&i|values[i].as_str()<=value);
        hi-lo
    }
}
fn safe_name(value:&str,paths:bool)->bool{
    if value.is_empty() || value.contains('\0') || (!paths && value.contains('/')){return false;}
    if value.split('/').any(|part|part.is_empty()||part=="."||part==".."){return false;}
    if cfg!(windows)&&value.split('/').any(|part|{
        let stem=part.split('.').next().unwrap_or("").trim_end_matches(' ').to_ascii_uppercase();
        let reserved=matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$") ||
            ["COM","LPT"].iter().any(|prefix|stem.strip_prefix(*prefix).is_some_and(|s|matches!(s,"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"|"¹"|"²"|"³")));
        reserved||part.ends_with('.')||part.ends_with(' ')||part.chars().any(|c|c.is_control()||matches!(c,'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|'))||
        Path::new(part).components().any(|c|!matches!(c,std::path::Component::Normal(_)))
    }){return false;}
    true
}
fn normalize_fd(value:&str)->String{
    let value=value.strip_prefix("./").or_else(||if cfg!(windows){value.strip_prefix(".\\")}else{None}).unwrap_or(value);
    if cfg!(windows){value.replace('\\',"/")}else{value.to_owned()}
}

pub struct ComparisonCorpus{
    fixture:Result<Fixture,String>,
    fixture_ms:Option<f64>,
    fzf:Option<Tool>,
    fd:Option<Tool>,
}
impl ComparisonCorpus{
    /// Start both native tools on sibling threads; run rust-common on the
    /// caller thread (its CandidateCorpus cache is intentionally not Sync).
    /// Caller may publish its own result as soon as it is ready.
    pub fn parallel<T>(&self,values:&[String],kind:Kind,query:&str,target:Option<&str>,cancel:&AtomicBool,run:impl FnOnce()->T)->(T,Vec<ExternalRun>){
        std::thread::scope(|s|{
            let fzf=s.spawn(||self.fzf(values,kind,query,target,cancel));
            let fd=s.spawn(||self.fd(values,query,target,cancel,false));
            let internal=run();
            let mut rows=vec![fzf.join().expect("fzf worker"),fd.join().expect("fd worker")];
            // Keep the raw native comparison intact. Add separately labelled
            // equivalent suffix checks when there is an unambiguous mapping.
            if !cancel.load(Ordering::Relaxed)&&matches!(kind,Kind::Files|Kind::Directories){
                if let Some(suffix)=crate::simple_suffix(query){
                    let fzf_query=format!("{suffix}$");
                    let mut fzf=self.fzf(values,kind,&fzf_query,target,cancel);
                    fzf.engine="fzf_suffix";fzf.syntax="equivalent literal suffix; same list";
                    let fd_query=format!("*{suffix}");
                    let mut fd=self.fd(values,&fd_query,target,cancel,true);
                    fd.engine="fd_suffix";fd.syntax="equivalent basename glob, ignore case; unranked";
                    rows.extend([fzf,fd]);
                }
            }
            (internal,rows)
        })
    }

    fn fzf(&self,values:&[String],kind:Kind,query:&str,target:Option<&str>,cancel:&AtomicBool)->ExternalRun{
        let mut r=blank("fzf",self.fzf.as_ref(),"native fuzzy / extended query; same list, NUL-delimited",values.len(),true);
        let Some(tool)=&self.fzf else{return r;};
        if values.iter().any(|value|value.contains('\0')){
            r.status="unavailable_for_corpus";r.detail=Some("embedded NUL in candidate".into());return r;
        }
        let mut cmd=command(&tool.path);
        cmd.args(["--read0","--print0"]).arg(format!("--filter={query}"));
        // fzf's default scoring applied to names/words; path scheme for paths.
        if matches!(kind,Kind::Files|Kind::Directories){cmd.arg("--scheme=path");}
        execute(&mut r,cmd,Some(values),values,None,target,cancel);
        r
    }
    fn fd(&self,values:&[String],query:&str,target:Option<&str>,cancel:&AtomicBool,glob:bool)->ExternalRun{
        let mut r=blank("fd",self.fd.as_ref(),"native regular expression on basename; isolated snapshot mirror; unranked",values.len(),false);
        r.fixture_ms=self.fixture_ms;
        let Some(tool)=&self.fd else{return r;};
        let fixture=match &self.fixture{
            Ok(f)=>f,
            Err(e)=>{r.status="unavailable_for_corpus";r.detail=Some(e.clone());return r;}
        };
        let mut cmd=command(&tool.path);
        cmd.current_dir(&fixture.root).args(["--hidden","--no-ignore","--color","never","--print0","--type",if fixture.directory{"d"}else{"f"}]);
        if glob{cmd.args(["--glob","--ignore-case"]);}
        cmd.args(["--",query,"."]);
        execute(&mut r,cmd,None,values,Some(fixture),target,cancel);
        r
    }
}
fn blank(engine:&'static str,tool:Option<&Tool>,syntax:&'static str,candidate_count:usize,ranked:bool)->ExternalRun{
    ExternalRun{
        engine,executable:tool.map(|t|t.path.to_string_lossy().into_owned()),version:tool.map(|t|t.version.clone()),syntax,
        status:"missing",detail:tool.is_none().then(||"Executable not found in PATH".into()),
        candidate_count,fixture_ms:None,elapsed_ms:None,first_result_ms:None,target_first_seen_ms:None,
        total_matches:None,native_matches:None,outside_corpus:0,target_position:None,top_hits:Vec::new(),ranked,
    }
}
#[derive(Default)]
struct Collected{
    count:usize,native:usize,outside:usize,top:Vec<String>,first:Option<f64>,
    target_position:Option<usize>,target_first:Option<f64>,
}
fn collect(stream:impl Read,values:&[String],fixture:Option<&Fixture>,target:Option<&str>,start:Instant)->io::Result<Collected>{
    let mut output=Collected::default();
    let mut reader=BufReader::new(stream);
    let mut buf=Vec::new();
    loop{
        buf.clear();
        if reader.read_until(0,&mut buf)?==0{break;}
        if buf.last()==Some(&0){buf.pop();}else{return Err(io::Error::other("output missing NUL separator"));}
        output.native+=1;
        let value=std::str::from_utf8(&buf).map_err(io::Error::other)?;
        let mut value=if fixture.is_some(){normalize_fd(value)}else{value.to_owned()};
        if fixture.is_some_and(|f|f.directory)&&value.ends_with('/'){value.pop();}
        let count=fixture.map_or(1,|f|f.multiplicity(values,&value));
        if count==0{output.outside+=1;continue;}
        let seen=ms(start);
        if output.first.is_none(){output.first=Some(seen);}
        if target==Some(value.as_str())&&output.target_position.is_none(){
            output.target_position=Some(output.count+1);output.target_first=Some(seen);
        }
        output.count+=count;
        for _ in 0..count.min(REPORT_TOP.saturating_sub(output.top.len())){output.top.push(value.clone());}
    }
    Ok(output)
}

fn execute(r:&mut ExternalRun,mut cmd:Command,input:Option<&[String]>,values:&[String],fixture:Option<&Fixture>,target:Option<&str>,cancel:&AtomicBool){
    if cancel.load(Ordering::Relaxed){r.status="cancelled";return;}
    let start=Instant::now();
    cmd.stdin(if input.is_some(){Stdio::piped()}else{Stdio::null()}).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child=match cmd.spawn(){
        Ok(child)=>child,
        Err(e)=>{r.status="error";r.detail=Some(e.to_string());return;}
    };
    let stdin=child.stdin.take();
    let stdout=child.stdout.take().expect("piped");
    let stderr=child.stderr.take().expect("piped");
    let (status,output,errors,write)=std::thread::scope(|scope|{
        let writer=scope.spawn(move ||->io::Result<()>{
            if let (Some(stdin),Some(input))=(stdin,input){
                let mut writer=io::BufWriter::new(stdin);
                for value in input{
                    if cancel.load(Ordering::Relaxed){break;}
                    writer.write_all(value.as_bytes())?;writer.write_all(&[0])?;
                }
                writer.flush()?;
            }
            Ok(())
        });
        let reader=scope.spawn(move ||collect(stdout,values,fixture,target,start));
        let errors=scope.spawn(move ||{
            let mut reader=BufReader::new(stderr);
            let mut bytes=Vec::new();let _=reader.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).trim().chars().take(2000).collect::<String>()
        });
        let status=loop{
            if cancel.load(Ordering::Relaxed)||start.elapsed()>Duration::from_secs(120){
                let _=child.kill();
                let _=child.wait();
                break Err(if cancel.load(Ordering::Relaxed){"cancelled"}else{"timeout"});
            }
            match child.try_wait(){
                Ok(Some(status))=>break Ok(status),
                Ok(None)=>std::thread::sleep(Duration::from_millis(1)),
                Err(_)=>{let _=child.kill();let _=child.wait();break Err("wait_error");}
            }
        };
        (status,reader.join().expect("output reader"),errors.join().expect("stderr reader"),writer.join().expect("input writer"))
    });
    r.elapsed_ms=Some(ms(start));
    let status=match status{Ok(status)=>status,Err(status)=>{r.status=status;return;}};
    if !status.success()&&!(r.engine=="fzf"&&status.code()==Some(1)){
        r.status="error";r.detail=Some(format!("exit {:?}: {errors}",status.code()));return;
    }
    if let Err(e)=write{r.status="error";r.detail=Some(e.to_string());return;}
    let output=match output{Ok(output)=>output,Err(e)=>{r.status="error";r.detail=Some(e.to_string());return;}};
    r.status="ok";r.detail=(!errors.is_empty()).then_some(errors);
    r.total_matches=Some(output.count);r.native_matches=Some(output.native);r.outside_corpus=output.outside;
    r.first_result_ms=output.first;r.target_first_seen_ms=output.target_first;
    r.target_position=output.target_position;r.top_hits=output.top;
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn mirror_uses_same_names_and_never_escapes(){
        assert!(!safe_name("../other",true));assert!(!safe_name("/absolute",true));assert!(!safe_name("a/../b",true));
        assert!(!safe_name("a/b",false));assert!(safe_name("a/Łódź 01.txt",true));
        let values=["src/a.py","README.md",".git/config.toml"].map(str::to_owned);
        let cancel=AtomicBool::new(false);
        let f=Fixture::create(Kind::Files,&values,&cancel).unwrap();
        assert_eq!(fs::read(f.root.join("src/a.py")).unwrap(),b"");
        assert_eq!(f.multiplicity(&values,"src/a.py"),1);
        let root=f.root.clone();drop(f);assert!(!root.exists());
    }
    #[test] fn implicit_ancestors_are_not_candidates(){
        let values=["nested/child","other"].map(str::to_owned);
        let f=Fixture::create(Kind::Directories,&values,&AtomicBool::new(false)).unwrap();
        let output=collect(&b"./nested\0./nested/child\0./other\0"[..],&values,Some(&f),Some("other"),Instant::now()).unwrap();
        assert_eq!(output.count,2);assert_eq!(output.outside,1);assert_eq!(output.target_position,Some(2));
    }
    #[test] fn optional_native_tools_use_raw_query(){
        let tools=Tools::detect();
        let values=["test/foo.txt","test/bar.txt","foo.rs"].map(str::to_owned);
        let cancel=AtomicBool::new(false);
        let corpus=tools.prepare(Kind::Files,&values,&cancel);
        let (_,runs)=corpus.parallel(&values,Kind::Files,"foo",Some("foo.rs"),&cancel,||());
        for r in runs{
            if r.status=="missing"{continue;}
            assert_eq!(r.status,"ok","{:?}",r.detail);
            assert_eq!(r.total_matches,Some(2));assert!(r.top_hits.contains(&"foo.rs".to_owned()));
        }
    }
}


// Standard-suite baseline: old Selio's text rank and natural tie-break,
// including leaf/depth priority in file mode. This deliberately does not
// simulate its asynchronous GUI or filesystem scanner.
pub fn legacy_baseline(values:&[String],kind:Kind,query:&str,target:Option<&str>,cancel:&AtomicBool)->ExternalRun{
    let mut r=blank("selio_legacy",None,"original Selio matcher, case-insensitive; same snapshot; ranked",values.len(),true);
    r.version=Some("user-provided Selio source snapshot".into());
    r.detail=None;
    let start=Instant::now();
    let paths=matches!(kind,Kind::Files|Kind::Directories);
    let mut rows=Vec::new();
    for value in values{
        if cancel.load(Ordering::Relaxed){r.status="cancelled";return r;}
        if let Some(mut rank)=legacy::match_rank(query,value,false){
            let mut depth=0;
            if paths{
                let leaf=value.rsplit('/').next().unwrap_or(value);
                if let Some(leaf_rank)=legacy::match_rank(query,leaf,false){rank=rank.min(leaf_rank);}
                depth=value.bytes().filter(|b|*b==b'/').count();
            }
            rows.push((rank,depth,value));
        }
    }
    rows.sort_unstable_by(|a,b|a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(||legacy::natural_cmp(a.2,b.2)));
    r.elapsed_ms=Some(ms(start));r.status="ok";
    r.total_matches=Some(rows.len());r.native_matches=Some(rows.len());
    r.target_position=target.and_then(|t|rows.iter().position(|row|row.2.as_str()==t)).map(|i|i+1);
    r.top_hits=rows.into_iter().take(REPORT_TOP).map(|row|row.2.as_str().to_owned()).collect();
    r
}
