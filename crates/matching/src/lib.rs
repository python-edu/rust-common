//! Niskopoziomowe dopasowanie pojedynczych napisów i naturalne sortowanie.
//! Typowy klient powinien używać rust-common-search, które buduje zapytania
//! i porządkuje pełne listy. Ten pakiet może być też użyty samodzielnie.
//!
//! API niskopoziomowe: literal, contiguous, path_terms, smart, regex_query,
//! typo i accent. Szczegóły punktów nie są kontraktem liczbowym.
//! Moduł hybrid oraz fold_for_search udostępniają także połączenia wewnętrzne
//! dla search; nie polegaj na ich cache, sygnaturach i etapach w aplikacji.
//!
//! # Przykład
//! ```
//! use rust_common_matching::literal::{Mode, Query};
//! let query = Query::new("config", false, Mode::Prefix);
//! assert!(query.rank("CONFIG.toml").is_some());
//! assert_eq!(query.rank("other.txt"), None);
//! ```

#![deny(missing_docs)]

use std::{borrow::Cow, cmp::Ordering, ops::Range};

pub mod contiguous;
mod evidence;
pub mod literal;
pub mod path_terms;
pub mod smart;
pub mod regex_query;
pub mod typo;
pub mod accent;
pub mod hybrid;

/// Wewnętrzne API search: zwraca pożyczony lub własny napis z lowercase.
/// Używa tej samej normalizacji dla przygotowanego i bezpośredniego wyszukiwania;
/// nie modyfikuje wejścia. Nie stosuje usuwania akcentów.
pub fn fold_for_search(value:&str)->Cow<'_,str>{fold(value,false)}

fn fold(value: &str, case_sensitive: bool) -> Cow<'_, str> {
    if case_sensitive || (value.is_ascii() && !value.bytes().any(|b| b.is_ascii_uppercase())) {
        Cow::Borrowed(value)
    } else {
        Cow::Owned(value.to_lowercase())
    }
}

/// All overlapping UTF-8-aligned occurrences of a nonempty needle.
fn occurrences<'a>(value: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    debug_assert!(!needle.is_empty());
    let mut offset=0;
    std::iter::from_fn(move || {
        let start=offset+value.get(offset..)?.find(needle)?;
        // Advance only one scalar; overlapping occurrences are required.
        offset=start+value[start..].chars().next()?.len_utf8();
        Some(start)
    })
}

/// Shared single-term ranking. Path terms distinguish word boundaries;
/// contiguous queries deliberately treat every substring equally.
fn rank_folded(query: &str, value: &str, word_boundary: bool) -> Option<u8> {
    if query.is_empty() || value == query {
        return Some(0);
    }
    if value.starts_with(query) {
        return Some(1);
    }
    if !word_boundary {
        return value.contains(query).then_some(2);
    }
    let mut found=false;
    for start in occurrences(value, query) {
        found=true;
        if value[..start].chars().next_back().is_some_and(|c| !c.is_alphanumeric()) {
            return Some(2);
        }
    }
    found.then_some(3)
}

/// Append a range in start order, joining adjacent or overlapping spans.
fn push_range(ranges: &mut Vec<Range<usize>>, range: Range<usize>) {
    if let Some(last) = ranges.last_mut() {
        if range.start <= last.end {
            last.end = last.end.max(range.end);
            return;
        }
    }
    ranges.push(range);
}

/// Compare numerical runs without parsing integers. The spelling-length
/// tie-break is deferred until every significant comparison is equal.
fn compare_runs(a:&str,b:&str,shorter_first:bool)->Ordering{
    compare_runs_case(a,b,shorter_first,false)
}

// The insensitive flag is used only for ASCII inputs. The Unicode caller
// folds its strings as before (including contextual case mappings).
fn compare_runs_case(mut a:&str,mut b:&str,shorter_first:bool,ascii_insensitive:bool)->Ordering{
    let mut spelling=Ordering::Equal;
    while let (Some(&x),Some(&y))=(a.as_bytes().first(),b.as_bytes().first()){
        if x.is_ascii_digit()&&y.is_ascii_digit(){
            let na=a.bytes().take_while(u8::is_ascii_digit).count();
            let nb=b.bytes().take_while(u8::is_ascii_digit).count();
            let va=a[..na].trim_start_matches('0');
            let vb=b[..nb].trim_start_matches('0');
            let order=va.len().cmp(&vb.len()).then_with(||va.cmp(vb));
            if order!=Ordering::Equal{return order;}
            if shorter_first{spelling=spelling.then(na.cmp(&nb));}
            (a,b)=(&a[na..],&b[nb..]);
        }else if x.is_ascii()&&y.is_ascii(){
            let order=if ascii_insensitive{x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase())}else{x.cmp(&y)};
            if order!=Ordering::Equal{return order;}
            (a,b)=(&a[1..],&b[1..]);
        }else{
            let x=a.chars().next().unwrap();
            let y=b.chars().next().unwrap();
            let order=x.cmp(&y);
            if order!=Ordering::Equal{return order;}
            (a,b)=(&a[x.len_utf8()..],&b[y.len_utf8()..]);
        }
    }
    a.len().cmp(&b.len()).then(spelling)
}
