//! An album matched with a MusicBrainz release (0.9.7, the owner: as Picard does): its own release where its files name
//! one, else the releases MusicBrainz finds by its name and artist, each scored on its tracks: as many, each found by its
//! title with the closest length. Certain where every track is within `release_match::CERTAIN_SECS` and every title its
//! own; likely where every track is found and most lengths are close. What a match gives: the album artist, the release's and the tracks'
//! MusicBrainz ids (`fixes`: written only when an administrator applies them). Matching asks MusicBrainz a few times an
//! album, so it runs as a task, each album's result kept (`UserData::album_match`) and asked again after `AGAIN`. What it decides
//! is the pure core's (SCENARIOS-S3 SE4: `cratarr_domain::release_match`); here it asks, reads and keeps.

/// The job's kind, as the runner's table names it (`runner::kinds`: Activity calls it "Matching").
pub const KIND: &str = "matching";
