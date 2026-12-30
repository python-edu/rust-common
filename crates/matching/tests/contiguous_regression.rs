use rust_common_matching::contiguous::*;
use std::cmp::Ordering;
#[test]
fn original_match_ranges() {
    assert_eq!(ranges("Save and SAVE", "sa"), vec![0..2, 9..11]);
    assert_eq!(ranges("İx", "i"), vec![0..2]);
    assert_eq!(ranges("e\u{301} x", "e"), vec![0..3]);
    assert!(ranges("a-b", "ab").is_empty());
    assert!(ranges("abc", "").is_empty());
}
#[test]
fn contiguous_rank_and_numeric_order() {
    assert_eq!(rank("Abc", "abc"), Some(0));
    assert_eq!(rank("Abcd", "ABC"), Some(1));
    assert_eq!(rank("zabc", "ABC"), Some(2));
    assert_eq!(rank("a-b-c", "abc"), None);
    let mut names = ["x10", "x02", "x01", "x1", "x2"];
    names.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(names, ["x1", "x01", "x2", "x02", "x10"]);
    assert_eq!(
        natural_cmp("x999999999999999999999", "x1000000000000000000000"),
        Ordering::Less
    );
}
