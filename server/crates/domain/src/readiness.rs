//! Whether Cratarr can do its work now (0.20's whole-stack health, A4): `/api/health` says the server is up and is always 200;
//! `/api/health/ready` says whether every part Cratarr needs answers, 503 naming each that does not. A part is probed off the
//! request path (a store opened to read and asked one question, a library's folder read), and judged here: broken after
//! [`FAILS_TO_BREAK`] failed probes in a row, so one blip (a busy disk, a moment of the NAS) is no alarm; whole again at its
//! next pass. A part Cratarr needs that was never probed is broken too: a probe left unwired says so, never passes silently.
//! A switched-on library is not ready until its first folder pass since the server started has ended, so nothing is built on a
//! library half read (SRV-6).

use crate::store::StoreName;

/// The stores Cratarr cannot work without: what it knows of the music, what it serves, the people's own data, their sign-ins
/// and what changed. The rest (artist info, Spotify, diagnostics, playlist sync, the visuals' signals) take a feature away
/// when broken, not Cratarr's work.
pub const NEEDED: [StoreName; 5] = [StoreName::Catalogue, StoreName::Library, StoreName::Userdata, StoreName::Sessions, StoreName::Journal];

/// Failed probes in a row that make a part broken.
pub const FAILS_TO_BREAK: u32 = 2;

/// Why a library whose first pass has not ended is not ready.
pub const FIRST_PASS_NOT_ENDED: &str = "first pass not ended";

/// A part Cratarr needs: one of its stores, a switched-on library's folder, or that library's first pass, by the library's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Store(StoreName),
    Library(String),
    FirstPass(String),
}

/// A switched-on library's first folder pass since the server started: ended or still reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstPass {
    pub library: String,
    pub ended: bool,
}

/// A part's probes so far: how many failed in a row (0 after a pass) and the last one's cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probed {
    pub part: Part,
    pub failed_in_a_row: u32,
    pub cause: Option<String>,
}

impl Probed {
    /// A part not probed yet.
    pub fn new(part: Part) -> Self {
        Self { part, failed_in_a_row: 0, cause: None }
    }

    /// After one more probe: a pass makes it whole, a failure counts on with its cause.
    #[must_use]
    pub fn after(&self, probe: Result<(), String>) -> Self {
        match probe {
            Ok(()) => Self::new(self.part.clone()),
            Err(cause) => Self { part: self.part.clone(), failed_in_a_row: self.failed_in_a_row + 1, cause: Some(cause) },
        }
    }

    fn broken(&self) -> bool {
        self.failed_in_a_row >= FAILS_TO_BREAK
    }

    fn why(&self) -> String {
        self.cause.clone().unwrap_or_default()
    }
}

/// The verdict: each broken part with why, the needed stores first in [`NEEDED`]'s order, then the libraries by name; none
/// when Cratarr can work.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Readiness {
    pub broken: Vec<(Part, String)>,
}

impl Readiness {
    pub fn ready(&self) -> bool {
        self.broken.is_empty()
    }
}

/// The verdict over the probes kept: a part broken after [`FAILS_TO_BREAK`] failures in a row, a needed store with no probe
/// kept broken as "not checked", a library whose first pass has not ended broken as [`FIRST_PASS_NOT_ENDED`]. A store not
/// needed is not judged.
pub fn of(probes: &[Probed], first_passes: &[FirstPass]) -> Readiness {
    let mut broken = Vec::new();
    for store in NEEDED {
        let part = Part::Store(store);
        match probes.iter().find(|p| p.part == part) {
            None => broken.push((part, "not checked".to_string())),
            Some(p) if p.broken() => broken.push((part, p.why())),
            Some(_) => {}
        }
    }
    // A library's parts by its name, its folder before its first pass.
    let mut libraries: Vec<(&str, u8, Part, String)> = probes
        .iter()
        .filter_map(|p| match &p.part {
            Part::Library(name) if p.broken() => Some((name.as_str(), 0, p.part.clone(), p.why())),
            _ => None,
        })
        .collect();
    libraries.extend(
        first_passes
            .iter()
            .filter(|f| !f.ended)
            .map(|f| (f.library.as_str(), 1, Part::FirstPass(f.library.clone()), FIRST_PASS_NOT_ENDED.to_string())),
    );
    libraries.sort_by_key(|l| (l.0, l.1));
    broken.extend(libraries.into_iter().map(|(_, _, part, why)| (part, why)));
    Readiness { broken }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing(part: Part) -> Probed {
        Probed::new(part).after(Ok(()))
    }

    fn all_passing() -> Vec<Probed> {
        NEEDED.iter().map(|s| passing(Part::Store(*s))).collect()
    }

    #[test]
    fn every_needed_part_passing_is_ready() {
        assert!(of(&all_passing(), &[]).ready());
    }

    #[test]
    fn a_failure_counts_on_and_a_pass_makes_whole() {
        let once = Probed::new(Part::Store(StoreName::Journal)).after(Err("disk I/O error".into()));
        assert_eq!((once.failed_in_a_row, once.cause.as_deref()), (1, Some("disk I/O error")));
        let twice = once.after(Err("database disk image is malformed".into()));
        assert_eq!((twice.failed_in_a_row, twice.cause.as_deref()), (2, Some("database disk image is malformed")));
        assert_eq!(twice.after(Ok(())), Probed::new(Part::Store(StoreName::Journal)));
    }

    #[test]
    fn one_failed_probe_is_no_alarm_two_in_a_row_break() {
        let mut probes = all_passing();
        probes[0] = probes[0].after(Err("unable to open database file".into()));
        assert!(of(&probes, &[]).ready(), "one blip");
        probes[0] = probes[0].after(Err("unable to open database file".into()));
        assert_eq!(of(&probes, &[]).broken, [(Part::Store(StoreName::Catalogue), "unable to open database file".to_string())]);
    }

    #[test]
    fn a_needed_store_never_probed_is_broken() {
        let probes: Vec<Probed> = all_passing().into_iter().filter(|p| p.part != Part::Store(StoreName::Sessions)).collect();
        assert_eq!(of(&probes, &[]).broken, [(Part::Store(StoreName::Sessions), "not checked".to_string())]);
    }

    #[test]
    fn a_librarys_folder_breaks_as_a_store_does_and_a_store_not_needed_never() {
        let mut probes = all_passing();
        let gone = Probed::new(Part::Library("Music".into())).after(Err("folder not found".into())).after(Err("folder not found".into()));
        let spotify = Probed::new(Part::Store(StoreName::Spotify)).after(Err("locked".into())).after(Err("locked".into()));
        probes.extend([gone, spotify]);
        assert_eq!(of(&probes, &[]).broken, [(Part::Library("Music".into()), "folder not found".to_string())]);
    }

    #[test]
    fn the_broken_are_named_in_the_parts_order() {
        let broken = |p: Part| Probed::new(p).after(Err("x".into())).after(Err("x".into()));
        let mut probes: Vec<Probed> = all_passing().into_iter().filter(|p| p.part != Part::Store(StoreName::Journal)).collect();
        probes.insert(0, broken(Part::Library("B".into())));
        probes.extend([broken(Part::Store(StoreName::Journal)), broken(Part::Library("A".into())), broken(Part::Store(StoreName::Catalogue))]);
        probes.retain(|p| p.part != Part::Store(StoreName::Catalogue) || p.failed_in_a_row > 0);
        let names: Vec<Part> = of(&probes, &[]).broken.into_iter().map(|(p, _)| p).collect();
        let want = [Part::Store(StoreName::Catalogue), Part::Store(StoreName::Journal), Part::Library("A".into()), Part::Library("B".into())];
        assert_eq!(names, want);
    }

    #[test]
    fn a_library_is_not_ready_until_its_first_pass_has_ended() {
        let reading = [FirstPass { library: "Music".into(), ended: false }];
        assert_eq!(of(&all_passing(), &reading).broken, [(Part::FirstPass("Music".into()), FIRST_PASS_NOT_ENDED.to_string())]);
        let ended = [FirstPass { library: "Music".into(), ended: true }];
        assert!(of(&all_passing(), &ended).ready());
    }

    #[test]
    fn a_librarys_folder_is_named_before_its_first_pass_and_the_libraries_by_name() {
        let broken = |p: Part| Probed::new(p).after(Err("x".into())).after(Err("x".into()));
        let mut probes = all_passing();
        probes.extend([broken(Part::Library("B".into())), broken(Part::Library("A".into()))]);
        let reading = [FirstPass { library: "B".into(), ended: false }, FirstPass { library: "A".into(), ended: false }];
        let names: Vec<Part> = of(&probes, &reading).broken.into_iter().map(|(p, _)| p).collect();
        let want = [
            Part::Library("A".into()),
            Part::FirstPass("A".into()),
            Part::Library("B".into()),
            Part::FirstPass("B".into()),
        ];
        assert_eq!(names, want);
    }
}
