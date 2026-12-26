use std::collections::BTreeMap;

/// Two, going to b.
pub fn go() -> BTreeMap<u32, u32> {
    BTreeMap::from([(2, 2)])
}

/// One, kept in a.
pub fn keep() -> u32 {
    1
}
