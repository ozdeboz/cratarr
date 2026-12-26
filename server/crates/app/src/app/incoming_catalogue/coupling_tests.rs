//! SCENARIOS-COUPLING's catalogue half (DC1a part 3b): a file Cratarr placed has no say in its folder's album and is no source of its
//! record's facts (COU.1, COU.2, COU.3, T-COU-1), the record's facts its files' by majority (T-COU-3, T-COU-12), namesakes through the
//! record (COU.4), one order from the track's place (COU.5, COU.6, COU.19), a missing track fetched back (COU.8), what "as placed"
//! means (COU.18). On real folders, as a pass reads them; the served half through a build.

use cratarr_store::catalogue::testing::IN;
use crate::app::app_catalogue::testing::Folders;
use cratarr_store::catalogue::testing::MUSIC;
use crate::app::app_catalogue::testing::{GH1, NIGHT_FERRY, R1, night_ferry, place_of, tagged};
use cratarr_incoming::app::incoming_catalogue::IncomingCatalogue;
use crate::app::app_catalogue::AppCatalogue;
use cratarr_catalogue::catalogue_ext::CatalogueTracks;

/// COU.19, a guard (FA2, D.1): Night Ferry in IN (a reissue numbering every track one on, 2-11, imported first) and MUSIC (1-10), one
/// record on the same tracks: the record's order is MUSIC's, the copy that decides, whichever copy plays; once MUSIC's copy is gone,
/// IN's numbers decide, read at that scan. Red first: the place given once from IN's numbers (a COU.5 build keeping it fails this).
#[test]
fn a_records_order_is_its_deciding_copys() {
    let f = Folders::new("cou19");
    let album = [("album", "Night Ferry"), ("albumartist", "Glass Harbour"), ("musicbrainz_albumartistid", GH1), ("musicbrainz_albumid", R1)];
    let in_rels: Vec<String> = (1..=10).map(|n| format!("{NIGHT_FERRY}/N{n}.flac")).collect();
    for (n, rel) in (1..=10).zip(&in_rels) {
        let (title, number) = (format!("N{n}"), (n + 1).to_string());
        f.add(IN, &[(rel.as_str(), tagged(&album, &[("title", title.as_str()), ("tracknumber", number.as_str())]))]);
    }
    f.lengths(IN, &in_rels.iter().zip(1..).map(|(rel, n)| (rel.as_str(), 180_000 + n * 7_000)).collect::<Vec<_>>());
    f.pass();
    let r = f.record_of(IN, &in_rels[0]).unwrap();
    assert_eq!(place_of(&f, IN, &in_rels[9]), (Some(1), Some(11)), "IN's numbers, alone");
    let (_, rels) = night_ferry(&f, MUSIC);
    let ranked = |f: &Folders| {
        let mut albums = f.albums();
        albums.iter_mut().for_each(|a| a.rank = if a.folder == cratarr_domain::ids::FolderKey::of_row(MUSIC) { 2 } else { 0 });
        f.cat.assign_records(&albums).unwrap();
    };
    ranked(&f);
    assert_eq!(f.record_of(MUSIC, &rels[0]), Some(r), "one record, two copies");
    assert_eq!(f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(MUSIC), &rels[9]), f.cat.track_of(cratarr_domain::ids::FolderKey::of_row(IN), &in_rels[9]), "on the same tracks");
    assert_eq!(place_of(&f, IN, &in_rels[9]), (Some(1), Some(10)), "MUSIC's order, the copy that decides, whichever plays");
    // MUSIC's copy deleted (Delete moves its folder to the trash: its rows marked trashed, no copy there any more).
    f.cat.mark_trashed(cratarr_domain::ids::FolderKey::of_row(MUSIC), NIGHT_FERRY, "100").unwrap();
    ranked(&f);
    assert_eq!(place_of(&f, IN, &in_rels[9]), (Some(1), Some(11)), "MUSIC's gone: IN's numbers, read at that scan");
}
