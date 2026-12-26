//! Replace (decision 0013): an upgrade in Incoming takes the place of its album in a main library, the one that album
//! is in (0101 point 2). Each old track is paired with a new file, which takes over its track id (playlists and play
//! data follow); the old files go to that library's own trash. Refused when an old track has no match. Write-ahead
//! like Keep and Delete; Undo puts it all back.
//!
//! Replace from someone's own music (RY01; OQ2, the owner: "Copy in, admins") is the same Replace with the new copy copied, not
//! moved: the own copy stays as it was, and the main library's copy is made anew on the same tracks (`replacing_from_copy`).


#[cfg(test)]
use cratarr_store::journal::TrackMove;
#[cfg(test)]
pub use cratarr_base::app::incoming_base::ReplaceRefused;

#[cfg(test)]
mod tests {
    use cratarr_incoming::app::incoming::testing::{folder, put};
    use cratarr_incoming::app::incoming::testing::{RY01_DIR, bobs_copy, lying, with_three_own};
    use super::*;
    use cratarr_base::moves::Step;
    use cratarr_incoming::app::incoming::replace::rows_follow;
    use cratarr_discography::serve::served_library::ServedLibrary;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTags, CatalogueTracks};
    use cratarr_playing::app::playing_catalogue::PlayingCatalogue;

    /// RF11 (the review of runs 11 and 12, RA18; RY01.6 case 3): Music's copy whose folder holds another record's copy inside it (a
    /// subfolder of another album) is refused, "Cratarr cannot see that album's folder", and nothing moves: the old folder goes to the
    /// trash whole, so what else lies in it must not. The guard reads the served library, which this test gives it on its thread
    /// (`index_in_tests`); with none, as every RY01 unit test ran before, it was skipped and the case untested. Its folder its copy's
    /// alone, the plan goes ahead.
    #[tokio::test]
    async fn replace_from_a_copy_refuses_a_music_folder_another_record_lies_in() {
        use cratarr_domain::settings::LibraryKind;
        let (svc, music, inc, ann, bob) = with_three_own("rf11-nested", RY01_DIR, RY01_DIR, Some("2019"), 2, 2).await;
        let c = svc.lib.catalogue();
        let served = cratarr_served::serve::Serve::open_on(None, &|_| None, c.clone()).unwrap();
        served.library.set_kinds(vec![(0, LibraryKind::Main), (1, LibraryKind::Incoming), (2, LibraryKind::Own), (3, LibraryKind::Own)]);
        let build = || {
            let rules = cratarr_store::catalogue::normalise::FolderRules::default();
            let (_, print) = served.library.change(&c, &rules).unwrap();
            crate::app::app_catalogue::record_glue::settle_and_build(&served.library, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &c, &rules, &print).unwrap();
        };
        build();
        cratarr_incoming::app::incoming::index_in_tests(Some(served.library.clone()));
        let at = bobs_copy(&svc, &bob, RY01_DIR).await;
        assert!(svc.plan_from_copy(&at, (0, RY01_DIR.into()), None).await.unwrap().is_ok(), "Music's folder its copy's alone: planned");
        let bonus = format!("{RY01_DIR}/Bonus/01 B - Other.mp3");
        std::fs::create_dir_all(music.join(RY01_DIR).join("Bonus")).unwrap();
        std::fs::write(music.join(&bonus), b"another record").unwrap();
        c.walk_all();
        c.pretend_read_for_tests();
        c.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(0), &bonus, &[("albumartist", "B"), ("artist", "B"), ("album", "Other"), ("title", "Other One"), ("tracknumber", "1")]);
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        build();
        let before = lying(&music);
        let refused = svc.plan_from_copy(&at, (0, RY01_DIR.into()), None).await.unwrap().err();
        let tapped = svc.replacing_from_copy(&at, (0, RY01_DIR.into()), None, None, &cratarr_domain::serve::who::Acting::Cratarr).await;
        cratarr_incoming::app::incoming::index_in_tests(None);
        assert!(matches!(refused, Some(ReplaceRefused::Other(ref why)) if why.contains("cannot see that album's folder")), "{refused:?}");
        assert!(tapped.is_err(), "the tap refused too");
        assert_eq!(lying(&music), before, "nothing moved");
        for d in [music, inc, ann, bob] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    /// S.2 case 3 (with RY01.2): Music's MP3 and Bob's FLAC each 8 files saying 10, on the same 8 tracks, short alike: the sheet counts
    /// 8 tracks taken over, and after the Replace Music's copy still lacks tracks by the numbers Health's "missing tracks" reads.
    #[tokio::test]
    async fn both_short_alike_the_sheet_counts_eight_and_musics_copy_still_lacks_tracks() {
        use cratarr_catalogue::catalogue::identity::Judged;
        use cratarr_catalogue::catalogue::identity::Lacks;
        use cratarr_libraries::catalogue::identity::lacks;
        let (svc, music, inc, ann, bob) = with_three_own("ry01-short8", RY01_DIR, RY01_DIR, Some("2019"), 8, 10).await;
        let at = bobs_copy(&svc, &bob, RY01_DIR).await;
        let (_, sheet, _) = svc.event_from_copy(&at, (0, RY01_DIR.into()), None, 100).await.unwrap();
        assert_eq!((sheet.tracks, sheet.added, sheet.files), (8, 0, 9), "8 tracks, and the cover");
        svc.replacing_from_copy(&at, (0, RY01_DIR.into()), None, Some(&sheet), &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
        let c = svc.lib.catalogue();
        let numbers = c.numbers_under(cratarr_domain::ids::FolderKey::of_row(0), RY01_DIR).unwrap();
        assert_eq!(numbers.len(), 8);
        assert_eq!(lacks(&Judged { files: numbers.into_iter().map(|(_, n)| n).collect(), ..Judged::default() }), Lacks::Short, "still missing tracks");
        for d in [music, inc, ann, bob] {
            std::fs::remove_dir_all(d).ok();
        }
    }

    #[test]
    fn the_new_files_take_over_the_old_tracks_and_undo_gives_each_its_own_back() {
        let (music, inc) = (folder("take-over-music"), folder("take-over-inc"));
        put(&music, "X/01.mp3", b"old one");
        put(&music, "X/02.mp3", b"old two");
        put(&inc, "A/1.flac", b"new one");
        put(&inc, "A/2.flac", b"new two");
        put(&inc, "A/3.flac", b"bonus");
        let c = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![music.clone(), inc.clone()]).unwrap();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap();
        let id = |f: i64, r: &str| c.track_of(cratarr_domain::ids::FolderKey::of_row(f), r).unwrap();
        let (old1, old2, own1, own2, own3) = (id(0, "X/01.mp3"), id(0, "X/02.mp3"), id(1, "A/1.flac"), id(1, "A/2.flac"), id(1, "A/3.flac"));
        let token = "100/X";
        let mv = |track, from: (i64, &str), to: (i64, &str), was| TrackMove { track, from: (from.0, from.1.into()), to: (to.0, to.1.into()), was };
        let replaced = vec![
            mv(Some(old1), (0, "X/01.mp3"), (1, ".cratarr-trash/100/X/01.mp3"), None),
            mv(Some(old2), (0, "X/02.mp3"), (1, ".cratarr-trash/100/X/02.mp3"), None),
        ];
        // The second new file keeps the old one's name: the plan moves the old file out first.
        let moves = vec![
            mv(Some(old1), (1, "A/1.flac"), (0, "X/01.flac"), Some(own1)),
            mv(Some(old2), (1, "A/2.flac"), (0, "X/02.mp3"), Some(own2)),
            mv(Some(own3), (1, "A/3.flac"), (0, "X/03.flac"), None),
        ];
        let roots = [music.clone(), inc.clone()];
        let steps: Vec<Step> = replaced
            .iter()
            .chain(&moves)
            .map(|m| Step { from: (roots[m.from.0 as usize].clone(), m.from.1.clone()), to: (roots[m.to.0 as usize].clone(), m.to.1.clone()) })
            .collect();

        cratarr_file_changes::moves::apply(&cratarr_base::turn::Turn::for_tests(), &steps).unwrap();
        rows_follow(&c, &moves, &replaced, token, false).unwrap();
        rows_follow(&c, &moves, &replaced, token, false).unwrap();
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(old1)), Some((0, "X/01.flac".into())));
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(old2)), Some((0, "X/02.mp3".into())));
        assert_eq!(std::fs::read(music.join("X/02.mp3")).unwrap(), b"new two");
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(own3)), Some((0, "X/03.flac".into())), "a bonus track keeps its own id");
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(own1)), None);
        c.walk_all();
        assert_eq!(c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap(), (0, 0), "the rows match the disk: nothing new, nothing moved");

        cratarr_file_changes::moves::revert(&cratarr_base::turn::Turn::for_tests(), &steps).unwrap();
        rows_follow(&c, &moves, &replaced, token, true).unwrap();
        rows_follow(&c, &moves, &replaced, token, true).unwrap();
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(old1)), Some((0, "X/01.mp3".into())));
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(old2)), Some((0, "X/02.mp3".into())));
        assert_eq!(std::fs::read(music.join("X/02.mp3")).unwrap(), b"old two");
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(own1)), Some((1, "A/1.flac".into())));
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(own2)), Some((1, "A/2.flac".into())));
        assert_eq!(c.file_of(cratarr_domain::ids::TrackId::from_raw(own3)), Some((1, "A/3.flac".into())));
        c.walk_all();
        assert_eq!(c.file().write_blocking(|cat_tx| c.identify(cat_tx)).unwrap(), (0, 0));
        for d in [music, inc] {
            std::fs::remove_dir_all(d).ok();
        }
    }
}
