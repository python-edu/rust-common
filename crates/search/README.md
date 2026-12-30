# rust-common-search

A provisional candidate search engine. It compiles queries once and searches
borrowed strings from any host, retaining bounded top-ranked results and an
exact match count. Cancellation is checked between candidates.

Use typed Settings directly, or the default optional TOML feature to read a
simple [search] section. See ../../examples/search.toml. The host supplies
TOML text, not a path. Missing keys retain defaults, unknown fields and modes
report errors. A profile changes defaults; named options override them.

Current modes: smart (default), exact, prefix, ranked substring, path terms
(AND), and basic fuzzy. The initial planner selects direct sort for a known
small stream (up to 256 candidates), otherwise bounded top-k. Both return
identical results; strategy = "top-k" can force the heap.
Current profiles: selector, files, directories, completion. Completion works with any
candidate words supplied by the editor; this is not yet a word index or a
complete Edutor completion provider. Refined fuzzy scoring, typo tolerance, indexing,
multi-field ranking, incremental results and concurrency are planned rather
than exposed as working features.


Smart supports strict simple patterns: `*.py`, `name*.py`, `^name`,
`name$`, `^name$`. A star matches zero or more characters. Glob patterns
are anchored to a whole field, ^/$ alone anchor prefix/suffix. In the files
profile match the final name unless the pattern contains a path separator,
in which case match the entire path (star can span separators there).
Whitespace-separated clauses are ANDed, including wildcard and free-text terms.
Quoted phrases and full regex are not implemented; a separate standard Regex
mode is planned. In Smart, bare .py is a literal substring (including
main.pyc and main.py.bak), not a suffix constraint. *.py and .py$ are
strict leaf suffixes; *.py* finds a literal substring in a leaf. Likewise
.tar matches .tar.gz, .tar.zst and .tar.txt. Dots are not regex wildcards
in Smart. Unanchored path-profile terms may match the parent path too.
Use an explicit literal mode to search for literal * or anchors.
Smart/fuzzy multi-term queries match independently across full paths.


Path components ending in / can match a directory name with internal skipped
characters, within a single component, e.g. 22education/ -> 22_education.
Adjacent slash-separated components match in order. Numeric directory
suffixes remain contiguous. In the directories profile the final component
is itself a directory. Completion accepts optional source priority and
frequency metadata for rank ties; literal matching and legacy adapters keep
their existing behavior.
