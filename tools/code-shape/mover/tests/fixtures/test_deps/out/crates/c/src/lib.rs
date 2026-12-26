//! Crate c: its library names what stays in a; its tests the moving file's helper.
pub fn top() -> u32 {
    fix_a::kept::kept()
}

#[cfg(test)]
mod tests {
    #[test]
    fn helped() {
        assert_eq!(fix_b::moving::stamp_for_tests() + super::top(), 3);
    }
}
