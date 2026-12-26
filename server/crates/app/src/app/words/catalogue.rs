//! The Catalogue sheet's server side (decision 0097's controls, 0.15): for each kind of word, whether Cratarr's are
//! written to the files, which sources say it (each on or off: a source off takes its words out of the kind
//! everywhere, kept to come back), and the kind's alias list (one spelling per word: real synonyms, the folding of
//! case, spaces and hyphens being automatic).
//!
//! - **Write**: genre, type and year by default (the decision); style, mood and tags leave the files' own. Type and year
//!   are one switch, 0.13's "Write types and years into files" (`file_facts`): one run writes both.
//! - **Sources** by kind as the store has them (`store`): AudioMuse's in every kind it feeds, Bandcamp's in each but mood; mood
//!   is AudioMuse's (and the hand's); the hand is always on.
//! - **Aliases**: genre's are the tag rules' (file fixes use them too); the others' are kept here.
//!
//! Kept as server choices (`words:write:<kind>`, `words:off:<kind>`, `words:aliases:<kind>`); the store is built again
//! at once when they change (`userdata::hand_words_stamp` counts them: a person's own, the owner 2026-12-07).
#[cfg(test)]
use std::collections::HashMap;

#[cfg(test)]
use cratarr_base::app::words::store::Kind;
#[cfg(test)]
use cratarr_records::app::words::store::Source;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_records::app::words::catalogue::off;
    use cratarr_records::app::words::catalogue::set_kind;
    use cratarr_records::app::words::catalogue::sources_of;

    /// The ruling, by coherence (2026-11-21): GEN made AudioMuse a source of genres, styles and tags by its scores
    /// (each word sorted by the word), so it is among the Catalogue sheet's sources of every kind it feeds, after the files, and
    /// switchable per kind like Bandcamp: switched off for a kind there, its words leave that kind, and come back when it is on.
    /// Mood stays AudioMuse's and the hand's.
    #[test]
    fn audiomuse_is_a_source_switchable_per_kind() {
        use cratarr_base::app::words::store::KINDS;
        use cratarr_records::app::words::store::Library;
        use cratarr_records::app::words::store::RecordIn;
        use cratarr_records::app::words::store::TrackIn;
        use cratarr_records::app::words::store::record;
        for k in KINDS {
            assert!(sources_of(k).contains(&Source::Audiomuse), "{}", k.name());
        }
        for k in [Kind::Genre, Kind::Style, Kind::Tag] {
            assert_eq!(&sources_of(k)[..3], &[Source::Hand, Source::Files, Source::Audiomuse], "{}: strongest first", k.name());
        }
        assert_eq!(sources_of(Kind::Mood), &[Source::Hand, Source::Audiomuse], "mood: AudioMuse's and the hand's");
        let serve = crate::app::app_serve::with_catalogue_for_tests(std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let on = |kind: &str| cratarr_records::app::words::catalogue::row(&serve.catalogue, &serve.userdata, kind).unwrap().sources.iter().find(|s| s.id == "audiomuse").map(|s| (s.name, s.on));
        let switch = |kind: &str, on: bool| set_kind(&serve.catalogue, &serve.userdata, kind, None, Some(&HashMap::from([("audiomuse".to_string(), on)])));
        for kind in ["genre", "style", "mood", "tag"] {
            assert_eq!(on(kind), Some(("AudioMuse", true)), "{kind}");
        }
        switch("genre", false).unwrap();
        assert_eq!((on("genre"), on("style"), on("mood"), on("tag")), (Some(("AudioMuse", false)), Some(("AudioMuse", true)), Some(("AudioMuse", true)), Some(("AudioMuse", true))), "off for genres alone");
        // A heard track: AudioMuse's "electronic" a genre, "night drive" a tag (no caller says it), "calm" its mood.
        let heard = TrackIn { id: "t1".into(), heard: true, heard_styles: vec![("electronic".into(), 0.6), ("night drive".into(), 0.6)], heard_moods: vec!["calm".into()], ..TrackIn::default() };
        let r = RecordIn { id: "r".into(), tracks: vec![heard], ..RecordIn::default() };
        let words = |serve: &cratarr_served::serve::Serve| {
            let lib = Library::of(std::slice::from_ref(&r), &HashMap::new()).with_off(off(&serve.userdata));
            let w = record(&lib, &r);
            KINDS.map(|k| w.kinds.iter().filter(|x| x.kind == k).flat_map(|x| x.words.iter().map(|w| w.word.clone())).collect::<Vec<_>>())
        };
        assert_eq!(words(&serve), [vec![], vec![], vec!["Calm".to_string()], vec!["Night Drive".to_string()]], "off: its genre leaves the kind, its tag and mood stay");
        switch("genre", true).unwrap();
        assert_eq!(on("genre"), Some(("AudioMuse", true)));
        assert_eq!(words(&serve)[0], ["Electronic"], "on again: back");
    }

    /// GEN.59 (OQ-GEN-25): Bandcamp among the Catalogue sheet's sources of Genre, Style and Tag, never Mood; switched off for a
    /// kind there, its words leave that kind, and come back when it is on.
    #[test]
    fn bandcamp_is_a_source_switchable_per_kind() {
        use cratarr_records::app::words::store::{Library, RecordIn, Said, TrackIn, record};
        for k in [Kind::Genre, Kind::Style, Kind::Tag] {
            assert!(sources_of(k).contains(&Source::Bandcamp), "{}", k.name());
        }
        assert!(!sources_of(Kind::Mood).contains(&Source::Bandcamp));
        let serve = crate::app::app_serve::with_catalogue_for_tests(std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let on = |kind: &str| cratarr_records::app::words::catalogue::row(&serve.catalogue, &serve.userdata, kind).unwrap().sources.iter().find(|s| s.id == "bandcamp").map(|s| (s.name, s.on));
        let switch = |kind: &str, on: bool| set_kind(&serve.catalogue, &serve.userdata, kind, None, Some(&HashMap::from([("bandcamp".to_string(), on)])));
        assert_eq!(on("tag"), Some(("Bandcamp", true)));
        switch("tag", false).unwrap();
        assert_eq!((on("tag"), on("genre"), on("style")), (Some(("Bandcamp", false)), Some(("Bandcamp", true)), Some(("Bandcamp", true))), "off for tags alone");
        assert!(switch("mood", true).is_err(), "Bandcamp says no mood");
        let r = RecordIn { id: "r".into(), tracks: vec![TrackIn::default()], said: vec![Said { source: Source::Bandcamp, word: "Paris".into(), raw_kind: "tag".into(), weight: 1.0 }], ..RecordIn::default() };
        let tags = |serve: &cratarr_served::serve::Serve| {
            let lib = Library::of(std::slice::from_ref(&r), &HashMap::new()).with_off(off(&serve.userdata));
            record(&lib, &r).kinds.iter().filter(|k| k.kind == Kind::Tag).flat_map(|k| k.words.iter().map(|w| w.word.clone())).collect::<Vec<_>>()
        };
        assert!(tags(&serve).is_empty(), "off: its words leave the kind");
        switch("tag", true).unwrap();
        assert_eq!((on("tag"), tags(&serve)), (Some(("Bandcamp", true)), vec!["Paris".to_string()]), "on again: back");
    }
}
