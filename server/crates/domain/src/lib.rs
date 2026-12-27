//! The catalogue's own tables (SCENARIOS-S3 SE2's first part): the library's files, where they lie, what their tags say, and the
//! tracks they are; their schema and every statement naming them. Below the store (SE2's ruling on placement): the store opens
//! the catalogue's file and runs what is here in its place, and its code not yet moved calls in.

pub mod albums;
// Decision 0035's core.
pub mod analysis;
pub mod app;
pub mod arrival;
pub mod artist;
pub mod artist_reads;
pub mod artist_rows;
pub mod can;
pub mod change;
pub mod convert;
pub mod count;
pub mod credited;
pub mod credits;
pub mod discogs_sides;
pub mod discover_rooms;
pub mod editions;
pub mod event_reads;
pub mod facts;
pub mod failures;
pub mod facts_due;
pub mod hold;
pub mod identity;
pub mod incomplete;
pub mod intake_heard;
pub mod joined_artists;
pub mod ids;
pub mod incoming;
pub mod issues;
pub mod label;
pub mod list_values;
pub mod listed_pages;
pub mod live;
pub mod lookups;
pub mod m3u;
pub mod naming;
pub mod objectives;
pub mod owners;
pub mod pace;
pub mod percent;
pub mod picture;
pub mod playlist_merge;
pub mod playlist_ops;
pub mod playlists;
pub mod preview;
pub mod readiness;
pub mod record;
pub mod relations;
pub mod release_match;
pub mod request;
pub mod rounds;
pub mod scrobble;
pub mod search;
pub mod serve;
pub mod settings;
pub mod sheet;
pub mod sizes;
pub mod source;
pub mod steps;
pub mod store;
pub mod titles;
pub mod twin;
pub mod upgrade;
pub mod view;
pub mod waits;
pub mod walk;
pub mod writability;
pub mod timestamp;
pub mod track_place;
pub mod userdata;
pub mod whats_new;
pub mod when;
pub mod which_page;
pub mod which_release;
pub mod words;
pub mod year;
/// A file's folder within its library folder ("" at its top).
pub fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(d, _)| d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_folder_is_all_before_its_name() {
        assert_eq!(["Air/Moon Safari/01.flac", "01.flac"].map(dir_of), ["Air/Moon Safari", ""]);
    }
}
