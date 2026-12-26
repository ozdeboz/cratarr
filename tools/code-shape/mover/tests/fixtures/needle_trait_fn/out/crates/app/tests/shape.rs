//! The user data's shape, read from its source.

#[test]
fn the_weight_is_its_own() {
    let text = include_str!("../../listening/src/listening_data.rs");
    assert!(text.contains("fn weight(&self) -> u32"));
}

#[test]
fn new_is_the_constructor() {
    let text = include_str!("../../store/src/userdata.rs");
    assert!(text.contains("pub fn new(count: u32) -> Self"));
}
