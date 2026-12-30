//! Dopasowanie ciągłe bez rozróżniania wielkości liter. Zawiera historyczną kolejność trafień i podświetlenia na granicach grafemów.
use crate::{compare_runs, literal, push_range};
use std::{cmp::Ordering, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

/// Dopasowuje query do value bez rozróżniania wielkości liter. Zwraca 0 dla dokładnego/pustego, 1 dla prefiksu, 2 dla fragmentu lub None.
pub fn rank(value: &str, query: &str) -> Option<u8> {
    literal::Query::new(query, false, literal::Mode::Substring).rank(value)
}

/// Zwraca scalone przedziały bajtów oryginalnego value, na pełnych grafemach, dla niepokrywających się dopasowań query bez rozróżniania wielkości liter. Pusta lista oznacza brak zakresów.
pub fn ranges(value: &str, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let lower = value.to_lowercase();
    let query = query.to_lowercase();
    let hits: Vec<_> = lower
        .match_indices(&query)
        .map(|(start, hit)| start..start + hit.len())
        .collect();
    if hits.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut offset = 0;
    for (start, grapheme) in value.grapheme_indices(true) {
        let end = offset + grapheme.to_lowercase().len();
        if hits.iter().any(|hit| hit.start < end && offset < hit.end) {
            push_range(&mut result, start..start + grapheme.len());
        }
        offset = end;
    }
    result
}

/// Porównuje a i b bez rozróżniania wielkości liter i numerycznie dla ciągów cyfr ASCII. Krótszy zapis tej samej liczby rozstrzyga remis; równoważne wielkością liter napisy mogą zwrócić Equal.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    if a.is_ascii()&&b.is_ascii(){return crate::compare_runs_case(a,b,true,true);}
    compare_runs(&a.to_lowercase(), &b.to_lowercase(), true)
}
