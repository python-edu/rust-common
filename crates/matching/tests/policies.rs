use rust_common_matching::{contiguous as c, path_terms as p};
use std::cmp::Ordering::{self, Equal, Greater, Less};

#[test]
fn distinct_query_policies() {
    assert_eq!(c::rank("private/sklep_abc/user", "user abc"), None);
    assert_eq!(p::match_rank("user abc", "private/sklep_abc/user", false), Some(2));
    assert_eq!(c::rank("a b", "a b"), Some(0));
    assert_eq!(c::rank("abc", " "), None);
    assert_eq!(p::match_rank(" ", "abc", false), Some(0));
}

#[test]
fn distinct_highlight_policies() {
    assert_eq!(c::ranges("banana", "ana"), vec![1..4]);
    assert_eq!(p::match_ranges("ana", "banana", false), vec![1..6]);
    assert_eq!(c::ranges("e\u{301}", "e"), vec![0..3]);
    assert_eq!(p::match_ranges("e", "e\u{301}", false), vec![0..1]);
    assert_eq!(p::match_ranges("A", "A a", true), vec![0..1]);
}

#[test]
fn distinct_ordering_policies() {
    assert_eq!(c::natural_cmp("x01", "x1"), Greater);
    assert_eq!(p::natural_cmp("x01", "x1"), Less);
    assert_eq!(c::natural_cmp("A", "a"), Equal);
    assert_eq!(p::natural_cmp("A", "a"), Less);
    // A significant later component outranks the spelling tie-break.
    assert_eq!(c::natural_cmp("a01/z", "a1/a"), Greater);
    assert_eq!(p::natural_cmp("a01/z", "a1/a"), Greater);
    let comparators: [fn(&str, &str) -> Ordering; 2] = [c::natural_cmp, p::natural_cmp];
    for compare in comparators {
        assert_eq!(compare("x000", "x1"), Less);
        assert_eq!(compare("ż2", "ż10"), Less);
        assert_eq!(compare("a9", "a10"), Less);
    }
}

#[test]
fn ranges_are_valid_utf8_slices() {
    let value = "İ/żółć e\u{301} 日本語 🔑";
    for query in ["i", "ŻÓŁĆ", "e", "日本", "🔑", "", "xyz"] {
        for ranges in [c::ranges(value, query), p::match_ranges(query, value, false)] {
            assert!(ranges.iter().all(|range| value.get(range.clone()).is_some()));
            assert!(ranges.windows(2).all(|pair| pair[0].end < pair[1].start));
        }
    }
}
