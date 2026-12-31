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

#[test]
fn gitignore_settings_and_legacy_parser() {
    use rust_common_filesystem::FilesystemSettings;
    assert!(!FilesystemSettings::from_toml("").unwrap().respect_gitignore);
    let text = "[filesystem]\nrespect_gitignore=true\nskip_technical_dirs=false\ninclude_technical_dirs=['target']";
    let config = FilesystemSettings::from_toml(text).unwrap();
    assert!(config.respect_gitignore);
    assert!(!config.filters.skip_technical_dirs);
    assert_eq!(config.filters.include_technical_dirs, ["target"]);
    assert!(!FilesystemSettings::from_toml("[filesystem]\nrespect_gitignore=false").unwrap().respect_gitignore);
    assert!(FilesystemSettings::from_toml("[filesystem]\nrespect_gitignore='yes'").is_err());
    assert!(FilesystemSettings::from_toml("[filesystem]\nunknown=true").is_err());
    assert!(ScanOptions::from_toml(text).is_err()); // old API never silently ignores the new switch
}
