//! Dopasowanie wszystkich członów tekstowych z preferencją granic słów i nazw ścieżek.
use crate::{compare_runs, fold, occurrences, push_range, rank_folded, evidence};
use std::{cmp::Ordering, ops::Range};

/// Wielokrotnego użytku zapytanie AND z członami dosłownymi, przygotowane do porównania nazw i ścieżek.
pub struct Query {
    terms: Vec<String>,
    case_sensitive: bool,
}

impl Query {
    /// Tworzy Query z query i case_sensitive; dzieli zapytanie po białych znakach, normalizuje i porządkuje człony.
    pub fn new(query: &str, case_sensitive: bool) -> Self {
        let mut terms: Vec<_> = query.split_whitespace()
            .map(|term| fold(term, case_sensitive).into_owned()).collect();
        // Sort once; lexical order breaks equal-length ties.
        terms.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        Self { terms, case_sensitive }
    }

    /// Zwraca ocenę candidate (mniej = lepiej) lub None. Uwzględnia granice słów, odrębne wystąpienia i nazwę końcowego składnika. Pusty wzorzec daje 0.
    pub fn rank(&self, candidate: &str) -> Option<u8> {
        if self.terms.is_empty() { return Some(0); }
        let folded = fold(candidate, self.case_sensitive);
        self.rank_with(&folded, &mut None)
    }

    /// Zwraca wybrany dowód dopasowania na oryginalnym candidate jako przedziały bajtów UTF-8 lub None.
    pub fn match_ranges(&self, candidate: &str) -> Option<Vec<Range<usize>>> {
        let folded = fold(candidate, self.case_sensitive);
        let mut spans = Vec::new();
        self.rank_with(&folded, &mut Some(&mut spans))?;
        Some(evidence::original(candidate, self.case_sensitive, spans))
    }

    pub(crate) fn rank_with(&self, candidate: &str, trace: &mut evidence::Trace<'_>) -> Option<u8> {
        if self.terms.is_empty() { return Some(0); }
        let rank = self.terms.iter().try_fold(0_u8, |rank, term| {
            rank_folded(term, candidate, true).map(|next| rank.max(next))
        })?;
        if self.terms.len() < 2 {
            if trace.is_some() { evidence::literal(&self.terms[0], candidate, true, 0, trace)?; }
            return Some(rank);
        }
        let leaf = candidate.rsplit(['/', '\\']).next().unwrap_or(candidate);
        let mut used = Vec::<Range<usize>>::new();
        for term in &self.terms {
            if let Some(start) = occurrences(candidate, term).find(|&i| {
                used.iter().all(|r| i + term.len() <= r.start || i >= r.end)
            }) {
                used.push(start..start + term.len());
            } else {
                if trace.is_some() { for term in &self.terms { evidence::literal(term, candidate, true, 0, trace)?; } }
                return Some(rank + 8);
            }
        }
        if let Some(spans) = trace.as_deref_mut() { spans.extend(used); }
        Some(rank + if self.terms.iter().any(|t| leaf.contains(t.as_str())) { 0 } else { 4 })
    }
}

/// Jednorazowy odpowiednik Query::new(query, case_sensitive).rank(candidate); zwraca ocenę lub None. Przy dużej liście kompiluj Query raz.
pub fn match_rank(query: &str, candidate: &str, case_sensitive: bool) -> Option<u8> {
    Query::new(query, case_sensitive).rank(candidate)
}

/// Historyczne API zakresów poszczególnych członów query w candidate, także nakładających się, po scaleniu. Granice znaków skalarnych UTF-8; nie gwarantuje dopasowania wszystkich członów. Dla dowodu trafienia użyj Query::match_ranges.
pub fn match_ranges(query: &str, candidate: &str, case_sensitive: bool) -> Vec<Range<usize>> {
    let mut folded = String::new();
    let mut positions = Vec::new();
    for (start, ch) in candidate.char_indices() {
        let part = if case_sensitive { ch.to_string() } else { ch.to_lowercase().collect() };
        positions.extend(std::iter::repeat((start, start + ch.len_utf8())).take(part.len()));
        folded.push_str(&part);
    }
    let mut ranges = Vec::new();
    for term in query.split_whitespace() {
        let term = fold(term, case_sensitive);
        for start in occurrences(&folded, term.as_ref()) {
            ranges.push(positions[start].0..positions[start + term.len() - 1].1);
        }
    }
    ranges.sort_by_key(|r| (r.start, r.end));
    let mut merged = Vec::new();
    for range in ranges {
        push_range(&mut merged, range);
    }
    merged
}

/// Porównuje a i b w oryginalnej pisowni, cyfry ASCII liczbowo bez parsowania do liczb maszynowych. Oryginalny zapis rozstrzyga remis.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    compare_runs(a, b, false).then_with(|| a.cmp(b))
}
