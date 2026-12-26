//! a's tests name p and the outside crate.

#[test]
fn p_and_odd() {
    assert_eq!(fix_p::value() + odd::value(), 2);
}
