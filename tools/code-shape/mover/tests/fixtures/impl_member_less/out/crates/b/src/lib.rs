//! Crate b.
pub mod db;
pub mod extra;

/// Four, by the handle's double.
pub fn four(db: &db::BDb, _kind: &fix_a::kind::Kind) -> u32 {
    let _ = db;
    db.double(2)
}
