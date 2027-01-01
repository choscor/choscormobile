use std::collections::BTreeSet;

use choscormobile_catalog::{LONGEST_FILE_NAME, free_file_name, is_file_name};

#[test]
fn a_saved_file_never_replaces_another() {
    let mut files = BTreeSet::new();
    for expected in ["cat.png", "cat 2.png", "cat 3.png"] {
        let name = free_file_name("cat.png", |name| files.contains(name)).expect("a free name");
        assert_eq!(name, expected);
        assert!(files.insert(name));
    }
}

#[test]
fn free_names_are_always_allowed_and_free() {
    let long = "ằ".repeat(LONGEST_FILE_NAME / 3);
    let long_ending = format!("a.{}", "b".repeat(LONGEST_FILE_NAME - 2));
    for wanted in [
        "a",
        ".hidden",
        "no ending.",
        "a.tar.gz",
        &long,
        &long_ending,
    ] {
        let mut files = BTreeSet::new();
        for _ in 0..120 {
            let name = free_file_name(wanted, |name| files.contains(name)).expect(wanted);
            assert!(is_file_name(&name), "{name}");
            assert!(files.insert(name));
        }
    }
}

#[test]
fn names_that_are_not_allowed_get_nothing() {
    let too_long = "a".repeat(LONGEST_FILE_NAME + 1);
    for wanted in ["", "a\nb", "a\0", &too_long] {
        assert_eq!(free_file_name(wanted, |_| false), None);
    }
    assert_eq!(free_file_name("a", |_| true), None, "no free name is left");
}
