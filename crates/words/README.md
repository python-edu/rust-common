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

## Source information (words 0.1.1)

- After matching/ranking and limiting the result list, call
  `index.source_info(&word.value)` for each displayed word (exact original spelling).
- Returns `Option<SourceInfo<'_>>`: best_source_id (borrowed &str), kind,
  frequency in this source, other_sources (distinct IDs excluding the winner).
- Select by priority, then descending per-source frequency, then smallest ID
  in Rust string order. Unknown word: None.
- No new storage or files opened; reads existing source and aggregate maps.
  Worst case one pass over sources per displayed word. Existing API unchanged.
- Query the index corresponding to the ranked results; copy the ID if the
  host must keep it beyond that borrow. Host maps IDs to display names.
