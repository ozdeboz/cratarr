//! The References door (CU15, `ports::References`): the one way Cratarr asks an outside source who a record is. Three questions:
//! a reference's tracklist (C51a's reader: MusicBrainz's release or release group, Discogs' release or master, Bandcamp's album),
//! the recordings AcoustID knows a print as, and the releases MusicBrainz finds by an artist and a title. Identification only (Q10):
//! Discover's discographies, labels and related artists stay where they are.
//!
//! - **The real adapter** (`Real`) asks each source in its own turn (TN) and keeps each answer's class (Paused, Away, NotFound …):
//!   it adds no pace of its own. It alone calls `acoustid::lookup`, MusicBrainz's release search and `references::read_reference`
//!   (`only_the_door_asks_who_a_record_is`).
//! - **The callers** take the door as it is installed, made for their server (`door(served)`): the gate (`track_fetch`), a card's hearing (`intake_card`),
//!   matching, and Soulseek's list (through `references::tracklist`'s reader, `read`). A test hands a stand-in (`StandIn`) to its own
//!   server (`StandIn::hand`, G4), never to a thread or the process: it answers only the questions it was built with, and any other
//!   is a violation.

#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
use cratarr_catalogue::catalogue::identity::Ref;

#[cfg(test)]
mod tests {

    use super::*;
    use cratarr_records::app::references_door::testing::release;
    use cratarr_records::app::references::testing::wanted;
    use cratarr_records::app::references::tracklist;
    use cratarr_outside::app::references_turn::SwitchedOff;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_records::app::references_door::ACOUSTID_KEY;
    use cratarr_records::app::references_door::Asked;
    use cratarr_records::app::references_door::References;
    use cratarr_records::app::references_door::StandIn;
    use cratarr_records::app::references_door::door;
    use cratarr_records::app::references_door::door_with_acoustid;
    use cratarr_records::app::references_door::listing;
    use cratarr_records::app::references_door::read;

    /// CU15.4: Soulseek's list through the door (`references::tracklist`, its reader the door): C51a's order, MusicBrainz's release
    /// asked first, then Discogs', then Bandcamp's (decision 0105 rule 1: the order says only who is asked first); a source switched
    /// off passed over; "no such release" giving way to the next; C51a's own cases answered by the stand-in as by their readers. A
    /// list is read once for a record in a round. (Soulseek's own job reads no Bandcamp page: THE Bandcamp rule, DC2's KM13.)
    #[tokio::test]
    async fn soulseek_reads_its_list_through_the_door() {
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let served = crate::app::app_serve::with_catalogue_for_tests(cat.clone());
        let (bandcamp, discogs) = (Ref::new("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks"), Ref::new("discogs", "release", "2000003"));
        let all = wanted(&cat, "Night Walks", &[("bandcamp", "album", &bandcamp.value), ("discogs", "release", "2000003"), ("musicbrainz", "release", "r3")]);
        let lamplight = || Some(listing(&[("Lamplight", Some(200_000))]));
        let door = StandIn::new().tracklist(release("r3"), lamplight()).tracklist(discogs.clone(), lamplight()).tracklist(bandcamp.clone(), lamplight()).hand(&served.outside);
        assert_eq!(tracklist(&cat, all, cratarr_records::app::references::ReadingContext::new(|r| read(Some(&served.userdata), Some(&served.outside), r, cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "musicbrainz", "MusicBrainz's release asked first");
        assert_eq!(tracklist(&cat, all, cratarr_records::app::references::ReadingContext::new(|r| read(Some(&served.userdata), Some(&served.outside), r, cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "musicbrainz", "kept: asked again, nothing read");
        assert_eq!(door.asked(), [Asked::Tracklist(release("r3"))], "read once");
        assert!(door.violations().is_empty(), "{:?}", door.violations());
        drop(door);

        // No such release gives way to the next.
        let undated = Ref::new("bandcamp", "album", "https://kitetheory.bandcamp.com/album/undated");
        let gone = wanted(&cat, "Undated", &[("bandcamp", "album", &undated.value), ("musicbrainz", "release", "r4")]);
        let door = StandIn::new().tracklist(release("r4"), None).tracklist(undated.clone(), Some(listing(&[("Morning", Some(200_000))]))).hand(&served.outside);
        assert_eq!(tracklist(&cat, gone, cratarr_records::app::references::ReadingContext::new(|r| read(Some(&served.userdata), Some(&served.outside), r, cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "bandcamp", "MusicBrainz has no such release: the next");
        assert_eq!(door.asked(), [Asked::Tracklist(release("r4")), Asked::Tracklist(undated)]);
        drop(door);

        // A source switched off is passed over (X3, Y12), and alone it is out of reach.
        let both = wanted(&cat, "Night Walks II", &[("musicbrainz", "release", "r5"), ("discogs", "release", "2000005")]);
        let five = Ref::new("discogs", "release", "2000005");
        let door = StandIn::new().tracklist_fails(release("r5"), || SwitchedOff("MusicBrainz").into()).tracklist(five, lamplight()).hand(&served.outside);
        assert_eq!(tracklist(&cat, both, cratarr_records::app::references::ReadingContext::new(|r| read(Some(&served.userdata), Some(&served.outside), r, cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await.unwrap().unwrap().timed.unwrap().0, "discogs");
        drop(door);
        let alone = wanted(&cat, "Alone", &[("musicbrainz", "release", "r6")]);
        let door = StandIn::new().tracklist_fails(release("r6"), || SwitchedOff("MusicBrainz").into()).hand(&served.outside);
        assert!(tracklist(&cat, alone, cratarr_records::app::references::ReadingContext::new(|r| read(Some(&served.userdata), Some(&served.outside), r, cratarr_outside::app::outside::By::for_tests()), crate::app::app_serve::testing::learns())).await.unwrap_err().is::<SwitchedOff>());
        assert!(door.violations().is_empty(), "{:?}", door.violations());
    }

    /// G4: a stand-in is its own server's alone. Handed to server A, A's door is it on any thread (a job's, wherever the runtime
    /// runs it); server B's door, on the very thread that handed it, is B's own, and so is a door made for no server; the door a
    /// card's job takes with A's key is A's stand-in too. RED before: the stand-in was the thread's, whatever the server.
    #[test]
    fn a_stand_in_is_its_own_servers_alone() {
        let serve = || crate::app::app_serve::with_catalogue_for_tests(Arc::new(Catalogue::open(None).unwrap()));
        let (a, b) = (serve(), serve());
        let stand = StandIn::new().hand(&a.outside);
        let is_stand = |d: &Arc<dyn References>| std::ptr::addr_eq(Arc::as_ptr(d), Arc::as_ptr(&stand));
        assert!(!is_stand(&door(Some(&b.userdata), Some(&b.outside))), "B's door is B's own");
        assert!(!is_stand(&door(None, None)), "a door for no server is the real one");
        let elsewhere = {
            let a = a.clone();
            std::thread::spawn(move || door(Some(&a.userdata), Some(&a.outside))).join().unwrap()
        };
        assert!(is_stand(&elsewhere), "A's door on another thread is A's stand-in");
        assert!(is_stand(&door_with_acoustid(&a.outside, None)), "the door a job takes with A's key is A's stand-in");
        assert!(!is_stand(&door_with_acoustid(&b.outside, None)), "and B's is B's own");
    }

    /// G2.3 (SCENARIOS-S3 G2: the door holds what it reads, set where it is made): a door made for server A asks AcoustID with A's
    /// key, whatever server the thread names (B, whose key is another). RED before: the door read the key through the process-wide
    /// locator.
    #[tokio::test]
    async fn g23_a_door_made_for_a_server_asks_acoustid_with_its_key() {
        let keyed = |key: &str| {
            let s = crate::app::app_serve::with_catalogue_for_tests(Arc::new(Catalogue::open(None).unwrap()));
            s.userdata.file().write_blocking(|ud_tx| s.userdata.set_import_choice(ud_tx, ACOUSTID_KEY, key)).unwrap();
            s
        };
        let (a, _b) = (keyed("key-a"), keyed("key-b"));
        let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (by, _fake) = {
            let sent = sent.clone();
            cratarr_outside::acoustid::faked(move |form| {
                sent.lock().unwrap().extend(form.iter().filter(|(k, _)| k == "client").map(|(_, v)| v.clone()));
                (200, r#"{"status":"ok","results":[]}"#.to_string())
            })
        };
        door(Some(&a.userdata), Some(&a.outside)).recordings(&cratarr_outside::app::turn::fakes::print(), by).await.unwrap();
        assert_eq!(*sent.lock().unwrap(), ["key-a"], "A's key");
    }

    /// G2.3 (the Discogs client holds its user data, read at each request; no locator): a Discogs read made for server A sends A's key,
    /// whatever server the thread names (B, another key); and the records' due read (`references::due_reader`) asks Discogs with its own
    /// server's key, never anonymously, the path that would go quiet. RED before: Discogs' key was read through the process-wide locator.
    #[tokio::test]
    #[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
    async fn g23_discogs_asks_with_the_key_of_the_server_it_is_for() {
        // Discogs asks only while its switch is on, which other tests turn off (Y12): read beside them, never between.
        let _switches = cratarr_store::app::switches::TEST_STATE.read().await;
        let keyed = |key: &str| {
            let s = crate::app::app_serve::with_catalogue_for_tests(Arc::new(Catalogue::open(None).unwrap()));
            s.userdata.file().write_blocking(|ud_tx| s.userdata.set_import_choice(ud_tx, cratarr_records::app::discogs::KEY, key)).unwrap();
            s.userdata.file().write_blocking(|ud_tx| s.userdata.set_import_choice(ud_tx, cratarr_records::app::discogs::SECRET, "secretsecret")).unwrap();
            s
        };
        let (a, _b) = (keyed("keyaaaaaaaa"), keyed("keybbbbbbbb"));
        let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
        // The App's fake Discogs (G4): every question's key noted, nothing there (404).
        let fake = {
            let sent = sent.clone();
            cratarr_outside::app::fake::Fake::new(Arc::new(move |q: &cratarr_core::app::reach::stand_ins::Asked| {
                if q.source == "discogs" {
                    sent.lock().unwrap().push(q.authorization.clone().unwrap_or_default());
                }
                Some((404, String::new()))
            }))
        };
        let by = cratarr_outside::app::outside::By::faked(&fake);
        let a_key = "Discogs key=keyaaaaaaaa, secret=secretsecret".to_string();
        cratarr_records::app::discogs::release_raw(&cratarr_records::app::discogs::Discogs::with(a.userdata.clone()), 9, by.clone()).await.unwrap();
        assert_eq!(sent.lock().unwrap().drain(..).collect::<Vec<_>>(), [a_key.clone()], "a read made for A");
        let read = cratarr_records::app::references::due_reader(a.userdata.clone(), a.outside.clone(), by);
        let _ = read(Ref::new("discogs", "release", "9")).await;
        assert_eq!(sent.lock().unwrap().drain(..).collect::<Vec<_>>(), [a_key], "the due read: its server's key");
    }
}
