//! A tests' file reading through `use super::*` a crate-private const its parent module imports privately, in a
//! format string alone (`"{RULE_NAME}"`), the module cut and the file's moving tests going with a piece to another
//! crate (census 3's analyses test, `{KEPT_BAND_WAVE}`): no occurrence names it, yet it is imported in the file and
//! widened as one read by name is.

mod common;

#[test]
fn a_name_a_cut_modules_private_use_binds_read_in_a_format_string_is_imported() {
    common::moves_as_expected("glob_private_use_format");
}
