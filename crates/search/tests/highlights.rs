use rust_common_search::{Mode, Profile, Query, Settings};

fn selected(mode:Mode,profile:Profile,query:&str,value:&str)->Option<Vec<String>> {
    let q=Query::new(query,Settings{mode,..Settings::preset(profile)}).unwrap();
    let result=q.match_ranges(value);
    assert_eq!(q.rank(value).is_some(),result.is_some());
    result.map(|spans|{
        assert!(spans.windows(2).all(|p|p[0].end<p[1].start));
        spans.into_iter().map(|r|value[r].to_owned()).collect()
    })
}
fn check(mode:Mode,profile:Profile,query:&str,value:&str,expected:&[&str]) {
    assert_eq!(selected(mode,profile,query,value),Some(expected.iter().map(|s|s.to_string()).collect()));
}
#[test]
fn literal_and_unicode() {
    check(Mode::Exact,Profile::Selector,"łódź","ŁÓDŹ",&["ŁÓDŹ"]);
    check(Mode::Prefix,Profile::Completion,"pri","Print",&["Pri"]);
    check(Mode::Substring,Profile::Selector,"i","İstanbul",&["İ"]);
    check(Mode::Substring,Profile::Selector,"e","Cafe\u{301}",&["e\u{301}"]);
    check(Mode::Substring,Profile::Selector,"σ","ΟΣΑ",&["Σ"]);
    check(Mode::Smart,Profile::Selector,"cat","bobcat cat",&["cat"]);
    let q=Query::new("cat",Settings::default()).unwrap();
    assert_eq!(q.match_ranges("bobcat cat"),Some(vec![7..10]));
    assert_eq!(selected(Mode::Exact,Profile::Selector,"x","y"),None);
}
#[test]
fn fuzzy_and_path_selection() {
    check(Mode::Fuzzy,Profile::Files,"cfg","projects/config.toml",&["c","f","g"]);
    check(Mode::Smart,Profile::Files,"cfg","config/archive.txt",&["c","f","g"]);
    check(Mode::Fuzzy,Profile::Files,"cfg","config/cab.txt",&["c","f","g"]);
    check(Mode::Smart,Profile::Files,"config","config/config.toml",&["config"]);
    check(Mode::Smart,Profile::Files,"config 19/","projects/archive19/config.toml",&["19/config"]);
    check(Mode::Smart,Profile::Files,"*.py 22education/","projects/22_education/hello.py",&["22","education/",".py"]);
    check(Mode::Smart,Profile::Files,"^config","projects/config.toml",&["config"]);
    check(Mode::Smart,Profile::Files,"a*b*.py","projects/axbzz.py",&["a","b",".py"]);
    check(Mode::Smart,Profile::Files,"*","projects/hello.py",&[]);
    check(Mode::Smart,Profile::Files,"","projects/hello.py",&[]);
    assert_eq!(selected(Mode::Smart,Profile::Files,"19/","projects/archive19.txt"),None);
}
#[test]
fn terms_and_overlap() {
    check(Mode::Terms,Profile::Files,"one two","two/one",&["two","one"]);
    check(Mode::Terms,Profile::Files,"abc abc","abc/abc",&["abc","abc"]);
    check(Mode::Terms,Profile::Files,"abc bc","abc",&["abc"]);
    check(Mode::Smart,Profile::Files,"config docs","docs/config.toml",&["docs","config"]);
}
