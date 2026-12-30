//! Read a search section from TOML supplied by its host. No file IO, and no
//! dependency on any particular application's configuration path.
use crate::{Case, Mode, Profile, Settings, Sort, Strategy, Quality};
use std::fmt;
use toml_edit::{DocumentMut, Item};

/// Błąd składni, klucza lub wartości ustawienia TOML, implementuje Display i Error.
#[derive(Debug, Eq, PartialEq)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for ConfigError {}

fn error(key: &str, message: &str) -> ConfigError {
    ConfigError(format!("search.{key}: {message}"))
}

fn string<'a>(item: &'a Item, key: &str) -> Result<&'a str, ConfigError> {
    item.as_str().ok_or_else(|| error(key, "expected a string"))
}

fn case_value(item:&Item,key:&str)->Result<Case,ConfigError>{
    match string(item,key)?{
        "sensitive"=>Ok(Case::Sensitive), "insensitive"=>Ok(Case::Insensitive),
        "smart"=>Ok(Case::Smart), "adaptive"=>Ok(Case::Adaptive),
        _=>Err(error(key,"expected sensitive, insensitive, smart or adaptive")),
    }
}

fn completion_case(document:&DocumentMut,mut settings:Settings)->Result<Settings,ConfigError>{
    // Host applications may have other [completion] fields; only case is
    // owned by this shared search configuration. Ignore this section for
    // all other profiles.
    if settings.profile==Profile::Completion{
        if let Some(item)=document.get("completion"){
            let table=item.as_table().ok_or_else(||ConfigError("completion: expected table".into()))?;
            if let Some(case)=table.get("case"){
                settings.case=case_value(case,"case").map_err(|e|ConfigError(e.0.replacen("search.","completion.",1)))?;
            }
        }
    }
    settings.validate().map_err(|message|ConfigError(message.to_owned()))
}

impl Settings {
    /// Czyta `text` jako TOML bez dostępu do plików. `[search]` nadpisuje
    /// `defaults`; jawny profile najpierw wybiera jego preset. W Completion
    /// `[completion].case` może nadpisać case. Inne sekcje są ignorowane.
    /// Zwraca zweryfikowane Settings albo ConfigError; zachowaj poprzednie ustawienia
    /// w aplikacji, jeśli nowe są błędne.
    pub fn from_toml(text: &str, defaults: Self) -> Result<Self, ConfigError> {
        let document = text.parse::<DocumentMut>()
            .map_err(|e| {
                let location = e.span().map(|span| format!(" at byte {}", span.start)).unwrap_or_default();
                ConfigError(format!("Invalid TOML{location}"))
            })?;
        let Some(section) = document.get("search") else {
            return completion_case(&document,defaults);
        };
        let table = section.as_table().ok_or_else(|| ConfigError("search: expected [search] table".into()))?;
        let mut settings = match table.get("profile") {
            None => defaults,
            Some(item) => Self::preset(match string(item, "profile")? {
                "selector" => Profile::Selector,
                "files" => Profile::Files,
                "directories" => Profile::Directories,
                "completion" => Profile::Completion,
                _ => return Err(error("profile", "expected selector, files, directories or completion")),
            }),
        };
        for (key, item) in table.iter() {
            match key {
                "profile" => {}
                "mode" => settings.mode = match string(item, key)? {
                    "smart" => Mode::Smart,
                    "fuzzy" => Mode::Fuzzy,
                    "exact" => Mode::Exact,
                    "prefix" => Mode::Prefix,
                    "substring" => Mode::Substring,
                    "terms" => Mode::Terms,
                    "regex" => Mode::Regex,
                    "typo" => Mode::Typo,
                    _ => return Err(error(key, "expected smart, exact, prefix, substring, terms, fuzzy, regex or typo")),
                },
                "case" => settings.case=case_value(item,key)?,
                "threads"=>{
                    let n=item.as_integer().ok_or_else(||error(key,"expected integer 0..8"))?;
                    if !(0..=8).contains(&n){return Err(error(key,"expected integer 0..8"));}
                    settings.threads=n as u8;
                }
                "sort" => settings.sort = match string(item, key)? {
                    "rank" => Sort::Rank,
                    "natural" => Sort::Natural,
                    "input" => Sort::Input,
                    _ => return Err(error(key, "expected rank, natural or input")),
                },
                "strategy" => settings.strategy = match string(item, key)? {
                    "auto" => Strategy::Auto,
                    "top-k" => Strategy::TopK,
                    _ => return Err(error(key, "expected auto or top-k")),
                },
                "quality" => settings.quality=match string(item,key)?{
                    "adaptive"=>Quality::Adaptive,"broad"=>Quality::Broad,
                    "balanced"=>Quality::Balanced,"strict"=>Quality::Strict,
                    _=>return Err(error(key,"expected adaptive, broad, balanced or strict")),
                },
                "ignore_diacritics"=>{
                    settings.ignore_diacritics=item.as_bool().ok_or_else(||error(key,"expected true or false"))?;
                }
                "typo_max_edits"=>{
                    let n=item.as_integer().ok_or_else(||error(key,"expected integer 0..2"))?;
                    if !(0..=2).contains(&n){return Err(error(key,"expected integer 0..2"));}
                    settings.typo_max_edits=n as u8;
                }
                "path_depth_weight"=>{
                    let n=item.as_integer().ok_or_else(||error(key,"expected integer 0..8"))?;
                    if !(0..=8).contains(&n){return Err(error(key,"expected integer 0..8"));}
                    settings.path_depth_weight=n as u8;
                }
                "limit" => {
                    let n = item.as_integer().ok_or_else(|| error(key, "expected an integer"))?;
                    settings.limit = usize::try_from(n).map_err(|_| error(key, "expected a positive integer"))?;
                }
                _ => return Err(error(key, "unknown setting")),
            }
        }
        completion_case(&document,settings)
    }
}
