# rust-common-words

First standalone lexical word index, no editor, OS, filesystem, search or LSP
dependency. Hosts supply document ID, kind, monotonically increasing revision
and UTF-8 content. Replacing a source replaces its words and stale updates
are ignored. Use the same ID for an unsaved buffer and the disk copy; the
higher buffer revision replaces disk words. A snapshot deduplicates exact
spellings and retains source priority, occurrence count and source count.

Current tokenizer accepts Unicode letters/numbers, underscores and common
combining marks, preserves case, ignores purely numeric and digit-leading
tokens and limits token length. Language-specific tokenization, Unicode
normalization, proximity, efficient incremental aggregate maintenance and
persistent indexing are future work. Search rank remains in the search
crate; source priority and frequency break matching-rank ties in Completion.
