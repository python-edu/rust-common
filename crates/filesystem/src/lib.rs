//! Odkrywa nazwy i metadane plików oraz katalogów w wybranym korzeniu.
//! Nie czyta zawartości kandydatów (opcjonalnie czyta pliki reguł .gitignore)
//! i nie zależy od interfejsu lub wyszukiwarki.
//! scan zwraca względne ścieżki UTF-8 z separatorem /; walk przekazuje
//! natywne PathBuf, typy wpisów i wyniki stopniowo.
//! Skanowanie może mieć ograniczenia i pominięcia opisane w [Stats].
//!
//! # Przykład konfiguracji
//!
//! ```
//! use rust_common_filesystem::{Limits, ScanOptions};
//! let limits = Limits::default();
//! let options = ScanOptions::default();
//! assert!(limits.max_candidates > 0);
//! assert!(options.skip_technical_dirs);
//! ```

#![deny(missing_docs)]

use std::{collections::HashSet, fs, io, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}};
mod ignore_rules;
mod walk;
pub use walk::{walk, walk_with_gitignore, Entry, EntryKind, WalkOptions};

/// Rodzaj elementów zwracanych przez skaner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Zwraca pliki.
    Files,
    /// Zwraca katalogi (bez samego korzenia).
    Directories,
}

/// Granice kosztu jednego skanu. Default: 1 mln wyników, 128 MiB napisów, 5 mln odwiedzin, głębokość 128.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maksymalna liczba zapamiętanych wyników.
    pub max_candidates: usize,
    /// Maksymalna suma bajtów ścieżek w wynikach.
    pub max_candidate_bytes: usize,
    /// Maksymalna liczba odwiedzonych elementów.
    pub max_visited: usize,
    /// Maksymalna głębokość przejścia względem korzenia.
    pub max_depth: usize,
}
impl Limits {
    /// Brak limitów liczbowych, wyłącznie dla jawnej polityki klienta,
    /// który sam kontroluje zużycie zasobów i anulowanie. Domyślne limity
    /// są zalecane dla nowych zastosowań.
    pub const fn unbounded() -> Self {
        Self { max_candidates: usize::MAX, max_candidate_bytes: usize::MAX,
            max_visited: usize::MAX, max_depth: usize::MAX }
    }
}
impl Default for Limits {
    fn default() -> Self {
        Self { max_candidates: 1_000_000, max_candidate_bytes: 128 * 1024 * 1024, max_visited: 5_000_000, max_depth: 128 }
    }
}

/// Opcjonalne wykluczenia dokładnych nazw katalogów, nie globy. Wybrany jawnie korzeń może być techniczny; magazyny poświadczeń pozostają wykluczone.
#[derive(Clone, Debug)]
pub struct ScanOptions {
    /// Czy pomijać techniczne katalogi.
    pub skip_technical_dirs: bool,
    /// Nazwy technicznych katalogów pomijanych przy włączonym filtrze.
    pub excluded_dir_names: Vec<String>,
    /// Wyjątki: dokładne nazwy, które mają zostać uwzględnione.
    pub include_technical_dirs: Vec<String>,
}
impl Default for ScanOptions {
    fn default()->Self {
        Self{
            skip_technical_dirs:true,
            excluded_dir_names:[".cache",".git","node_modules","__pycache__","target",".venv","venv",
                ".pytest_cache",".mypy_cache",".ruff_cache",".tox",".nox",".gradle",
                "__pypackages__",".ipynb_checkpoints","site-packages","dist-packages"].iter().map(|s|s.to_string()).collect(),
            include_technical_dirs:Vec::new(),
        }
    }
}
fn same_name(a:&str,b:&str)->bool{
    if cfg!(windows){a.eq_ignore_ascii_case(b) || (!a.is_ascii() || !b.is_ascii()) && a.to_lowercase()==b.to_lowercase()}else{a==b}
}
impl ScanOptions {
    /// Zwraca domyślną politykę ze świadomym pomijaniem technicznych katalogów.
    pub fn interactive()->Self{Self::default()}
    /// Zwraca politykę bez opcjonalnych wykluczeń technicznych. Obowiązkowe wykluczenia nadal obowiązują.
    pub fn all()->Self{Self{skip_technical_dirs:false,..Self::default()}}
    fn excludes(&self,path:&Path)->bool{
        self.skip_technical_dirs&&path.file_name().and_then(|s|s.to_str()).is_some_and(|name|
            self.excluded_dir_names.iter().any(|item|same_name(item,name))&&
            !self.include_technical_dirs.iter().any(|item|same_name(item,name)))
    }
}
/// Ustawienia dla nowych klientów, bez zmiany struktury ScanOptions.
/// Domyślnie zachowują politykę dotychczasowych skanów (bez .gitignore).
#[derive(Clone, Debug, Default)]
pub struct FilesystemSettings {
    /// Dotychczasowe opcjonalne wykluczenia katalogów.
    pub filters: ScanOptions,
    /// Respektuj .gitignore w korzeniu skanu i odwiedzanych podkatalogach.
    pub respect_gitignore: bool,
}

#[cfg(feature="toml")]
mod config;
#[cfg(feature="toml")]
pub use config::ConfigError;

/// Liczby zdarzeń i ograniczeń z jednego skanowania. Nie oznaczają kompletnego indeksu dysku.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// Liczba odwiedzonych wpisów.
    pub visited: usize,
    /// Liczba zapisanych kandydatów.
    pub candidates: usize,
    /// Suma bajtów zapisanych ścieżek.
    pub candidate_bytes: usize,
    /// Liczba niedostępnych wpisów lub błędów dostępu, w tym błędnych/niedostępnych plików .gitignore (raz na plik).
    pub inaccessible: usize,
    /// Liczba napotkanych symlinków/reparse points: scan je pomija, walk może je zwrócić.
    pub symlinks: usize,
    /// Liczba pominiętych katalogów przez polityki wykluczeń.
    pub excluded_dirs: usize,
    /// Podzbiór excluded_dirs: pominięcia techniczne.
    pub optional_excluded_dirs: usize,
    /// Liczba plików/linków pominiętych przez filtr projektu lub .gitignore.
    pub filtered_files: usize,
    /// Liczba pominiętych granic montowania.
    pub mount_boundaries: usize,
    /// Liczba pominięć nazw niebędących UTF-8.
    pub non_unicode: usize,
    /// Liczba pominięć przez maksymalną głębokość.
    pub depth_skipped: usize,
    /// Nazwa osiągniętego limitu lub None; inne pominięcia są liczone osobno.
    pub limit: Option<&'static str>,
}

/// Wynik skanowania: korzeń, względne teksty kandydatów i diagnostyka zakresu.
pub struct Scan {
    /// Kanoniczna ścieżka korzenia.
    pub root: PathBuf,
    /// Napisy względne z separatorem /, bez automatycznego rankingu.
    pub values: Vec<String>,
    /// Diagnostyka pominięć oraz limitów.
    pub stats: Stats,
}

/// Przerwanie skanu, nie statystyka pominiętych wpisów.
#[derive(Debug)]
pub enum ScanError {
    /// Błąd I/O lub niedozwolony korzeń.
    Io(
        /// Przyczyna systemowa błędu dostępu.
        io::Error
    ),
    /// Anulowano operację. Nie zwracamy częściowego skanu jako zakończonego.
    Cancelled,
}

/// Propozycja korzenia do zaprezentowania użytkownikowi. Nie gwarantuje możliwości jego odczytania.
#[derive(Clone, Debug)]
pub struct RootChoice {
    /// Etykieta dla użytkownika.
    pub label: String,
    /// Ścieżka proponowanego korzenia.
    pub path: PathBuf,
}

/// Zwraca katalog domowy z USERPROFILE w Windows lub HOME na pozostałych systemach; None, jeśli brak niepustej wartości. Nie sprawdza jego dostępności.
pub fn home_dir() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name).filter(|p| !p.is_empty()).map(PathBuf::from)
}

#[cfg(target_os = "linux")]
fn mount_entries() -> Vec<(PathBuf, String, String)> {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    fn decode(value: &str) -> PathBuf {
        let bytes = value.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 3 < bytes.len()
                && bytes[i+1..i+4].iter().all(|c| (b'0'..=b'7').contains(c)) {
                let v = u16::from(bytes[i+1]-b'0')*64 + u16::from(bytes[i+2]-b'0')*8 + u16::from(bytes[i+3]-b'0');
                if v <= 255 { out.push(v as u8); i += 4; continue; }
            }
            out.push(bytes[i]); i += 1;
        }
        PathBuf::from(OsString::from_vec(out))
    }
    let text = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    text.lines().filter_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        let mount = left.split_whitespace().nth(4)?;
        let mut right = right.split_whitespace();
        let fs_type = right.next()?.to_owned();
        let source = right.next()?.to_owned();
        Some((decode(mount), fs_type, source))
    }).collect()
}

#[cfg(windows)]
fn drive_roots() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" { fn GetLogicalDrives() -> u32; }
    // Win32 returns a bit mask, A: = bit zero. This does not open a drive.
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1_u32 << *i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char))).collect()
}

/// Zwraca odrębne propozycje home, bieżącego katalogu, dysków Windows lub / i rozpoznawanych montowań Linux. Nie skanuje ich zawartości.
pub fn roots() -> Vec<RootChoice> {
    let mut list = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |label: String, path: PathBuf| {
        if seen.insert(path.clone()) { list.push(RootChoice { label, path }); }
    };
    if let Some(home) = home_dir() { add(format!("Home — {}", home.display()), home); }
    if let Ok(cwd) = std::env::current_dir() { add(format!("Bieżący katalog — {}", cwd.display()), cwd); }
    #[cfg(windows)]
    for path in drive_roots() { add(format!("Dysk {}", path.display()), path); }
    #[cfg(unix)]
    add("System plików — /".into(), PathBuf::from("/"));
    #[cfg(target_os = "linux")]
    for (path, typ, source) in mount_entries() {
        let removable = ["/media", "/run/media", "/mnt"].iter().any(|p| path.starts_with(p));
        let disk = source.starts_with("/dev/") && !source.starts_with("/dev/loop");
        let remote = matches!(typ.as_str(), "nfs" | "nfs4" | "cifs" | "smb3" | "fuse.sshfs");
        if removable || disk || remote {
            add(format!("{} — {}", path.display(), typ), path);
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(entries) = fs::read_dir("/Volumes") {
        for entry in entries.flatten() {
            let path = entry.path();
            add(format!("Wolumin {}", path.display()), path);
        }
    }
    list
}

fn mount_boundaries() -> HashSet<PathBuf> {
    #[cfg(target_os = "linux")]
    { mount_entries().into_iter().map(|(p, _, _)| p).collect() }
    #[cfg(not(target_os = "linux"))]
    { HashSet::new() }
}

fn excluded(path: &Path) -> bool {
    // Do not index names inside common credential stores. Explicitly choosing
    // such a root does not bypass this safety boundary.
    path.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(s.to_ascii_lowercase().as_str(), ".ssh" | ".gnupg" | ".password-store")
    })
}

#[cfg(windows)]
fn reparse(path: &Path) -> io::Result<bool> {
    use std::os::windows::fs::MetadataExt;
    Ok(fs::symlink_metadata(path)?.file_attributes() & 0x400 != 0)
}
#[cfg(not(windows))]
fn reparse(_: &Path) -> io::Result<bool> { Ok(false) }

/// Odkrywa pliki lub katalogi w `root` zgodnie z `kind`, `limits` i
/// domyślnymi opcjami. Sprawdza cancel podczas pracy. Zwraca Scan (także
/// jeśli osiągnięto limity, opisane w stats), ScanError dla błędu korzenia lub anulowania.
/// Nie wchodzi w symlinki, reparse points, magazyny poświadczeń ani zagnieżdżone
/// montowania na Linuxie.
pub fn scan(root: &Path, kind: Kind, limits: Limits, cancel: &AtomicBool) -> Result<Scan, ScanError> {
    scan_with_options(root,kind,limits,&ScanOptions::default(),cancel)
}

/// Jak scan, ale z jawnymi ScanOptions. Nie wyłącza obowiązkowych zabezpieczeń. Zwraca Scan lub ScanError.
pub fn scan_with_options(root:&Path,kind:Kind,limits:Limits,options:&ScanOptions,cancel:&AtomicBool)->Result<Scan,ScanError>{
    scan_with_gitignore(root, kind, limits, options, false, cancel)
}

/// Jak [scan_with_options], z możliwością włączenia respektowania .gitignore.
/// Wzorce są stosowane od wybranego korzenia, z pierwszeństwem najbliższego
/// pliku reguł. Nie analizuje indeksu Git ani globalnych wykluczeń.
/// Negacje nie przywracają pominiętych katalogów ani wpisów odrzuconych
/// przez inne filtry. Błędy reguł są liczone w Stats::inaccessible.
pub fn scan_with_gitignore(root: &Path, kind: Kind, limits: Limits,
    options: &ScanOptions, respect_gitignore: bool, cancel: &AtomicBool)
    -> Result<Scan, ScanError>
{
    scan_inner(root, kind, limits, cancel, false, options, respect_gitignore)
}

/// Odkrywa nazwy plików potencjalnie tekstowych w jawnie wybranym
/// projekcie; pomija ukryte i typowe katalogi zależności oraz wrażliwe nazwy.
/// Nie odczytuje treści ani nie sprawdza, czy plik jest naprawdę tekstowy.
/// Limity i anulowanie działają jak w scan; treść bezpiecznie odczytuje host.
pub fn scan_project_text(root:&Path,limits:Limits,cancel:&AtomicBool)->Result<Scan,ScanError>{
    scan_project_text_with_gitignore(root, limits, &ScanOptions::all(), false, cancel)
}

/// Jak [scan_project_text], z jawnymi dodatkowymi filtrami katalogów i .gitignore.
/// Nie czyta treści kandydatów; czyta wyłącznie pliki reguł, jeśli włączone.
/// Aby zachować pozostałą politykę scan_project_text, użyj ScanOptions::all().
/// Wykluczenia wrażliwych nazw i katalogów projektu pozostają obowiązkowe.
pub fn scan_project_text_with_gitignore(root: &Path, limits: Limits,
    options: &ScanOptions, respect_gitignore: bool, cancel: &AtomicBool)
    -> Result<Scan, ScanError>
{
    scan_inner(root, Kind::Files, limits, cancel, true, options, respect_gitignore)
}

fn project_excluded(path:&Path)->bool{
    path.file_name().and_then(|s|s.to_str()).is_some_and(|s|{
        let name=s.to_ascii_lowercase();
        name.starts_with('.')||matches!(name.as_str(),"target"|"node_modules"|"venv"|"env"|"__pycache__"|"dist"|"build"|"vendor")
    })
}
/// Sprawdza samą nazwę i rozszerzenie path według węższej polityki projektu. Nie potwierdza typu MIME, zawartości ani bezpieczeństwa całej ścieżki.
pub fn project_text_name(path:&Path)->bool{
    let Some(name)=path.file_name().and_then(|s|s.to_str()) else{return false;};
    let name=name.to_ascii_lowercase();
    if name.starts_with('.')||["secret","password","credential","private_key"].iter().any(|term|name.contains(*term)){return false;}
    path.extension().and_then(|s|s.to_str()).is_some_and(|ext|matches!(ext.to_ascii_lowercase().as_str(),
        "rs"|"py"|"pyi"|"c"|"h"|"cpp"|"hpp"|"java"|"kt"|"js"|"jsx"|"ts"|"tsx"|"go"|"rb"|"lua"|"sh"|"ps1"|"html"|"css"|"md"|"rst"|"txt"|"sql"|"xml"|"tex"))
}

fn scan_inner(root:&Path,kind:Kind,limits:Limits,cancel:&AtomicBool,project:bool,options:&ScanOptions,respect_gitignore:bool)->Result<Scan,ScanError>{
    let root = walk::checked_root(root, project, false, cancel)?;
    let policy = walk::Policy { filters: options, hidden_files: true,
        hidden_directories: true, include_links: false, cross_mounts: false,
        project, native: false, respect_gitignore };
    let mut values = Vec::new();
    let stats = walk::visit_tree(&root, limits, &policy, cancel, |path, entry, stats| {
        if !matches!((kind, entry), (Kind::Files, EntryKind::File) | (Kind::Directories, EntryKind::Directory)) {
            return Ok(true);
        }
        let relative = path.strip_prefix(&root).expect("child of root");
        let Some(text) = relative.to_str() else { stats.non_unicode += 1; return Ok(true); };
        let normalized = if cfg!(windows) { text.replace('\\', "/") } else { text.to_owned() };
        if !walk::record_candidate(stats, limits, normalized.len()) { return Ok(false); }
        values.push(normalized);
        Ok(true)
    })?;
    values.sort_unstable();
    if cancel.load(Ordering::Relaxed) { return Err(ScanError::Cancelled); }
    Ok(Scan { root, values, stats })
}
