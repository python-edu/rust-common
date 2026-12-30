//! Versioned, synthetic, immutable corpus definitions. No real files are read.
use rust_common_search::{Profile, Mode};

pub const CORPUS_VERSION: &str = "2026-12-29-v7";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind { Files, Directories, Applications, Commands, Extensions, Windows, Words, Symbols, Text, Generic }

pub const KINDS: [Kind; 10] = [Kind::Files, Kind::Directories, Kind::Applications, Kind::Commands, Kind::Extensions, Kind::Windows, Kind::Words, Kind::Symbols, Kind::Text, Kind::Generic];
pub const SIZES: [usize; 4] = [100, 10_000, 100_000, 1_000_000];

#[derive(Clone, Copy)]
pub struct Scenario {
    pub query: &'static str,
    pub target: &'static str,
}

const FILES: &[&str] = &[
    "22_education/python/numpy.md", "data.json", "13_Adam/2024.pdf", "Adam Kowalski.pdf", "movie.mov", "movie.mov.bak", ".mov-config",
    "README.md", "Cargo.toml", "config.toml", "config.json", "settings.yaml",
    "main.rs", "main.py", "index.html", "styles.css", "script.js", "app.ts",
    "report.pdf", "budget.xlsx", "presentation.pptx", "letter.docx", "notes.txt",
    "photo.jpg", "logo.png", "archive.tar.gz", "backup.zip", "data.csv", "database.sqlite",
    "01_wstęp.txt", "02-instrukcja.pdf", "2_raport.pdf", "10_raport.pdf",
    "2024-02-29_raport.pdf", "2024-12-31_raport.pdf", "2025-01-01_raport.pdf",
    "20241231_backup.zip", "31.12.2024-notatki.txt", "2024_12_31_backup.zip",
    "raport-2024-12-31-v2.pdf", "raport-2024-12-31-v10.pdf", "report 001 final.docx",
    "report 010 final.docx", "invoice_2.pdf", "invoice_10.pdf", "config-local.toml",
    "config_local.toml", "app_config.rs", "reconfigure.py", "confg.toml",
    "Zażółć_gęślą_jaźń.txt", "Łódź-2025.pdf", "Łódź-2024.pdf",
    "Überblick_2024.pdf", "Straße-01.txt", "résumé.pdf", "café-menu.pdf",
    "año_2025.txt", "niño-01.png", "ação.pdf", "informação.txt",
    "Příliš_žluťoučký.txt", "Český-Krumlov.jpg", "Ľubomír.txt", "árvíztűrő.docx",
    "Ședință-2025.pdf", "București-02.jpg", "Göteborg.png", "smørrebrød.txt",
    "Århus-2025.pdf", "Helsinki_äö.txt", "Reykjavík.jpg", "Þingvellir.txt",
    "Ελλάδα-2025.pdf", "Αθήνα.txt", "Київ-2025.pdf", "София-01.txt",
    "Zürich_01.jpg", "Ljubljana-čšž.txt", "Ryga_āčē.txt", "Vilnius_ąčė.txt",
    "cafe\u{301}.txt", "café.txt", "Projekt A/config.toml",
    "Projekt B/src/config.rs", "Dokumenty/2024/raport.pdf",
    "Dokumenty/2025/raport.pdf", "Zdjęcia/2024-12-31/IMG_0001.jpg",
    "home/user/.config/settings.toml", ".gitignore", ".env.example",
    "projekty/projekt19/config.py", "projekty/projekt19/config_local.py",
    "projects/project19/config.toml", "projekty/projekt19/notatki.txt",
    "projekty/projekt20/config.py", "Pobrane/instalator.exe", "Downloads/setup.msi",
    "Desktop/todo.txt", "22_education/python/examples.py", "22_education_old/python/examples.py.swp",
    "etc/hosts", "usr/share/doc/README.md", "Program Files/Editor/config.ini",
    "Users/user/Documents/2025-report.docx", "Nauka/Python/01_hello.py",

];
const DIRS: &[&str] = &[
    "Documents", "Downloads", "Desktop", "Pictures", "Music", "Videos", "Projects",
    "07_foto", "7_foto", "007_foto", "17_foto", "107_foto", "117_foto", "70_foto",
    "04_walidacja", "13_walidacja", "13_walidacja/Hanover", "2014_Hanover", "13_walidacja/Hannover", "Users/user/AppData/Local",
    "projects/archive/foto", "25_yanmar/foto", "22_education/python",
    "src", "tests", "build", "dist", "target", "backup", "archives", "config",
    ".config", ".local/share", "Dokumenty", "Pobrane", "Zdjęcia", "Projekty",
    "01_Studia", "02-Praca", "2_Projekt", "10_Projekt", "2024-02-29",
    "2024-12-31", "2025-01-01", "20241231_backup", "31.12.2024-notatki",
    "2024_12_31_backup", "raporty-2024/01_styczeń", "raporty-2024/10_październik",
    "projekt-v2", "projekt-v10", "projekt_final", "projekt-final", "Projekt A/src",
    "Projekt B/src", "Łódź-2025", "Zażółć_gęślą_jaźń", "Überblick", "Straße-01",
    "résumé", "café", "año_2025", "niño-01", "ação", "Příliš_žluťoučký",
    "Český-Krumlov", "Ľubomír", "árvíztűrő", "Ședință-2025", "București-02",
    "Göteborg", "smørrebrød", "Århus-2025", "Helsinki_äö", "Reykjavík", "Þingvellir",
    "Ελλάδα-2025", "Αθήνα", "Київ-2025", "София-01", "Zürich_01",
    "Ljubljana-čšž", "Ryga_āčē", "Vilnius_ąčė", "cafe\u{301}", "Dokumenty/2024",
    "Dokumenty/2025", "Zdjęcia/2024-12-31", "home/user/.config",
    "Nauka", "Studia", "Praca", "projekty/projekt1", "projekty/projekt2",
    "projekty/projekt10", "projekty/projekt19", "projects/project19",
    "22_education", "22_education_old", "tmp", "etc", "usr/bin", "usr/share", "var/log",
    "Public", "Templates", "home/user/.cache",
    "Windows/System32", "Program Files", "Program Files (x86)", "ProgramData",
    "Users/user/Documents", "Users/user/Downloads",
    "Nauka/Python",
];
const APPS: &[&str] = &["Firefox", "Mozilla Thunderbird", "Chromium", "Google Chrome", "LibreOffice Writer", "LibreOffice Calc", "Visual Studio Code", "Code - OSS", "Kate", "Konsole", "GNOME Terminal", "Windows Terminal", "Alacritty", "Kitty", "qutebrowser", "Krita", "GIMP", "VLC media player", "Settings", "Edutor", "Selio", "Kalendarz", "Przeglądarka plików", "Éditeur de texte"];
const COMMANDS: &[&str] = &["git status", "git config", "git commit", "git checkout", "git switch", "cargo build", "cargo test", "cargo run", "cargo check", "find", "grep", "rg", "fd", "ls", "cd", "pwd", "mkdir", "python", "python3", "python -m venv", "pip install", "ssh", "scp", "just test", "just build", "systemctl status", "Get-ChildItem", "Get-Content"];
const WINDOWS: &[&str] = &["Edutor — main.rs", "Edutor — config.toml", "Firefox — Dokumentacja Rust", "Firefox — Python tutorial", "Terminal — project", "Terminal — ~/tools", "LibreOffice Writer — raport.docx", "LibreOffice Calc — budget.xlsx", "Kate — settings.json", "Konsole — git status", "Settings — Network", "Edutor — Zażółć.txt", "Firefox — Über uns"];
const WORDS: &[&str] = &["config", "configuration", "configure", "config_path", "reconfigure", "confg", "print", "println", "private", "project", "imprint", "printf", "input", "integer", "index", "initialize", "initialization", "interface", "iteration", "file", "filename", "filesystem", "file_name", "get_file", "getFile", "HTTPServer", "http_server", "żółć", "żółty", "zażółć", "Łódź", "café", "cafe\u{301}", "über", "Straße", "niño", "ação", "Český", "Ședință", "Göteborg", "Ελλάδα", "Київ"];
const SYMBOLS: &[&str] = &["Config", "ConfigError", "Configuration", "load_config", "save_config", "get_config", "configure_app", "read_file", "read_file_async", "FileReader", "FileWriter", "SearchQuery", "QueryPlanner", "SearchResult", "search_words", "search_files", "calculate_total", "calculateTotal", "HTTPServer", "http_server", "parse_date", "parseDate", "AppState", "AppSettings"];
const TEXT: &[&str] = &["Read the configuration file.", "Set the default configuration.", "The project contains configuration files.", "The quick brown fox jumps over the lazy dog.", "Search files using a name or path.", "Save changes before closing the editor.", "Wyszukiwanie plików i katalogów.", "Zażółć gęślą jaźń.", "Raport z dnia 2024-12-31.", "Die Straße ist lang.", "Le café est ouvert.", "El niño lee un libro.", "Καλημέρα κόσμε.", "Київ — столиця України."];
const GENERIC: &[&str] = &["Configuration", "Settings", "Preferences", "Documentation", "config", "app_config", "reconfigure", "item2", "item10", "item001", "item-2024-12-31", "Alpha Beta", "Beta Alpha", "Zażółć", "résumé", "Straße", "Ελλάδα", "Київ"];

impl Kind {
    pub fn label(self) -> &'static str { match self {
        Self::Files => "Pliki", Self::Directories => "Katalogi", Self::Applications => "Aplikacje",
        Self::Commands => "Polecenia", Self::Extensions => "Rozszerzenia plików", Self::Windows => "Okna", Self::Words => "Podpowiadanie słów",
        Self::Symbols => "Symbole", Self::Text => "Treść dokumentów", Self::Generic => "Ogólny",
    } }
    pub fn id(self) -> &'static str { match self {
        Self::Files => "files", Self::Directories => "directories", Self::Applications => "applications",
        Self::Commands => "commands", Self::Extensions => "extensions", Self::Windows => "windows", Self::Words => "words",
        Self::Symbols => "symbols", Self::Text => "text", Self::Generic => "generic",
    } }
    pub fn profile(self) -> Profile { match self {
        Self::Files => Profile::Files,
        Self::Directories => Profile::Directories,
        Self::Words => Profile::Completion,
        _ => Profile::Selector,
    } }
    pub fn base(self) -> &'static [&'static str] { match self {
        Self::Files => FILES, Self::Directories => DIRS, Self::Applications => APPS,
        Self::Commands => command_fixture(), Self::Extensions => extension_fixture(), Self::Windows => WINDOWS, Self::Words => WORDS,
        Self::Symbols => SYMBOLS, Self::Text => TEXT, Self::Generic => GENERIC,
    } }
    pub fn scenarios(self) -> &'static [Scenario] { match self {
        Self::Files => &[
            Scenario { query: "config", target: "config.toml" },
            Scenario { query: "raport 2024 12 31", target: "2024-12-31_raport.pdf" },
            Scenario { query: "łódź", target: "Łódź-2025.pdf" },
            Scenario { query: "cfg", target: "config.toml" },
            Scenario { query: "invoice_", target: "invoice_2.pdf" },
            Scenario { query: "config 19/", target: "projekty/projekt19/config.py" },
            Scenario { query: "19/ cfg", target: "projekty/projekt19/config.py" },
            Scenario { query: "config*.py", target: "projekty/projekt19/config.py" },
            Scenario { query: "*.py", target: "main.py" },
            Scenario { query: ".mov", target: "movie.mov" },
            Scenario { query: ".mov*", target: ".mov-config" },
            Scenario { query: "*.mov*", target: "movie.mov" },
            Scenario { query: "^config", target: "config.toml" },
            Scenario { query: ".pdf$", target: "report.pdf" },
            Scenario { query: "20241231", target: "20241231_backup.zip" },
            Scenario { query: "año", target: "año_2025.txt" },
            Scenario { query: "straße", target: "Straße-01.txt" },
            Scenario { query: "*.py 22education", target: "22_education/python/examples.py" },
            Scenario { query: "*.md 22education/", target: "22_education/python/numpy.md" },
            Scenario { query: "*.md 22education/pyth", target: "22_education/python/numpy.md" },
        ],
        Self::Directories => &[
            Scenario { query: "projekt", target: "projekt-v2" },
            Scenario { query: "foto", target: "07_foto" },
            Scenario { query: "7 foto", target: "07_foto" },
            Scenario { query: "^07 foto", target: "07_foto" },
            Scenario { query: "13 wali", target: "13_walidacja" },
            Scenario { query: "hanower", target: "13_walidacja/Hanover" },
            Scenario { query: "2024 backup", target: "2024_12_31_backup" },
            Scenario { query: "český", target: "Český-Krumlov" },
            Scenario { query: "proj", target: "projekt-v2" },
            Scenario { query: "nauka", target: "Nauka" },
            Scenario { query: "downloads", target: "Downloads" },
            Scenario { query: "projekty 19", target: "projekty/projekt19" },
            Scenario { query: "appdata local", target: "Users/user/AppData/Local" },
            Scenario { query: "^projekt", target: "projekt-v2" },
            Scenario { query: "22education/", target: "22_education" },
            Scenario { query: "22education/pyth", target: "22_education/python" },
        ],
        Self::Applications => &[
            Scenario { query: "firefox", target: "Firefox" },
            Scenario { query: "libre calc", target: "LibreOffice Calc" },
            Scenario { query: "vsc", target: "Visual Studio Code" },
            Scenario { query: "studio code", target: "Visual Studio Code" },
            Scenario { query: "terminal", target: "Windows Terminal" },
            Scenario { query: "thndr", target: "Mozilla Thunderbird" },
        ],
        Self::Commands => &[
            Scenario { query: "git co", target: "git commit" },
            Scenario { query: "cargo test", target: "cargo test" },
            Scenario { query: "gcf", target: "git config" },
            Scenario { query: "^git", target: "git status" },
            Scenario { query: "python venv", target: "python -m venv" },
            Scenario { query: "gci", target: "Get-ChildItem" },
        ],
        Self::Extensions => &[
            Scenario { query: ".tar", target: ".tar" },
            Scenario { query: ".tar.gz", target: ".tar.gz" },
            Scenario { query: ".py", target: ".py" },
            Scenario { query: ".md", target: ".md" },
        ],
        Self::Windows => &[
            Scenario { query: "edutor config", target: "Edutor — config.toml" },
            Scenario { query: "firefox rust", target: "Firefox — Dokumentacja Rust" },
            Scenario { query: "terminal", target: "Terminal — project" },
            Scenario { query: "edutor zażółć", target: "Edutor — Zażółć.txt" },
        ],
        Self::Words => &[
            Scenario { query: "pri", target: "print" },
            Scenario { query: "config", target: "config" },
            Scenario { query: "żół", target: "żółć" },
            Scenario { query: "cfg", target: "config" },
            Scenario { query: "file", target: "file" },
            Scenario { query: "http", target: "HTTPServer" },
            Scenario { query: "café", target: "café" },
            Scenario { query: "dog", target: "dog" },
            Scenario { query: "pie", target: "pies" },
            Scenario { query: "wor", target: "word" },
            Scenario { query: "impor", target: "import" },
            Scenario { query: "sys", target: "sys" },
            Scenario { query: "def", target: "def" },
            Scenario { query: "książ", target: "książka" },
        ],
        Self::Symbols => &[
            Scenario { query: "config", target: "Config" },
            Scenario { query: "load", target: "load_config" },
            Scenario { query: "fr", target: "FileReader" },
            Scenario { query: "read file", target: "read_file" },
            Scenario { query: "search", target: "SearchQuery" },
        ],
        Self::Text => &[
            Scenario { query: "configuration", target: "Read the configuration file." },
            Scenario { query: "2024-12-31", target: "Raport z dnia 2024-12-31." },
            Scenario { query: "zażółć", target: "Zażółć gęślą jaźń." },
            Scenario { query: "file path", target: "Search files using a name or path." },
            Scenario { query: "^read", target: "Read the configuration file." },
        ],
        Self::Generic => &[
            Scenario { query: "config", target: "config" },
            Scenario { query: "item", target: "item2" },
            Scenario { query: "straße", target: "Straße" },
            Scenario { query: "alpha beta", target: "Alpha Beta" },
            Scenario { query: "item*", target: "item2" },
        ],
    } }
}

const CURATED:&str=include_str!("../datasets/words-curated-pl-tech.txt");
const SCOWL:&str=include_str!("../datasets/scowl-en_US-words.txt");

fn command_fixture()->&'static [&'static str]{
    static DATA:std::sync::OnceLock<Vec<&'static str>>=std::sync::OnceLock::new();
    DATA.get_or_init(||{
        let mut seen=std::collections::HashSet::new();
        COMMANDS.iter().copied().chain(rust_common_catalog::COMMANDS.iter().map(|e|e.name))
            .filter(|name|seen.insert(*name)).collect()
    })
}
fn extension_fixture()->&'static [&'static str]{
    static DATA:std::sync::OnceLock<Vec<&'static str>>=std::sync::OnceLock::new();
    DATA.get_or_init(||{
        let mut seen=std::collections::HashSet::new();
        [".tar",".tar.gz",".py",".md"].into_iter().chain(rust_common_catalog::EXTENSIONS.iter().map(|e|e.suffix))
            .filter(|value|seen.insert(*value)).collect()
    })
}
/// Regex has its own queries: glob-like patterns from Smart are not regex.
pub fn standard_jobs(kind:Kind)->Vec<(&'static str,Mode,&'static str)>{
    let mut jobs:Vec<_>=kind.scenarios().iter().flat_map(|case|
        crate::BASELINE_MODES.into_iter().map(move |mode|(case.query,mode,case.target))).collect();
    let (query,target)=match kind{
        Kind::Files=>(r"(^|/)config\.toml$","config.toml"),
        Kind::Directories=>(r"^07_foto$","07_foto"),
        Kind::Applications=>(r"^Visual Studio Code$","Visual Studio Code"),
        Kind::Commands=>(r"^git (status|config)$","git status"),
        Kind::Extensions=>(r"^\.tar(?:\.gz)?$",".tar.gz"),
        Kind::Windows=>(r"^Edutor.*config\.toml$","Edutor — config.toml"),
        Kind::Words=>(r"^print$","print"),
        Kind::Symbols=>(r"^FileReader$","FileReader"),
        Kind::Text=>(r"^Read the configuration file\.$","Read the configuration file."),
        Kind::Generic=>(r"^item2$","item2"),
    };
    jobs.push((query,Mode::Regex,target));
    // Explicit typo scenarios use alphabetic words rather than glob syntax.
    let typo_case=match kind{
        Kind::Files=>Some(("confg","config.toml")),
        Kind::Directories=>Some(("hanower","13_walidacja/Hanover")),
        Kind::Applications=>Some(("firefx","Firefox")),
        Kind::Commands=>Some(("cagro","cargo")),
        Kind::Words=>Some(("prnit","print")),
        Kind::Text=>Some(("configuraton","Read the configuration file.")),
        _=>None,
    };
    if let Some((query,target))=typo_case{jobs.push((query,Mode::Typo,target));}
    let hybrid:&[(&str,&str)]=match kind{
        Kind::Files=>&[
            ("^Łódź","Łódź-2025.pdf"),("^łódź","Łódź-2025.pdf"),
            ("json datą","data.json"),("json datż","data.json"),("lodz","Łódź-2025.pdf"),
            (r"r:^13 Adam *.pdf r:\d{4}","13_Adam/2024.pdf"),
            (r#"r:"Adam Kowalski""#,"Adam Kowalski.pdf"),
            (r"*.pdf r:\d{4}","2024-12-31_raport.pdf"),
        ],
        Kind::Directories=>&[
            ("4 walixd","04_walidacja"),("4 walix","04_walidacja"),("honover","2014_Hanover"),
            ("hanow 14","2014_Hanover"),(r"r:^07_foto$","07_foto"),
            ("r:^13 walid","13_walidacja"),
        ],
        Kind::Applications=>&[("firefx","Firefox"),("^Firefox","Firefox"),("^firefox","Firefox")],
        Kind::Commands=>&[("cagro test","cargo test")],
        Kind::Words=>&[("lodz","Łódź"),("prnit","print"),("Def","def"),("deF","def"),("dEf","def"),("iMpo","import"),("pRin","print"),("cOnfig","config"),("ŁÓdź","Łódź")],
        _=>&[],
    };
    jobs.extend(hybrid.iter().map(|&(query,target)|(query,Mode::Smart,target)));
    jobs
}
fn dictionary_words()->&'static [&'static str]{
    static WORD_LIST:std::sync::OnceLock<Vec<&'static str>>=std::sync::OnceLock::new();
    WORD_LIST.get_or_init(||{
        let mut seen=std::collections::HashSet::new();
        WORDS.iter().copied().chain(CURATED.lines()).chain(SCOWL.lines())
            .filter(|word| !word.is_empty()&&seen.insert(*word)).collect()
    })
}
pub fn full_dictionary_size()->usize {dictionary_words().len()}

/// Return the synthetic completion words and end offset of natural fixture
/// entries. Additional stress identifiers are unique and reproducible.
pub fn word_fixture(size:usize)->(Vec<String>,usize){
    let mut values:Vec<String>=dictionary_words().iter().take(size).map(|w|(*w).to_owned()).collect();
    let natural_end=values.len();
    let stems=["fixture_parser","fixture_reader","fixture_settings","fixture_config","fixture_project","fixture_buffer","fixture_search","fixture_data"];
    for i in natural_end..size{
        values.push(format!("{}_{i:06}",stems[i%stems.len()]));
    }
    (values,natural_end)
}

/// The first 100 entries of large corpora equal the small corpus. Unique
/// generated candidates use a stable, varied template, not OS enumeration.
pub fn generate(kind: Kind, size: usize) -> Vec<String> {
    if kind==Kind::Words {return word_fixture(size).0;}
    let base = kind.base();
    let mut values: Vec<String> = base.iter().take(size).map(|s| (*s).into()).collect();
    let topics = ["report", "config", "notatki", "budget", "projekt", "manual", "data", "backup", "zdjęcia", "invoice", "archive", "résumé", "Überblick", "Český", "Київ", "Ελλάδα"];
    let exts = ["pdf", "txt", "md", "rs", "py", "toml", "json", "yaml", "csv", "xlsx", "docx", "jpg", "png", "zip", "tar.gz", "html", "js"];
    let roots = ["Documents", "Downloads", "Desktop", "Pictures", "Music", "Videos", "Projects",
    "07_foto", "projects/archive/foto", "25_yanmar/foto", "22_education/python", "Projekty", "Pobrane", "Nauka", "Praca", "src", "tests", "backup", "archives", "home/user/.config", "usr/share", "var/log", "Program Files", "Users/user/AppData/Local"];
    let groups = ["reports", "docs", "config", "src", "tests", "data", "tmp", "examples"];
    for i in values.len()..size {
        let topic = topics[i % topics.len()];
        let ext = if i>=100 && i%3==0 { rust_common_catalog::EXTENSIONS[(i/3)%rust_common_catalog::EXTENSIONS.len()].suffix.trim_start_matches('.') } else { exts[(i / topics.len()) % exts.len()] };
        let root = roots[(i / 11 + i / 997) % roots.len()];
        let parent = match (i / 5) % 5 {
            0 => format!("projekty/projekt{}/{}", (i / 131) % 250 + 1, groups[(i / 13) % groups.len()]),
            1 => format!("{root}/{}", groups[(i / 17) % groups.len()]),
            2 => format!("{root}/{}/{}", 2020 + i % 7, (i / 23) % 100),
            3 => format!("{root}/{}", (i / 1000) % 1000),
            _ => format!("{root}/projekt{}", (i / 101) % 250 + 1),
        };
        let year = 2020 + i % 7;
        let month = 1 + (i / 7) % 12;
        let day = 1 + (i / 84) % 28;
        let date = format!("{year:04}-{month:02}-{day:02}");
        let stem = match i % 5 {
            0 => format!("{date}_{topic}_{i}"),
            1 => format!("{i:06}-{topic}"),
            2 => format!("{topic}-{date}-v{i}"),
            3 => format!("{topic}_{i}"),
            _ => format!("{topic} {i}"),
        };
        let value = match kind {
            Kind::Files => format!("{parent}/{stem}.{ext}"),
            Kind::Directories => format!("{parent}/{stem}"),
            Kind::Applications => format!("{} — extension {i}", base[i % base.len()]),
            Kind::Commands => format!("{} --profile={stem}", base[i % base.len()]),
            Kind::Extensions => format!("{}.fixture_{i:06}", base[i % base.len()]),
            Kind::Windows => format!("{} — document {i}", base[i % base.len()]),
            Kind::Words => unreachable!("word fixture handled above"),
            Kind::Symbols => format!("{}_impl_{i}", base[i % base.len()]),
            Kind::Text => format!("{} Test document {i}: {stem}.", base[i % base.len()]),
            Kind::Generic => format!("sample {stem}"),
        };
        values.push(value);
    }
    values
}
