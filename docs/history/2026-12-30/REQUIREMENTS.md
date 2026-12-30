# Rust Common requirements

## Goals and scope

Build independently maintained, portable, reusable Rust libraries for
high-quality, high-performance search. Selio and Edutor are the initial
consumers, not dependencies. Keep a single implementation of genuinely
shared mechanisms; preserve application-specific behavior until changes
are explicitly approved. No editor, launcher, UI or resident service here.

Performance and quality are goals to measure, not claims of beating fzf.
Excellent default quality is a first-class acceptance criterion: users must
not need a configuration file or tuning to get good results. Defaults evolve
through relevance fixtures and reproducible performance measurements. Allow
independent overrides for users with different needs.

## Matching modes and ranking

The default mode is smart: combine exact, prefix, word-boundary, substring,
AND-term and fuzzy matching in a context-dependent ranking. Explicit modes
remain available. Simple glob and anchor patterns are supported; typo tolerance,
advanced glob and structured fields will be added through measured iterations. Initial smart fuzzy uses a greedy scalar
subsequence with a gap penalty, not optimal alignment; short queries do not
activate fuzzy automatically. Preserve the existing two compatibility
policies for rank, highlights and natural ordering. Add the following only
with defined semantics, regression tests and quality/performance measurements:

- refined fuzzy subsequence matching with gap, boundary and consecutive bonuses;
  evaluate fast and higher-quality algorithms, including pathological inputs;
- approximate matching with bounded typo tolerance, independently selectable
  from fuzzy subsequence matching;
- glob and regular expressions when justified; report invalid expressions,
  bound expensive work, and do not silently fall back;
- composable AND/OR/NOT, literal phrases and explicit field predicates;
- optional hybrid modes with explicit and documented ranking;
- independently selectable case sensitivity, smart-case, Unicode
  normalization and diacritic policy. Never alter original names or contents.

Support deterministic score and tie-break policies, numeric natural order
without overflow, highlighting mapped to original UTF-8 bytes, and configurable
priorities for names, paths, boundaries, source and other available metadata.
Profiles must be useful without manual weight tuning. Do not silently change
existing Edutor completion matching or Selio path ranking.

## Adaptive execution and profiles

Separate matching quality (what matches and in what order) from execution
planning (how to discover and rank candidates). A planner in search must
select strategies automatically, not require manual corpus-size thresholds.

Consider candidate count, number of words/lines/files, total bytes and
length distribution, query length and complexity, index availability and
freshness, change frequency, available memory/CPU, storage latency, previous
query results and the task profile. Small in-memory corpora may use direct
scan/sort; large or unknown streams use bounded top-k; indexed discovery,
incremental search, caching, measured parallelism and progressive publication
are future strategies. The initial planner uses only known iterator bounds
(<=256 candidates: direct; otherwise top-k) with a provisional threshold.

Equivalent exact execution strategies must return the same ranked results
and count. Any time/quality budget or approximate search affecting
completeness must be explicit, with partial-result status and no silent loss.
Progressive results must be revision-tagged and allow selection by stable ID,
so UI refresh cannot change the selected action. Retain the selected item
where possible; cancellation must not publish stale results.

Default smart profiles should serve files, directories, applications, commands,
windows, completion, symbols, text and generic selectors. Initial profiles:
selector, files and completion; others and structured metadata are planned.
Default tradeoff is balanced; optional quality/speed preferences are future
config settings whose behavior must be documented and measured.

For 100 files or three small buffers direct execution can be preferable;
for home, a disk or a 1000-file project use bounded processing, appropriate
indices and incremental updates. No fixed corpus-size boundary is a product
requirement; benchmarks must guide thresholds and indexing costs.

## Easy TOML configuration

Have sensible defaults; configuration is optional. Provide one documented
schema and ready-to-copy examples. A short profile selection is sufficient;
simple independent overrides select modes, case, order and result limits.
Advanced fields and weights may be added when their semantics are stable.

- Support partial overrides and validate keys, types, enum values and limits.
  Never silently accept misspellings or unimplemented modes.
- Report which setting is invalid; hosts retain the last valid settings.
- Configuration is declarative, not arbitrary executable code.
- Expose typed APIs independent of TOML; the optional parser consumes text
  supplied by the host. Do not read application-specific files or paths.
- Hosts must preserve unrelated settings/comments and apply validated
  changes without rebuilding when possible. Per-context settings (files,
  commands, applications, completion) must be independently selectable.
- Never expose cryptographic secrets or document contents in diagnostics.

The initial parser accepts a single [search] section per invocation; the host
chooses its context, defaults and text. Future integration must preserve the
host's broader configuration schema.

## Search performance and correctness

- Compile query and policy once; minimize candidate-loop allocations.
- Separate scoring from highlight generation; compute details on displayed hits.
- Stream/index candidates, reuse proven narrowing results and newly discovered
  entries; never rescan disk merely because the user typed a character.
- Use bounded top-k selection and deterministic ordering; exact match count
  or clearly documented partial counts.
- Control memory, work budgets and index lifetime. Prefer ASCII fast paths
  with correct Unicode fallback; use concurrency/SIMD only after measurement.
- Cancel superseded work and distinguish request/document revisions; publish
  progressive results safely. Never apply stale results.
- Keep I/O, matching, query orchestration and presentation separable.
- Benchmarks must distinguish discovery, query compile, ranking, sorting,
  end-to-end response and peak memory. Include quality fixtures and fair
  comparisons with fzf on equivalent input and matching semantics.

The initial engine is synchronous, accepts borrowed strings, checks
cancellation between candidates, chooses bounded direct sort or top-k, and
returns exact counts. Advanced indexing, async snapshots, parallelism,
optimal fuzzy alignment and typo tolerance are not implemented.

## Word completion without LSP

The engine must support candidate words from the current buffer, other open
buffers, files in explicitly selected project roots and local dictionaries.
LSP is optional and its richer semantics remain independent.

A separate word-provider/index layer must tokenize language-appropriate
words/identifiers, incrementally maintain counts and source identities, and
invalidate by document revision or file changes. Prefer in-memory unsaved
buffer content over its on-disk copy. Deduplicate suggestions while retaining
source information; allow frequency, proximity and source priority ranking.
Bound large-file scanning, skip binary/inaccessible files and honor project
exclusions; no global or sensitive-source scanning by default. Allow
per-provider enablement, scope and priority. Word suggestions are lexical,
not inferred signatures, types or semantic analysis.

During Edutor integration preserve existing completion behavior using the
explicit compatibility policy (exact/prefix/substring, configured source
priority and natural order). The new smart default is an independent library
policy; switch the application only after quality tests and approval. Completion changes
and replacement ranges belong to the editor and its undo transaction.
A local word index does not replace LSP or document-content search.

## Acceptance

- Independent tests for each crate, including old Selio and Edutor fixtures.
- Differential/quality cases for Unicode, ranking, overlap and query policies.
- Reproducible benchmarks and bounded resource use before optimization claims.
- Integration tests in separate application worktrees; normal Edutor releases
  do not depend on unfinished extraction.
- No stable API or public distribution until regression and licensing review.


## Independent interactive search test lab

Provide a minimal native GUI test application separate from production crates,
targeting Linux X11/Wayland and Windows. Select a fixed versioned dataset
category, size and search mode; no configuration editor or manual planner
controls before defaults are refined. Categories include files, directories,
applications, commands, windows, words, symbols, document text and generic
strings. Use deterministic synthetic corpus expansion and fixed intent
queries alongside free-form queries. Include common file names/extensions,
leading numbers, numeric ordering, dates in several formats, separators,
spaces, and European national characters (Latin, Greek and Cyrillic).
Small and large datasets share the same initial fixtures.

Run tests against the actual engine with background cancellation and explicit
timing boundaries. Record all completed runs, corpus and engine identity,
actual rankings, intended target position, counts, timings, strategy, platform
and optional user notes in a local versioned JSON report. Default report
directory is ~/Pobrane on Linux and the Windows Downloads known folder.
Synthetic testing must not discover real user data. Use measured relevance and timing to improve defaults before
exposing advanced settings or changing application behavior.


## Follow-up from interactive testing

In smart and explicit fuzzy, whitespace-separated path terms must be able
to match independently across the full path, irrespective of term order.
Keep path-separator and all-numeric terms contiguous in the files profile.
Prefer exact filename/stem and natural leaf order ahead of arbitrary parent
directory order; keep the existing legacy policies for explicit terms,
literal modes and existing application adapters unchanged.

Smart supports a small documented pattern language: * as a wildcard,
^ at the beginning and $ at the end as anchors. Glob patterns match a full
field; anchored non-glob patterns match prefix, suffix or both. For the files
profile use the leaf unless the pattern contains a path separator. Strict
patterns must not silently fall back to fuzzy. Explicit literal modes remain
available for literal special characters. This is not a full regex engine;
a separately selectable full regex mode remains a future decision.

Automate standard queries over all dataset classes and modes with timing
samples, deterministic fixtures, expected intent targets and ranked quality
summaries. Automated regression tests must assert positive and negative
matching conditions separately from exploratory intent metrics. Manual
testing supplements, rather than replaces, automated testing.


## Real filesystem test source and automatic logging

Preserve the synthetic datasets as default. Add explicit real-file and
real-directory discovery via a separate filesystem crate, with home, current
directory, detected drives/mounts and manual root selection. No file contents
are read. Reuse an in-memory discovery snapshot for query/mode changes.
Bound candidate count, string bytes, visited entries and traversal depth;
skip symlink/reparse traversal, credential-store directories, inaccessible
entries, non-UTF-8 names and nested Linux mounts; report omissions and limits.
No claim of a full disk index when coverage is limited.

Every graphical session automatically opens a unique local append-only
JSONL session journal in ~/Pobrane (Linux) or the Windows Downloads known
folder. Log control/query changes, discovery statistics, completed results,
cancellation, errors, notes and session summary. Keep manual and automatic
test results separable; do not require shell redirection or manual report
saving. Display the output path or clear errors. Real names and selected
scope are sensitive local data: disclose before upload, never send
automatically. Do not open file contents or password stores.


## Completion and regressions from real test sessions

Convert reproduced interactive failures to fixed, anonymized fixtures
and automated regression assertions. In smart mode, combine wildcard
clauses and free-text clauses as independent AND predicates. A path clause
may match adjacent components, including missing separators within a name
(e.g. 22education/ matches directory 22_education); numeric directory
suffixes remain contiguous. A directory leaf is a directory, not a file.
Do not cross component boundaries to satisfy one structural predicate.

The words crate accepts versioned UTF-8 sources and produces a deduplicated
lexical snapshot with source priority and frequency. The search crate uses
metadata after match category when ranking completion. The test lab uses
simulated current/other buffers plus project documents, and may explicitly
read a selected project's bounded text-file subset. Never automatically
read home, disks, credential stores or common dependency/build directories.
The lexical test lab is not an editor and does not apply changes to documents.
No LSP, background home-wide word index or semantic inference is involved.


## Dictionary and folder chooser usability

Completion tests must contain a broad, versioned real vocabulary, not
mainly generated identifiers. Bundle a redistributable dictionary derivative
with complete notices, supplemented by Polish/technical fixtures and fixed
queries. Default interactive completion uses the full natural vocabulary;
small and stress sizes remain selectable. Dictionary source provenance must
be visible in reports and ranking. Do not silently use host dictionaries in
reproducible tests.

Provide GUI directory navigation with home and drive selection, parent and
child browsing, and explicit confirmation. Real word completion asks the
user to choose a project subdirectory; never repeatedly index a whole home
or drive just because the previous file search used that scope.

### Match evidence and highlighting

- All eight search modes expose optional, on-demand selected match ranges.
  Ranges are sorted, merged, half-open UTF-8 byte offsets into the original
  string, aligned to grapheme boundaries. A rejected candidate returns no
  evidence; a wildcard-only or empty query may have an empty range list.
- Smart and Fuzzy must use the same matching decisions for evidence as for
  ranking (including leaf preference, path components, and fuzzy gaps).
  Pattern wildcards do not highlight arbitrary consumed characters.
- The GUI highlights only the engine's evidence. No additional matcher or
  per-candidate evidence allocation is required during ranking. The lab
  records ranges for displayed results in both automatic and session reports.

### Adaptive quality and incremental search (Legion session regressions)

- Default Smart uses a consistent Balanced matching policy at every
  corpus size (including unknown size). Adaptive execution selects indexes,
  filtering, serial/parallel ranking and presentation scheduling; it must
  not silently change the membership or rank of the same candidate.
  Explicit TOML search.quality may select broad, balanced or strict.
  Fuzzy retains the broad bounded budget and accepts short fuzzy queries.
- Non-contiguous words must not be assembled across path separators.
  Bound both individual and total gaps, choose the best successful bounded
  window, and display precisely that evidence. Explicit Strict rejects short
  fuzzy guesses in parent components. Prefer literal filename terms over
  literal parent terms, then fuzzy filename terms over fuzzy parent terms.
- A bare dot-prefixed term (.py, .tar, .dowolny) is a literal contiguous
  fragment, not a file type or suffix. It matches anywhere in the path in
  file/directory profiles; filename matches rank higher. Explicit glob
  *.py and suffix anchor .py$ match only the final leaf ending in .py;
  *.py* matches a leaf containing .py. Full path patterns explicitly
  include a path separator. Do not silently interpret ordinary dots as
  regex wildcards or apply any extension allowlist. Numeric
  terms must not match arbitrary slices of longer digit runs. Directory
  predicates like 19/ intentionally match longer trailing numbers (119/,
  8219/) at lower priority than an exact trailing number 19.
- A reusable immutable corpus may prefilter by necessary alphanumeric
  presence and strict leaf anchors/suffixes, refining the complete previous
  filter only if logically implied by the new query. Never use truncated
  top-k as the next corpus. Identical results and original candidate indices
  are required with or without the optimization. Replace corpus on refresh.
- Filesystem providers expose configurable exact directory-name exclusions.
  File and directory scans default to skipping cache/build/dependency
  directories. TOML filesystem.include_technical_dirs allows individual
  exact-name exceptions; filesystem.skip_technical_dirs=false enables
  all technical directories. Explicitly selecting such a root is permitted.
  Mandatory credential exclusions remain in effect.
- Retain the fixed 864 automatic scenarios for comparison; regression tests
  reproduce anonymized noise cases from the real session. Report selected
  quality, prefilter count and whether a previous filter was reused.


## Root proximity, explicit Regex and reference catalogs

- Smart/Fuzzy rank in file and directory profiles must prefer closer results
  when textual relevance is comparable. A direct child such as `07_foto`
  should outrank nested exact `foto` for the query `foto` by default.
  The root is the selected search scope, not necessarily Home. Proximity
  changes ordering only, never excludes a result; strong text matches retain
  priority over weak fuzzy ones. Default weight: directories 4, files 1,
  other profiles 0; TOML `[search] path_depth_weight = 0` disables the bias,
  valid range 0–8. Explicit modes and non-rank sorting must not use it.
- Match consecutive word/CamelCase initials independently of fuzzy gap budgets,
  e.g. VSC, Get-ChildItem and FileReader. Preserve literal matches and evidence.
- Explicit Regex uses standard Rust regex syntax over the entire candidate,
  unlike Smart's simplified anchors and glob patterns. Invalid syntax is
  reported, never falls back to another mode. Regex alternation cannot use
  a character-presence filter that assumes all branches must match.
- A separate, non-executing catalog crate supplies cross-platform command and
  extension reference data. Do not equate curated names with installed
  commands; runtime discovery and execution are separate host responsibilities.
  Extension entries (including compound suffixes) must not constrain matching.
- The lab exposes both catalogs, adds relevant tests and records text rank,
  effective rank, depth, and configured weight for each relevant result.
  Continue measuring large-corpus performance; optimization must preserve
  results and match evidence.

## Numeric fragments and typo correction

- In Smart/Fuzzy filesystem profiles, bare digits match contiguous portions
  of any digit run. `7 foto` includes 07, 107, 117, 70, etc.; zero padding
  must not exclude an otherwise equivalent number. Prefer full numeric
  spelling, then equivalent padded values, then partial runs provisionally.
  Explicit path, wildcard and anchor clauses retain their previous semantics.
- Add an explicit Typo mode based on bounded optimal string alignment
  (restricted Damerau-Levenshtein). In Smart a single alphabetic word can
  be corrected (4–5 character minimum depending on size, 1 or 2 edits).
  Typo accepts up to eight alphabetic words, each up to 64 characters.
  No correction crosses a word boundary. Patterns remain strict.
  Configurable `typo_max_edits` defaults to 2, permits 0–2.
- Cached signatures must be a lossless superset even for deletions,
  substitutions, transpositions and leading-zero normalization.
- Prefer coherent matches within a parent component only when no strong
  leaf match dominates. Keep first-class file-name relevance.
- Maintain one beginner tutorial in `docs/SEARCH-TUTORIAL.md`, including
  examples distinguishing literal dots, globs, anchors, Regex, and
  typo correction. When migrating Selio and Edutor, incorporate this
  versioned shared chapter into each native tutorial, with host-specific
  navigation and only the features actually available.

## Composable inline Regex, accents and partial correction

- Smart accepts precisely one inline Regex prefix, `r:`. Each expression
  ends at whitespace, or supports spaces inside double quotes immediately
  after the prefix. All clauses are ANDed. No alternate aliases or path
  scope declaration; Regex always sees the full candidate text. A
  regex-only query in Smart must have the same ordering as explicit Regex.
  Invalid or incomplete expressions are errors, never silently fuzzy.
- Apply typo correction to ordinary terms individually, including prefixes
  of alphabetic words. Numeric, glob, anchor, path and Regex clauses
  remain obligatory and uncorrected. Short queries use conservative bounds.
- Optional diacritic-insensitive literal matching defaults on in Smart;
  exact spelling retains precedence. Unicode canonical decomposition and
  common stroked European letters; never change the displayed strings.
  TOML: `ignore_diacritics = true`. Regex and explicit literal modes stay
  independent of this preference.
- Optimize bounded edit checks (fast zero/one-edit, shared band for two-edit
  prefixes); per-clause necessary-condition signatures must never reject a
  valid candidate. Verify cached vs exhaustive equality on edits and mode
  changes. Benchmark speed and quality before claiming improvement.
- Tutorial and tester describe mixed Regex, accent correction and typo
  evidence. The apps consume the one shared syntax after engine integration.


## Native comparison and incremental feedback

- Adaptive Case is the default in all profiles. Ordinary query terms match
  case-insensitively; accidental uppercase must not suppress a valid
  candidate. Lowercase spelling preference is a tie breaker after text
  quality and profile context, never a penalty that demotes a more
  relevant result. Explicit uppercase can add a small ranking penalty.
  Explicit case = "smart" retains the strict uppercase policy. Explicit Regex and each inline regex clause
  retain independent Smart Case by default; regex flags override it.
- Test Lab compares every interactive query automatically with native fzf
  and fdfind/fd, using exactly the raw query and same candidate snapshot.
  No shell or user interaction. For unambiguous literal suffixes, log
  additional separately named equivalent fzf suffix and fd glob runs;
  never mix these with the raw-query results.
  Missing programs, native syntax errors, timeouts, cancellations and
  unrepresentable names must be distinct from zero results.
- fzf consumes the NUL-delimited snapshot; fd searches a private, disposable
  empty-file mirror of the snapshot with its native basename Regex behavior.
  No original file contents are copied or re-read. Reject a mirror that
  cannot represent all candidate names; never silently alter or omit them.
  Implicit parent directories are not extra candidates. Report mirror setup
  separately from search; only one mirror per snapshot. Delete on normal exit.
- Every run logs native versions, raw syntax, count, first output and
  wall-clock time, top results, known target positions and status. fd is
  unranked; its output positions are not relevance ranks. Concurrent CLI
  timing includes process and pipe costs and CPU contention. Do not equate
  it with isolated in-memory algorithm timing or real filesystem traversal.
- Standard Smart scenarios also run the original Selio matcher baseline.
  Other explicit standard modes need not rerun identical native queries.
- Smart progressive evaluation returns provisional high-confidence results
  before expensive correction within each bounded batch. Cancel promptly on query change. Do not
  present provisional counts as complete; verify final results against
  the synchronous engine. Preserve result semantics and original evidence.
- Keep the comparison harness in test-lab only. Do not make Selio or Edutor
  depend on fzf/fd or require either binary to run normally.

## Prepared execution and latency

- Prefer lossless filters and reuse of normalized data to lowering relevance.
  Strict dotted substrings remain whole-path substrings, not automatically
  suffixes: .tar also matches .tar.gz; *.tar and .tar$ remain suffix patterns.
- Keep optional indexes and per-query typo memoization bounded. Falling back
  from an index must preserve membership, scores, counts and evidence.
  Compare full and indexed results, including edits, case, Unicode,
  compound extensions, query broadening and cancellation.
- Measure index preparation cost and approximate retained index bytes,
  first provisional result latency and complete search latency separately.
- Smart Selector prefers shorter labels on equal text scores; do not
  override completion priority/frequency, filesystem proximity, explicit
  natural/input sorting or pure regex ordering.

## Repeated path components and progressive latency

- Reuse exact scalar results (including failed probes) for repeated parent
  strings and path components during a single Smart execution. Multi-term
  and per-term scoring may reuse these values under the same case/profile/
  quality policy. Preserve original scoring precedence and evidence.
- Bound transient memo key payload, entry counts and key length; correctness
  must not depend on fitting into the cache. Avoid normal memoization for
  single short terms. Evaluate hard constraints first and selective longer
  terms before equally expensive shorter terms.
- Progressive evaluation uses bounded batches (initially 4096 candidates)
  so a correction-only hit need not wait for a whole-corpus first pass.
  Provisional rankings may change; each candidate contributes exactly once
  to complete counts and final ordering. The batch size is not a public
  semantic requirement.
- Extend optional default technical exclusions with Python installed
  dependencies (site-packages, dist-packages), language/tool caches,
  test environments and notebook checkpoints. All are exact directory
  names, individually reversible; do not blanket-exclude arbitrary names
  such as envs, source, lib, registry or build. This changes discovered
  candidate sets, not matcher semantics.

## Completion case recovery and adaptive parallel ranking

- All profiles default to Adaptive Case. Candidate eligibility is unchanged
  by casing; use a cheap spelling preference, not a second full matcher.
  A case-inconsistent exact hit must not automatically hide a consistent
  prefix. Distinguish correction in results, preserve the original token,
  and let the host insert it only on explicit acceptance. Explicit regex
  and inline regex clauses preserve their own matching semantics. No
  automatic rewriting of source text.
- The TOML completion.case option overrides case for the completion profile
  only; search.threads controls prepared Smart ranking. 0 automatic, 1
  serial, 2–8 upper bound. Default automatic selection follows the
  filtered candidate count and available cores and keeps small/single-core
  workloads serial. No required extra dependency.
- Parallel workers rank disjoint sets under the identical comparator and
  merge their local top-k and exact full counts. Progressive snapshots are
  serialized to the host; cancellation stops all workers. Original
  indices, evidence, duplicate spellings, deterministic final ranking,
  counts and source ordering must agree with the serial engine.
- Optimize rank-only paths by retaining original depth/leaf information
  and avoiding work on provably noncompetitive top-k candidates. Bypass
  parent memoization when shallow strings are cheaper to scan. Do not
  change membership or ranking as a side effect of an execution
  optimization. Semantic policy changes must be explicitly tested and documented.

Prepared completion snapshots may carry immutable provider priority and
frequency per original candidate. Indexed and parallel merging must use
the same metadata as direct streaming; no changes to provider discovery or
word identity. Refresh the snapshot on buffer/project revision.


## Foundation stabilization and adoption gate (2026-12-30)

- Keep matching, search, filesystem, words and catalog independently
  consumable; no frontend, application, LSP or global state in the core.
  Selio and Edutor pin a validated revision, and may update independently.
- Independent oracles for hard predicates must measure false positives and
  false negatives, not only a selected target's position. Test complete
  match counts, including results outside top-k, corpus-size invariance,
  Unicode, cancellation, mixed-case input, edits/backtracking, and
  progressive/serial/parallel equality.
- Interactive lab distinguishes full count, returned limit and visible list.
  Logs retain first 50 annotated results; current filesystem view defaults
  to up to 10000 rows (TOML limit can override), virtualized and with lazy
  evidence outside the reported top 50. Report presentation time separately.
  Pure suffix glob and anchor use an independently implemented leaf suffix
  count on the exact candidate snapshot. A count mismatch blocks adoption.
- Optimize rank-only paths first; combine evidence/diagnostics in a single
  explanation pass for displayed hits. Keep caches only where comparative
  timings justify them. Report both unprepared and prepared search and
  compare identical semantic policies before claiming a speed improvement.
- Benchmark ordinary inputs and held-out examples not used to tune ranking,
  including broad/ambiguous queries and negative cases. Compare raw UX and
  equivalent semantics separately; do not rank fd as a relevance engine.
  Evaluate mature alternative fuzzy matchers (e.g. nucleo-matcher) in an
  isolated experiment before adding a dependency or replacing matching.
- Edutor's lexical completion works without LSP through words sources
  (current/open buffers, project, dictionary) and search ranking. Language
  keywords and snippets can be supplied by an independent language provider;
  lexical suggestions are not semantic parsing, type/member resolution,
  syntax checking or syntax highlighting. Those belong to independent
  language/syntax components, optionally backed by a parser or LSP.
  Do not couple them to the general search algorithm. Buffer revisions and
  cancellation keep suggestions current; the editor owns insertion.
- No claim of superiority over fzf/fd/legacy or production readiness until
  equivalent benchmark and held-out quality gates pass on supported hosts.

### Ranking foundation: separator recovery and bounded result pages

- Smart treats adjacent letters/digits joined by underscores, hyphens or
  spaces as a possible spelling variant (e.g. my_share, my-share, myshare).
  Literal matches in a leaf or parent retain priority over separator
  recovery even with root proximity weighting. Separator recovery ranks
  before typo correction at the same case preference; the correction does
  not cross path or dot boundaries and never changes regex, wildcard or anchor semantics.
  Original labels and evidence are retained.
- Smart must not accept a standalone unrelated word solely by deleting
  two leading characters (myshare -> share). Explicit Typo retains its
  ordinary edit-distance budget. Preserve valid single-edit corrections.
- Eliminate redundant work for a pure literal leaf suffix after a
  lossless prefilter. Retain the same comparator, exact match count and
  original case preference. Natural numeric/Unicode order must not change.
- A per-page limit is a memory/presentation bound, not a result-set cap.
  A prepared immutable corpus supports exclusive cursor paging with the
  same query, ranking and corpus revision. The test lab exposes subsequent
  pages and records their global positions; changing the query/source
  starts again at the first page. Paging must not accumulate unbounded
  heaps. Later pages may rescan the candidate subset.
- Recent files and their history are owned by Edutor as a separate
  command; no shared recent-file policy or Selio feature is required.

### Repeatable real-home regression suite

The test lab must replay previously completed interactive file and directory
queries using the current home directory and the same prepared search
provider, without a GUI. Private query manifests and reports remain outside
the repository. Deduplicate identical category/mode/query/scan-scope tuples,
preserve original spelling and punctuation, and use the latest historical
observation for comparison. Scan and prepare each requested scope once.
Record per-query total, ranked evidence, timings, native fzf/fd comparison
when available, historical deltas, independent suffix checks and scan
completeness. Append each result to a report in Downloads (Pobrane on Linux)
so completed results survive interruption. Historical rank or count changes
are review signals, not proof of regressions when the live filesystem or
matching policy changes. Provide an engine-only run for quick iterations.

### Conservative corrections and broad-query performance

- Smart corrections need lexical evidence; preserve ordinary single-edit
  corrections and credible two-edit variants (Hanover/Hannover from
  hanower), but avoid unrelated two-edit prefixes such as handler and
  answer. Explicit Typo preserves the full selected distance budget.
- In filesystem profiles, Smart can repair an alphabetic filename stem
  immediately preceding a literal dotted fragment (nummpy.html ->
  numpy.html). The dotted fragment is mandatory and unanchored, so
  numpy.html.bak remains eligible. Wildcards, anchors, bare dot fragments,
  explicit Regex, and explicit non-Smart modes keep their own semantics.
- Reuse already calculated ordinary-clause scores during correction;
  bounded, execution-local evidence is preferable to another cache.
  Broad pure-regex queries must not pay Smart scoring or case folding
  overhead. Keep the existing comparator and match count, including
  cursor pages, parallel execution, cancellation, and progressive preview.
- Regression tests must verify scalar/prepared/progressive equality and
  independent regex membership/order. Repeat the home replay and fixed
  quality benchmark before approving integration. Timings on one host
  are not proof of superiority on every dataset or platform.
