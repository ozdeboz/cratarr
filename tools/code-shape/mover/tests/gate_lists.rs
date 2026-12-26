//! The gate's lists follow a move (0.20's gate changes: moves keep every list): the mover says what each list's own
//! move step takes, a whole file moved by its path, a cut file's function by its name and the cut file by where its code
//! went. A test the move writes beside its trait's file (`<stem>_tests.rs`) follows to that file.

mod common;

#[test]
fn a_whole_file_moved_takes_its_lines_with_it() {
    let (_, moved) = common::moved("whole_file");
    let lists = moved.expect("the plan applies").gate_lists;
    assert_eq!(lists.files, [("crates/a/src/serve/foo.rs".to_string(), "crates/b/src/serve/foo.rs".to_string())]);
    assert_eq!((lists.functions.len(), lists.splits.len()), (0, 0), "nothing cut");
}

#[test]
fn a_cut_files_function_follows_it_and_the_file_splits() {
    let (_, moved) = common::moved("cut_fn");
    let lists = moved.expect("the plan applies").gate_lists;
    assert_eq!(lists.functions, [("crates/a/src/util.rs#go".to_string(), "crates/b/src/util.rs".to_string())]);
    assert_eq!(lists.splits, [("crates/a/src/util.rs".to_string(), vec!["crates/b/src/util.rs".to_string()])]);
    assert!(lists.files.is_empty(), "no file moved whole");
}

#[test]
fn a_cut_files_listed_closure_follows_the_piece_holding_its_line() {
    // Both functions' closures are `||`, one staying in a and one going to b: by its name alone the list's line cannot say
    // which it is. Clippy's report before the move says where the listed one is (complexity.json), in `go`.
    let (_, moved) = common::moved("cut_closure_by_line");
    let lists = moved.expect("the plan applies").gate_lists;
    assert!(
        lists.functions.contains(&("crates/a/src/util.rs#||".to_string(), "crates/b/src/util.rs".to_string())),
        "the listed closure goes with go to b: {:?}",
        lists.functions
    );
    assert!(lists.functions.iter().all(|(from, _)| from != "crates/a/src/util.rs#||#2"), "one closure listed, one moved: {:?}", lists.functions);
}

#[test]
fn a_test_written_beside_its_trait_file_follows_to_that_tests_file() {
    let (_, moved) = common::moved("scan_tests_beside");
    let lists = moved.expect("the plan applies").gate_lists;
    let to = |name: &str, file: &str| (format!("crates/store/src/userdata.rs#{name}"), format!("crates/listening/src/{file}"));
    assert_eq!(
        lists.functions,
        [
            to("doubled", "listening_data.rs"),
            to("doubles", "listening_data_tests.rs"),
            to("one", "listening_data_tests.rs"),
            to("weight", "listening_data.rs"),
        ],
        "a test's function and its helper are in the tests' file the move writes beside the trait's"
    );
    assert_eq!(
        lists.splits,
        [("crates/store/src/userdata.rs".to_string(), vec!["crates/listening/src/listening_data.rs".to_string(), "crates/listening/src/listening_data_tests.rs".to_string()])],
        "the cut file's code went to both"
    );
}
