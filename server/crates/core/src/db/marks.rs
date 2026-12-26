//! The marks of the owners whose crates sit above the store (SCENARIOS-S3 SE2's first part, 0.19: claims and marks, no code
//! moved). The store's statements on such an owner's tables are made as it through these, below the store, while its code stays
//! where it is; where a later part moves that code into a crate of the owner's own, its mark goes with it. The owners below the
//! store keep theirs here too, no longer in their own crates: `Catalogue`, `Records` (discography's), `Served` (library's) and
//! `Media`. The core's own is here too: this is its crate.

use cratarr_domain::owners::Owner;

use super::Owns;

/// The core's: each file's step receipts, and the diagnostics' file.
pub struct Core;
impl Owns for Core {
    const OWNER: Owner = Owner::Core;
}

/// The runner's: its jobs' rows.
pub struct Runner;
impl Owns for Runner {
    const OWNER: Owner = Owner::Runner;
}

/// The base's.
pub struct Base;
impl Owns for Base {
    const OWNER: Owner = Owner::Base;
}

/// Listening's.
pub struct Listening;
impl Owns for Listening {
    const OWNER: Owner = Owner::Listening;
}

/// The playlists'.
pub struct Playlists;
impl Owns for Playlists {
    const OWNER: Owner = Owner::Playlists;
}

/// The crates'.
pub struct Crates;
impl Owns for Crates {
    const OWNER: Owner = Owner::Crates;
}

/// Playing's.
pub struct Playing;
impl Owns for Playing {
    const OWNER: Owner = Owner::Playing;
}

/// The requests'.
pub struct Requests;
impl Owns for Requests {
    const OWNER: Owner = Owner::Requests;
}

/// The arrivals' (Incoming).
pub struct Incoming;
impl Owns for Incoming {
    const OWNER: Owner = Owner::Incoming;
}

/// The catalogue's: a statement made through `Owned<Catalogue>` is the catalogue's.
pub struct Catalogue;
impl Owns for Catalogue {
    const OWNER: Owner = Owner::Catalogue;
}

/// The records' (discography's): a statement made through `Owned<Records>`, or while its guard lives, is the records'.
pub struct Records;
impl Owns for Records {
    const OWNER: Owner = Owner::Records;
}

/// The served's (library's): a statement made through `Owned<Served>` is the served's.
pub struct Served;
impl Owns for Served {
    const OWNER: Owner = Owner::Served;
}

/// The media's (SCENARIOS-S3 SE2): a statement made through `Owned<Media>` is the media's (its analyses, signals, AudioMuse).
pub struct Media;
impl Owns for Media {
    const OWNER: Owner = Owner::Media;
}
