//! Music sources: the servers and players Cratarr works alongside. Each kind of source is a plugin compiled into
//! the binary: a module that implements [`Source`] and is listed in [`KINDS`]. See decision 0005.
//!
//! Writing a plugin:
//! - Describe the settings it needs with [`Field`]s. The Settings page draws the form from them, so a plugin needs
//!   no UI code. A secret names the fields it is tied to (`bound_to`); the core then refuses to reuse a saved secret
//!   once one of those changes, so a stored key is never sent somewhere new.
//! - `connect` turns saved values into a [`Source`]. With `partial` set it must work from just enough to reach the
//!   server (the page is still filling in the rest) and fill the dynamic choices.
//! - Report what is playing and which library a track is in, with the track's path as the source sees it. The core
//!   owns everything about playlist files: it works out where that path lies in the playlist folder (`placement`),
//!   decides whether a track may be added, and tells the source when playlist files change.
//! - Optional extras have default implementations (see [`Source::album_details`]).

// The plugins (`cratarr`, `jellyfin`, `subsonic`) and their list (`kinds`) are above the stores (SPLIT-PLAN P2).
use serde::Serialize;

/// A composer as a record, a track or a search result names them (0.10): the key the page addresses them by, and
/// their name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ComposerRef {
    pub key: String,
    pub name: String,
}
