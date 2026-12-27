//! What a Want's copy of a record the library holds came to, and the album actions' rules the requests read (the copy a Want
//! copies, who asked for an album, who may add it and where it goes), below the requests that read them (moved from
//! `albums`, which keeps their names).

use cratarr_domain::ids::FolderKey;
use cratarr_domain::ids::AccountId;
use std::collections::HashMap;

use super::library::Active;
use cratarr_index::{serve::copies::Copy, serve::copies::copy_for};
use cratarr_domain::settings::LibraryKind;

/// What a Want's copy of a record the library holds came to (T5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WantCopy {
    /// Made in the asker's own music.
    Made,
    /// The asker has no own music, or a copy of it is in theirs already, or its one whole copy is in own music switched off: no copy to
    /// make.
    Nothing,
    /// No copy of it is known whole (S.1): nothing copied; the Want goes to the fetchers.
    NoneWhole,
    /// Below the floor (AL03.1), asked for a copy that shares its blocks alone, it would not: nothing copied; the Want waits for space.
    NoSpace,
    /// Not made, and why.
    Failed(String),
}

/// What a Want of a record the library holds copies into its asker's own music (T5): nothing where the asker holds a copy of it in
/// their own music already, nor where it is whole only in own music switched off; none where no copy is known whole; else the copy, by
/// its catalogue folder and place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    Theirs,
    Off,
    NoneWhole,
    From(i64, String),
}

/// The copy a Want copies (T5; the owner's "Yes, from anyone's"): of a record's copies, each judged for copying (S.1), those not
/// short, in a kept library, not switched off (`off`, catalogue folders): the one that plays for most (`copy_for` for no one: a
/// main library's, then, where only own music holds it, anyone's first added; a tie by the libraries' order and place). `asker`:
/// the asker's own music's folder, where it is in use. Pure.
pub fn want_copy(copies: &[(Copy, cratarr_catalogue::catalogue::identity::Lacks)], asker: Option<i64>, off: &[i64]) -> Chosen {
    if asker.is_some_and(|a| copies.iter().any(|(c, _)| c.folder == FolderKey::of_row(a))) {
        return Chosen::Theirs;
    }
    let whole = copies.iter().filter(|(c, l)| c.kind != LibraryKind::Incoming && crate::catalogue::identity::copies(*l)).map(|(c, _)| c.clone());
    let (switched_off, on): (Vec<Copy>, Vec<Copy>) = whole.partition(|c| off.contains(&c.folder.number()));
    let none = if switched_off.is_empty() { Chosen::NoneWhole } else { Chosen::Off };
    copy_for(&on, None, &[]).map_or(none, |c| Chosen::From(c.folder.number(), c.dir.clone()))
}

/// When a copy came, of an album listed as that one copy's library lists it: the copy's own date. Where it has none, the record's,
/// which is no later: when the first of its tracks was seen, whatever copy it was in.
pub fn copy_came(al: &cratarr_core::source::Album) -> Option<i64> {
    match al.copies.as_slice() {
        [only] => only.added.or(al.added),
        _ => al.added,
    }
}

/// Who asked for the record an album is (its id names it, C49b), where this copy of it is theirs: it came after they asked (R32,
/// N14; `copy_came`). An Incoming copy that was there before, an upgrade another fetched, is no requester's.
pub fn requester_of<'a>(asked: &'a HashMap<i64, cratarr_domain::request::Requester>, al: &cratarr_core::source::Album) -> Option<&'a String> {
    cratarr_domain::ids::served::record_number(&al.id).and_then(|record| asked.get(&record)).filter(|r| r.of_copy(copy_came(al))).map(|r| &r.user)
}

/// Whether the viewer may add an Incoming album (0101 point 2): an administrator any; a user their own request's, and only while
/// their own music is on (X5): a user's album goes nowhere else. Pure.
pub fn may_add(a: &Active, admin: bool, viewer: Option<&str>, requester: Option<&str>) -> bool {
    admin || viewer.is_some_and(|v| requester == Some(v) && a.cfg.own_music_on(&AccountId::from_raw(v) /* I2: base next */))
}

/// Whether the viewer may delete an Incoming album (0101 point 2, R32): an administrator any; a user their own request's, one that
/// came after they asked (`requester_of`). Cratarr must be able to write in its folder too (the Incoming view's `deletable`). Pure.
pub fn may_delete_waiting(admin: bool, viewer: Option<&str>, requester: Option<&str>) -> bool {
    admin || viewer.is_some_and(|v| requester == Some(v))
}

/// Where an Incoming album goes by default (0101 point 2), the page's and Home Assistant's promote's alike (X5): its requester's own
/// music, else its library's setting, else the first main library. `requester`: the first to ask for it before this copy came
/// (`requests::requesters`), an account still on. Pure.
pub fn default_target(a: &Active, library: Option<&str>, requester: Option<&str>) -> Option<String> {
    let set = library.and_then(|l| a.cfg.libraries.get(l)).and_then(|l| l.keep_to.clone());
    requester.and_then(|r| a.own_of(r)).or(set).or_else(|| a.main().into_iter().next())
}
