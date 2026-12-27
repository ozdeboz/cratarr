//! SCENARIOS-F53's app half: an arrival's "Which release" row as its read works it out from what is kept (F53.2–F53.5, F53.8–F53.10,
//! F53.12), and the arrival's job with the reads that make nothing and the row's Confirm (F53.7). Folder 0 is a main library (MUSIC)
//! and folder 1 an Incoming one (IN2), as the served kinds read where none are set (`kind_in`).

use std::sync::Arc;

use cratarr_domain::facts::{RefTrack, Reference};
use cratarr_domain::which_release::{State, What, track_says};

use cratarr_incoming::app::intake_card::Check;
use cratarr_incoming::app::intake_card::CheckKey;
use cratarr_domain::which_release::Light as CheckState;
use cratarr_incoming::app::intake_card::Confirmed;
use cratarr_incoming::app::intake_card::Suggestion;
use cratarr_incoming::app::intake_card::confirm;
use cratarr_incoming::app::intake_card::suggested;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use super::testing::{Fx, by, ms, salt, salt_bandcamp, salt_files, salt_lines, salt_lines_as};
use crate::app::testing::IN2;
use cratarr_discography::discography_catalogue::{CatalogueReferences, CatalogueTracklists, CatalogueRecordRows};
use cratarr_base::app::base_data::BaseData;
use crate::app::app_serve::AppServe;
use cratarr_index::index_data::IndexData;
use cratarr_records::app::records_catalogue::RecordsCatalogue;
use cratarr_listening::app::listening_data::UserDataImports;

const MUSIC: i64 = 0;

/// Salt Lines' three lists kept for the record `salt_lines_as(also)` made.
fn salt_kept(fx: &Fx, r: i64, also: &str) {
    crate::app::testing::keep(fx, r, "musicbrainz", "release", &format!("R70{also}"), &salt(10));
    crate::app::testing::keep(fx, r, "bandcamp", "album", &format!("P70{also}"), &salt_bandcamp());
    crate::app::testing::keep(fx, r, "discogs", "release", &format!("D70{also}"), &salt(12));
}

/// F53.3: every source named, in whatever order they answered. Salt Lines, IN2 holding S1–S10 (and its twelve-track twin,
/// S1–S12); three runs of one fixture, the lists kept MusicBrainz, Bandcamp, Discogs; Discogs, Bandcamp, MusicBrainz; Bandcamp,
/// Discogs, MusicBrainz. Once all three are kept the row is the same in every run, green by MusicBrainz and Bandcamp; while only
/// Discogs' twelve are kept, Closest to them with S11 and S12 missing, MusicBrainz and Bandcamp named as waiting; the twin whole by
/// Discogs' twelve alone, by V10 with S11 and S12 extra, then whole by both with no version named. Never two runs differing at the
/// end; never the first answer named alone. Red first: today's row reads MusicBrainz's match only.
#[tokio::test]
async fn the_which_release_row_reads_every_kept_list() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let mut ends = Vec::new();
    for order in [["musicbrainz", "bandcamp", "discogs"], ["discogs", "bandcamp", "musicbrainz"], ["bandcamp", "discogs", "musicbrainz"]] {
        let fx = crate::app::testing::new();
        let (salt_r, twin) = (salt_lines(&fx), salt_lines_twin(&fx));
        crate::app::testing::copy(&fx, salt_r, IN2, &salt_files(10));
        crate::app::testing::copy(&fx, twin, IN2, &salt_files(12));
        let mut kept: Vec<&str> = Vec::new();
        for source in order {
            for (r, also) in [(salt_r, ""), (twin, "t")] {
                match source {
                    "musicbrainz" => crate::app::testing::keep(&fx, r, "musicbrainz", "release", &format!("R70{also}"), &salt(10)),
                    "bandcamp" => crate::app::testing::keep(&fx, r, "bandcamp", "album", &format!("P70{also}"), &salt_bandcamp()),
                    _ => crate::app::testing::keep(&fx, r, "discogs", "release", &format!("D70{also}"), &salt(12)),
                }
            }
            kept.push(source);
            let (row, twin_row) = (crate::app::testing::row(&fx, salt_r, IN2), crate::app::testing::row(&fx, twin, IN2));
            match kept.as_slice() {
                ["discogs"] => {
                    assert_eq!((row.release.state, by(&row)), (State::Closest, vec!["discogs"]), "{order:?}: {row:?}");
                    let missing: Vec<&str> = row.release.differ.iter().filter(|d| d.what == What::Missing).map(|d| d.title.as_str()).collect();
                    assert_eq!(missing, ["S11", "S12"]);
                    assert_eq!(row.release.waiting, ["musicbrainz", "bandcamp"], "the others named as waiting: {}", row.check.said);
                    assert!(row.check.said.contains("MusicBrainz and Bandcamp not read yet"), "{}", row.check.said);
                    assert_eq!((twin_row.release.state, by(&twin_row)), (State::Agrees, vec!["discogs"]));
                    assert_eq!(twin_row.check.said, "Matches Discogs: all 12 tracks; MusicBrainz and Bandcamp not read yet");
                }
                [_] if !kept.contains(&"discogs") => {
                    assert_eq!(row.release.state, State::Agrees, "{order:?}");
                    assert_eq!((twin_row.release.state, twin_row.release.version.is_some()), (State::Agrees, true), "whole by V10: {twin_row:?}");
                    let extra: Vec<&str> = twin_row.release.differ.iter().filter(|d| d.what == What::Extra).map(|d| d.title.as_str()).collect();
                    assert_eq!(extra, ["S11", "S12"], "S11 and S12 extra, green");
                }
                _ => {}
            }
        }
        let (row, twin_row) = (crate::app::testing::row(&fx, salt_r, IN2), crate::app::testing::row(&fx, twin, IN2));
        assert_eq!((row.check.state, by(&row)), (CheckState::Green, vec!["musicbrainz", "bandcamp"]), "{order:?}");
        assert_eq!(row.check.said, "Matches MusicBrainz and Bandcamp: all 10 tracks");
        assert_eq!((twin_row.release.state, twin_row.release.version, twin_row.release.by.len()), (State::Agrees, None, 0), "the twin: whole, no version named");
        ends.push((row.check.clone(), twin_row.check.clone()));
    }
    assert!(ends.windows(2).all(|w| w[0] == w[1]), "one row in every run: {ends:?}");
}

/// The twin of Salt Lines (its twelve-track copy), on a record of its own, its references its own.
fn salt_lines_twin(fx: &Fx) -> i64 {
    salt_lines_as(fx, "t")
}

/// F53.2: Kelpe's "Answered EP", a Soulseek arrival on its request's record (the join WM.9 makes, a pin), names Bandcamp. al-140
/// holds its Bandcamp page by a link and its list of five; IN2 holds the five. The row green, "Matches Bandcamp: all 5 tracks", by
/// Bandcamp alone; each track line Bandcamp's length; with every other check green, Keep suggested. Never "No source knows it";
/// never a search for it (its reference is sure); never the read asking anything. Red first: today's row reads red.
#[tokio::test]
async fn kelpes_arrival_names_bandcamp() {
    use cratarr_records::app::references_door::StandIn;
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let kelpe = crate::app::testing::record(&fx, "Answered EP");
    crate::app::testing::refer(&fx, kelpe, "bandcamp", "album", "https://kelpe.bandcamp.com/album/answered-ep", "link");
    let five: Vec<(String, Option<i64>)> = (1..=5).map(|i| (format!("K{i}"), Some(ms(i)))).collect();
    crate::app::testing::keep(&fx, kelpe, "bandcamp", "album", "https://kelpe.bandcamp.com/album/answered-ep", &five);
    crate::app::testing::copy(&fx, kelpe, IN2, &(1..=5).map(|i| (i, format!("K{i}"), ms(i) + 400)).collect::<Vec<_>>());
    let row = crate::app::testing::row(&fx, kelpe, IN2);
    assert_eq!((row.check.state, row.check.said.as_str(), by(&row)), (CheckState::Green, "Matches Bandcamp: all 5 tracks", vec!["bandcamp"]), "{row:?}");
    for i in 0..5 {
        let (len, said) = track_says(&row.release, i).expect("each track line its reference length");
        assert!(said.starts_with("Bandcamp says") && len == ms(i as u32 + 1), "{said}");
    }
    let green = |key| Check { key, state: CheckState::Green, said: String::new() };
    assert_eq!(suggested(&[row.check.clone(), green(CheckKey::Acoustid), green(CheckKey::Sound), green(CheckKey::OneRecord)]), Some(Suggestion::Keep));
    let door = StandIn::new();
    let door = Arc::new(door);
    assert!(cratarr_incoming::app::arrival_job::begin_through(fx.served.catalogue.clone(), fx.served.userdata.clone(), fx.served.outside.clone(), kelpe, door.clone()).await.is_none(), "its reference is sure: no search");
    assert!(door.asked().is_empty(), "nothing asked for it");
}

/// F53.4 (the card): each track line says its version's sources. Salt Lines, S10 10:38 in every list, IN2's S10 2:00: Closest,
/// "MusicBrainz and Bandcamp, 10 tracks; track 10's length differs (2:00 against 10:38)", each line "MusicBrainz, Bandcamp say …",
/// S10's none. Tide Book's "T10" (3:11) agrees with Discogs' "T10 (Edit)" (3:10): its lines say Discogs. Never a line saying
/// MusicBrainz where MusicBrainz is not in the version named. Red first: today's lines say MusicBrainz's match.
#[tokio::test]
async fn a_track_line_says_its_versions_sources() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let r = salt_lines(&fx);
    let long = |n: u32| -> Vec<(String, Option<i64>)> { (1..=n).map(|i| (format!("S{i}"), Some(if i == 10 { 638_000 } else { ms(i) }))).collect() };
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R70", &long(10));
    crate::app::testing::keep(&fx, r, "bandcamp", "album", "P70", &long(10));
    crate::app::testing::keep(&fx, r, "discogs", "release", "D70", &long(12));
    let mut files = salt_files(10);
    files[9].2 = 120_000;
    crate::app::testing::copy(&fx, r, IN2, &files);
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!(row.check.said, "Closest: MusicBrainz and Bandcamp, 10 tracks; track 10's length differs (2:00 against 10:38)");
    let lines: Vec<Option<String>> = (0..10).map(|i| track_says(&row.release, i).map(|(_, s)| s)).collect();
    assert!(lines[..9].iter().all(|l| l.as_deref().is_some_and(|l| l.starts_with("MusicBrainz, Bandcamp say"))), "{lines:?}");
    assert_eq!(lines[9], None, "track 10's file pairs none");
    // Tide Book: MusicBrainz's T10 7:40, Discogs' "T10 (Edit)" 3:10, the file "T10" 3:11.
    let tide = crate::app::testing::record(&fx, "Tide Book");
    crate::app::testing::refer(&fx, tide, "musicbrainz", "release", "R71", "link");
    crate::app::testing::refer(&fx, tide, "discogs", "release", "D71", "link");
    crate::app::testing::keep(&fx, tide, "musicbrainz", "release", "R71", &(1..=10).map(|i| (format!("T{i}"), Some(if i == 10 { 460_000 } else { ms(i) }))).collect::<Vec<_>>());
    crate::app::testing::keep(&fx, tide, "discogs", "release", "D71", &(1..=10).map(|i| if i == 10 { ("T10 (Edit)".to_string(), Some(190_000)) } else { (format!("T{i}"), Some(ms(i))) }).collect::<Vec<_>>());
    crate::app::testing::copy(&fx, tide, IN2, &(1..=10).map(|i| if i == 10 { (10, "T10".to_string(), 191_000) } else { (i, format!("T{i}"), ms(i)) }).collect::<Vec<_>>());
    let row = crate::app::testing::row(&fx, tide, IN2);
    assert_eq!((row.check.said.as_str(), by(&row)), ("Matches Discogs: all 10 tracks", vec!["discogs"]));
    assert!((0..10).all(|i| track_says(&row.release, i).is_some_and(|(_, s)| s.starts_with("Discogs says"))), "never MusicBrainz's");
}

/// F53.5 (the card's words): Grey Shore's two MusicBrainz releases, R141a (2013) and R141b (2015, G3 6 s longer), both kept; IN2
/// holds R141b's G3. "Matches MusicBrainz's 2015 release: all 10 tracks". Never R141a for being read first.
#[tokio::test]
async fn the_row_names_the_release_it_matches_on_the_card() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let grey = crate::app::testing::record(&fx, "Grey Shore");
    for (value, g3, year) in [("R141a", ms(3), "2013"), ("R141b", ms(3) + 6_000, "2015")] {
        crate::app::testing::refer(&fx, grey, "musicbrainz", "release", value, "link");
        crate::app::testing::keep(&fx, grey, "musicbrainz", "release", value, &(1..=10).map(|i| (format!("G{i}"), Some(if i == 3 { g3 } else { ms(i) }))).collect::<Vec<_>>());
        { let cat = crate::app::testing::cat(&fx); cat.file().write_blocking(|cat_tx| cat.said(cat_tx, grey, "year", "musicbrainz", &cratarr_discography::discography_catalogue::facts::of_ref("release", value), Some(year), 1)) }.unwrap();
    }
    crate::app::testing::copy(&fx, grey, IN2, &(1..=10).map(|i| (i, format!("G{i}"), if i == 3 { ms(3) + 6_000 } else { ms(i) })).collect::<Vec<_>>());
    let row = crate::app::testing::row(&fx, grey, IN2);
    assert_eq!(row.check.said, "Matches MusicBrainz's 2015 release: all 10 tracks");
    assert_eq!(row.release.releases.iter().map(|r| r.value.as_str()).collect::<Vec<_>>(), ["R141b"]);
}

/// F53.8: red only where no source references the record. (a) al-142, only Last.fm's kept words: no list; (b) Salt Lines, every
/// source switched off since its lists were kept: the kept lists judge; (c) its references kept, no list read, MusicBrainz switched
/// off: waiting on Discogs and Bandcamp; (d) al-143, no reference, its searches answered with nothing: red, the only red; (e) its
/// two guesses, neither pairing whole: amber, both named. Never red on (a), (b), (c), (e); never the read storing or asking anything.
/// Red first: today's row reads red without MusicBrainz's match or Discogs' facts.
#[tokio::test]
async fn red_only_where_no_source_references_it() {
    use cratarr_store::{
        app::switches::BANDCAMP, app::switches::DISCOGS, app::switches::MUSICBRAINZ, app::switches::set_for_tests,
    };
    let state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    // (a) Last.fm's words alone.
    let low = crate::app::testing::record(&fx, "Low Fields");
    let words = [cratarr_store::userdata::words::RawWord { word: "idm".into(), kind: "tag".into(), weight: 1.0 }, cratarr_store::userdata::words::RawWord { word: "ambient".into(), kind: "tag".into(), weight: 0.8 }];
    fx.served.userdata.file().write_blocking(|ud_tx| fx.served.userdata.set_words(ud_tx, &ids::record(low), "lastfm", &words, true, 1)).unwrap();
    crate::app::testing::copy(&fx, low, IN2, &salt_files(10));
    let a = crate::app::testing::row(&fx, low, IN2);
    assert_eq!((a.release.state, a.check.state, a.check.said.as_str()), (State::NoList, CheckState::Amber, "No source gives its tracklist"));
    // (b) Every source switched off since its lists were kept.
    let salt_r = salt_lines(&fx);
    crate::app::testing::keep(&fx, salt_r, "musicbrainz", "release", "R70", &salt(10));
    crate::app::testing::keep(&fx, salt_r, "bandcamp", "album", "P70", &salt_bandcamp());
    crate::app::testing::keep(&fx, salt_r, "discogs", "release", "D70", &salt(12));
    crate::app::testing::copy(&fx, salt_r, IN2, &salt_files(10));
    let was: Vec<(&'static str, bool)> = [MUSICBRAINZ, DISCOGS, BANDCAMP].into_iter().map(|s| (s, set_for_tests(state.held(), s, false))).collect();
    let b = crate::app::testing::row(&fx, salt_r, IN2);
    assert_eq!((b.check.state, by(&b)), (CheckState::Green, vec!["musicbrainz", "bandcamp"]), "the kept lists judge: {b:?}");
    for (s, on) in was {
        set_for_tests(state.held(), s, on);
    }
    // (c) Its references kept, no list read; MusicBrainz switched off, Discogs and Bandcamp not asked.
    let unread = salt_lines_twin(&fx);
    crate::app::testing::copy(&fx, unread, IN2, &salt_files(10));
    let was = set_for_tests(state.held(), MUSICBRAINZ, false);
    let c = crate::app::testing::row(&fx, unread, IN2);
    set_for_tests(state.held(), MUSICBRAINZ, was);
    assert_eq!((c.release.state, c.release.waiting.clone()), (State::Waiting, vec!["discogs".to_string(), "bandcamp".to_string()]), "{c:?}");
    // (d) No reference at all, its searches answered with nothing.
    let none = crate::app::testing::record(&fx, "Untitled Shore");
    crate::app::testing::copy(&fx, none, IN2, &salt_files(10));
    for source in ["musicbrainz", "discogs"] {
        fx.served.userdata.file().write_blocking(|ud_tx| fx.served.userdata.set_import_choice(ud_tx, &format!("arrival:searched:{source}:{}", ids::record(none)), "1")).unwrap();
    }
    let d = crate::app::testing::row(&fx, none, IN2);
    assert_eq!((d.check.state, d.check.said.as_str()), (CheckState::Red, "No source knows it"));
    // (e) Two guesses, neither pairing whole.
    let guessed = crate::app::testing::record(&fx, "Untitled Shore (guessed)");
    crate::app::testing::copy(&fx, guessed, IN2, &salt_files(10));
    crate::app::testing::refer(&fx, guessed, "musicbrainz", "release", "R143", "search");
    crate::app::testing::keep(&fx, guessed, "musicbrainz", "release", "R143", &(1..=10).map(|i| (format!("S{i}"), Some(if i == 7 { ms(7) + 6_000 } else { ms(i) }))).collect::<Vec<_>>());
    crate::app::testing::refer(&fx, guessed, "discogs", "master", "D143", "search");
    crate::app::testing::keep(&fx, guessed, "discogs", "master", "D143", &(1..=10).map(|i| (format!("S{i}"), None)).collect::<Vec<_>>());
    let e = crate::app::testing::row(&fx, guessed, IN2);
    assert_eq!((e.release.state, e.check.state), (State::Guessed, CheckState::Amber), "{e:?}");
    assert_eq!(e.release.guesses.iter().map(|g| g.reference.value.as_str()).collect::<Vec<_>>(), ["R143", "D143"]);
    for row in [&a, &b, &c, &e] {
        assert_ne!(row.check.state, CheckState::Red);
    }
}

/// F53.8 (f): 0.17's carried certain match, judged by today's pairing (the owner's 02:32): al-145's R145, `how` "search", never
/// confirmed. (f1) its list not read: a guess; (f2) MUSIC's copy pairs whole with its list both ways: a reference, the IN2 arrival
/// green by it; (f3) MUSIC's track 4 6 s longer: a guess; (f4) only the arrival pairs whole: a guess (C15), no count shown. Never
/// the stored "certain" label read; never the arrival confirming by its own pairing. Red first: today's row reads the stored match.
#[tokio::test]
async fn a_carried_match_is_judged_by_todays_pairing() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let field = |fx: &Fx| -> i64 {
        let r = crate::app::testing::record(&fx, "Field Notes");
        crate::app::testing::refer(&fx, r, "musicbrainz", "release", "R145", "search");
        crate::app::testing::copy(&fx, r, IN2, &salt_files(10));
        r
    };
    // (f1)
    let fx = crate::app::testing::new();
    let r = field(&fx);
    let f1 = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((f1.release.state, f1.check.state), (State::Guessed, CheckState::Amber));
    assert_eq!(f1.release.guesses.iter().map(|g| g.reference.value.as_str()).collect::<Vec<_>>(), ["R145"]);
    // (f2)
    let fx = crate::app::testing::new();
    let r = field(&fx);
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R145", &salt(10));
    crate::app::testing::copy(&fx, r, MUSIC, &(1..=10).map(|i| (i, format!("S{i}"), ms(i) + 500)).collect::<Vec<_>>());
    let f2 = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((f2.check.state, f2.check.said.as_str()), (CheckState::Green, "Matches MusicBrainz: all 10 tracks"), "{f2:?}");
    // (f3)
    let fx = crate::app::testing::new();
    let r = field(&fx);
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R145", &salt(10));
    crate::app::testing::copy(&fx, r, MUSIC, &(1..=10).map(|i| (i, format!("S{i}"), if i == 4 { ms(4) + 6_000 } else { ms(i) })).collect::<Vec<_>>());
    let f3 = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((f3.release.state, f3.check.state), (State::Guessed, CheckState::Amber));
    // (f4)
    let fx = crate::app::testing::new();
    let r = field(&fx);
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R145", &salt(10));
    let f4 = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((f4.release.state, f4.check.state), (State::Guessed, CheckState::Amber), "the arrival confirms nothing (C15): {f4:?}");
    assert!(!crate::app::testing::whole(&fx, r, IN2), "a guess never makes the copy whole: no count shows");
}

/// F53.9 (kind 3): a busy source never holds the row. Salt Lines, IN2 holding S1–S10, Bandcamp's ten kept, MusicBrainz answering
/// 503 (its turn held) and Discogs not asked: green by Bandcamp, MusicBrainz named as not answering; Discogs' twelve kept after:
/// unchanged; MusicBrainz's ten after it answers: by MusicBrainz and Bandcamp. Each change logged for the open section (LV1). Never
/// the whole row waiting on MusicBrainz; never the read asking it. Red first: today's row waits on MusicBrainz.
#[tokio::test]
async fn a_busy_source_never_holds_the_row() {
    use cratarr_core::app::reach::stand_ins::StandIns;
    let _state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| None)).await;
    let fx = crate::app::testing::new();
    let r = salt_lines(&fx);
    crate::app::testing::copy(&fx, r, IN2, &salt_files(10));
    crate::app::testing::keep(&fx, r, "bandcamp", "album", "P70", &salt_bandcamp());
    // Its server's MusicBrainz turn (the seam: each server's outside services hold their own).
    let outside = fx.served.outside.clone();
    let held = outside.turn(cratarr_outside::app::outside::Source::MusicBrainz).as_held();
    outside.turn(cratarr_outside::app::outside::Source::MusicBrainz).hold_until(cratarr_core::app::moment::now_secs() + 600, None);
    let logged = |before: i64| {
        fx.served.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
        let now = fx.served.userdata.change_rev().unwrap();
        assert!(now > before, "the change reaches the open section (LV1): {now} > {before}");
        now
    };
    let rev = fx.served.userdata.change_rev().unwrap();
    let t = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((t.check.state, by(&t)), (CheckState::Green, vec!["bandcamp"]), "{t:?}");
    assert!(t.check.said.starts_with("Matches Bandcamp: all 10 tracks") && t.check.said.contains("MusicBrainz didn't answer; asked again later"), "{}", t.check.said);
    crate::app::testing::keep(&fx, r, "discogs", "release", "D70", &salt(12));
    let rev = logged(rev);
    let t10 = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((t10.check.state, by(&t10)), (CheckState::Green, vec!["bandcamp"]), "Discogs' twelve differ and are not named");
    outside.turn(cratarr_outside::app::outside::Source::MusicBrainz).put_back(held);
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R70", &salt(10));
    logged(rev);
    let after = crate::app::testing::row(&fx, r, IN2);
    assert_eq!(after.check.said, "Matches MusicBrainz and Bandcamp: all 10 tracks");
    assert!(stand_ins.asked().is_empty(), "the reads asked nothing: {:?}", stand_ins.asked());
}

/// F53.10 (kind 6): the row, the holding and Versions read one rule. Every copy of F53.1 (a)–(i) and F53.6 (with the pick) on its
/// record in IN2: the row Agrees exactly where the holding reads the copy whole; its `by` the version's own sources; never "has of"
/// counts said from the named version. Red first: on F53.1 (b)'s copy, today's row is amber while the holding reads it whole.
#[tokio::test]
async fn the_row_and_the_holding_agree() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let low = |ns: &[u32]| -> Vec<(String, Option<i64>)> { ns.iter().map(|n| (format!("L{n}"), Some(ms(*n)))).collect() };
    let low_files = |ns: &[u32]| -> Vec<(u32, String, i64)> { ns.iter().zip(1..).map(|(n, place)| (place, format!("L{n}"), ms(*n))).collect() };
    let mut cases: Vec<(&str, i64, Option<Reference>)> = Vec::new();
    for (name, files) in [("a", salt_files(10)), ("b", salt_files(12)), ("d", salt_files(9))] {
        let r = salt_lines_as(&fx, name);
        salt_kept(&fx, r, name);
        crate::app::testing::copy(&fx, r, IN2, &files);
        cases.push((name, r, None));
    }
    // (c) S7 5 s longer; (e) "S4 (Bonus Track)"; (f) "S10 (Live)".
    for (name, n, title, delta) in [("c", 7u32, "S7", 5_000i64), ("e", 4, "S4 (Bonus Track)", 0), ("f", 10, "S10 (Live)", 900)] {
        let r = salt_lines_as(&fx, name);
        salt_kept(&fx, r, name);
        let mut files = salt_files(10);
        files[n as usize - 1] = (n, title.to_string(), ms(n) + delta);
        crate::app::testing::copy(&fx, r, IN2, &files);
        cases.push((name, r, None));
    }
    // (g) V10 alone kept, S1–S12.
    let g = crate::app::testing::record(&fx, "Salt Lines (g)");
    crate::app::testing::refer(&fx, g, "musicbrainz", "release", "R70g", "group");
    crate::app::testing::keep(&fx, g, "musicbrainz", "release", "R70g", &salt(10));
    crate::app::testing::copy(&fx, g, IN2, &salt_files(12));
    cases.push(("g", g, None));
    // (h), (i) Low Ceiling.
    for (name, ns) in [("h", vec![1, 2, 3, 4, 5, 6, 7, 8, 10, 11]), ("i", vec![1, 2, 3, 4, 5, 6, 7, 8, 10])] {
        let r = crate::app::testing::record(&fx, "Low Ceiling");
        crate::app::testing::refer(&fx, r, "musicbrainz", "release", &format!("R72{name}"), "link");
        crate::app::testing::refer(&fx, r, "discogs", "release", &format!("D72{name}"), "link");
        crate::app::testing::keep(&fx, r, "musicbrainz", "release", &format!("R72{name}"), &low(&[1, 2, 3, 4, 5, 6, 7, 8, 9]));
        crate::app::testing::keep(&fx, r, "discogs", "release", &format!("D72{name}"), &low(&[1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12]));
        crate::app::testing::copy(&fx, r, IN2, &low_files(&ns));
        cases.push((name, r, None));
    }
    // F53.6: root's pick of Discogs' twelve, (a) S1–S12, (b) S1–S10.
    for (name, n) in [("6a", 12), ("6b", 10)] {
        let r = crate::app::testing::record(&fx, "Salt Lines (picked)");
        let value = format!("D70{name}");
        crate::app::testing::refer(&fx, r, "musicbrainz", "release", &format!("R70{name}"), "group");
        crate::app::testing::refer(&fx, r, "discogs", "release", &value, "link");
        crate::app::testing::keep(&fx, r, "musicbrainz", "release", &format!("R70{name}"), &salt(10));
        crate::app::testing::keep(&fx, r, "discogs", "release", &value, &salt(12));
        let pick = Reference::new("discogs", "release", &value);
        assert!({ let cat = crate::app::testing::cat(&fx); cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, r, Some(&pick))) }.unwrap());
        crate::app::testing::copy(&fx, r, IN2, &salt_files(n));
        cases.push((name, r, Some(pick)));
    }
    for (name, r, pick) in cases {
        let row = crate::app::testing::row(&fx, r, IN2);
        let whole = crate::app::testing::whole(&fx, r, IN2);
        assert_eq!(row.release.state == State::Agrees, whole, "{name}: the row Agrees exactly where the copy is whole: {row:?}");
        if !whole {
            assert_eq!(row.release.state, State::Closest, "{name}: Closest exactly where it is not");
        }
        if let Some(i) = row.release.version {
            assert_eq!(row.release.by, row.versions[i].by, "{name}: the version's own sources");
        }
        if pick.is_some() {
            assert!(row.release.picked || row.release.version.is_none(), "{name}: the pick judges");
        }
        assert!(!row.check.said.contains(" of "), "{name}: no count of the named version said as the holding's: {}", row.check.said);
    }
}

/// F53.12: a Lidarr arrival named by its files' release, every source of it compared. al-144's files name R144 (sure); MusicBrainz's
/// link names D144 and P144; MusicBrainz's eleven and Bandcamp's agree, Discogs' eleven without lengths agree by titles: "Matches
/// MusicBrainz, Discogs and Bandcamp: all 11 tracks". C12: a file 6 s off stays a length difference though every title agrees. Never
/// a search for it. Red first: today's row names "a MusicBrainz edition" alone.
#[tokio::test]
async fn a_files_release_arrival_names_every_agreeing_source() {
    use cratarr_records::app::references_door::StandIn;
    let _state = cratarr_records::app::references::TestState::set().await;
    let night = |n: u32| -> Vec<(String, Option<i64>)> { (1..=n).map(|i| (format!("N{i}"), Some(ms(i)))).collect() };
    let build = |fx: &Fx, off: Option<u32>| -> i64 {
        let r = crate::app::testing::record(&fx, "Night Ferry II");
        crate::app::testing::refer(&fx, r, "musicbrainz", "release", "R144", "files");
        crate::app::testing::refer(&fx, r, "discogs", "release", "D144", "link");
        crate::app::testing::refer(&fx, r, "bandcamp", "album", "P144", "link");
        crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R144", &night(11));
        crate::app::testing::keep(&fx, r, "bandcamp", "album", "P144", &(1..=11).map(|i| (format!("N{i}"), Some(ms(i) + 700))).collect::<Vec<_>>());
        crate::app::testing::keep(&fx, r, "discogs", "release", "D144", &(1..=11).map(|i| (format!("N{i}"), None)).collect::<Vec<_>>());
        crate::app::testing::copy(&fx, r, IN2, &(1..=11).map(|i| (i, format!("N{i}"), if Some(i) == off { ms(i) + 6_000 } else { ms(i) })).collect::<Vec<_>>());
        r
    };
    let fx = crate::app::testing::new();
    let r = build(&fx, None);
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((row.check.state, row.check.said.as_str()), (CheckState::Green, "Matches MusicBrainz, Discogs and Bandcamp: all 11 tracks"), "{row:?}");
    let door = Arc::new(StandIn::new());
    assert!(cratarr_incoming::app::arrival_job::begin_through(fx.served.catalogue.clone(), fx.served.userdata.clone(), fx.served.outside.clone(), r, door.clone()).await.is_none());
    assert!(door.asked().is_empty(), "its files name its release: no search");
    let fx = crate::app::testing::new();
    let off = build(&fx, Some(5));
    let row = crate::app::testing::row(&fx, off, IN2);
    assert_eq!(row.release.state, State::Closest, "never whole by Discogs' lengthless list beside one with lengths (C12): {row:?}");
    assert!(matches!(row.release.differ.as_slice(), [d] if matches!(d.what, What::Length { .. })), "{row:?}");
}

/// The database as the reads may never change it: its references, lists, facts and the arrival's marks.
fn kept_rows(fx: &Fx, record: i64) -> (Vec<String>, usize, usize, usize, Option<String>) {
    let refs: Vec<String> = crate::app::testing::cat(fx).references_of(&ids::record(record)).unwrap().into_iter().map(|(r, row)| format!("{}:{}:{} {} {}", r.source, r.kind, r.value, row.how, row.confirmed)).collect();
    let lists = crate::app::testing::cat(fx).lists_kept(record).unwrap().len();
    let facts = crate::app::testing::cat(fx).facts_said(record).unwrap().len();
    let marks = fx.served.userdata.import_choices("arrival:").unwrap().len();
    let counting = crate::app::testing::cat(fx).record(record).unwrap().unwrap().counting;
    (refs, lists, facts, marks, counting)
}

/// The untitled record arriving in Incoming (its folder's library an Incoming one), with the references' test state held and no
/// outside answer stood in: the two guards, which the test holds while it runs, its fixture and the record.
async fn arriving() -> (cratarr_records::app::references::TestState, cratarr_core::app::reach::stand_ins::StandIns, Fx, i64) {
    let state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = cratarr_core::app::reach::stand_ins::StandIns::set(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| None)).await;
    let fx = crate::app::testing::new();
    fx.served.library.set_kinds(vec![(MUSIC, cratarr_domain::settings::LibraryKind::Main), (IN2, cratarr_domain::settings::LibraryKind::Incoming)]);
    let r = untitled(&fx);
    (state, stand_ins, fx, r)
}

/// `al-143`'s shape: made by an arrival's tags in IN2 (a folder dropped in by hand: no item, no ids), no reference, ten files.
fn untitled(fx: &Fx) -> i64 {
    let r = crate::app::testing::record(fx, "Untitled Shore");
    crate::app::testing::copy(fx, r, IN2, &salt_files(10));
    r
}

/// The stand-in door F53.7 (b) asks through: MusicBrainz's search finding R143 (ten tracks with lengths, each within 1 s of the
/// files; track 7 `off` ms longer where given), Discogs' finding D143 (ten tracks, no lengths, the titles agreeing). It answers
/// nothing of Bandcamp's: a question of it is a violation.
fn door_for(off: i64) -> Arc<cratarr_records::app::references_door::StandIn> {
    use cratarr_records::{
        app::references_door::About, app::references_door::Candidate, app::references_door::Listing,
        app::references_door::StandIn,
    };
    let mb: Vec<RefTrack> = (1..=10).map(|i| RefTrack { side: None, disc: 1, position: i, title: format!("S{i}"), length_ms: Some(ms(i) + 300 + if i == 7 { off } else { 0 }), recording: Some(format!("rec-{i}")) }).collect();
    let dc: Vec<RefTrack> = (1..=10).map(|i| RefTrack { side: None, disc: 1, position: i, title: format!("S{i}"), length_ms: None, recording: None }).collect();
    let about = About { title: "Untitled Shore".into(), artist: "Glass Harbour".into(), year: Some(2019), ..About::default() };
    Arc::new(
        StandIn::new()
            .find("Glass Harbour", "Untitled Shore", vec![Candidate { id: "R143".into(), score: 100, tracks: Some(10) }])
            .masters("Glass Harbour", "Untitled Shore", vec![Candidate { id: "D143".into(), score: 100, tracks: None }])
            .tracklist(Ref::new("musicbrainz", "release", "R143"), Some(Listing { tracks: mb, about: Some(about), ..Listing::default() }))
            .tracklist(Ref::new("discogs", "master", "D143"), Some(Listing { tracks: dc, ..Listing::default() })),
    )
}

/// Runs the arrival's job for `record` through `door` to its end (begun as the record pass begins it, no one placing it).
async fn job(fx: &Fx, record: i64, door: Arc<cratarr_records::app::references_door::StandIn>) {
    let task = cratarr_incoming::app::arrival_job::begin_through(fx.served.catalogue.clone(), fx.served.userdata.clone(), fx.served.outside.clone(), record, door).await.expect("the arrival's job begun");
    let id = format!("job:{}", task.id);
    for _ in 0..1000 {
        if cratarr_runner::runner().rows().iter().all(|r| r.id != id) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the arrival's job never ended");
}

/// Whether a job of the arrival's or the hearing's kind runs now (the reads begin none).
fn arrival_jobs_running() -> bool {
    cratarr_runner::runner().rows().iter().any(|r| r.kind == cratarr_incoming::app::arrival_job::KIND || r.kind == cratarr_incoming::app::intake_card::KIND)
}

/// F53.7 (b): opening the arrival makes nothing. al-143, no reference; the section read before the job's searches answer, after, and
/// once more: no source asked (every stand-in counts zero from the reads), no task begun, nothing stored. While the searches haven't
/// answered the row waits on them, never red. The job (begun by the record pass, no one placing it) asks MusicBrainz's search and
/// Discogs' once each, never Bandcamp, keeps each candidate (`how` "search", not confirmed) and its list, no "certain" label and no
/// count. Red first: today's read searches MusicBrainz and stores its match.
#[tokio::test]
async fn opening_the_arrival_makes_nothing() {
    use cratarr_core::app::reach::stand_ins::StandIns;
    use cratarr_records::app::references_door::Asked;
    let _state = cratarr_records::app::references::TestState::set().await;
    let stand_ins = StandIns::set(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| None)).await;
    let fx = crate::app::testing::new();
    let r = untitled(&fx);
    let before = kept_rows(&fx, r);
    let first = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((first.check.state, first.release.waiting.clone()), (CheckState::Waiting, vec!["musicbrainz".to_string(), "discogs".to_string()]), "waits on the searches, never red: {first:?}");
    assert_eq!(kept_rows(&fx, r), before, "the read stored nothing");
    assert!(!arrival_jobs_running(), "the read began nothing");
    let door = door_for(0);
    job(&fx, r, door.clone()).await;
    let asked = door.asked();
    assert_eq!(asked.iter().filter(|a| matches!(a, Asked::Find(..))).count(), 1, "MusicBrainz's search once: {asked:?}");
    assert_eq!(asked.iter().filter(|a| matches!(a, Asked::FindMasters(..))).count(), 1, "Discogs' once");
    assert!(asked.iter().all(|a| !matches!(a, Asked::Tracklist(t) if t.source == "bandcamp")), "never Bandcamp");
    assert!(door.violations().is_empty(), "{:?}", door.violations());
    let (refs, lists, _, _, counting) = kept_rows(&fx, r);
    assert_eq!(refs, ["discogs:master:D143 search false", "musicbrainz:release:R143 search false"], "each candidate a guess");
    assert_eq!((lists, counting), (2, None), "each list kept; no count worked out");
    let after = kept_rows(&fx, r);
    for _ in 0..2 {
        let _ = crate::app::testing::row(&fx, r, IN2);
        assert_eq!(kept_rows(&fx, r), after, "the reads after store nothing");
    }
    assert!(stand_ins.asked().is_empty(), "no outside ask from the reads or past the door: {:?}", stand_ins.asked());
    // Asked once: begun again, nothing more.
    assert!(cratarr_incoming::app::arrival_job::begin_through(fx.served.catalogue.clone(), fx.served.userdata.clone(), fx.served.outside.clone(), r, door.clone()).await.is_none(), "each search once");
}

/// The audit of 0.18.8 (M2): MusicBrainz's search refused (a pause) failed the whole job: no refusal kept, Discogs never asked, and
/// nothing asked again until the next restart. Now the refusal is kept per source with S2.3's backoff and the other source is asked;
/// within the backoff nothing begins, and once it has passed the watch's round (`again_through`) asks again, with no new build.
#[tokio::test]
async fn a_refused_arrival_search_is_asked_again_after_its_backoff() {
    use cratarr_records::{app::references_door::Asked, app::references_door::StandIn};
    let (_state, _stand_ins, fx, r) = arriving().await;
    let subject = ids::record(r);
    let paused = || anyhow::Error::new(cratarr_outside::app::turn::Paused { source: "MusicBrainz", until: 0, unreachable: false });
    let door = Arc::new(StandIn::new().find_fails("Glass Harbour", "Untitled Shore", paused).masters("Glass Harbour", "Untitled Shore", Vec::new()));
    job(&fx, r, door.clone()).await;
    let key = cratarr_incoming::app::arrival_job::refusal_key("musicbrainz", &subject);
    let ud = fx.served.userdata.clone();
    assert_eq!(ud.refusal(&key).unwrap().map(|(_, times)| times), Some(1), "MusicBrainz's refusal kept");
    assert!(cratarr_incoming::app::arrival_job::searched(&ud, &subject, "discogs"), "Discogs asked, though MusicBrainz refused");
    assert!(!cratarr_incoming::app::arrival_job::searched(&ud, &subject, "musicbrainz"), "MusicBrainz not marked asked");
    assert!(cratarr_incoming::app::arrival_job::begin_through(fx.served.catalogue.clone(), fx.served.userdata.clone(), fx.served.outside.clone(), r, door.clone()).await.is_none(), "within its backoff: nothing begun");
    // Its backoff passed (a second refusal, long ago: two minutes' wait, ten thousand seconds past).
    ud.file().write_blocking(|ud_tx| ud.refused(ud_tx, &key, cratarr_core::app::moment::now_secs() - 10_000)).unwrap();
    let answering = Arc::new(StandIn::new().find("Glass Harbour", "Untitled Shore", Vec::new()));
    let begun = cratarr_incoming::app::arrival_job::again_through(&crate::app::app_served::record_reader(&fx.served), answering.clone()).await;
    assert_eq!(begun.len(), 1, "asked again by the watch's round, no build");
    for _ in 0..1000 {
        if !arrival_jobs_running() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(answering.asked().iter().filter(|a| matches!(a, Asked::Find(..))).count(), 1, "MusicBrainz asked again once");
    assert!(answering.asked().iter().all(|a| !matches!(a, Asked::FindMasters(..))), "Discogs, answered, not asked again");
    assert!(answering.violations().is_empty(), "{:?}", answering.violations());
    assert_eq!(ud.refusal(&key).unwrap(), None, "answered: its refusal cleared");
    assert!(cratarr_incoming::app::arrival_job::searched(&ud, &subject, "musicbrainz"));
    assert!(cratarr_incoming::app::arrival_job::again_through(&crate::app::app_served::record_reader(&fx.served), answering).await.is_empty(), "nothing refused: nothing begun");
}

/// The review of 0.18.9 (2026-12-03, the owner: 0.19's changes): a refused search's row goes when its record is no arrival any
/// more, at the watch's round that finds it gone from Incoming, so the rows never pile up; an arrival's own row stays.
#[tokio::test]
async fn a_refusal_row_goes_once_its_record_leaves_incoming() {
    use cratarr_records::app::references_door::StandIn;
    let (_state, _stand_ins, fx, r) = arriving().await;
    let paused = || anyhow::Error::new(cratarr_outside::app::turn::Paused { source: "MusicBrainz", until: 0, unreachable: false });
    let door = Arc::new(StandIn::new().find_fails("Glass Harbour", "Untitled Shore", paused).masters("Glass Harbour", "Untitled Shore", Vec::new()));
    job(&fx, r, door).await;
    let ud = fx.served.userdata.clone();
    let held = cratarr_incoming::app::arrival_job::refusal_key("musicbrainz", &ids::record(r));
    assert!(ud.refusal(&held).unwrap().is_some(), "the arrival's refusal kept, within its backoff");
    let left = cratarr_incoming::app::arrival_job::refusal_key("musicbrainz", &ids::record(r + 100_000));
    ud.file().write_blocking(|ud_tx| ud.refused(ud_tx, &left, cratarr_core::app::moment::now_secs())).unwrap();
    let begun = cratarr_incoming::app::arrival_job::again_through(&crate::app::app_served::record_reader(&fx.served), Arc::new(StandIn::new())).await;
    assert!(begun.is_empty(), "within its backoff: nothing begun");
    assert!(ud.refusal(&held).unwrap().is_some(), "an arrival's refusal stays");
    assert_eq!(ud.refusal(&left).unwrap(), None, "no arrival any more: its refusal row goes");
}

/// S11: an arrival's search answered keeps its mark and clears its refusal in one write: a failure at the refusal keeps no
/// mark, so the source is asked again after its backoff, never marked asked with its refusal kept.
#[tokio::test]
async fn an_arrival_searchs_mark_and_its_answer_go_together() {
    use cratarr_records::app::references_door::StandIn;
    let (_state, _stand_ins, fx, r) = arriving().await;
    let subject = ids::record(r);
    let (key, ud) = (cratarr_incoming::app::arrival_job::refusal_key("musicbrainz", &subject), fx.served.userdata.clone());
    // MusicBrainz refused it once, long ago: its backoff passed.
    ud.file().write_blocking(|ud_tx| ud.refused(ud_tx, &key, cratarr_core::app::moment::now_secs() - 10_000)).unwrap();
    // Its answer not kept, as a full disk would: a TEMP trigger on the writer's own connection.
    ud.exec_for_tests("CREATE TEMP TRIGGER no_answer BEFORE DELETE ON refusals BEGIN SELECT RAISE(ABORT, 'refused'); END");
    job(&fx, r, Arc::new(StandIn::new().find("Glass Harbour", "Untitled Shore", Vec::new()).masters("Glass Harbour", "Untitled Shore", Vec::new()))).await;
    assert!(ud.refusal(&key).unwrap().is_some(), "its refusal kept");
    assert!(!cratarr_incoming::app::arrival_job::searched(&ud, &subject, "musicbrainz"), "so not marked asked: asked again after its backoff");
}

/// F53.7 (b), C15: an arrival never confirms its own find. After the job, the arrival's pairing with MusicBrainz's find is whole, but
/// an Incoming arrival isn't added yet: both finds stay guesses, the row amber, the copy not whole (no count, no delivery). Red first:
/// today's row is green by the stored "certain" label.
#[tokio::test]
async fn an_arrival_never_confirms_its_own_find() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let r = untitled(&fx);
    job(&fx, r, door_for(0)).await;
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((row.release.state, row.check.state), (State::Guessed, CheckState::Amber), "{row:?}");
    assert!(!crate::app::testing::whole(&fx, r, IN2), "a guess never makes the copy whole");
}

/// F53.7 (b), (e): the guesses shown as guesses, MusicBrainz's and Discogs' alike, each "probably", with Confirm; Keep not suggested.
/// (b) Confirm of MusicBrainz's: its list judges, green, Discogs' guess no longer shown, Keep suggested with the others green. (e) its
/// track 7 6 s longer: Confirm makes it Closest, track 7's length said, amber. Red first: no Discogs candidate beside MusicBrainz's,
/// no Confirm.
#[tokio::test]
async fn a_guess_is_named_as_a_guess() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let green = |key| Check { key, state: CheckState::Green, said: String::new() };
    for (off, after) in [(0i64, State::Agrees), (6_000, State::Closest)] {
        let fx = crate::app::testing::new();
        let r = untitled(&fx);
        job(&fx, r, door_for(off)).await;
        let row = crate::app::testing::row(&fx, r, IN2);
        assert_eq!(row.release.state, State::Guessed);
        assert_eq!(row.release.guesses.iter().map(|g| (g.reference.source.as_str(), g.reference.value.as_str())).collect::<Vec<_>>(), [("musicbrainz", "R143"), ("discogs", "D143")]);
        assert!(row.check.said.starts_with("Probably MusicBrainz's Untitled Shore or Discogs' D143"), "{}", row.check.said);
        assert_eq!(suggested(&[row.check.clone(), green(CheckKey::Acoustid)]), None, "Keep not suggested while the row is a guess");
        let mb = Reference::new("musicbrainz", "release", "R143");
        assert_eq!(confirm(&fx.served.catalogue, &ids::record(r), &mb).unwrap(), Confirmed::Kept);
        let row = crate::app::testing::row(&fx, r, IN2);
        assert_eq!((row.release.state, by(&row), row.release.guesses.len()), (after, vec!["musicbrainz"], 0), "{off}: {row:?}");
        if after == State::Agrees {
            assert_eq!(row.check.said, "Matches MusicBrainz: all 10 tracks");
            assert_eq!(suggested(&[row.check.clone(), green(CheckKey::Acoustid)]), Some(Suggestion::Keep));
        } else {
            assert!(matches!(row.release.differ.as_slice(), [d] if matches!(d.what, What::Length { .. }) && d.title == "S7"), "{row:?}");
        }
    }
}

/// F53.7 (f), C15: a main copy confirms a find. As (b), with al-143 also in MUSIC (ten files pairing whole with MusicBrainz's find,
/// each within 1 s): MusicBrainz's find is a reference by that pairing, worked out at the read, no Confirm; the arrival's row green
/// by it. Red first: today's green comes from the stored label, not MUSIC's copy.
#[tokio::test]
async fn a_main_copy_confirms_a_find() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let r = untitled(&fx);
    crate::app::testing::copy(&fx, r, MUSIC, &(1..=10).map(|i| (i, format!("S{i}"), ms(i) + 600)).collect::<Vec<_>>());
    job(&fx, r, door_for(0)).await;
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((row.check.state, row.check.said.as_str()), (CheckState::Green, "Matches MusicBrainz: all 10 tracks"), "{row:?}");
    let refs = crate::app::testing::cat(&fx).references_of(&ids::record(r)).unwrap();
    assert!(refs.iter().all(|(_, row)| row.how == "search" && !row.confirmed), "nothing stored says so: {refs:?}");
}

/// F53.7 (d), kind 4: two Confirms race, one stands. (e) after the job; root confirms MusicBrainz's candidate, then dave, his section
/// read before root's Confirm, Discogs': refused "It changed since; nothing was undone.", nothing kept; the row shows root's
/// reference. Red first: no Confirm on the row.
#[tokio::test]
async fn two_confirms_race_one_stands() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let r = untitled(&fx);
    job(&fx, r, door_for(6_000)).await;
    let daves = crate::app::testing::row(&fx, r, IN2);
    assert_eq!(daves.release.guesses.len(), 2, "dave's section shows both");
    assert_eq!(confirm(&fx.served.catalogue, &ids::record(r), &Reference::new("musicbrainz", "release", "R143")).unwrap(), Confirmed::Kept);
    let kept = kept_rows(&fx, r);
    assert_eq!(confirm(&fx.served.catalogue, &ids::record(r), &Reference::new("discogs", "master", "D143")).unwrap(), Confirmed::ChangedSince);
    assert_eq!(kept_rows(&fx, r), kept, "a refused Confirm keeps nothing");
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!(by(&row), ["musicbrainz"], "root's confirmed reference: {row:?}");
}

/// F53.7 (a), a guard on VR01's per-reference lists: a Bandcamp page 0.16's search found by name (`how` "search"), its seven kept,
/// beside Salt Lines' sure lists, IN2 holding those seven: never named as agreeing, judging nothing; the row reads as without it, and
/// shows no guess (the record has sure lists).
#[tokio::test]
async fn a_guessed_list_is_no_source_of_the_row() {
    let _state = cratarr_records::app::references::TestState::set().await;
    let fx = crate::app::testing::new();
    let r = salt_lines(&fx);
    crate::app::testing::keep(&fx, r, "musicbrainz", "release", "R70", &salt(10));
    crate::app::testing::keep(&fx, r, "bandcamp", "album", "P70", &salt_bandcamp());
    crate::app::testing::keep(&fx, r, "discogs", "release", "D70", &salt(12));
    crate::app::testing::refer(&fx, r, "bandcamp", "album", "P70s", "search");
    crate::app::testing::keep(&fx, r, "bandcamp", "album", "P70s", &salt(7));
    crate::app::testing::copy(&fx, r, IN2, &salt_files(7));
    let row = crate::app::testing::row(&fx, r, IN2);
    assert_eq!((row.release.state, by(&row)), (State::Closest, vec!["musicbrainz", "bandcamp"]), "V10 and V12 judge: {row:?}");
    assert!(row.release.releases.iter().all(|x| x.value != "P70s") && row.release.guesses.is_empty(), "the guessed page names nothing");
}
