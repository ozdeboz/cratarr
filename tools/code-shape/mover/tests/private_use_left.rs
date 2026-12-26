//! A private use only other files read, through its module (`crate::helper`), goes once they all leave its crate:
//! each now reads the item where it is, as no other crate may read a private use.

mod common;

#[test]
fn a_private_use_its_readers_left_goes_and_they_read_the_item_where_it_is() {
    common::moves_as_expected("private_use_left");
}
