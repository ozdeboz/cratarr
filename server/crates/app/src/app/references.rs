//! A record's references (0.14, the owner, 2026-11-02: one Health item for them): each source that may know the record
//! (MusicBrainz, Discogs, Bandcamp, AcoustID), as agreeing, differing, found (known, not compared) or missing, with what
//! it says (its tracks, year, type, page); which one counts; and whether the record was checked by hand. A record no
//! reference speaks for is Health's item.
//!
//! - **Kept in the catalogue** (decision 0100, `catalogue::records`): what each source knows the record by, and the tracklist
//!   each gives. What 0.14 kept as one JSON an album (`record_references`) moved there at 0.17's step.
//! - **One measure of agreeing:** a source's list agrees with the files as `identity::agrees` says, row and count alike, and
//!   the one that counts is `identity::counting`'s, worked out whenever a list arrives (`work_out`) unless chosen by hand: "Use
//!   this", or a link pasted.
//! - **A list read once:** one not kept yet is read when the record is opened, and kept: MusicBrainz's release (its own titles,
//!   which a match keeps none of), Discogs' release. Bandcamp's page is looked up when the record is opened, as before, and read
//!   then; what it found is kept as a guess.
#[cfg(any(test, feature = "test-utils"))]
use std::sync::Arc;

#[cfg(any(test, feature = "test-utils"))]
use anyhow::Result;

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_catalogue::catalogue::identity::Ref;
#[cfg(test)]
use cratarr_domain::ids::served as ids;

#[cfg(test)]
use cratarr_core::app::moment::now_secs;


/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_records::app::references::Read;
    use cratarr_records::app::references::testing::list;

    /// A reader answering each reference by its source: a list of `titles` for those named, the rest as `other` says; it
    /// counts what it was asked.
    pub fn reader(lists: &'static [(&'static str, &'static [&'static str])], asked: Arc<std::sync::Mutex<Vec<String>>>, other: fn() -> Result<Option<Read>>) -> impl Fn(Ref) -> std::future::Ready<Result<Option<Read>>> {
        move |r: Ref| {
            asked.lock().unwrap().push(format!("{}:{}", r.source, r.kind));
            let answer = match lists.iter().find(|(s, _)| *s == r.source) {
                Some((_, titles)) => Ok(Some((list(&titles.iter().map(|t| (*t, Some(200_000))).collect::<Vec<_>>()), None, Default::default()))),
                None => other(),
            };
            std::future::ready(answer)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_outside::app::references_turn::SwitchedOff;
    use super::testing::*;
    use cratarr_records::app::references::Choose;
    use cratarr_records::app::references::PageList;
    use cratarr_records::app::references::Read;
    use cratarr_records::app::references::ReadMore;
    use cratarr_records::app::references::ReadingContext;
    use cratarr_records::app::references::Standing;
    use cratarr_records::app::references::TestState;
    use cratarr_records::app::references::choose_in;
    use cratarr_records::app::references::kept;
    use cratarr_records::app::references::testing::list;
    use cratarr_records::app::references::page_read_now;
    use cratarr_records::app::references::page_read_of;
    use cratarr_records::app::references::page_read_settled;
    use cratarr_records::app::references::read_at_open;
    use cratarr_records::app::references::read_reference;
    use cratarr_records::app::references::sources;
    use cratarr_records::app::references::tracklist;
    use cratarr_records::app::references::testing::wanted;
    use cratarr_discography::discography_catalogue::{CatalogueReferences, CatalogueTracklists, CatalogueRecordRows};
    use cratarr_records::app::records_catalogue::RecordsCatalogue;

    /// R23 (N16): with MusicBrainz switched off, a record not had is judged by its next list in the order; one MusicBrainz alone
    /// counts is out of reach until it is on again, nothing said against it.
    #[tokio::test]
    async fn with_musicbrainz_off_a_record_is_judged_by_its_next_list() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let both = wanted(&cat, "Night Walks", &[("musicbrainz", "release", "r5"), ("discogs", "release", "2000005")]);
        let off = |r: Ref| {
            std::future::ready(if r.source == "musicbrainz" { Err(anyhow::Error::from(SwitchedOff("MusicBrainz"))) } else { Ok(Some((list(&[("Lamplight", Some(200_000))]), None, Default::default()))) })
        };
        assert_eq!(tracklist(&cat, both, ReadingContext::new(off, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "discogs");
        let alone = wanted(&cat, "Undated", &[("musicbrainz", "release", "r6")]);
        assert!(tracklist(&cat, alone, ReadingContext::new(off, crate::app::app_serve::testing::learns())).await.unwrap_err().is::<SwitchedOff>());
    }

    /// R33 (N17, the owner's): a list without its tracks' lengths judges no Soulseek folder by itself: kept, and counting where
    /// nothing counts, it gives way to the next list in the design's order that has them, and stands beside it as the fallback.
    #[tokio::test]
    async fn a_list_without_lengths_gives_way_to_the_next_with_them() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Night Walks", &[("discogs", "release", "2000007"), ("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks")]);
        let read = |r: Ref| std::future::ready(Ok(Some((list(&[("Lamplight", if r.source == "discogs" { None } else { Some(200_000) })]), None, Default::default()))));
        let first = tracklist(&cat, record, ReadingContext::new(read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap();
        assert_eq!((first.timed.map(|(s, _)| s), first.untimed.map(|(s, _)| s)), (Some("bandcamp".to_string()), Some("discogs".to_string())));
        assert_eq!(cat.record(record).unwrap().unwrap().counting, None, "VR10, changed by design: nothing is counted, by order or by agreement");
        let nothing = |_| std::future::ready(Err::<Option<Read>, _>(anyhow::anyhow!("nothing is read again")));
        let again = tracklist(&cat, record, ReadingContext::new(nothing, crate::app::app_serve::testing::learns())).await.unwrap().unwrap();
        assert_eq!(again.timed.map(|(s, _)| s).as_deref(), Some("bandcamp"), "both kept: the counted list first, then the next");
    }

    /// Y12: with Bandcamp switched off, a record counted by Bandcamp's list (the GROUCH kind) is judged by its next list, its count
    /// kept: Bandcamp's reference says it is switched off, and nothing is asked of Bandcamp.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn with_bandcamp_off_a_record_is_judged_by_its_next_list() {
        let one = cratarr_store::app::switches::TEST_STATE.write().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Further", &[("bandcamp", "album", "https://grouch.bandcamp.com/album/further"), ("discogs", "release", "2000011")]);
        // VR10: a count is a hand's pick alone (the fixture's worked-out count, changed by design).
        cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, record, Some("bandcamp"), true)).unwrap();
        let read = |r: Ref| async move { if r.source == "bandcamp" { read_reference(cratarr_records::app::discogs::Discogs::anonymous(), r, cratarr_outside::app::outside::By::for_tests()).await } else { Ok(Some((list(&[("Lamplight", Some(200_000))]), None, Default::default()))) } };
        let was = cratarr_store::app::switches::set_for_tests(&one, cratarr_store::app::switches::BANDCAMP, false);
        let judged = tracklist(&cat, record, ReadingContext::new(read, crate::app::app_serve::testing::learns())).await;
        cratarr_store::app::switches::set_for_tests(&one, cratarr_store::app::switches::BANDCAMP, was);
        assert_eq!(judged.unwrap().unwrap().timed.map(|(s, _)| s).as_deref(), Some("discogs"));
        assert_eq!(cat.record(record).unwrap().unwrap().counting.as_deref(), Some("bandcamp"), "its count kept");
    }

    /// R25 (N6): the release a release group's list was read from is kept as the record's reference, as found (`search`), so the
    /// record knows which edition its list is.
    #[tokio::test]
    async fn a_groups_release_read_is_kept_as_a_reference() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Signal", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000190")]);
        let release = "00000000-0000-4000-8000-000000000191";
        let read = |_| std::future::ready(Ok(Some((list(&[("Signal", Some(200_000))]), Some(Ref::new("musicbrainz", "release", release)), Default::default()))));
        tracklist(&cat, record, ReadingContext::new(read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap();
        let refs = cat.references_of(&ids::record(record)).unwrap();
        // VR8 (H1), changed by design: a release read through a group that is no guess is `group`, never a search's guess.
        assert!(refs.iter().any(|(r, row)| (r.kind.as_str(), r.value.as_str(), row.how.as_str()) == ("release", release, "group")), "{refs:?}");
    }

    /// C51a: a record's counting list is read once and kept: asked again, the kept list answers and nothing is read.
    #[tokio::test]
    async fn tracklist_reads_once_and_keeps() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Signal", &[("musicbrainz", "release", "r7")]);
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = reader(&[("musicbrainz", &["Signal"])], asked.clone(), || Ok(None));
        let (source, first) = tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap();
        let (_, again) = tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap();
        assert_eq!((source.as_str(), first.len(), again), ("musicbrainz", 1, first.clone()));
        assert_eq!(asked.lock().unwrap().len(), 1, "read once");
        assert_eq!(cat.reference_tracks(record).unwrap(), [("musicbrainz".to_string(), first)], "kept");
    }

    /// C51a: the list that counts is the counting source's: a record counted by Discogs reads Discogs', though MusicBrainz is
    /// first in the order.
    #[tokio::test]
    async fn tracklist_follows_counting() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Two Rooms", &[("musicbrainz", "release", "r2"), ("discogs", "release", "2000002")]);
        cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, record, Some("discogs"), true)).unwrap();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = reader(&[("musicbrainz", &["Hall"]), ("discogs", &["Hall", "Stair"])], asked.clone(), || Ok(None));
        let (source, list) = tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap();
        assert_eq!((source.as_str(), list.len()), ("discogs", 2));
        assert_eq!(*asked.lock().unwrap(), ["discogs:release"]);
    }

    /// D18 (C54): the References panel works on a record not had. It is read with its names from the catalogue, its list as found
    /// (no files to hold it against). A link pasted on it is its hand reference and counts, the list kept from another reference
    /// let go of, so Search now (`tracklist`) reads what was pasted; "Use this" the same.
    #[tokio::test]
    async fn the_references_panel_works_on_a_record_not_had() {
        let served = cratarr_served::serve::Serve::open_on(None, &|_| None, Arc::new(Catalogue::open(None).unwrap())).unwrap();
        let (cat, records) = (served.catalogue().clone(), crate::app::discography_db::testing::of(&served));
        let record = wanted(&cat, "Night Walks", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000192"), ("discogs", "release", "2000010")]);
        let album = ids::record(record);
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list(&[("Lamplight", Some(200_000)), ("Bonus", Some(90_000))]))).unwrap();
        let k = kept(&served.library, &served.catalogue, &served.userdata, &records, &album, record).unwrap();
        assert_eq!((k.title.as_str(), k.artist.as_str()), ("Night Walks", "Glass Harbour"));
        let mb = &sources(&k, None)[0];
        assert_eq!((mb.state, mb.said.as_str(), mb.tracks), (Standing::Found, "2 tracks", Some(2)), "no files to hold it against");
        let release = "00000000-0000-4000-8000-000000000193";
        choose_in(&served.library, &served.catalogue, &served.userdata, &records, &album, record, &Choose { link: Some(format!("https://musicbrainz.org/release/{release}")), ..Choose::default() }).unwrap();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = {
            let asked = asked.clone();
            move |r: Ref| {
                asked.lock().unwrap().push(format!("{}:{}", r.kind, r.value));
                std::future::ready(Ok(Some((list(&[("Lamplight", Some(200_000))]), None, Default::default()))))
            }
        };
        let (source, pasted) = tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap();
        assert_eq!((source.as_str(), pasted.len()), ("musicbrainz", 1), "the pasted release's list, not the one kept before");
        assert_eq!(*asked.lock().unwrap(), [format!("release:{release}")]);
        asked.lock().unwrap().clear();
        choose_in(&served.library, &served.catalogue, &served.userdata, &records, &album, record, &Choose { counting: Some(Some("discogs".into())), ..Choose::default() }).unwrap();
        assert_eq!(tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "discogs", "Use this");
        assert_eq!(*asked.lock().unwrap(), ["release:2000010"]);
    }

    /// C51a: a record not had counts its first reference in the design's order whose list answers: MusicBrainz before Discogs
    /// before Bandcamp; one answering nothing (no such release) gives way to the next. That source counts from then on.
    #[tokio::test]
    async fn a_record_not_had_counts_its_first_reference_in_order() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let all = wanted(&cat, "Night Walks", &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks"), ("discogs", "release", "2000003"), ("musicbrainz", "release", "r3")]);
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let every = reader(&[("musicbrainz", &["Lamplight"]), ("discogs", &["Lamplight"]), ("bandcamp", &["Lamplight"])], asked.clone(), || Ok(None));
        assert_eq!(tracklist(&cat, all, ReadingContext::new(&every, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "musicbrainz");
        assert_eq!(cat.record(all).unwrap().unwrap().counting, None, "VR10, changed by design: the order says who is asked first, nothing counts");
        let gone = wanted(&cat, "Undated", &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/undated"), ("musicbrainz", "release", "r4")]);
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mb_gone = reader(&[("bandcamp", &["Morning"])], asked.clone(), || Ok(None));
        assert_eq!(tracklist(&cat, gone, ReadingContext::new(&mb_gone, crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "bandcamp", "MusicBrainz has no such release: the next");
        assert_eq!(*asked.lock().unwrap(), ["musicbrainz:release", "bandcamp:album"]);
    }

    /// C51a, the owner's rule: a record with files where no list agrees counts nothing, and nothing is read for it, until an
    /// administrator picks a list. Its own lists are not tried in order: that is a record not had's way alone.
    #[tokio::test]
    async fn a_record_with_files_where_nothing_agrees_counts_nothing() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = cat.record_for_tests("Tide Tables", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &Ref::new("musicbrainz", "release", "r1"), "files")).unwrap());
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, record, "musicbrainz", &list(&[("Other", Some(1_000)), ("Neap", Some(180_000))]))).unwrap();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = reader(&[("musicbrainz", &["Slack Water", "Neap"])], asked.clone(), || Ok(None));
        assert_eq!(tracklist(&cat, record, ReadingContext::new(&read, crate::app::app_serve::testing::learns())).await.unwrap(), Err("No list counts until one is chosen".to_string()));
        assert!(asked.lock().unwrap().is_empty(), "nothing read");
        assert_eq!(cat.record(record).unwrap().unwrap().counting, None);
    }

    /// C51a, R23 (N3): Bandcamp's bot check where Bandcamp is the only reference is Bandcamp out of reach, nothing said against the
    /// record: asked again later; with no reference at all, no list, and why in few words; nothing counts.
    #[tokio::test]
    async fn a_record_with_only_bandcamp_behind_its_check_has_no_list() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "After Hours", &[("bandcamp", "album", "https://paperlantern.bandcamp.com/album/after-hours")]);
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let checked = reader(&[], asked, || Err(anyhow::Error::from(cratarr_outside::bandcamp::NotRead)));
        assert!(cratarr_outside::bandcamp::not_read(&tracklist(&cat, record, ReadingContext::new(&checked, crate::app::app_serve::testing::learns())).await.unwrap_err()));
        let none = wanted(&cat, "Quiet Lanes", &[]);
        assert_eq!(tracklist(&cat, none, ReadingContext::new(&checked, crate::app::app_serve::testing::learns())).await.unwrap(), Err("No list to judge by".to_string()));
        assert_eq!(cat.record(record).unwrap().unwrap().counting, None);
    }

    /// DC1a part 2's read (found by lane D, 2026-11-22; LOOKUPS: lookups are jobs): a record's read is a job, never cut by a page's
    /// limit. A record not had, opened: its one source answers after 1.5 s, past what a page's read was cut at in tests (1 s;
    /// 300 s in production) and within the turn's patience (10 s a question). Its list is kept, the read ended, and its source is
    /// never said unanswered. Never a job's read cut by how long a page would wait. Red first: the job's reads carried the page's
    /// `PAGE_READ_AT_MOST` and said the source unanswered.
    #[tokio::test]
    async fn a_records_read_job_is_never_cut_by_a_pages_limit() {
        let _state = TestState::set().await;
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Late Answer", &[("musicbrainz", "release", "00000000-0000-4000-8000-000000000a15")]);
        let late = |_: Ref| async {
            tokio::time::sleep(std::time::Duration::from_millis(1_500)).await;
            Ok::<Option<Read>, anyhow::Error>(Some((list(&[("Late One", Some(200_000)), ("Late Two", Some(210_000))]), None, ReadMore::default())))
        };
        let now = now_secs();
        assert!(matches!(read_at_open(&cat, &cratarr_outside::app::outside::Outside::for_tests(), record, now, ReadingContext::new(late, crate::app::app_serve::testing::learns())).await, PageList::Looking(_)), "begun as a job, the open waiting on nothing");
        page_read_settled(&cat, record).await;
        let kept: Vec<usize> = cat.lists_kept(record).unwrap().iter().map(|l| l.tracks.len()).collect();
        assert_eq!(kept, [2], "its list kept: the job waited for its source");
        let said = match page_read_now(&cat, &cratarr_outside::app::outside::Outside::for_tests(), record, now) {
            Some(PageList::Said(said)) => said.iter().map(|s| s.said).collect(),
            _ => Vec::new(),
        };
        assert!(!said.contains(&"unanswered"), "never said unanswered: {said:?}");
    }

    /// F1.9's other half, kept with the cut gone (2026-11-22): a read never hangs. A source that never answers is
    /// bounded by its own client: MusicBrainz (the App's fake, silenced: as a server that takes the connection and never answers) is said unanswered once its
    /// client's 20 s are out, and the record's read job ends. Never a read left running for good. A guard, not red first (it held
    /// before the cut went, then by the page's limit).
    #[tokio::test]
    async fn a_source_that_never_answers_ends_unanswered_by_its_own_client() {
        let _state = TestState::set().await;
        // The App's fake (G4): MusicBrainz silent, each question ended as its client's timeout ends one a server never answers.
        let fake = cratarr_outside::app::fake::Fake::new(Arc::new(|_: &cratarr_core::app::reach::stand_ins::Asked| Some((404, String::new()))));
        fake.silence("musicbrainz");
        let by = cratarr_outside::app::outside::By::faked(&fake);
        let reading = by.clone();
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let record = wanted(&cat, "Never Answered", &[("musicbrainz", "release", "00000000-0000-4000-8000-000000000a16")]);
        let (now, started) = (now_secs(), std::time::Instant::now());
        assert!(matches!(read_at_open(&cat, by.outside(), record, now, ReadingContext::new(move |r| read_reference(cratarr_records::app::discogs::Discogs::anonymous(), r, reading.clone()), crate::app::app_serve::testing::learns())).await, PageList::Looking(_)));
        for _ in 0..6_000 {
            if page_read_of(&cat, record) != Some(true) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_ne!(page_read_of(&cat, record), Some(true), "the job ended: never left being read");
        assert!(started.elapsed() >= std::time::Duration::from_secs(20), "ended by the client's timeout, no sooner: {:?}", started.elapsed());
        let said: Vec<(&str, &str)> = match page_read_now(&cat, by.outside(), record, now + 60) {
            Some(PageList::Said(said)) => said.iter().map(|s| (s.source, s.said)).collect(),
            _ => Vec::new(),
        };
        assert_eq!(said, [("musicbrainz", "unanswered")], "said unanswered");
        assert!(fake.count("musicbrainz") >= 1, "MusicBrainz asked");
    }
}
