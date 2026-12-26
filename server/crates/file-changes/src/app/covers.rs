//! Change cover (0.9.5, the owner: not happy with an album's cover, look up others and choose one): an album's cover
//! candidates (its Discogs master's and some of its releases', the Cover Art Archive's), and the one chosen kept as the record's
//! chosen cover in Cratarr's own store (0.18, the owner, 2026-11-20 21:42: "Cover in the database"; COU.11): a command on the one
//! path (`PickCover`), its Undo the cover shown before; no file written (writing into and beside files is 0.19's). "Before
//! adding"'s cover is kept the same way, as an entry of the sheet's own run (`fetched`, `keep_picked`, `undo_picked`; the owner,
//! 2026-12-16: "Keep it in the store", "One run, one Undo"). What remains of the 0.17 writer (`write_kept`, `undo_kept`) serves
//! the Undo of the cover runs written before 0.19.6. Cratarr's own library only: the albums whose files it holds.

/// A run's entry that keeps a record's chosen cover in Cratarr's store ("Before adding"'s cover): nothing written into or
/// beside a file.
pub const PICK: &str = "pick";
