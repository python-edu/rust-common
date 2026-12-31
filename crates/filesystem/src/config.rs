//! Parse only the independent filesystem section; no configuration file I/O.
use crate::{FilesystemSettings, ScanOptions};
use std::fmt;
use toml_edit::{DocumentMut,Item};

/// Błąd konfiguracji `[filesystem]`, implementuje Display i Error.
#[derive(Debug,Eq,PartialEq)]
pub struct ConfigError(String);
impl fmt::Display for ConfigError{
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str(&self.0)}
}
impl std::error::Error for ConfigError{}

fn names(item:&Item,key:&str)->Result<Vec<String>,ConfigError>{
    let error=||ConfigError(format!("filesystem.{key}: expected an array of directory names (not paths)"));
    item.as_array().ok_or_else(error)?.iter().map(|v|{
        let name=v.as_str().ok_or_else(error)?;
        if name.is_empty()||name=="."||name==".."||name.contains(['/', '\\'])||name.chars().any(char::is_control){return Err(error());}
        Ok(name.to_owned())
    }).collect()
}
impl ScanOptions{
    /// Czyta text jako TOML bez otwierania pliku; `[filesystem]` nadpisuje domyślne ScanOptions, inne sekcje są ignorowane. Zwraca opcje lub ConfigError dla niedozwolonych kluczy/wartości.
    pub fn from_toml(text:&str)->Result<Self,ConfigError>{
        Ok(parse(text, false)?.filters)
    }
}
impl FilesystemSettings {
    /// Czyta sekcję `[filesystem]`, w tym opcjonalne respect_gitignore (bool).
    /// Bez tego klucza zachowuje dotychczasową politykę skanowania.
    /// Zwraca ConfigError dla nieznanych kluczy lub niepoprawnych wartości.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        parse(text, true)
    }
}
fn parse(text: &str, allow_gitignore: bool) -> Result<FilesystemSettings, ConfigError> {
        let document=text.parse::<DocumentMut>().map_err(|e|{
            let where_=e.span().map(|r|format!(" at byte {}",r.start)).unwrap_or_default();
            ConfigError(format!("Invalid TOML{where_}"))
        })?;
        let mut settings=FilesystemSettings::default();
        let Some(section)=document.get("filesystem") else{return Ok(settings);};
        let table=section.as_table().ok_or_else(||ConfigError("filesystem: expected [filesystem] table".into()))?;
        for (key,item) in table.iter(){
            match key{
                "skip_technical_dirs"=>settings.filters.skip_technical_dirs=item.as_bool().ok_or_else(||ConfigError("filesystem.skip_technical_dirs: expected a boolean".into()))?,
                "excluded_dir_names"=>settings.filters.excluded_dir_names=names(item,key)?,
                "include_technical_dirs"=>settings.filters.include_technical_dirs=names(item,key)?,
                "respect_gitignore" if allow_gitignore => settings.respect_gitignore = item.as_bool().ok_or_else(||ConfigError("filesystem.respect_gitignore: expected a boolean".into()))?,
                _=>return Err(ConfigError(format!("filesystem.{key}: unknown setting"))),
            }
        }
        Ok(settings)
}
