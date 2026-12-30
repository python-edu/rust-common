use rust_common_search::{CandidateCorpus,Case,Mode,Profile,Query,Settings,Sort};
use std::sync::atomic::{AtomicBool,Ordering};

#[test]
fn smart_place_name_typo_is_conservative_without_changing_explicit_typo(){
    let settings=Settings::preset(Profile::Directories);
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new(["handler","handlers","answer","Anowa","Hanover","Hannover",
        "projects/Hanover/logs","projects/Hannover/logs"].into_iter().map(str::to_owned).collect());
    let q=Query::new("hanower",settings).unwrap();
    let result=corpus.search(&q,&cancel).unwrap().0;
    assert_eq!(result,q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap());
    assert_eq!(result.hits[0].value,"Hanover");
    assert_eq!(result.hits[1].value,"Hannover");
    for value in ["handler","handlers","answer"]{
        assert_eq!(q.rank(value),None,"{value}");
    }
    for value in ["Hanover","Hannover","projects/Hanover/logs","projects/Hannover/logs"]{
        assert!(q.rank(value).is_some(),"{value}");
        assert!(q.match_ranges(value).is_some());
    }
    for text in ["honover","hanow"]{
        let q=Query::new(text,settings).unwrap();
        assert!(q.rank("Hanover").is_some(),"{text}");
        if text=="honover"{assert!(q.rank("Hannover").is_some(),"{text}");}
        assert_eq!(q.rank("Anowa"),None);
    }
    let typo=Query::new("hanower",Settings{mode:Mode::Typo,..settings}).unwrap();
    assert!(typo.rank("handler").is_some());
    assert!(typo.rank("answer").is_some());
}

#[test]
fn smart_filename_repairs_stem_but_dotted_fragment_is_literal(){
    let settings=Settings::preset(Profile::Files);
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new(["numpy.html","docs/numpy.html","numpy.html.bak","numpy.htm",
        "numpy.py","numpy/other.html","numpy.h_t_m_l","unrelated.html","numpy.tar.gz"]
        .into_iter().map(str::to_owned).collect());
    for text in ["nummpy.html","nampy.html","nmpy.html"]{
        let q=Query::new(text,settings).unwrap();
        for value in ["numpy.html","docs/numpy.html","numpy.html.bak"]{
            assert!(q.rank(value).is_some(),"{text}: {value}");
        }
        for value in ["numpy.htm","numpy.py","numpy/other.html","numpy.h_t_m_l","unrelated.html"]{
            assert_eq!(q.rank(value),None,"{text}: {value}");
        }
        let cold=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
        assert_eq!(corpus.search(&q,&cancel).unwrap().0,cold);
        assert_eq!(corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap().0,cold);
    }
    let q=Query::new("nummpy.html",settings).unwrap();
    assert_eq!(q.match_ranges("docs/numpy.html"),Some(vec![5..15]));
    assert_eq!(Query::new("nummpy.html",Settings{typo_max_edits:0,..settings}).unwrap().rank("numpy.html"),None);
    assert!(Query::new("nummpy.html docs",settings).unwrap().rank("docs/numpy.html").is_some());
    assert!(Query::new("nummpy.tar.gz",settings).unwrap().rank("numpy.tar.gz").is_some());
    for text in ["nummpy.","nummpy.h","nummpy.htm","nummpy .html"]{
        assert!(Query::new(text,settings).unwrap().rank("numpy.html").is_some(),"{text}");
    }
    for text in ["^nummpy.html","nummpy.html$","*nummpy.html"]{
        assert_eq!(Query::new(text,settings).unwrap().rank("numpy.html"),None);
    }
    assert!(Query::new("myargs.py",settings).unwrap().rank("my_args.py").is_some());
    assert!(Query::new(".html",settings).unwrap().rank("numpy.html.bak").is_some());
    assert_eq!(Query::new(".html$",settings).unwrap().rank("numpy.html.bak"),None);
    assert_eq!(Query::new("Nummpy.html",Settings{case:Case::Sensitive,..settings}).unwrap().rank("numpy.html"),None);
}

#[test]
fn broad_regex_top_k_matches_independent_membership_and_order(){
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new((0..6144).rev().map(|i|
        format!("project{}/{}_{i}.{}",i%27,["Łódź","NUMPY","numpy"][i%3],["html","py"][i%2])).collect());
    for (mode,text,patterns) in [
        (Mode::Smart,"r:^",vec!["^"]),
        (Mode::Smart,r"r:^project\d+ r:\d+\.html$",vec![r"^project\d+",r"\d+\.html$"]),
        (Mode::Regex,r"numpy_\d+",vec![r"numpy_\d+"]),
    ]{
        let predicates=patterns.iter().map(|p|rust_common_matching::regex_query::Query::new(p,false).unwrap()).collect::<Vec<_>>();
        let mut expected=corpus.values().iter().enumerate().filter(|(_,v)|predicates.iter().all(|p|p.rank(v).is_some())).map(|(i,_)|i).collect::<Vec<_>>();
        for sort in [Sort::Input,Sort::Rank,Sort::Natural]{
            if sort!=Sort::Input{
                expected.sort_by(|&a,&b|rust_common_matching::path_terms::natural_cmp(&corpus.values()[a],&corpus.values()[b]).then(a.cmp(&b)));
            }else{expected.sort_unstable();}
            let settings=Settings{mode,sort,case:Case::Insensitive,threads:2,limit:37,..Settings::preset(Profile::Files)};
            let q=Query::new(text,settings).unwrap();
            let cold=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
            let (result,_)=corpus.search(&q,&cancel).unwrap();
            assert_eq!(result,cold);
            assert_eq!(result.total_matches,expected.len());
            assert_eq!(result.hits.iter().map(|h|h.index).collect::<Vec<_>>(),expected[..37]);
            let (progressive,_)=corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap();
            assert_eq!(progressive,result);
            let (page,_)=corpus.search_page_after(&q,&cancel,result.hits.last().unwrap().index).unwrap().unwrap();
            assert_eq!(page.total_matches,expected.len());
            assert_eq!(page.hits.iter().map(|h|h.index).collect::<Vec<_>>(),expected[37..74]);
        }
    }
    let q=Query::new("r:^",Settings{threads:1,..Settings::preset(Profile::Files)}).unwrap();
    assert!(corpus.search_progressive(&q,&cancel,&mut |_|cancel.store(true,Ordering::Relaxed)).is_err());
}
