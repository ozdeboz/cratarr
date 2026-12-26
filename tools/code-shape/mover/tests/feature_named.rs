//! A file naming a feature the crate it goes to lacks takes the feature with it: there, the code under that feature
//! is built as it was.

mod common;

#[test]
fn a_feature_the_crate_it_goes_to_lacks_comes_with_the_file() {
    common::moves_as_expected("feature_named");
}
