//! Sources saved from the Settings page, in `CRATARR_DATA_DIR/settings.json`. Once the file holds sources it is the
//! whole truth; until then one Jellyfin source is made from the `JELLYFIN_*` environment variables (first run).
//! Secrets are never sent to the page, and a saved secret is only reused while the fields it is bound to stay the
//! same. See decisions 0004, 0005 and 0009.
use serde::{Deserialize, Serialize};

/// What a library is (0101 point 1). The settings' list holds main and Incoming libraries; each account's own music
/// comes from the own-music folder (0101 point 9), never from the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub enum LibraryKind {
    /// The household's music: every main library is equal, the first taking every fallback.
    Main,
    /// A fetcher's new music, waiting to be heard and kept.
    Incoming,
    /// An account's own music (0084).
    Own,
}

impl LibraryKind {
    /// The quality limit of a library of this kind without one of its own: a main library's and own music's CD
    /// format (decision 0013's Keep), Incoming's none.
    pub fn quality(self) -> Quality {
        match self {
            LibraryKind::Main | LibraryKind::Own => Quality::Cd,
            LibraryKind::Incoming => Quality::None,
        }
    }

    /// As the page says it.
    pub fn as_str(self) -> &'static str {
        match self {
            LibraryKind::Main => "main",
            LibraryKind::Incoming => "incoming",
            LibraryKind::Own => "own",
        }
    }
}

/// A library's quality limit (decision 0096's amendment, the owner, 2026-11-02: in place of the format): lossless files
/// above it become FLAC at it as they move in or are kept into it; lossy files and those within it move as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub enum Quality {
    /// No limit: the files move as they are ("as_is", the format before the limit).
    #[serde(alias = "as_is")]
    None,
    /// Up to 24-bit/96 kHz.
    Hr96,
    /// Up to 24-bit/48 kHz.
    Hr48,
    /// CD format, 16-bit/44.1 kHz (decision 0013's Keep).
    Cd,
}

impl Quality {
    /// The bits and rate files are converted down to; none for no limit.
    pub fn limit(self) -> Option<crate::convert::Limit> {
        use crate::convert::Limit;
        match self {
            Quality::None => None,
            Quality::Hr96 => Some(Limit { bits: 24, rate: 96_000 }),
            Quality::Hr48 => Some(Limit { bits: 24, rate: 48_000 }),
            Quality::Cd => Some(crate::convert::CD),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_library_has_its_word() {
        assert_eq!([LibraryKind::Main, LibraryKind::Incoming, LibraryKind::Own].map(LibraryKind::as_str), ["main", "incoming", "own"]);
    }

    #[test]
    fn a_quality_is_the_bits_and_rate_files_come_down_to() {
        let limits = [Quality::None, Quality::Hr96, Quality::Hr48, Quality::Cd].map(|q| q.limit().map(|l| (l.bits, l.rate)));
        assert_eq!(limits, [None, Some((24, 96_000)), Some((24, 48_000)), Some((16, 44_100))]);
    }
}
