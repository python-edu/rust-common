use rust_common_words::{tokens, Index, SourceInfo, SourceKind};
use SourceKind::*;

#[test]
fn priority_frequency_id_and_distinct_sources() {
    let mut index = Index::default();
    index.replace("dict", 1, Dictionary, &"word ".repeat(100));
    index.replace("proj", 1, Project, &"word ".repeat(50));
    index.replace("z.py", 1, OpenBuffer, "word word");
    index.replace("a.py", 1, OpenBuffer, "word word");
    index.replace("0.py", 1, OpenBuffer, "word");
    index.replace("active.py", 1, CurrentBuffer, "word");
    assert_eq!(index.source_info("word"), Some(SourceInfo {
        best_source_id: "active.py", kind: CurrentBuffer, frequency: 1, other_sources: 5,
    }));
    index.remove("active.py");
    assert_eq!(index.source_info("word"), Some(SourceInfo {
        best_source_id: "a.py", kind: OpenBuffer, frequency: 2, other_sources: 4,
    }));
    index.replace("z.py", 2, OpenBuffer, "word word word");
    assert_eq!(index.source_info("word"), Some(SourceInfo {
        best_source_id: "z.py", kind: OpenBuffer, frequency: 3, other_sources: 4,
    }));
}

#[test]
fn exact_spelling_and_unknown_words() {
    let mut index = Index::default();
    assert_eq!(index.source_info(""), None);
    index.replace("Łódź/α.py", 1, Project, "Łódź łódź Łódź café cafe\u{301}");
    assert_eq!(index.source_info("Łódź").unwrap().frequency, 2);
    assert_eq!(index.source_info("łódź").unwrap().frequency, 1);
    assert_eq!(index.source_info("café").unwrap().best_source_id, "Łódź/α.py");
    assert!(index.source_info("cafe\u{301}").is_some());
    assert_eq!(index.source_info("ŁÓDŹ"), None);
    assert_eq!(index.source_info("cafe"), None);
    assert_eq!(index.source_info("Łódź").unwrap().other_sources, 0);
}

#[test]
fn revisions_replace_id_and_remove_sources() {
    let mut index = Index::default();
    index.replace("x", 1, Project, "word old");
    index.replace("y", 1, Dictionary, "word word");
    assert!(index.replace("x", 2, CurrentBuffer, "word new"));
    assert!(!index.replace("x", 1, Project, "old"));
    assert!(!index.replace("x", 2, Project, "old"));
    assert_eq!(index.source_info("old"), None);
    assert_eq!(index.source_info("word").unwrap().other_sources, 1);
    assert_eq!(index.source_info("word").unwrap().kind, CurrentBuffer);
    assert!(index.replace("x", 3, OpenBuffer, ""));
    assert_eq!(index.source_info("new"), None);
    assert_eq!(index.source_info("word"), Some(SourceInfo {
        best_source_id: "y", kind: Dictionary, frequency: 2, other_sources: 0,
    }));
    index.remove("y");
    assert_eq!(index.source_info("word"), None);
}

#[test]
fn tie_is_independent_of_insertion_order() {
    for ids in [["b", "A", "a"], ["a", "b", "A"], ["A", "a", "b"]] {
        let mut index = Index::default();
        for id in ids {
            index.replace(id, 1, Project, "same same");
        }
        assert_eq!(index.source_info("same").unwrap().best_source_id, "A");
    }
}

#[test]
fn incremental_index_matches_full_text_oracle() {
    use std::{cmp::Reverse, collections::BTreeMap};
    let mut index = Index::default();
    let mut live = BTreeMap::new();
    for revision in 1..=240u64 {
        let id = format!("file{}", revision % 29);
        let kind = [CurrentBuffer, OpenBuffer, Project, Dictionary][revision as usize % 4];
        let text = format!("{} token{} {}", "shared ".repeat((revision % 5 + 1) as usize),
            revision % 11, if revision % 3 == 0 { "Łódź" } else { "Python" });
        if revision % 5 == 0 {
            assert_eq!(index.remove(&id), live.remove(&id).is_some());
        } else {
            assert!(index.replace(&id, revision, kind, &text));
            live.insert(id, (kind, text));
        }
        let before = index.snapshot();
        for word in &before {
            let mut rows: Vec<_> = live.iter().filter_map(|(id, (kind, text))| {
                let count = tokens(text).filter(|token| *token == word.value.as_str()).count() as u32;
                (count > 0).then_some((id.as_str(), *kind, count))
            }).collect();
            rows.sort_by_key(|&(id, kind, count)| (kind.priority(), Reverse(count), id));
            let (id, kind, frequency) = rows[0];
            assert_eq!(index.source_info(&word.value), Some(SourceInfo {
                best_source_id: id, kind, frequency, other_sources: (rows.len() - 1) as u32,
            }), "revision {revision}, word {}", word.value);
            assert_eq!(word.meta.sources as usize, rows.len());
        }
        assert_eq!(before, index.snapshot());
        assert_eq!(index.source_info("missing"), None);
    }
}
