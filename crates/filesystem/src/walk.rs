//! Natywne i tekstowe ścieżki korzystają z jednego przejścia po drzewie.
use super::{excluded, mount_boundaries, project_excluded, project_text_name, reparse,
    Limits, ScanError, ScanOptions, Stats};
use super::ignore_rules::Rules;
use std::{collections::VecDeque, fs, io, path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering}};

/// Typ wpisu przekazywanego przez [walk].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    /// Zwykły plik.
    File,
    /// Katalog.
    Directory,
    /// Symlink lub punkt reparse; nie jest przeszukiwany.
    Link,
    /// Link, którego cel nie istnieje. Inne błędy metadanych zwracają Link.
    BrokenLink,
}

/// Natywny wpis, bez utraty znaków niebędących UTF-8.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    /// Ścieżka względna względem wybranego korzenia, z separatorami systemu.
    pub relative: PathBuf,
    /// Typ wpisu. Linków nigdy nie używa się do rekurencji.
    pub kind: EntryKind,
}

/// Polityka skanowania strumieniowego. Filtry działają niezależnie od interfejsu.
/// Domyślnie pomija ukryte pliki/katalogi i katalogi techniczne, pokazuje linki.
#[derive(Clone, Debug)]
pub struct WalkOptions {
    /// Opcjonalne wykluczenia dokładnych nazw katalogów.
    pub filters: ScanOptions,
    /// Uwzględnij ukryte pliki i linki (Windows: również atrybut hidden).
    pub hidden_files: bool,
    /// Uwzględnij ukryte katalogi. Wyłączone oznacza pominięcie całego poddrzewa.
    pub hidden_directories: bool,
    /// Zwracaj linki i uszkodzone linki, bez przechodzenia do ich celów.
    pub include_links: bool,
    /// Pozwól przechodzić przez zagnieżdżone montowania na Linuxie.
    /// Domyślnie false; tylko jawny wybór klienta dla zgodności z jego polityką.
    pub cross_mounts: bool,
}
impl Default for WalkOptions {
    fn default() -> Self {
        Self { filters: ScanOptions::default(), hidden_files: false,
            hidden_directories: false, include_links: true, cross_mounts: false }
    }
}

/// Odkrywa razem pliki, katalogi i opcjonalnie linki. Przekazuje od razu
/// każdy Entry do `emit`, od najpłytszych poziomów, bez zbierania i sortowania
/// wszystkich wyników. `emit` zwraca false, aby przerwać; tak samo jak cancel
/// skutkuje Err(Cancelled). Zwraca Stats (w tym osiągnięty limit) albo ScanError.
/// Przekazane już wpisy mogą być niepełne. Nie czyta treści, nie wchodzi w
/// linki/reparse points, magazyny poświadczeń i wirtualne katalogi systemu.
/// Wybrany jawnie korzeń może być techniczny, lecz nie chroniony. Klient
/// odpowiada za wątek roboczy, backpressure i odrzucanie nieaktualnych wyników.
pub fn walk(
    root: &Path,
    limits: Limits,
    options: &WalkOptions,
    cancel: &AtomicBool,
    emit: impl FnMut(Entry) -> bool,
) -> Result<Stats, ScanError> {
    walk_with_gitignore(root, limits, options, false, cancel, emit)
}

/// Jak [walk], z opcjonalnym respektowaniem .gitignore.
/// Odczytuje reguły raz na odwiedzany katalog; zachowuje płytkie wyniki,
/// anulowanie, natywne ścieżki, filtry i niezależną widoczność ukrytych
/// wpisów. Nie śledzi symlinków plików reguł ani nie czyta indeksu Git.
/// Błąd odczytu lub kompilacji reguł udostępnia Stats::inaccessible;
/// poprawne reguły oraz pozostałe filtry nadal obowiązują.
pub fn walk_with_gitignore(
    root: &Path,
    limits: Limits,
    options: &WalkOptions,
    respect_gitignore: bool,
    cancel: &AtomicBool,
    mut emit: impl FnMut(Entry) -> bool,
) -> Result<Stats, ScanError> {
    let root = checked_root(root, false, true, cancel)?;
    let policy = Policy { filters: &options.filters, hidden_files: options.hidden_files,
        hidden_directories: options.hidden_directories, include_links: options.include_links,
        cross_mounts: options.cross_mounts, project: false, native: true, respect_gitignore };
    visit_tree(&root, limits, &policy, cancel, |path, kind, stats| {
        let relative = path.strip_prefix(&root).expect("child of root");
        let bytes = relative.as_os_str().len();
        if !record_candidate(stats, limits, bytes) { return Ok(false); }
        if !emit(Entry { relative: relative.to_path_buf(), kind }) {
            return Err(ScanError::Cancelled);
        }
        Ok(true)
    })
}

pub(super) fn record_candidate(stats: &mut Stats, limits: Limits, bytes: usize) -> bool {
    if stats.candidates >= limits.max_candidates {
        stats.limit = Some("candidates");
        return false;
    }
    if stats.candidate_bytes.saturating_add(bytes) > limits.max_candidate_bytes {
        stats.limit = Some("candidate_bytes");
        return false;
    }
    stats.candidate_bytes = stats.candidate_bytes.saturating_add(bytes);
    stats.candidates += 1;
    true
}

pub(super) fn checked_root(root: &Path, project: bool, native: bool, cancel: &AtomicBool)
    -> Result<PathBuf, ScanError>
{
    if cancel.load(Ordering::Relaxed) { return Err(ScanError::Cancelled); }
    let root = root.canonicalize().map_err(ScanError::Io)?;
    if root.ancestors().any(excluded) || (project && root.ancestors().any(project_excluded)) {
        return Err(ScanError::Io(io::Error::new(io::ErrorKind::PermissionDenied, "credential store excluded")));
    }
    if native && system_excluded(&root) {
        return Err(ScanError::Io(io::Error::new(io::ErrorKind::PermissionDenied, "System directory excluded")));
    }
    Ok(root)
}

fn system_excluded(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    { ["/proc", "/sys", "/dev", "/run"].iter().any(|p| path.starts_with(p)) }
    #[cfg(windows)]
    {
        std::env::var_os("SystemRoot").is_some_and(|root| {
            let path = path.to_string_lossy();
            let root = PathBuf::from(root).join("WinSxS");
            // canonicalize on Windows can prepend a verbatim-path prefix.
            let plain = |s: &str| s.strip_prefix(r"\\?\").unwrap_or(s).to_lowercase();
            plain(&path) == plain(&root.to_string_lossy())
            || Path::new(&plain(&path)).starts_with(Path::new(&plain(&root.to_string_lossy())))
        })
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    { let _ = path; false }
}

fn hidden(entry: &fs::DirEntry) -> bool {
    let dot = entry.file_name().to_string_lossy().starts_with('.');
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        dot || entry.metadata().map(|m| m.file_attributes() & 2 != 0).unwrap_or(false)
    }
    #[cfg(not(windows))]
    { dot }
}

pub(super) struct Policy<'a> {
    pub filters: &'a ScanOptions,
    pub hidden_files: bool,
    pub hidden_directories: bool,
    pub include_links: bool,
    pub cross_mounts: bool,
    pub project: bool,
    /// Native walk is breadth-first; text scan retains bounded-depth DFS.
    pub native: bool,
    pub respect_gitignore: bool,
}

// The only recursive discovery implementation. The buffered text adapter and
// native streaming adapter differ only in traversal order/output policy.
// One open iterator per depth (DFS), or one iterator and pending dirs (BFS).
pub(super) fn visit_tree(
    root: &Path,
    limits: Limits,
    policy: &Policy<'_>,
    cancel: &AtomicBool,
    mut visit: impl FnMut(&Path, EntryKind, &mut Stats) -> Result<bool, ScanError>,
) -> Result<Stats, ScanError> {
    let children = fs::read_dir(root).map_err(ScanError::Io)?;
    let mut stats = Stats::default();
    let initial = Rules::default().in_directory(root, policy.respect_gitignore, cancel, &mut stats)?;
    let mut stack = vec![(children, 1usize, initial)];
    let mut pending = VecDeque::<(PathBuf, usize, Rules)>::new();
    let mounts = if policy.cross_mounts { Default::default() } else { mount_boundaries() };
    loop {
        if cancel.load(Ordering::Relaxed) { return Err(ScanError::Cancelled); }
        if stack.is_empty() {
            let Some((dir, depth, parent_rules)) = pending.pop_front() else { break; };
            match fs::read_dir(&dir) {
                Ok(children) => {
                    let rules = parent_rules.in_directory(&dir, policy.respect_gitignore, cancel, &mut stats)?;
                    stack.push((children, depth, rules));
                }
                Err(_) => stats.inaccessible += 1,
            }
            continue;
        }
        let (next, depth) = {
            let (entries, depth, _) = stack.last_mut().expect("nonempty stack");
            (entries.next(), *depth)
        };
        let Some(next) = next else { stack.pop(); continue; };
        if stats.visited >= limits.max_visited { stats.limit = Some("visited"); break; }
        stats.visited += 1;
        let entry = match next { Ok(e) => e, Err(_) => { stats.inaccessible += 1; continue; } };
        let path = entry.path();
        let typ = match entry.file_type() { Ok(t) => t, Err(_) => { stats.inaccessible += 1; continue; } };
        let link = if typ.is_symlink() { true } else {
            match reparse(&path) {
                Ok(flag) => flag,
                Err(_) => { stats.inaccessible += 1; continue; }
            }
        };
        let rules = &stack.last().expect("nonempty stack").2;
        if link {
            stats.symlinks += 1;
            if !policy.include_links || (!policy.hidden_files && hidden(&entry)) { continue; }
            if rules.ignores(&path, false) { stats.filtered_files += 1; continue; }
            let kind = match fs::metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => EntryKind::BrokenLink,
                _ => EntryKind::Link,
            };
            if !visit(&path, kind, &mut stats)? { break; }
            continue;
        }
        if typ.is_dir() {
            if mounts.contains(&path) || (cfg!(target_os = "linux") && ["/proc", "/sys", "/dev"].iter().any(|p| path == Path::new(p))) {
                stats.mount_boundaries += 1;
                continue;
            }
            if excluded(&path) || (policy.project && project_excluded(&path)) || (policy.native && system_excluded(&path)) {
                stats.excluded_dirs += 1;
                continue;
            }
            if policy.filters.excludes(&path) {
                stats.excluded_dirs += 1;
                stats.optional_excluded_dirs += 1;
                continue;
            }
            if !policy.hidden_directories && hidden(&entry) { continue; }
            if rules.ignores(&path, true) { stats.excluded_dirs += 1; continue; }
            if !visit(&path, EntryKind::Directory, &mut stats)? { break; }
            if depth >= limits.max_depth { stats.depth_skipped += 1; continue; }
            if policy.native {
                pending.push_back((path, depth + 1, rules.clone()));
            } else {
                match fs::read_dir(&path) {
                    Ok(children) => {
                        let child_rules = rules.in_directory(&path, policy.respect_gitignore, cancel, &mut stats)?;
                        stack.push((children, depth + 1, child_rules));
                    }
                    Err(_) => stats.inaccessible += 1,
                }
            }
        } else if typ.is_file() {
            if !policy.hidden_files && hidden(&entry) { continue; }
            if policy.project && !project_text_name(&path) { stats.filtered_files += 1; continue; }
            if rules.ignores(&path, false) { stats.filtered_files += 1; continue; }
            if !visit(&path, EntryKind::File, &mut stats)? { break; }
        }
    }
    if cancel.load(Ordering::Relaxed) { return Err(ScanError::Cancelled); }
    Ok(stats)
}
