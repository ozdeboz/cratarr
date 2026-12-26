//! A crate is listed where a path names it: a method of a type another crate's function returns names no crate. The
//! moving file's destination lists the crate its path names, not the one its method reaches; a crate whose method it
//! reached before the move, and whose path it writes after, lists it.

mod common;

#[test]
fn a_crate_is_listed_where_a_path_names_it_never_where_a_method_reaches_its_type() {
    common::moves_as_expected("path_heads");
}
