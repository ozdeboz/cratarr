//! A cut file's inline module staying while a piece reading it by its bare name (`busy::two()`) moves (docs/
//! versions/0.20.md, "The mover": the cuts): the piece imports the module as any sibling it reads.

mod common;

#[test]
fn a_module_read_by_its_bare_name_is_carried_with_its_reader() {
    common::moves_as_expected("cut_module_sibling");
}
