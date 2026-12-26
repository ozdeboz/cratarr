//! Lifted members naming their type's snake name (docs/versions/0.20.md, "The mover": the lifts): no clash where no
//! parameter of that name is added (a member taking no receiver) or where the name is a path's segment.

mod common;

#[test]
fn a_lifted_members_own_name_for_its_type_clashes_only_with_its_parameter() {
    common::moves_as_expected("lift_name_kept");
}
