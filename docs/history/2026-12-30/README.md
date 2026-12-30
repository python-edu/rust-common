# Rust Common

Independent reusable Rust libraries for Selio, Edutor
and potentially other applications.

## Initial scope

- Matching, ranking, highlighting and natural sorting.
- High-performance, configurable candidate search.
- Initial bounded filesystem discovery; later indexing and path completion.
- Initial lexical index for buffer/project word providers without LSP.

## Principles

See DEVELOPMENT-PRINCIPLES.md, REQUIREMENTS.md and ARCHITECTURE.md.
Configuration examples: examples/search.toml.
Performance measurement: BENCHMARKS.md.

## Status

Initial implementation. Smart (default), exact, prefix, substring, AND-term
and basic fuzzy modes, compiled queries, bounded adaptive execution and optional
TOML parser are implemented in source. Native tests and benchmarks are pending;
optimal fuzzy scoring, typo tolerance, structured fields, persistent filesystem indexing and live editor integration
are not implemented.
No stable public API yet.


## Interactive testing

The independent test-lab application provides a minimal native GUI over the
real search crate. Run `just lab` after resolving the optional GUI dependencies.
See test-lab/README.md for datasets, reports and current limitations.


### Reference catalogs and ranking

`rust-common-catalog` supplies independent curated command and extension
data (Linux, Windows, macOS), not installed-program discovery.
The search engine supports a separate Regex mode and a root-relative
proximity weight in ranked Smart/Fuzzy searches (see `examples/search.toml`).
The test lab offers full catalogs or synthetic stress data.

See [beginner search tutorial](docs/SEARCH-TUTORIAL.md) for practical usage.
It is the canonical shared chapter to include in Selio and Edutor when
integrating this engine.

### Replay real home-directory queries

Place the private `rust-common-home-cases.json` manifest in the default
report directory (Linux: `~/Pobrane`; Windows: Downloads). Run
`just lab-home` to replay the same file/directory queries, automatically
including native fzf/fd comparisons. For a faster engine-only iteration use
`just lab-home-fast`. The current home directory is detected automatically;
no files are opened for content. The append-only `search-home-replay-*.jsonl`
report contains the current ranked results and the historical comparison.
Keep the manifest and reports outside Git because they can contain personal
search strings and path names.
