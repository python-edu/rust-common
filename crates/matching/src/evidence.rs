//! Evidence is collected on demand, after ranking, in original UTF-8 bytes.
use crate::{occurrences, push_range, rank_folded};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) type Trace<'a> = Option<&'a mut Vec<Range<usize>>>;

pub(crate) fn record(trace: &mut Trace<'_>, range: Range<usize>) {
    if !range.is_empty() {
        if let Some(spans) = trace.as_deref_mut() { spans.push(range); }
    }
}

pub(crate) fn literal(query: &str, value: &str, boundary: bool, offset: usize, trace: &mut Trace<'_>) -> Option<u8> {
    let rank = rank_folded(query, value, boundary)?;
    if trace.is_some() && !query.is_empty() {
        let start = if rank <= 1 { 0 }
            else if boundary && rank == 2 {
                occurrences(value, query).find(|&i| value[..i].chars().next_back().is_some_and(|c| !c.is_alphanumeric()))?
            } else { value.find(query)? };
        record(trace, offset + start..offset + start + query.len());
    }
    Some(rank)
}

// Lowercasing can expand a scalar (e.g. İ). Account for the byte length
// of each original grapheme; contextual sigma changes spelling, not length.
pub(crate) fn original(value: &str, sensitive: bool, mut spans: Vec<Range<usize>>) -> Vec<Range<usize>> {
    if spans.is_empty() { return spans; }
    spans.sort_by_key(|r| (r.start, r.end));
    let mut folded_offset = 0;
    let mut merged = Vec::new();
    let mut first = 0;
    for (start, grapheme) in value.grapheme_indices(true) {
        let len = if sensitive { grapheme.len() } else { grapheme.chars().flat_map(char::to_lowercase).map(char::len_utf8).sum() };
        let end = folded_offset + len;
        while first < spans.len() && spans[first].end <= folded_offset { first += 1; }
        if first < spans.len() && spans[first].start < end {
            push_range(&mut merged, start..start + grapheme.len());
        }
        folded_offset = end;
    }
    merged
}
