//! The catalogue file's open steps in order (decision 0115 point 3): each owner's start on the file, handed to its open. The two old
//! data moves come before the change logs' triggers, which watch what they write; the changed files' marks last of the file's, as
//! their triggers are on the records' tables too. Then, once the catalogue is open, the writes the crate facts watch counted (OWN-1
//! catalogue row 8), the analyses' signals attached (OWN-1 S4), and the files a newer tag reader reads again marked.

use cratarr_store::catalogue::open_steps::{self as s, OpenStep};

/// The catalogue's open steps, in the order they run.
pub fn catalogue() -> Vec<OpenStep> {
    vec![
        s::CATALOGUE.into(),
        s::RECORDS.into(),
        s::ARTISTS.into(),
        s::ARTIST_ROWS.into(),
        s::LABELS.into(),
        s::ARTIST_NUMBERS.into(),
        s::METERS.into(),
        s::ANALYSIS_SHAPES.into(),
        cratarr_catalogue::index_log::OPEN.into(),
        s::FACTS.into(),
        s::BANDCAMP_PAGES.into(),
        s::BANDCAMP_CREDITS.into(),
        s::CREDITS.into(),
        s::COVERS.into(),
        cratarr_discography::record_log::OPEN.into(),
        cratarr_catalogue::changed_files::OPEN.into(),
        s::FACTS_COUNTED.into(),
        s::SIGNALS.into(),
        s::READER.into(),
    ]
}

/// The user data file's open steps, in the order they run after the store's own: the change log's triggers on the records'
/// views last, as they read the tables as every step before leaves them.
pub fn userdata() -> Vec<cratarr_core::db::step::Step> {
    use cratarr_store::userdata::open_steps as u;
    vec![
        u::TAGS,
        u::WORKS,
        u::OVERRIDES,
        u::PLAYLIST_OP_WHY,
        u::PLAYLISTS,
        u::PREFERENCES,
        u::PLAY_QUEUES,
        u::SNAPSHOT_PICTURES,
        u::PLAYLIST_ITEM_PID,
        u::SCROBBLE_OFF,
        u::REQUEST_RECORD,
        u::REVIEW_FOLDER,
        u::HEARD_FOLDER,
        u::SCROBBLES,
        u::ANSWER_NAMES,
        u::PLAYS_FOLLOWED,
        u::ANNOTATION_OWN,
        u::RELEASE_TYPES_KEPT_RULE,
        u::ALBUM_COMPLETE_DISCS,
        u::EXCLUDED_ARTISTS,
        u::LABELS,
        u::RECORD_TRIGGERS,
    ]
}

#[cfg(test)]
mod tests {
    /// The tests below the top open the catalogue with the same steps in the same order (`open_steps::for_tests`), so the two lists
    /// cannot drift.
    #[test]
    fn the_tests_open_the_catalogue_as_the_top_does() {
        let names = |steps: Vec<cratarr_store::catalogue::open_steps::OpenStep>| steps.iter().map(|s| s.name()).collect::<Vec<_>>();
        assert_eq!(names(cratarr_discography::discography_catalogue::open_steps::testing::for_tests()), names(super::catalogue()));
    }

    /// The same for the user data file's steps (`open_steps::for_tests`).
    #[test]
    fn the_tests_open_the_user_data_as_the_top_does() {
        let names = |steps: Vec<cratarr_core::db::step::Step>| steps.iter().map(|s| s.name).collect::<Vec<_>>();
        assert_eq!(names(cratarr_store::userdata::open_steps::testing::for_tests()), names(super::userdata()));
    }
}
