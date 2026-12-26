//! a's utilities.
use fix_a::util::Item;
use fix_a::util::base;

/// The first thing showing two, going to b.
pub fn go() -> Item {
    Item { shown: 2, ..base() }
}
