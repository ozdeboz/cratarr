//! What was handed fetches or not, and a short copy's arrival and its acceptance.

use super::*;

/// DW2, DW21: something fetches the record while Lidarr took it and is on, or Soulseek searches and is on; a Want Lidarr didn't know
/// is fetched while Soulseek searches (the 57 Discogs-only Wants of 2026-12-20). Switching Soulseek off makes them nothing fetched at
/// once. Red first: nothing said whether a request is fetched; the page read "Not handed over" in the words.
#[test]
fn something_fetches_while_lidarr_took_it_or_soulseek_searches_and_is_on() {
    let both = On { lidarr: true, soulseek: true };
    let h = |lidarr: Lidarr, soulseek: bool| Handed { lidarr, soulseek, ..Handed::default() };
    assert!(h(Lidarr::Unknown, true).fetches(both), "Lidarr didn't know it, Soulseek searches");
    assert!(h(Lidarr::Took, false).fetches(both));
    assert!(h(Lidarr::Away, true).fetches(both));
    assert!(h(Lidarr::Refused, true).fetches(both));
    assert!(!h(Lidarr::Unknown, true).fetches(On { lidarr: true, soulseek: false }), "Soulseek switched off since");
    assert!(!h(Lidarr::Took, false).fetches(On { lidarr: false, soulseek: true }), "Lidarr switched off since");
    for l in [Lidarr::NotYet, Lidarr::Unknown, Lidarr::Refused, Lidarr::Away] {
        assert!(!h(l, false).fetches(both), "{l:?} alone: nothing fetches");
    }
    for l in [Lidarr::StoppedOnArrival, Lidarr::StopOwed, Lidarr::StoppedTakenBack, Lidarr::KeptForAnother] {
        assert!(!h(l, false).fetches(both), "{l:?}: Lidarr not at it");
    }
}

/// K7 (P31-P35, P45): a short copy placed for a record with no other copy arrives short; a whole copy, a copy not placed for it, or
/// nothing there, never. Red first: never said.
#[test]
fn a_short_placed_copy_arrives_short() {
    assert_eq!(arrived_short(true, 8, 10), Some((8, 10)));
    assert_eq!(arrived_short(true, 10, 10), None, "whole: the round delivers it");
    assert_eq!(arrived_short(false, 8, 10), None, "not placed for it: today's rule (P45)");
    assert_eq!(arrived_short(true, 0, 10), None, "nothing there");
}

/// P37, P40, P44: Accept as delivered is the asker's own or one who answers requests', of an approved request whose copy arrived
/// short; who may not is told so first. Red first: never allowed.
#[test]
fn accept_as_delivered_is_the_askers_or_a_managers() {
    for (own, manages, approved, short, said) in [
        (true, false, true, true, Accept::Yes),
        (false, true, true, true, Accept::Yes),
        (false, false, true, true, Accept::NotYours),
        (false, false, false, false, Accept::NotYours),
        (true, false, false, true, Accept::NotOpen),
        (true, true, true, false, Accept::NotShort),
    ] {
        assert_eq!(may_accept(own, manages, approved, short), said, "own {own}, manages {manages}, approved {approved}, short {short}");
    }
}
