//! Skompilowany wzorzec dosłowny. Normalizuje zapytanie raz, nie dla każdego kandydata.
use crate::{fold, rank_folded, evidence};
use std::ops::Range;

/// Rodzaj prostego dopasowania, bez fuzzy i interpretacji znaków specjalnych.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Cały tekst odpowiada wzorcowi.
    Exact,
    /// Początek odpowiada wzorcowi.
    Prefix,
    /// Dowolny ciągły fragment odpowiada wzorcowi.
    Substring,
}

/// Skompilowany wzorzec dosłowny wielokrotnego użytku.
pub struct Query {
    text: String,
    case_sensitive: bool,
    mode: Mode,
}

impl Query {
    /// Tworzy Query z text, flagi case_sensitive i wybranego Mode. Normalizuje wzorzec raz, bez działania na kandydatach.
    pub fn new(text: &str, case_sensitive: bool, mode: Mode) -> Self {
        Self { text: fold(text, case_sensitive).into_owned(), case_sensitive, mode }
    }

    /// Zwraca wybrany dowód dopasowania jako przedziały bajtów UTF-8 oryginalnego candidate, na granicach grafemów. None oznacza brak trafienia.
    pub fn match_ranges(&self, candidate: &str) -> Option<Vec<Range<usize>>> {
        self.rank(candidate)?;
        let folded = fold(candidate, self.case_sensitive);
        let mut spans = Vec::new();
        evidence::literal(&self.text, &folded, false, 0, &mut Some(&mut spans))?;
        Some(evidence::original(candidate, self.case_sensitive, spans))
    }

    /// Zwraca surową ocenę tekstu candidate (mniej = lepiej) lub None. Pusty wzorzec dopasowuje wszystko; dopasowanie dokładne ma pierwszeństwo.
    pub fn rank(&self, candidate: &str) -> Option<u8> {
        if self.text.is_empty() { return Some(0); }
        let candidate = fold(candidate, self.case_sensitive);
        let candidate: &str = candidate.as_ref();
        match self.mode {
            Mode::Exact => (candidate == self.text.as_str()).then_some(0),
            Mode::Prefix if candidate == self.text.as_str() => Some(0),
            Mode::Prefix => candidate.starts_with(self.text.as_str()).then_some(1),
            Mode::Substring => rank_folded(&self.text, candidate, false),
        }
    }
}
