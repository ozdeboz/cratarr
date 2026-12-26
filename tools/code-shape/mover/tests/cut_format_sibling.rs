//! A cut unit reads a private sibling staying home in a format string alone (`{COLUMNS}`, a name the index never sees
//! read): the piece going takes a use of it, and it is widened, as a sibling named in code is.

mod common;

#[test]
fn a_sibling_read_in_a_format_string_alone_is_used_and_widened() {
    common::moves_as_expected("cut_format_sibling");
}
