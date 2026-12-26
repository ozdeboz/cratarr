//! A tests' module's helper a staying test reads only in a format string (`"{ONE}"`; census 1's `ANNOTATION_BEFORE`,
//! read so by a test going to listening, went with a test going to crates alone): the index names no such read, yet it
//! is one. The helper's tests part ways, so it is refused, as any helper whose tests part ways is.

mod common;

#[test]
fn a_helper_a_test_reads_in_a_format_string_parts_with_it() {
    common::refuses("test_helper_captured", "crates/a/src/hub.rs: line 20: a helper of tests going to a, b; copying it is not built yet");
}
