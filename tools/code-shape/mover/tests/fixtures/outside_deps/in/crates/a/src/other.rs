//! What stays: it names an outside crate the moving file names too, and two crates of the tree's.
use thing::Thing;

pub fn kept() -> Thing {
    Thing::new(fix_c::one() + fix_d::two())
}
