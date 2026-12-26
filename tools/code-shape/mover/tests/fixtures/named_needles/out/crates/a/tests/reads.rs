//! A test reading a's utilities' source.

#[test]
fn keep_is_written_once() {
    assert_eq!(include_str!("../../c/src/util.rs").matches("fn keep(").count(), 1);
}
