#![cfg(feature="toml")]
use rust_common_filesystem::ScanOptions;

#[test]
fn defaults_and_overrides(){
    let options=ScanOptions::from_toml("").unwrap();
    assert!(options.skip_technical_dirs);
    assert!(options.excluded_dir_names.contains(&"node_modules".into()));
    let options=ScanOptions::from_toml("[filesystem]\ninclude_technical_dirs=['node_modules','target']").unwrap();
    assert!(options.skip_technical_dirs);
    assert_eq!(options.include_technical_dirs,["node_modules","target"]);
    let options=ScanOptions::from_toml("[filesystem]\nskip_technical_dirs=false").unwrap();
    assert!(!options.skip_technical_dirs);
    let options=ScanOptions::from_toml("[filesystem]\nexcluded_dir_names=['custom']").unwrap();
    assert_eq!(options.excluded_dir_names,["custom"]);
}
#[test]
fn invalid_options_rejected(){
    for input in ["[filesystem]\nskip_technical_dirs='no'","[filesystem]\ninclude_technical_dirs=['../secret']","[filesystem]\ninclude_technical_dirs=[1]","[filesystem]\nunknown=true"]{
        assert!(ScanOptions::from_toml(input).is_err(),"{input}");
    }
}
