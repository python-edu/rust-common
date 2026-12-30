# Search Test Lab

A separate developer GUI for evaluating the real Rust Common search engine.
No application integration, persistent indexing, LSP or configuration editor.
Real file/directory discovery is now a separate opt-in source. The optional GUI feature uses eframe (native windows
through winit, OpenGL via glow). Linux X11/Wayland and Windows are test targets;
macOS is not verified. The library tests do not require the GUI feature.
The first build resolves new dependencies and may require crates.io access.

## Run

From the workspace root, after updating the lockfile:
- `just test` runs library and headless lab tests.
- `just lab` launches the native graphical test window (release mode).

Choose the dataset type, size (100, 10,000, 100,000 or 1,000,000) and one of the
eight implemented modes. Data switches automatically. Enter a query; after a
short debounce a cancellable background worker executes a real search.
Only one corpus is cached and stale results never replace the active view.
The 50 best returned results are displayed with raw rank (lower is better).
Previous completed searches remain selectable. A close cancels pending work.

The standard-test button runs fixed queries for the selected corpus through
six legacy modes and dedicated Regex and Typo queries, five samples per query/mode. Intended targets express a useful
human search goal, not an assertion that every algorithm must find them.
An absent target is reported as outside the returned top-k, not necessarily
absent from the entire corpus. Timings are measured in the worker, excluding
GUI rendering, corpus generation and query compilation (reported separately).
Five samples are a smoke measurement; p95 is the nearest-rank maximum with
five samples, not a statistically robust tail estimate.

The corpus is generated from immutable lists and deterministic templates in
src/datasets.rs. Each larger size has the same initial small dataset. The
first 100 filenames/directories feature common file types, leading numbers,
dates in ISO/compact/local formats, numbering, spaces, underscores, hyphens,
and European Latin/Greek/Cyrillic characters. Composed/decomposed accented
forms are included. Generated larger datasets are synthetic stress workloads,
not a representative count of real installed applications or windows.

The nine dataset categories map to four implemented library profiles:
files -> Files, directories -> Directories, words -> Completion, all others -> Selector.
Dedicated rankings, real file/buffer discovery, and normalization/diacritic
policies are not implemented yet; test results must not imply otherwise.

Reports contain all completed searches in the current session, raw timings,
profile/mode/preset, corpus version, settings, source fingerprint, top 50
hits, overall count, target position, OS/architecture and optional notes.
Synthetic automatic reports use no real filesystem data. The real source
records relative filenames and entered queries/notes locally; no file content.
Automatic JSON reports use ~/Pobrane on Linux and the Windows Downloads folder.


## Version 2 corpus and automated suite

Use `just lab-auto` for all fixed intent queries × six legacy modes, plus dedicated Regex and Typo queries, × two corpus sizes
(100 and 10,000 candidates): 864 completed searches, five timing samples each.
It exports a JSON report without opening the GUI. `just lab-auto-large`
repeats the suite for 100,000 and 1,000,000 candidates and may take much longer.
The report schema includes grouped top-1/top-5/top-10 hit counts, returned
target count and truncated mean reciprocal rank. Compare modes cautiously:
the targets represent intent; an exact mode need not satisfy partial terms.
Automated regression tests separately assert explicit positive/negative
contracts, ranking, dataset diversity and actual engine operation.

The files and directories stress corpus now contains realistic varied roots,
including system directories and nested project folders. Each corpus version
is immutable; compare performance only on identical versions and sizes.
The lab can be closed using its Close (Esc) button or Escape; the session journal is automatically written.


## Real directory source and automatic session journal

The GUI starts with fixed test data, not a scan of the user's machine. Choose
"Prawdziwy katalog / dysk" to opt into real file and directory names. Choose
Home, the working directory, a detected drive/mount, or enter a custom path
and click Użyj katalogu / odśwież. Type a nonempty query to start scanning.
Changing query/mode reuses a snapshot; changing root or file/directory kind,
or pressing refresh, rebuilds it. Typing does not cancel an in-progress scan
of the same source; changing the scan scope, stop or close does. The first
scan may take time. Stat limits and omissions are shown and logged; there is
no claim of an exhaustive whole-disk index. In file/directory mode no file contents are opened.

Each GUI launch creates one append-only JSON Lines file named
search-session-<unix-ms>-<pid>.jsonl in ~/Pobrane or the Windows known
Downloads folder (USERPROFILE/Downloads fallback), creating the output
directory if necessary. Header, control edits, searches, scan metadata,
completed ranked results, history selection, notes and session summary are
written as events, with each record flushed. A crash may leave an incomplete
final line; earlier lines remain parseable. No manual save or shell redirection
is required. Save errors are visibly shown. The headless lab-auto continues
to generate its existing versioned JSON report. Logs remain local until the
user chooses to share; real relative paths, the chosen root and query text
can reveal personal information, so inspect before uploading.


## Lexical completion (first implementation)

Choose Podpowiadanie słów with synthetic data to test index-driven completions
from simulated current/other buffers and project documents. Choose real
source and explicitly select a specific project for actual lexical suggestions.
Project mode refuses whole home/root scopes, filters hidden/dependency/build
directories and sensitive-looking filenames, only reads allowlisted text/source
extensions, and bounds discovery, file size (1 MiB), total read text (16 MiB)
and returned word snapshot (100,000 unique words). These are provisional
scope limits, not guarantees against secrets in ordinary source files.
The session log records suggested words, so review before sharing.
No live Edutor buffer integration or content editing yet. The headless suite
also uses synthetic word-index snapshots, not only pre-made word lists.


## Dictionary v4 and folder navigation

Selecting synthetic completion automatically chooses the full bundled
dictionary (about 80,000 deduplicated words and identifiers), rather than
the 100-element smoke dataset. Smaller fixed sizes and stress sizes remain
available. The local SCOWL English dictionary derivative contains 78,497
alphabetic entries; original curated PL/EN and programming words supplement
it. See datasets/README.md and SCOWL-COPYRIGHT.txt. Dictionary-only words
have dictionary priority; simulated buffer/project occurrences can improve
their priority. The complete dictionary is independent of host-installed
dictionaries. Not a complete Polish morphological dictionary.

The folder chooser works inside the lab on Linux/Windows, with disk/home
choices, path input, parent navigation, asynchronous directory listing,
direct file count, and a confirm button. Directory browsing does not read
file contents or log unselected filenames. Real completion prompts for a
specific project folder rather than automatically searching home.

### Match highlighting

Yellow backgrounds identify the specific characters selected by the engine,
including disjoint fuzzy characters and path clauses. Wildcard gaps and
unmatched characters remain uncolored. Report schema 4 adds `match_spans`
to each displayed hit: half-open original UTF-8 byte ranges as
`[[start,end], ...]`; an empty list is valid for a query with no literal
evidence, while null indicates an unexpected evidence failure. Evidence is
computed after the timed searches and is also recorded in the automatically
saved session log.

### Adaptive Smart and incremental filtering

Smart automatically resolves its fuzzy budget based on the number of
candidates before filtering. The report (schema 5) records resolved_quality,
considered_candidates and reused_filter. Interactive non-word searches use an
immutable reusable corpus; automatic timings remain full-corpus cold
searches to compare with earlier reports. Use `just lab-incremental` for
a million-entry direct comparison of cached vs full queries with equality
assertions. Dataset preparation includes signature creation. Real files and
directories are scanned with optional cache/build/dependency exclusions by
default; uncheck the option to scan without these additional exclusions.
Reports identify all optional names and counts.


### Filesystem TOML

On Linux: `$XDG_CONFIG_HOME/rust-common/test-lab.toml` (default
`~/.config/rust-common/test-lab.toml`). On Windows:
`%APPDATA%/rust-common/test-lab.toml`; on macOS:
`~/Library/Application Support/rust-common/test-lab.toml`.
No file is required for recommended defaults. The parser reads the
`[filesystem]` section on startup; errors are displayed and logged.
See `examples/filesystem.toml`. Keep `skip_technical_dirs=true`
and add individual names to `include_technical_dirs`; set
`skip_technical_dirs=false` to include all technical directories.
The checkbox overrides the boolean for the current session only.


### Dot, wildcard and suffix

Smart treats ordinary dots literally. Test `.py`, `*.py`, `.py$`,
`*.py*` and `.tar` on files with multiple suffixes. A bare dot-prefixed
term is not an extension predicate. Glob and anchors are exact leaf
constraints unless a directory separator explicitly selects the full path.


## Corpus v5

Includes regression fixtures for root-level `07_foto` and nested exact names,
command initials, an expanded command catalog and an Extensions category.
The full-catalog size contains real curated names only; larger selected sizes
add clearly synthetic stress entries. The fixed 100-entry set is a subset.
Some generated file extensions also come from the reference catalog.
Reports schema 6 adds text rank, path depth and weight. Hover over the rank
in the result table for details. Invalid Regex patterns are logged as errors,
not completed searches. As the corpus changed, comparisons with v4 are
indicative only; compare timing on identical corpora and queries.

## Corpus v6: numeric fragments and Typo

The suite includes number fragments and leading zeros, anchored folder names,
MOV glob examples and misspellings. Typo has separate valid alphabetic test
queries. Smart only corrects a single plain word in this iteration. Correction
highlights the actual word; compare actual spelling and ranking in the report.
The corpus is changed, so compare timings on overlapping fixtures cautiously.

Report schema 7 includes the configured and resolved typo budget and flags
results selected through Typo (including exact words in explicit Typo mode).

## Corpus v7

Additional standard Smart scenarios exercise mixed `r:`, typo prefixes,
multi-term typo correction and European accents. Report schema 8 reports
inline Regex count and whether accent/typo fallback won. The incremental
benchmark retains its original million-entry corpus and adds mixed queries.
Cold searches can apply freshly computed lossless signatures; independent
regression tests compare the returned count against unfiltered per-candidate
rank evaluation as well as cached/cold equality.


## Automatic native comparisons (schema 11)

No switches are needed. When fzf and fdfind (or fd) are installed on PATH,
each interactive search runs both in parallel with rust-common. The native
programs receive the exact typed pattern; fzf is in filter mode (path scheme
for file/dir lists); fd uses its default basename regex semantics. A syntax
error is logged as an error, not as zero matches. fd cannot consume a list:
the lab creates a private temporary tree of empty files/directories from the
exact snapshot once, validates names and excludes implicit parent directories
from reported results. This enables apples-to-apples candidate membership
without reading the real files again. Non-file kinds are mirrored as literal
filenames only where the full corpus is representable; otherwise fd reports
`unavailable_for_corpus`. Large corpora may require substantial temporary
filesystem metadata space and preparation/cleanup time. Close normally to
remove the mirror; a forced process kill may leave a temporary directory.
Rust-common and fzf remain available if fd fails or is missing.

The GUI displays fast provisional Smart results, clearly labeled as
incomplete, then the final ranking and comparison timing. Native results
are logged in `comparison_result` events, even for an invalid Smart query.
Standard Smart runs compare both native tools plus a copy of the previous
Selio text matcher; other standard modes do not repeat the same external
query. No manual action is necessary. CLI time includes startup/I/O and
contention; prepare time is separate; fd native output order is not a
relevance ranking. Full per-engine top results and known target positions
are written to the usual report; previews log their provisional count.
The external tools are optional lab dependencies, not library dependencies.

The session records `corpus_index` when a new candidate snapshot is
prepared, with candidate count, index-only time and approximate retained
index bytes. The GUI reuses the prepared corpus across queries. The
additional automatic Smart case scenarios exercise uppercase and lowercase
Unicode/ASCII prefixes; fixtures themselves are unchanged.
`just lab-incremental` measures first preview and final latency separately.

Smart previews process bounded candidate batches; provisional hits can
include corrections from an earlier batch before later exact matches.
The final count and ordering remain authoritative. Default technical-name
exclusions now include site-packages, dist-packages, __pypackages__,
.pytest_cache, .mypy_cache, .ruff_cache, .tox, .nox, .gradle and
.ipynb_checkpoints. Use the existing TOML exceptions or choose the
excluded root directly when those files are needed.

### Completion case and parallel performance

All profiles use Adaptive Case by default, with a small ranking preference
for the original case. A correction is marked "Aa" in final results and
case_penalty in reports (schema 11); no candidate spelling is changed.
The interactive window reads search/ completion overrides from the same
test-lab.toml at startup. The category and mode chosen in the window
remain authoritative (omit search.profile). Example:

```toml
[search]
threads = 0

[completion]
case = "adaptive"
```

Set threads=1 for serial testing or 2–8 for an explicit bound. Standard
automatic tests deliberately ignore local overrides. Reports include
actual workers and requested_threads; prepared word/provider metadata snapshots use the same indexing and
parallel ranking; arbitrary streaming iterators remain serial. The incremental benchmark compares prepared serial and
automatic parallel timing on the same data without native CLI contention.


Current interactive filesystem results default to up to 10000 retained
hits, unless TOML sets another limit. The current view is virtualized,
with lazily computed evidence beyond the first 50 logged hits. Older
history entries retain the report subset. The independent suffix count
is shown and logged for pure suffix glob/anchor queries. Raw fzf/fd CLI
results remain, with separately labelled equivalent suffix comparisons.
