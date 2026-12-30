# rust-common-matching

Two explicit compatibility policies for text matching, highlighting and
natural ordering:

- `contiguous::{rank, ranges, natural_cmp}`: case-insensitive contiguous
  selector queries and grapheme-aligned highlighting.
- `path_terms::{match_rank, match_ranges, natural_cmp}`: whitespace-separated
  path/name queries with explicit case sensitivity and historical ranking.

The provisional smart module adds a hybrid rank and explicit greedy fuzzy
matching; legacy APIs and highlight policies remain unchanged.

Both comparator implementations compare numeric runs without integer
conversion. All returned highlight ranges are original UTF-8 byte offsets.

The API is provisional during integration. No GUI, operating-system or
configuration dependencies. Run `cargo test --locked --workspace` after
generating the workspace lockfile.
