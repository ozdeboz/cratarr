//! A crate's lines followed to where their tracks are now (`Catalogue::lines_now`): the crates' facts are a version built by
//! their job (SCENARIOS-S3.1), and a file moved since names a place that holds nothing; its track, as that version has it, says
//! where it lies now, so a crate never shows a row with no track after a move.

use cratarr_store::catalogue::testing::gone;
use cratarr_catalogue::catalogue::testing::lines_now_album;
use crate::app::incoming_catalogue::IncomingCatalogue;
use cratarr_catalogue::catalogue_ext::{CatalogueTracks, CatalogueLines};

/// Moved by Cratarr (Keep, Move: its rows follow in place): the line where the track lies now.
#[test]
fn a_line_whose_file_cratarr_moved_follows_it() {
    let (cat, roots) = lines_now_album("moved");
    let (line, track) = (cat.line_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac").unwrap(), cat.track_of(cratarr_domain::ids::FolderKey::of_row(0), "A/00.flac"));
    assert!(track.is_some());
    cat.move_files(0, "A", 1, "B").unwrap();
    assert_eq!(cat.lines_now(&[(line, track)]).unwrap(), [cat.line_of(cratarr_domain::ids::FolderKey::of_row(1), "B/00.flac").unwrap()]);
    gone(&roots);
}
