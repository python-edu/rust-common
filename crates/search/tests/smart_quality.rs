use rust_common_search::{Case,CandidateCorpus,Mode,Profile,Quality,Query,ResolvedQuality,Settings,Sort};
use std::sync::atomic::AtomicBool;

fn files(text:&str,size:usize)->Query{
    Query::for_size(text,Settings::preset(Profile::Files),Some(size)).unwrap()
}

#[test]
fn observed_legion_false_positives_and_good_matches(){
    let q=files("myargs.py",1_000_000);
    assert_eq!(q.rank("work/myargs.py"),Some(0));
    assert!(q.rank("work/my_args.py").is_some());
    assert!(q.rank("work/myargs.py.bak").is_some());
    assert_eq!(files("myargs.py$",1_000_000).rank("work/myargs.py.bak"),None);
    let q=files("myargs 03",1_000_000);
    assert!(q.rank("03_Programming/python/myargs.py").is_some());
    assert_eq!(q.rank("cache/a5038fc/AsyncWebAssemblyJavascriptGenerator.js"),None);
    assert_eq!(q.rank("03_Programming/python/MACOSX_DEPLOYMENT_TARGET.rst"),None);
    let q=files("html numpy",1_000_000);
    assert!(q.rank("python-libraries/numpy/numpy.html").is_some());
    assert_eq!(q.rank("python-libraries/numpy/course.toml"),None);
    let q=files("num .md",1_000_000);
    assert!(q.rank("docs/number.md").unwrap()<q.rank("num_cpus/CHANGELOG.md").unwrap());
    assert!(q.rank("num_cpus/.md-cache/CHANGELOG.txt").is_some());
    assert!(q.rank("docs/number.md.bak").is_some());
    let q=files("num .md$",1_000_000);
    assert_eq!(q.rank("num_cpus/.md-cache/CHANGELOG.txt"),None);
    assert_eq!(q.rank("docs/number.md.bak"),None);
    let q=files("19/ cfg",1_000_000);
    assert!(q.rank("projects/project19/config.py").is_some());
    for value in ["projects/project119/config.py","projects/8219/config.py"]{
        assert!(q.rank("projects/project19/config.py").unwrap()<q.rank(value).unwrap());
    }
    assert_eq!(q.rank("projects/project109/config.py"),None);
    assert_eq!(files("myargs",1_000_000).rank("my/a/r/g/s.txt"),None);
}

#[test]
fn adaptive_and_explicit_modes(){
    let q=files("cfg",100);
    assert_eq!(q.resolved_quality(),ResolvedQuality::Balanced);
    let small=q.rank("c-----f--g.txt");
    let q=files("cfg",1_000_000);
    assert_eq!(q.resolved_quality(),ResolvedQuality::Balanced);
    assert_eq!(q.rank("c-----f--g.txt"),small);
    assert!(q.rank("config.toml").is_some());
    let q=Query::for_size("cfg",Settings{quality:Quality::Broad,..Settings::preset(Profile::Files)},Some(1_000_000)).unwrap();
    assert!(q.rank("c-----f--g.txt").is_some());
    let q=Query::for_size("cfg",Settings{mode:Mode::Fuzzy,..Settings::preset(Profile::Files)},Some(1_000_000)).unwrap();
    assert!(q.rank("c-----f--g.txt").is_some());
    let q=files("cfg",1_000_000);
    assert!(q.rank("cxxxxxx/config.toml").is_some());
    // Later compact alignment beats a much earlier, poor alignment.
    let q=files("cfg",10_000);
    let value="c___________con_fig.toml";
    assert!(q.rank(value).is_some());
    let spans=q.match_ranges(value).unwrap();
    assert!(spans.iter().all(|r|r.start>=12));
}

#[test]
fn hard_filter_refinement_is_identical_to_full_search_even_after_edits(){
    let corpus=CandidateCorpus::new(["helper.py","helper.toml","docs/HELIX.py","src/hello.py",
        "src/myargs.py","src/my_args.py","src/myargs.py.bak","docs/Łódź.py","c/İ.py","ΟΣ/ΟΣ.py"]
        .into_iter().map(str::to_owned).collect());
    let no=AtomicBool::new(false);
    for (text,expected_reuse) in [
        ("^he",false),("^hel",true),("^hel .py",true),("^hel py .py",true),
        ("^hel",false),("hel",false),("^hel",true),("*.toml",false),("*.py",false),
        ("myargs.py",false),("Łódź.py",false),("^İ",false),("^İ .py",true),
    ]{
        let query=files(text,corpus.values().len());
        let (actual,stats)=corpus.search(&query,&no).unwrap();
        let expected=query.search(corpus.values().iter().map(String::as_str),&no).unwrap();
        assert_eq!(actual,expected,"{text}");
        assert_eq!(stats.reused,expected_reuse,"{text}");
        assert!(stats.considered<=corpus.values().len());
    }
    for case in [Case::Sensitive,Case::Insensitive,Case::Smart]{
        for sort in [Sort::Input,Sort::Rank,Sort::Natural]{
            let query=Query::for_size("^HE *.py",Settings{case,sort,limit:1,..Settings::preset(Profile::Files)},Some(corpus.values().len())).unwrap();
            assert_eq!(corpus.search(&query,&no).unwrap().0,query.search(corpus.values().iter().map(String::as_str),&no).unwrap());
        }
    }
    assert!(corpus.search(&files("*.py",10),&AtomicBool::new(true)).is_err());
    let query=files("*.py",10);
    assert_eq!(corpus.search(&query,&no).unwrap().0,query.search(corpus.values().iter().map(String::as_str),&no).unwrap());
}

#[test]
fn literal_dot_glob_and_anchors_are_distinct(){
    let candidates=["src/main.py","src/MAIN.PY","src/.py","src/main.pyc","src/main.py.bak",
        "src/main.python","src/main.py.txt","src/copy","src/python.txt","src/.py-cache/main.rs",
        "src/backup.tar","src/backup.tar.gz","src/backup.tar.xz","src/backup.tar.bz2",
        "src/backup.tar.zst","src/backup.tar.txt","src/tar.gz","src/a.md.bak","src/a.md","src/a.m_d"];
    for size in [100,10_000,1_000_000]{
        for dot in [".py",".tar",".md",".dowolny"]{
            let literal=files(dot,size);
            let glob=files(&format!("*{dot}"),size);
            let anchored=files(&format!("{dot}$"),size);
            let anywhere=files(&format!("*{dot}*"),size);
            for value in candidates{
                let folded=value.to_lowercase();
                let leaf=folded.rsplit('/').next().unwrap();
                // Unanchored literal searches include the entire path,
                // while explicit glob and suffix constraints use the leaf.
                for (query,expected) in [
                    (&literal,folded.contains(dot)),(&glob,leaf.ends_with(dot)),
                    (&anchored,leaf.ends_with(dot)),(&anywhere,leaf.contains(dot))
                ]{
                    assert_eq!(query.rank(value).is_some(),expected,"{dot} {value}");
                    if expected{
                        let spans=query.match_ranges(value).unwrap();
                        let selected=spans.into_iter().map(|r|&folded[r]).collect::<Vec<_>>();
                        assert_eq!(selected,[dot],"{value}");
                    }else{assert!(query.match_ranges(value).is_none());}
                }
            }
        }
    }
    for value in ["base/.dowolny","base/test.dowolny.txt","base/test.dowolny_suffix"]{
        assert!(files(".dowolny",1_000_000).rank(value).is_some());
    }
    assert!(files("config .py",1_000_000).rank("project/config.py.bak").is_some());
    assert_eq!(files("config .py$",1_000_000).rank("project/config.py.bak"),None);
    assert!(files("config .py$",1_000_000).rank("project/config.py").is_some());
    let selector=Query::new(".py",Settings::preset(Profile::Selector)).unwrap();
    assert!(selector.rank("x.py.bak").is_some());
    assert_eq!(selector.rank(".p-y"),None);
}

#[test]
fn removing_a_suffix_constraint_restores_previously_excluded_candidates(){
    let corpus=CandidateCorpus::new(["main.py","main.pyc","main.py.bak","dir.py/readme.md","other.txt"].into_iter().map(str::to_owned).collect());
    let no=AtomicBool::new(false);
    for (text,expected,reused) in [
        ("*.py",1,false),(".py",4,false),("*.py",1,true),(".py$",1,true),("*.py*",3,false),(".py",4,true)
    ]{
        let query=files(text,corpus.values().len());
        let (actual,stats)=corpus.search(&query,&no).unwrap();
        assert_eq!(actual.total_matches,expected,"{text}");
        assert_eq!(stats.reused,reused,"{text}");
        assert_eq!(actual,query.search(corpus.values().iter().map(String::as_str),&no).unwrap());
    }
}

#[test]
fn progressive_search_has_identical_complete_results(){
    let corpus=CandidateCorpus::new(["src/config.py","src/confg.py","src/Config.py","project19/config.toml",
        "src/hanover.txt","src/honover.txt","src/dane.csv","src/Łódź.py","src/lodz.py","src/CFG.py"]
        .into_iter().map(str::to_owned).collect());
    let cancel=AtomicBool::new(false);
    for text in ["config","Config","cfg","19/ cfg","r:^src/ .py","honover","lodz","*.py","data csv","^Config","r:^\\D+ .py"]{
        for sort in [Sort::Rank,Sort::Natural,Sort::Input]{
            let q=Query::for_size(text,Settings{sort,limit:3,..Settings::preset(Profile::Files)},Some(corpus.values().len())).unwrap();
            let expected=corpus.search(&q,&cancel).unwrap().0;
            let mut seen=0;
            let actual=corpus.search_progressive(&q,&cancel,&mut |partial|{
                assert!(partial.total_matches>=seen);
                assert!(partial.hits.len()<=3);
                seen=partial.total_matches;
            }).unwrap().0;
            assert_eq!(actual,expected,"{text}");
            assert!(seen<=actual.total_matches);
        }
    }
    let q=files("config",corpus.values().len());
    let stop=AtomicBool::new(false);
    assert!(corpus.search_progressive(&q,&stop,&mut |_|stop.store(true,std::sync::atomic::Ordering::Relaxed)).is_err());
}

#[test]
fn indexed_corpus_matches_independent_scalar_scores(){
    // Activate posting lists and memoization; each query sees recurring
    // words and parents, but original names (including Unicode) differ.
    let mut values:Vec<String>=(0..2400).map(|i|{
        let root=["project19/config","project20/Config","Łódź/ΟΣ","nested/.py-cache","source/İ","docs/hanover"][i%6];
        let stem=["myargs","my_args","config","honover","numpy","CHANGELOG","notes","AsyncWebAssemblyJavascriptGenerator"][(i/7)%8];
        let ext=["py","PY","md","html","tar.gz","pyc"][(i/13)%6];
        format!("{root}/{stem}_{i}.{ext}")
    }).collect();
    values.extend(["07_foto","src/.Ky","src/.KY","docs/.ky-cache/readme.md","a/.py","a.py.bak","nested/0/07_foto"].into_iter().map(str::to_owned));
    let corpus=CandidateCorpus::new(values);
    let cancel=AtomicBool::new(false);
    for case in [Case::Smart,Case::Sensitive,Case::Insensitive]{
        for text in ["myargs","myargs .py","myargx .py","*.py","*.py*",".py",".PY","^Config","config .py$","numpy .html",
            "numpy .html$","honover","Łódź","lodz","^İ .py","19/ cfg","r:^project19/ numpy",r"r:\.(py|md)$",
            "*.ky",".KY",".ky","7 foto","data csv","config 19/","myargs","config .py .md","*.tar.gz"]{
            let q=Query::for_size(text,Settings{case,sort:Sort::Input,limit:10_000,..Settings::preset(Profile::Files)},Some(corpus.values().len())).unwrap();
            let reference:Vec<_>=corpus.values().iter().enumerate().filter_map(|(i,value)|q.rank(value).map(|rank|(i,rank))).collect();
            let (cached,_)=corpus.search(&q,&cancel).unwrap();
            let (progressive,_)=corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap();
            let direct=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
            assert_eq!(cached.total_matches,reference.len(),"{case:?} {text}");
            assert_eq!(cached.hits.iter().map(|h|(h.index,h.text_rank)).collect::<Vec<_>>(),reference,"{case:?} {text}");
            assert_eq!(progressive,cached,"progressive {case:?} {text}");
            assert_eq!(direct,cached,"direct {case:?} {text}");
        }
    }
}

#[test]
fn dotted_postings_narrow_without_losing_path_matches(){
    let mut values:Vec<String>=(0..3000).map(|i|format!("src/config_{i}.html")).collect();
    values.extend(["docs/config.py","docs/config.py.bak","dir.py/config.rs","config.PY"].into_iter().map(str::to_owned));
    let corpus=CandidateCorpus::new(values);
    let no=AtomicBool::new(false);
    for (text,expected) in [(".py",4),("config .py",4),("*.py",2),(".py",4),(".py$",2),("*.py*",3),(".py",4)]{
        let q=files(text,corpus.values().len());
        let (result,stats)=corpus.search(&q,&no).unwrap();
        assert_eq!(result.total_matches,expected,"{text}");
        assert!(stats.considered<=4,"{text}: {}",stats.considered);
    }
    let aborted=AtomicBool::new(true);
    assert!(CandidateCorpus::new_cancellable(vec!["a".into()],&aborted).is_err());
}

#[test]
fn smart_selector_prefers_compact_labels_on_equal_scores(){
    let cancel=AtomicBool::new(false);
    for (pattern,target,distractor) in [
        ("terminal","Windows Terminal","GNOME Terminal — extension"),
        ("^git","git status","git --profile=archive"),
        ("search","SearchQuery","search_files_impl"),
    ]{
        let mut values:Vec<String>=(0..200).map(|i|format!("{distractor}_{i}")).collect();
        values.push(target.into());
        let query=Query::new(pattern,Settings::preset(Profile::Selector)).unwrap();
        let result=query.search(values.iter().map(String::as_str),&cancel).unwrap();
        assert_eq!(result.hits[0].value,target,"{pattern}");
    }
}

#[test]
fn cached_parent_components_match_scalar_on_deep_and_mixed_paths(){
    let roots=["library/raster_tools/notebooks","work/raster/tool/notebooks","work/rasxter_tols",
        "archive/07_foto/2024","archive/107_foto/2007","source/Łódź/ΟΣ","source/İ/Config",
        "windows\\RasterTools\\nested","x/.py/cache","project19/config"];
    let leaves=["raster_intro.ipynb","main.py","README.md","toolintr.py","confg.rs","file_07.csv",
        "rstr.py","lodz.py","photo.PY","alpha beta.txt","myargs.py"];
    let values:Vec<String>=(0..4800).map(|i|format!("{}/layer_{}/{}_{}",
        roots[i%roots.len()],i%31,leaves[(i/11)%leaves.len()],i)).collect();
    let corpus=CandidateCorpus::new(values);
    let stop=AtomicBool::new(false);
    for profile in [Profile::Files,Profile::Directories]{
        for case in [Case::Smart,Case::Insensitive,Case::Sensitive]{
            for text in ["raster tool","raster tool intr","raster toolintr","rstr","7 foto","07 foto",
                "19/ cfg",".py main","^Raster","RasterTools","config","lodz","Łódź","İ","r:^archive/ 7 foto",
                "alpha beta","raster raster","tool raster","qwerty asdfgh"]{
                let q=Query::for_size(text,Settings{profile,case,sort:Sort::Input,limit:10_000,
                    ..Settings::preset(profile)},Some(corpus.values().len())).unwrap();
                let expected:Vec<_>=corpus.values().iter().enumerate().filter_map(|(i,v)|q.rank(v).map(|rank|(i,rank))).collect();
                let actual=corpus.search(&q,&stop).unwrap().0;
                let progressive=corpus.search_progressive(&q,&stop,&mut |_|{}).unwrap().0;
                assert_eq!(actual.total_matches,expected.len(),"{profile:?} {case:?} {text}");
                assert_eq!(actual.hits.iter().map(|h|(h.index,h.text_rank)).collect::<Vec<_>>(),expected,"{profile:?} {case:?} {text}");
                assert_eq!(progressive,actual,"progressive {profile:?} {case:?} {text}");
            }
        }
    }
}

#[test]
fn typo_only_preview_arrives_before_whole_stream_is_consumed(){
    use rust_common_search::Candidate;
    use std::cell::Cell;
    let q=files("confg",12000);
    assert!(q.used_typo("config.py"));
    let consumed=Cell::new(0);
    let values=(0..12000).map(|i|{
        consumed.set(i+1);
        Candidate{value:if i==0{"config.py"}else{"unrelated.txt"},priority:0,frequency:0}
    });
    let mut first=None;
    let result=q.search_candidates_progressive(values,&AtomicBool::new(false),&mut |partial|{
        if first.is_none(){first=Some(consumed.get());}
        assert_eq!(partial.hits[0].value,"config.py");
    }).unwrap();
    assert_eq!(result.total_matches,1);
    assert!(first.is_some_and(|n|n<=4096),"first preview: {first:?}");
}

#[test]
fn parallel_prepared_search_is_identical_including_previews_and_cancellation(){
    let values:Vec<String>=(0..18000).map(|i|{
        let roots=["projects/LongProjectName/config","docs/raster_tools/notebooks","win\\Parent\\Nested","Łódź/archive/config","src"];
        let leaves=["config.py","Config.py","confg.py","main.py","readme.md","raster_tool.py"];
        // Intentional identical strings exercise the original-index tie break.
        format!("{}/section_{}/{}",roots[i%roots.len()],i%31,leaves[(i/7)%leaves.len()])
    }).collect();
    let corpus=CandidateCorpus::new(values);
    let cancel=AtomicBool::new(false);
    for sort in [Sort::Rank,Sort::Natural,Sort::Input]{
        for text in ["config","confg",".py","raster tool",r"r:^projects/ config",""]{
            let settings=Settings{threads:1,sort,limit:17,..Settings::preset(Profile::Files)};
            let q=Query::for_size(text,settings,Some(corpus.values().len())).unwrap();
            let serial=corpus.search(&q,&cancel).unwrap().0;
            let q=Query::for_size(text,Settings{threads:3,..settings},Some(corpus.values().len())).unwrap();
            let (parallel,stats)=corpus.search(&q,&cancel).unwrap();
            if text=="config"{assert!(stats.workers>1);}
            assert_eq!(serial,parallel,"{sort:?} {text}");
            let mut last=0;
            let (progressive,_)=corpus.search_progressive(&q,&cancel,&mut |rows|{
                assert!(rows.total_matches>=last);
                assert!(rows.hits.len()<=17);
                last=rows.total_matches;
            }).unwrap();
            assert_eq!(parallel,progressive,"progressive {sort:?} {text}");
        }
    }
    let q=Query::new("config",Settings{threads:3,..Settings::preset(Profile::Files)}).unwrap();
    let stop=AtomicBool::new(false);
    let result=corpus.search_progressive(&q,&stop,&mut |_|stop.store(true,std::sync::atomic::Ordering::Relaxed));
    assert!(result.is_err());
}

#[test]
fn prepared_depth_matches_scalar_even_beyond_compact_storage(){
    let corpus=CandidateCorpus::new(vec![format!("{}config.py","/".repeat(65536)),"src/config.py".into()]);
    let q=files("config",2);
    let cancel=AtomicBool::new(false);
    let indexed=corpus.search(&q,&cancel).unwrap().0;
    let direct=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
    assert_eq!(indexed,direct);
    assert_eq!(indexed.hits[1].path_depth,65536);
}

#[test]
fn prepared_completion_preserves_case_and_provider_metadata_in_parallel(){
    use rust_common_search::{Candidate,CandidateMeta};
    let names=["def","Default","default","Defender","deFine","debug","definitely"];
    let values:Vec<String>=(0..10000).map(|i|names[i%names.len()].to_owned()).collect();
    let metadata:Vec<_>=(0..values.len()).map(|i|CandidateMeta{priority:(i%4) as u8,frequency:(i%97) as u32}).collect();
    let stop=AtomicBool::new(false);
    let corpus=CandidateCorpus::new_with_metadata(values,metadata.clone(),&stop).unwrap();
    assert!(corpus.has_metadata());
    for text in ["Def","deF","dEf","def","de"]{
        let q=Query::new(text,Settings{threads:3,limit:13,..Settings::preset(Profile::Completion)}).unwrap();
        let direct=q.search_candidates(corpus.values().iter().zip(&metadata).map(|(value,m)|Candidate{
            value,priority:m.priority,frequency:m.frequency}),&stop).unwrap();
        let (indexed,stats)=corpus.search(&q,&stop).unwrap();
        assert!(stats.workers>1,"{text}");
        assert_eq!(direct,indexed,"{text}");
        assert_eq!(indexed,corpus.search_progressive(&q,&stop,&mut |_|{}).unwrap().0,"{text}");
    }
}


#[test]
fn corpus_size_and_execution_never_change_match_semantics(){
    let values=["07_foto","107_foto","117_foto","7_foto","projekte/projekt19/config.py",
        "03_Programowanie/DocTorat","Doktorat","src/main.py","src/MAIN.PY","src/main.py.bak",
        "notes/Łódź","docs/numpy.html","c-----f--g.txt","config.toml","JSON/data.json",
        "dir.py/foo.txt","raster/tool","pathlib","unrelated"];
    let cancel=AtomicBool::new(false);
    for profile in [Profile::Files,Profile::Directories,Profile::Selector,Profile::Completion]{
        let settings=Settings{limit:100,..Settings::preset(profile)};
        for text in ["7 foto","doktoraT","cfg","numpy .html","*.py",".py$","myargx","ŁÓDŹ","patlI","r:^src/"]{
            let expected=Query::for_size(text,settings,Some(10)).unwrap().search(values,&cancel).unwrap();
            for size in [256,257,10_000,99_999,100_000,1_000_000]{
                let q=Query::for_size(text,settings,Some(size)).unwrap();
                assert_eq!(q.search(values,&cancel).unwrap(),expected,"{profile:?} {text} size={size}");
            }
        }
    }
}

#[test]
fn suffix_oracle_checks_membership_and_counts_beyond_previous_top_k(){
    let mut values=Vec::new();
    for i in 0..4000{
        let dir=if i%2==0{"03_Programowanie"}else{"99_other"};
        values.push(format!("{dir}/item_{i}.{}",["py","PY","py.bak","pyc"][i%4]));
    }
    // Same suffix in a parent folder is not a filename match.
    values.extend(["foo.py/sub.txt","03_Programowanie/.py","other/Łódź.py","other/İ.py","foo\\bar.PY"]
        .into_iter().map(str::to_owned));
    let corpus=CandidateCorpus::new(values);
    let cancel=AtomicBool::new(false);
    let expected:std::collections::BTreeSet<_>=corpus.values().iter().enumerate()
        .filter(|(_,v)|v.rsplit(['/', '\\']).next().unwrap().to_lowercase().ends_with(".py"))
        .map(|(i,_)|i).collect();
    let settings=Settings{limit:Settings::MAX_LIMIT,..Settings::preset(Profile::Files)};
    for text in ["*.py",".py$","*.py 03","*.py",".py$",".py","*.py"]{
        let q=Query::for_size(text,settings,Some(corpus.values().len())).unwrap();
        let actual=corpus.search(&q,&cancel).unwrap().0;
        let direct=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
        assert_eq!(actual,direct,"{text}");
        let got:std::collections::BTreeSet<_>=actual.hits.iter().map(|h|h.index).collect();
        if matches!(text,"*.py"|".py$"){assert_eq!(got,expected);assert_eq!(actual.total_matches,expected.len());}
        if text=="*.py 03"{assert!(got.is_subset(&expected));assert!(got.len()>0);}
        if text==".py"{assert!(expected.is_subset(&got));}
    }
    let q=Query::new("*.py",Settings{limit:50,..settings}).unwrap();
    let result=corpus.search(&q,&cancel).unwrap().0;
    assert_eq!(result.hits.len(),50);
    assert_eq!(result.total_matches,expected.len());
}


#[test]
fn lowercase_case_preference_respects_context_and_preserves_exact_spelling_ties(){
    let cancel=AtomicBool::new(false);
    // More than one direct-search threshold and an indexed filter, with
    // enough distractors to exercise bounded ranking and preview merging.
    let mut values:Vec<String>=(0..5000).map(|i|format!("search_files_impl_{i}")).collect();
    values.extend(["SearchQuery","searchquery"].into_iter().map(str::to_owned));
    let corpus=CandidateCorpus::new(values);
    let settings=Settings{limit:2,threads:2,..Settings::preset(Profile::Selector)};
    for (pattern,first,second) in [
        ("search","searchquery","SearchQuery"),
        ("Search","SearchQuery","searchquery"),
    ]{
        let q=Query::new(pattern,settings).unwrap();
        let direct=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
        let indexed=corpus.search(&q,&cancel).unwrap().0;
        let progressive=corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap().0;
        assert_eq!(direct,indexed);
        assert_eq!(direct,progressive);
        assert_eq!(direct.total_matches,5002);
        assert_eq!(direct.hits[0].value,first);
        assert_eq!(direct.hits[1].value,second);
        assert_eq!(direct.hits[0].case_penalty,0);
        assert!(direct.hits[1].case_penalty>0);
        if pattern=="search"{assert_eq!(direct.hits[0].rank,direct.hits[1].rank);}
    }
    let settings=Settings::preset(Profile::Files);
    let q=Query::new("config",settings).unwrap();
    let result=q.search(["Config","config-extra"],&cancel).unwrap();
    assert_eq!(result.hits[0].value,"Config");
    assert!(result.hits[0].rank<result.hits[1].rank);

    let q=Query::new("def",Settings::preset(Profile::Completion)).unwrap();
    let result=q.search_candidates([
        rust_common_search::Candidate{value:"Defender",priority:0,frequency:1},
        rust_common_search::Candidate{value:"defender",priority:2,frequency:1},
    ],&cancel).unwrap();
    assert_eq!(result.hits[0].value,"Defender");
    assert_eq!(result.hits[0].rank,result.hits[1].rank);
}

#[test]
fn smart_separator_recovery_and_conservative_typo() {
    let values=["my_share","my-share","my share","myshare","share","my/share","my.share"];
    for profile in [Profile::Files,Profile::Directories,Profile::Selector,Profile::Completion]{
        let settings=Settings{limit:100,..Settings::preset(profile)};
        let corpus=CandidateCorpus::new(values.iter().map(|s|s.to_string()).collect());
        for text in ["myshare","my_share","my-share","my share"]{
            let q=Query::new(text,settings).unwrap();
            let cold=q.search(values,&AtomicBool::new(false)).unwrap();
            assert_eq!(cold,corpus.search(&q,&AtomicBool::new(false)).unwrap().0,"{profile:?} {text}");
            for value in &values[..4]{
                assert!(q.rank(value).is_some(),"{profile:?} {text} -> {value}");
                assert!(q.match_ranges(value).is_some());
                if text!="my share"{assert!(!q.used_typo(value),"{profile:?} {text} -> {value}");}
            }
        }
        let q=Query::new("myshare",settings).unwrap();
        assert_eq!(q.rank("share"),None);
        let explicit=Query::new("myshare",Settings{mode:Mode::Typo,..settings}).unwrap();
        assert!(explicit.rank("share").is_some());
        // Strict syntax is never normalized.
        assert_eq!(Query::new("my-share$",settings).unwrap().rank("my_share"),None);
    }
}

#[test]
fn bounded_pages_equal_full_ranking_in_all_sorts() {
    let values:Vec<String>=(0..12_345).map(|i|format!("d{}/file{:05}.{}",i%37,i,
        if i%19==0{"PY"}else{"py"})).collect();
    let corpus=CandidateCorpus::new(values);
    let cancel=AtomicBool::new(false);
    for sort in [Sort::Rank,Sort::Natural,Sort::Input]{
        for text in ["*.py",".py$","file"]{
            let settings=Settings{limit:1377,sort,threads:2,..Settings::preset(Profile::Files)};
            let q=Query::new(text,settings).unwrap();
            let expected:Vec<_>={
                // Compare the first 10,000 rows with one-shot top-k and
                // verify completeness/uniqueness beyond that boundary.
                let full=Query::new(text,Settings{limit:Settings::MAX_LIMIT,..settings}).unwrap();
                corpus.search(&full,&cancel).unwrap().0.hits
            };
            let first=corpus.search(&q,&cancel).unwrap().0;
            let total=first.total_matches;
            let mut hits=first.hits;
            let mut seen:std::collections::HashSet<_>=hits.iter().map(|h|h.index).collect();
            while hits.len()<total{
                let page=corpus.search_page_after(&q,&cancel,hits.last().unwrap().index).unwrap().unwrap().0;
                assert_eq!(page.total_matches,total);
                assert!(!page.hits.is_empty());
                for hit in &page.hits{assert!(seen.insert(hit.index));}
                hits.extend(page.hits);
            }
            assert_eq!(hits.len(),total);
            assert_eq!(&hits[..expected.len()],expected.as_slice());
            assert!(corpus.search_page_after(&q,&cancel,hits.last().unwrap().index).unwrap().unwrap().0.hits.is_empty());
            assert!(corpus.search_page_after(&q,&cancel,usize::MAX).unwrap().is_none());
        }
    }
}

#[test]
fn strict_suffix_fast_path_equals_direct_and_progressive(){
    let corpus=CandidateCorpus::new((0..4000).map(|i|format!("dir{}/file{}.{}",i%11,i,
        ["py","PY","py.bak","rs"][i%4])).collect());
    let cancel=AtomicBool::new(false);
    for pattern in ["*.py",".py$","*.PY","*.rs","*.py *","^file *.py"]{
        for case in [Case::Sensitive,Case::Insensitive,Case::Adaptive,Case::Smart]{
            let q=Query::new(pattern,Settings{case,limit:100,threads:2,..Settings::preset(Profile::Files)}).unwrap();
            let direct=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
            assert_eq!(direct,corpus.search(&q,&cancel).unwrap().0, "{pattern} {case:?}");
            assert_eq!(direct,corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap().0);
        }
    }
}
