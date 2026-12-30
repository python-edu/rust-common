//! Parse only the independent filesystem section; no configuration file I/O.
use crate::ScanOptions;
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
        let document=text.parse::<DocumentMut>().map_err(|e|{
            let where_=e.span().map(|r|format!(" at byte {}",r.start)).unwrap_or_default();
            ConfigError(format!("Invalid TOML{where_}"))
        })?;
        let mut options=Self::default();
        let Some(section)=document.get("filesystem") else{return Ok(options);};
        let table=section.as_table().ok_or_else(||ConfigError("filesystem: expected [filesystem] table".into()))?;
        for (key,item) in table.iter(){
            match key{
                "skip_technical_dirs"=>options.skip_technical_dirs=item.as_bool().ok_or_else(||ConfigError("filesystem.skip_technical_dirs: expected a boolean".into()))?,
                "excluded_dir_names"=>options.excluded_dir_names=names(item,key)?,
                "include_technical_dirs"=>options.include_technical_dirs=names(item,key)?,
                _=>return Err(ConfigError(format!("filesystem.{key}: unknown setting"))),
            }
        }
        Ok(options)
    }
}
