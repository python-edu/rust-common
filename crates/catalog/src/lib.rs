//! Stałe listy popularnych komend i rozszerzeń plików.
//! Nie wykrywa zainstalowanych programów, nie uruchamia poleceń, nie ogranicza
//! dopasowania plików. Host decyduje, które elementy prezentować użytkownikowi.
//!
//! ```
//! use rust_common_catalog::EXTENSIONS;
//! assert!(EXTENSIONS.iter().any(|entry| entry.suffix == ".tar.gz"));
//! ```

#![deny(missing_docs)]

/// Referencyjna komenda wraz z deklarowanymi platformami i kategorią.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// Nazwa lub typowy zapis komendy.
    pub name: &'static str,
    /// Identyfikatory linux, macos, windows, rozdzielone przecinkiem.
    pub platforms: &'static str,
    /// Umowna kategoria referencyjna.
    pub category: &'static str,
}
/// Referencyjne rozszerzenie nazwy pliku, także złożone, np. .tar.gz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extension {
    /// Rozszerzenie z kropką, także złożone.
    pub suffix: &'static str,
    /// Umowna kategoria referencyjna.
    pub category: &'static str,
}
macro_rules! commands {
    ($(($platforms:literal,$category:literal): [$($name:literal),+]),+ $(,)?) => {
        /// Stała lista komend. Platformy opisują typowe środowiska, nie dostępność na tym komputerze.
        pub const COMMANDS: &[Command] = &[$($(Command {name:$name, platforms:$platforms,category:$category},)+)+];
    };
}
commands! {
    ("linux,macos,windows","development"): ["git","git status","git diff","git log","git config","git add","git commit","git checkout","git switch","git branch","git fetch","git pull","git push","git stash","cargo","cargo build","cargo test","cargo check","cargo run","cargo fmt","cargo clippy","rustc","rustup","python","python3","python -m venv","pip","pip install","pytest","uv","node","npm","npm install","npm test","npx","pnpm","yarn","make","cmake","ninja","just","just test","just build","gcc","clang","go","go test","java","javac","gradle","mvn","dotnet","docker","docker compose","podman","kubectl"],
    ("linux,macos,windows","search"): ["rg","fd","fzf","grep","find"],
    ("linux,macos","files"): ["ls","cd","pwd","mkdir","rmdir","touch","cp","mv","rm","ln","chmod","chown","stat","file","du","df","tree","basename","dirname","realpath","readlink","rsync","locate","which","whereis"],
    ("linux,macos","text"): ["cat","less","more","head","tail","sort","uniq","cut","paste","tr","sed","awk","wc","diff","tee","xargs","jq","yq","bat","nano","vim","nvim","emacs","man","printf","echo"],
    ("linux,macos,windows","network"): ["ssh","scp","sftp","curl","wget","ping","traceroute","nslookup","dig","ipconfig","netstat"],
    ("linux,macos","system"): ["ps","top","htop","kill","uname","whoami","id","env","printenv","date","uptime","history","lsof","mount","umount","sudo","tar","gzip","gunzip","zip","unzip","xz","bzip2","zstd"],
    ("linux","system"): ["systemctl","systemctl status","journalctl","lsblk","free","ip","ss","apt","apt search","dnf","pacman","flatpak","snap","loginctl","swaymsg","hyprctl","wayland-info","xdg-open","updatedb"],
    ("macos","system"): ["open","brew","brew search","sw_vers","diskutil","launchctl","defaults","pbcopy","pbpaste"],
    ("windows","system"): ["dir","copy","move","del","where","tasklist","taskkill","winget","winget search","choco","scoop","robocopy","xcopy","explorer","cmd","powershell","pwsh","wsl","systeminfo","Get-ChildItem","Get-Content","Get-Command","Get-Process","Get-Service","Get-Location","Set-Location","Copy-Item","Move-Item","New-Item","Remove-Item","Select-String","Get-Help","Get-Item","Measure-Object","Sort-Object","Where-Object","ForEach-Object","Test-Path","Resolve-Path","Get-FileHash"]
}
macro_rules! extensions {
    ($($category:literal: [$($suffix:literal),+]),+ $(,)?) => {
        /// Stała lista popularnych rozszerzeń do podpowiedzi; nie jest listą dopuszczalnych typów plików.
        pub const EXTENSIONS: &[Extension] = &[$($(Extension {suffix:$suffix,category:$category},)+)+];
    };
}
extensions! {
    "documents": [".txt",".md",".pdf",".doc",".docx",".odt",".rtf",".tex",".rst",".epub",".org",".adoc",".pages",".xls",".xlsx",".ods",".csv",".tsv",".ppt",".pptx",".odp",".key",".numbers"],
    "source": [".rs",".py",".pyw",".js",".jsx",".ts",".tsx",".html",".htm",".css",".scss",".sass",".c",".h",".cpp",".hpp",".cc",".cxx",".cs",".java",".kt",".kts",".go",".rb",".php",".swift",".lua",".sh",".bash",".zsh",".fish",".ps1",".bat",".cmd",".sql",".r",".jl",".dart",".vue",".svelte",".ipynb",".wasm",".zig",".nim",".ex",".exs",".erl"],
    "configuration": [".toml",".json",".jsonl",".yaml",".yml",".ini",".conf",".cfg",".xml",".env",".properties",".lock",".desktop",".service",".plist"],
    "archives": [".zip",".7z",".rar",".tar",".tar.gz",".tar.xz",".tar.bz2",".tar.zst",".tgz",".gz",".xz",".bz2",".zst",".iso",".dmg",".deb",".rpm",".apk",".msi",".exe",".appimage"],
    "images": [".jpg",".jpeg",".png",".gif",".webp",".svg",".bmp",".tif",".tiff",".heic",".avif",".ico",".raw",".cr2",".nef",".dng"],
    "media": [".mp3",".wav",".flac",".ogg",".opus",".aac",".m4a",".mp4",".mkv",".webm",".mov",".avi",".m4v",".srt",".vtt"],
    "data": [".sqlite",".sqlite3",".db",".parquet",".feather",".h5",".hdf5",".npy",".npz",".pkl",".bib",".ics",".vcf",".log",".bak",".tmp",".swp",".diff",".patch",".pem",".crt",".cer",".ttf",".otf",".woff",".woff2"]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_unique_and_has_platforms_and_compound_extensions() {
        let mut names=std::collections::HashSet::new();
        for entry in COMMANDS { assert!(names.insert(entry.name.to_lowercase()),"{}",entry.name); assert!(!entry.platforms.is_empty()); }
        let mut suffixes=std::collections::HashSet::new();
        for entry in EXTENSIONS { assert!(entry.suffix.starts_with('.')); assert!(suffixes.insert(entry.suffix)); }
        for ext in [".tar", ".tar.gz", ".py", ".md"] { assert!(suffixes.contains(ext)); }
        for platform in ["linux","macos","windows"] { assert!(COMMANDS.iter().any(|e|e.platforms.split(',').any(|p|p==platform))); }
    }
}
