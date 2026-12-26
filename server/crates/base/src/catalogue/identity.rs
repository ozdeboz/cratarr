//! Which new file is a gone file that moved (decision 0011 §4). Only for changes made outside Cratarr: Cratarr's own
//! moves and replacements write the track id themselves. Pure.
//!
//! A pair is made only when it is unambiguous both ways: one new file and one gone file fit, and no other. The gone
//! files of one track are one fit: they are its copies, and any of them gives the new file the same id. The surest fit
//! comes first: a `mv` keeps a file's size and modified time, which together with its length say it is that file, whatever it is
//! called now and whatever it says of itself. Short of that, tags alone never pair two files, so retagging or a format
//! change made elsewhere gives a new id rather than a wrong one.
use cratarr_catalogue::catalogue::identity::Lacks;

/// Whether a copy of it is copied (OQ-Q (b)): all but a short one, so untidy tags never refuse a copy.
pub fn copies(lacks: Lacks) -> bool {
    lacks != Lacks::Short
}
