//! A crate's lines followed to where their tracks are now (`Catalogue::lines_now`): the crates' facts are a version built by
//! their job (SCENARIOS-S3.1), and a file moved since names a place that holds nothing; its track, as that version has it, says
//! where it lies now, so a crate never shows a row with no track after a move.

use super::testing::lines_now_album;
use cratarr_store::catalogue::testing::gone;
use crate::catalogue_ext::{CatalogueScan, CatalogueTracks, CatalogueLines};

/// A file still where its line says: the line as it is.
#[test]
fn a_line_whose_file_is_there_is_itself() {
    let (cat, roots) = lines_now_album("there");
    let line = cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap();
    let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac");
    assert_eq!(cat.lines_now(&[(line.clone(), track)]).unwrap(), [line]);
    gone(&roots);
}

/// Its track taken by another (`track_moved`, a take): the line of the track that took it.
#[test]
fn a_line_whose_track_was_taken_follows_the_track_that_took_it() {
    let (cat, roots) = lines_now_album("taken");
    let (line, goes) = (cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap());
    let stays = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01.flac").unwrap();
    std::fs::remove_file(roots[0].join("A/00.flac")).unwrap();
    cat.walk_all();
    cat.execute_for_tests(&format!("INSERT OR REPLACE INTO track_moved (old, id, followed) VALUES ({goes}, {stays}, 0)"));
    assert_eq!(cat.lines_now(&[(line, Some(goes))]).unwrap(), [cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/01.flac").unwrap()]);
    gone(&roots);
}

/// Nothing to follow (a file with no track yet, or a track with no file now): the line as it is, its row as today's.
#[test]
fn a_line_with_nothing_to_follow_is_itself() {
    let (cat, roots) = lines_now_album("nothing");
    let line = cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap();
    let track = cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac");
    std::fs::remove_file(roots[0].join("A/00.flac")).unwrap();
    cat.walk_all();
    assert_eq!(cat.lines_now(&[(line.clone(), None), (line.clone(), track)]).unwrap(), [line.clone(), line]);
    gone(&roots);
}
