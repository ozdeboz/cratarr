//! Crate b.
pub mod db;

/// Four, by the handle's double.
pub fn four(db: &db::BDb, _kind: &fix_a::kind::Kind) -> u32 {
    let _ = db;
    _kind.double(2)
}
