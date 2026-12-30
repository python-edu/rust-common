# Rust Common architecture

```text
               Selio                  Edutor
                   \                  /
                  host / application adapters
                         |
                +--------+--------+
                |                 |
         rust-common-search    candidate providers
         query, planner, rank   filesystem / word index / others
                |
         rust-common-matching
         literal, path terms, scoring, byte ranges
```

Search receives data and policies; it does not enumerate operating system
resources, open files, read passwords, or edit documents. Candidate providers
discover and update their own sources, and the host controls scope, memory
budgets and lifecycle. The initial filesystem library handles bounded discovery; future extensions
cover metadata filtering and location indexing. A future word index handles
lexical tokens, source identity, counts and revisions. It supplies words from
buffers and project files to search; it does not implement a language server.

## Initial working boundary

- matching: policy-specific query compilation, hybrid/fuzzy matching and per-candidate rank,
  matching ranges and natural order. Public compatibility functions preserve
  old application's signatures. Both policies use common ranking primitives,
  range merging and numeric comparison. No OS, UI, config or I/O.
- search: typed settings, compiled literal, AND, fuzzy or hybrid query, streamed borrowed
  strings, bounded direct sort or heap, exact count, deterministic ties and cancellation
  between candidates. Optional TOML parsing without file I/O. Tests exercise
  ordinary words as candidates.
- Search currently accepts single string values and input ordinals; future
  structured fields, stable candidate identities, source-aware ranking,
  incremental/parallel execution and caches require a separate measured
  design step. No indexing or background workers are created by this code.

Existing Unicode behavior (including context-sensitive casing differences)
and historical path-term scoring are retained for compatibility. Changes
require explicit tests and approval. The optional TOML parser is in search,
not matching. Host settings adapters translate application configuration to
typed Settings; parse/validate before replacing active settings.

Dependencies flow inward. A provider may invoke search but search does not
depend on an application's provider. Future filesystem/word-index crates
must not import Selio, Edutor or their configuration. Use local path
dependencies only in experimental worktrees; pin an accessible revision
before merging. Edutor's public build must not require private-only code.

## Modular adaptive design

One Cargo workspace, independently consumable crates: matching (no provider or
I/O dependency), search (depends on matching and optionally TOML), filesystem (initial discovery)
and words (initial lexical source index). Provider APIs must avoid application-specific ownership.
The initial planner in search chooses between direct and top-k based on the
iterator's size hint. Future planning will also consume provider estimates
of volume, index state, update rate and resource costs. Provider-specific
index construction remains outside matching and search.

Smart matching is the default in library presets. The files profile prefers
the final path component, then the path; other initial profiles rank whole
candidate words/text. Exact/prefix/boundary/substring precede multi-term or
greedy fuzzy matches. Smart fuzzy accepts multiple terms, each non-structural fuzzy term
requiring at least three scalars; explicit fuzzy can use short queries. These are provisional quality
policies, not claims of optimality. Legacy applications initially retain
their explicit compatibility policies before adopting smart.

## Dependency and test policy

The Unicode crate is pinned to the current version locked by both apps.
The optional TOML parser uses the version already locked by Selio. No additional benchmarking framework or third-party filesystem dependency
is introduced; root discovery uses standard facilities and narrow OS adapters. Independent default and no-TOML tests,
release baseline and native integration tests are required before adoption.


## Search test lab

The root test-lab crate references search; no production library depends on
it. Core dataset generation, report serialization and search invocation
can be tested without GUI features. Native GUI-only dependencies are optional.
The UI sends versioned requests to a worker, which caches one immutable
synthetic corpus and cancels superseded queries; results from obsolete
requests can be logged but cannot replace the active results. Synthetic datasets do not scan any real
filesystem or editor buffers. A separate opt-in source uses the filesystem crate. The lab records exact execution
settings and engine source fingerprint for reproducible evaluation.


The smart policy also handles strict simple wildcard/anchor patterns without
using a regular expression engine. For multi-term fuzzy search the compiled
query requires each member independently across the whole candidate,
including parent path components; structural path terms remain literal.
File-profile smart/fuzzy rank ties prefer natural leaf order. The headless
test-lab auto binary runs fixed scenarios through the same engine and report
code as the GUI.


The first filesystem crate uses standard-library discovery and platform root
enumeration; it supplies bounded relative path snapshots without importing
search or UI. The test lab owns source selection, cache revision and session
journal. Real scan cancellation is separate from query cancellation so typing
during discovery does not repeatedly restart the same scan. Source changes
and explicit refresh invalidate the cache. Automatic JSONL logging is a
lab responsibility, not a library responsibility.


The words crate is text-only and accepts versioned source snapshots; filesystem
provides a narrower allowlisted project discovery policy independently.
The lab reads bounded UTF-8 project files only after explicit selection
and passes them to words. Search accepts optional candidate metadata;
completion rank ties use source priority then frequency, then natural order.
Synthetic completion uses real lexical token collection over simulated sources.
Actual editor buffers, replacement ranges and undo transactions remain Edutor's
responsibility and are not integrated yet.


The test-lab's fixed dictionary assets are independent of production crates
and come with source notices. The lab selects a deterministic prefix of a
stable mixed corpus, or its full vocabulary, and passes dictionary entries
as a separate word-index source. The directory chooser is a lightweight
lab-only UI with a single directory-listing worker, independent of the
recursive discovery worker.

### Match evidence

`rust-common-search::Query::match_ranges` delegates to compiled matching
policies. Smart/Fuzzy, patterns, path components and multi-term matching
share the ranking path with an optional trace. Literal mode uses its
accepted literal occurrence. Evidence is normalized to original UTF-8
grapheme boundaries by the matching crate. Hosts choose their own colors
and request evidence only for visible or otherwise selected hits; ranking
and the bounded result heap do not store evidence. Test Lab logs selected
ranges after timed search samples, not as part of search timing.

### Quality and reusable candidate corpus

The matching crate owns the bounded window policy and evidence; the search
crate selects quality from the whole corpus size in Query::for_size.
Query::new uses balanced quality by default when the size is unknown.
The execution planner remains independent of scoring. CandidateCorpus owns
immutable strings, 64-bit necessary-character signatures, and a single
reusable necessary-condition index. Prefix/suffix/character constraints are
only a superset filter. A plain dotted term never supplies a hard suffix;
only explicit glob or anchor syntax does. Removing a suffix constraint
must broaden the filter, not reuse its potentially incomplete subset. A weaker or incompatible query restarts from the
whole corpus; a stronger one may refine the previous filter. All ranking
and original candidate indices are preserved. No result or metadata is
silently discarded. Completion metadata continues through search_candidates.

Filesystem exclusions are owned by ScanOptions, independently of search.
The optional default-on toml feature parses the independent [filesystem]
section using the already pinned toml_edit dependency. Hosts can opt out of
that feature when supplying ScanOptions directly. scan uses the recommended
default exclusions; ScanOptions::all enables technical directories without
disabling mandatory safety boundaries. The project word provider keeps its
separate discovery policy.


## Catalog and rank metadata

The new `rust-common-catalog` crate is dependency-free and independent of
matching, search, providers and applications. It exposes typed static reference
entries; the lab consumes them as candidate data. Hosts discover installed
commands independently and may choose whether to combine with reference data.
The search crate computes root-relative proximity only in rank-sorted
Smart/Fuzzy filesystem profiles, preserves raw matching scores, and publishes
depth plus effective rank for diagnostics. Regex compilation belongs to matching;
search skips the character mask for Regex to preserve alternation semantics.

### Prepared Smart execution

CandidateCorpus retains original strings and IDs, plus reusable lowercase
spellings and shallow-first iteration order. ASCII lowercase strings reuse
their original storage; additional lowercase payload is capped at 64 MiB,
after which lowercasing is performed on demand. A corpus of at least 1024
items may hold inverted posting lists for literal dot + two ASCII
alphanumeric characters, capped at 32 MiB of posting capacity. If the
cap is exceeded, discard the optional posting index rather than truncate it.
Strict dotted literals, globs and anchors can use these necessary
conditions, never fuzzy words or regular expressions. Removing a
constraint always broadens the candidate set as required.

Smart shares one folded spelling across normal matching, accent matching
and correction. Strict dotted substring conditions run before fuzzy work.
At larger execution sizes, correction memoizes bounded ASCII prefix
distances and repeated parent-path scores per query (at most eight term
caches, 8192 word entries and 4096 parent entries each). No cache is shared
between queries. Original strings still determine CamelCase and evidence.
Shallow-first traversal affects previews only; final results keep their
original candidate indices, counts and comparator. For nonempty non-regex-only
Smart Selector searches, shorter labels break otherwise equal relevance
scores before natural order. Completion metadata and filesystem ranking are
unchanged. Index construction is cancellable.

### Query-local path memoization and bounded progressive batches

Smart score-only normal matching reuses exact parent literal/numeric scores,
parent fuzzy scores, component fuzzy scores and coherent-parent scores.
The hybrid query shares normal memo tables between its whole-path normal
matcher and individual plain clauses; all have identical case and quality
policy. Evidence uses the scalar path, never cached byte offsets from a
different spelling. The coherent-parent memo belongs to the single complete
multi-term query. Eight term tables maximum, with 1 MiB key payload each for
literal and fuzzy parents and 512 KiB for fuzzy components (16384/16384/8192
entries respectively); the coherent table allows 1 MiB and 16384 entries.
Long keys (>512 bytes) or full tables fall back to computing. These limits
exclude HashMap overhead and existing typo caches. All caches die after the
execution and never narrow a subsequent query. Single short terms skip the
normal memo; leaf literal hits skip parent memo lookups.

Progressive search handles at most 4096 candidates per batch, collecting
normal hits before resolving the deferred hits in that batch. The final
heap accumulates only final per-candidate scores, with monotonic provisional
counts. Results in the first few batches are not a complete ranking.

### Adaptive Case and parallel execution

Adaptive Case is the default in all profiles. Raw text scores remain
case-insensitive; a lightweight literal spelling / requested uppercase
check computes a three-point mismatch cost without recompiling or running
a second matcher. Only explicit uppercase adds that cost to effective rank.
For lowercase queries it is a tie breaker after text quality and context
(e.g. compact labels, path proximity and completion source priority).
Hit.case_penalty exposes this preference (a heuristic, not a
case-sensitive alignment proof). Hit.value and evidence
preserve original spelling. Each inline regex clause independently uses
Smart Case unless an explicit sensitive/insensitive policy is selected.
The configuration is read from search.case or completion.case (latter
overrides only Completion). case = "smart" is the previous strict uppercase
policy. The default Adaptive quality resolves to Balanced at every size;
only execution adapts. Explicit Broad and Strict remain available.

CandidateCorpus precomputes compact u16 depths (exact overflow fallback)
and stores a complete filter snapshot in Arc<Vec<usize>>, replacing
RefCell with Mutex. Release the filter lock before ranking. No application
or parallel worker mutates the immutable candidate data.
Prepared Smart ranking can partition a complete necessary filter into
disjoint slices and use scoped standard-library threads, each with its
own bounded heap and memo caches. Automatic workers: serial below 100000
considered candidates or fewer than four logical cores, otherwise up to
four, at most half available logical cores and about 50000 candidates per
worker. Explicit 2–8 settings allow smaller slices but cap workers to
available work (at least about 2048 candidates per worker); threads=1
disables parallel ranking. Prepared snapshots can retain provider priority/frequency metadata for
completion; streaming arbitrary iterators remain serial in this iteration. Individual worker snapshots are merged
on the calling thread, at most about every 50 ms after first publication.
Final merge uses original global indices and the identical rank comparator.
Memo memory is per worker; limits bound each cache but aggregate memory
can grow with worker count. No background worker is left after return.

Top-k rejection uses an admissible lower bound (raw text rank, or global
index for Input ordering). It never drops a match from total counts.


### Stabilization boundaries

The optional parent matching memo is used only on prepared corpora; raw
streams avoid it, retaining bounded typo memoization where applicable.
Both execution paths use the same necessary-condition signature when
appropriate. Explanation combines matching spans and correction diagnostics
on demand, not in the candidate hot loop. The interactive test view
virtualizes its retained top-k, annotating only reported or visible rows.
The report remains bounded. A separate suffix oracle checks raw candidate
names; it is not part of production matching.

Edutor consumes the independent word source index and shared ranking.
Language-specific keyword or snippet providers can add candidates without
LSP; parsing, syntax analysis/highlighting and editor insertion are not
the responsibility of matching/search. There is no dependency from
matching to words or to an application.


The words index incrementally maintains merged frequencies and source-kind
counts as one source is replaced or removed, so a buffer edit does not
re-merge every project document. Its borrowed words() iterator avoids
copies when ownership is unnecessary. The owned snapshot remains available;
it still copies distinct spellings and prepared search needs a new revision.
This tradeoff holds an extra aggregate record per distinct spelling.

## Production library adoption

| Crate | Edutor | Selio |
| --- | --- | --- |
| matching | matching names, words, commands | matching names, applications, commands |
| search | ranked lists, completion queries | ranked selectors and file/directory results |
| filesystem | project and file discovery | file/directory discovery |
| words | lexical index of buffers and project files | not required |
| catalog | not required initially | command and extension metadata |

The test lab remains a development-only crate. Edutor owns its recent-file
command and history. Applications own UI, filtering scope and actions.
The prepared search API exposes cursor paging for a fixed corpus/query; it
reuses lossless filters and the existing total comparator, not an
unbounded list of ranked hits.

### Broad predicates and correction reuse

The matching crate keeps a fixed array of at most eight evaluated
ordinary path-clause scores in the first-pass deferred state. The
correction phase can reuse those values, including evaluated misses.
This is not a shared or long-lived cache. A filename correction reuses
the existing bounded edit-distance algorithm on an alphabetic stem and
requires its adjacent dotted fragment literally.

The search crate treats regex-only queries as compiled predicates with
zero text rank; workers clone the compiled regex handles, skip Smart
scoring, and periodically select a bounded top-k batch with the existing
total comparator. Parallel workers return sorted local pages; the
coordinator merges them with one heap entry per worker. The comparator,
exact count, and page continuation remain independent of strategy.
