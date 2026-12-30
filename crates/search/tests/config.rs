#![cfg(feature = "toml")]
use rust_common_search::{Case, Mode, Profile, Settings, Sort, Strategy};

#[test]
fn defaults_and_simple_overrides() {
    let base = Settings::preset(Profile::Files);
    assert_eq!(Settings::from_toml("[editor]\nfoo=true", base).unwrap(), base);
    let settings = Settings::from_toml("[search]\nprofile='completion'\ncase='smart'\nlimit=8", base).unwrap();
    assert_eq!(settings.profile, Profile::Completion);
    assert_eq!(settings.mode, Mode::Smart);
    assert_eq!(settings.case, Case::Smart);
    assert_eq!(settings.limit, 8);
    assert_eq!(settings.sort, Sort::Rank);
    assert_eq!(settings.strategy, Strategy::Auto);
    assert_eq!(Settings::from_toml("[search]\nstrategy='top-k'\nmode='fuzzy'", base).unwrap().strategy, Strategy::TopK);
    let example = include_str!("../../../examples/search.toml");
    assert_eq!(Settings::from_toml(example, base).unwrap().mode, Mode::Smart);
}

#[test]
fn invalid_options_are_not_silently_ignored() {
    for input in [
        "[search]\nmod='terms'",
        "[search]\nmode='approximate'",
        "[search]\nstrategy='maybe'",
        "[search]\nlimit=0",
        "[search]\nlimit=-1",
        "[search]\nlimit=10001",
        "[search]\nlimit='5'",
        "[search]\ncase='maybe'",
        "search=4",
        "[search",
    ] {
        assert!(Settings::from_toml(input, Settings::default()).is_err(), "{input}");
    }
}

#[test]
fn syntax_errors_do_not_echo_document_contents() {
    let error = Settings::from_toml("[unrelated]\nsecret = 'DO_NOT_ECHO", Settings::default()).unwrap_err();
    assert!(!error.to_string().contains("DO_NOT_ECHO"));
}

#[test]
fn quality_is_configurable(){
    use rust_common_search::Quality;
    let settings=Settings::from_toml("[search]\nquality='strict'",Settings::default()).unwrap();
    assert_eq!(settings.quality,Quality::Strict);
    assert!(Settings::from_toml("[search]\nquality='invalid'",Settings::default()).is_err());
}

#[test]
fn regex_and_proximity_are_configurable(){
    let defaults=Settings::preset(Profile::Directories);
    assert_eq!(defaults.path_depth_weight,4);
    let settings=Settings::from_toml("[search]\nmode='regex'\npath_depth_weight=0",defaults).unwrap();
    assert_eq!(settings.mode,Mode::Regex);
    assert_eq!(settings.path_depth_weight,0);
    for bad in ["-1","9","'4'"]{
        assert!(Settings::from_toml(&format!("[search]\npath_depth_weight={bad}"),defaults).is_err());
    }
}

#[test]
fn typo_mode_and_edit_budget_are_configurable(){
    let s=Settings::from_toml("[search]\nmode='typo'\ntypo_max_edits=1",Settings::default()).unwrap();
    assert_eq!(s.mode,Mode::Typo);
    assert_eq!(s.typo_max_edits,1);
    assert!(Settings::from_toml("[search]\ntypo_max_edits=3",s).is_err());
}

#[test]
fn accent_policy_is_configurable(){
    let settings=Settings::from_toml("[search]\nignore_diacritics=false",Settings::default()).unwrap();
    assert!(!settings.ignore_diacritics);
    assert!(Settings::from_toml("[search]\nignore_diacritics='yes'",settings).is_err());
}

#[test]
fn adaptive_completion_and_workers_from_toml(){
    use rust_common_search::Profile;
    let completion=Settings::preset(Profile::Completion);
    let files=Settings::preset(Profile::Files);
    let text="[completion]\ncase='smart'\n[search]\nthreads=2";
    let c=Settings::from_toml(text,completion).unwrap();
    assert_eq!(c.case,Case::Smart);
    assert_eq!(c.threads,2);
    let f=Settings::from_toml(text,files).unwrap();
    assert_eq!(f.case,Case::Adaptive);
    assert_eq!(f.threads,2);
    assert_eq!(Settings::from_toml("[completion]\ncase='adaptive'",completion).unwrap().case,Case::Adaptive);
    assert_eq!(Settings::from_toml("[search]\ncase='adaptive'",files).unwrap().case,Case::Adaptive);
    assert!(Settings::from_toml("[completion]\ncase='invalid'",completion).is_err());
    assert!(Settings::from_toml("[search]\nthreads=9",files).is_err());
}
