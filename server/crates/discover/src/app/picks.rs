//! ListenBrainz's picks for Discover (LOOK-2): its recommendations, its Weekly Exploration and its new releases, each asked for,
//! kept and failing on its own. A part not answered shows its last good picks, which go through the look's one list as new ones
//! do, so what was added, dismissed or excluded since leaves them. An empty answer is an answer, and takes their place.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use cratarr_domain::failures::Failure;
use cratarr_domain::ids::AccountId;
use cratarr_listening::app::lastfm::Progress;
use cratarr_outside::app::outside::{By, Source};
use cratarr_outside::app::references_turn::SwitchedOff;
use cratarr_outside::app::turn;
use cratarr_store::userdata::UserData;

use super::discover::{Candidate, DatedNote, from_exploration, from_fresh, from_recommended};
use crate::discover_data::DiscoverData;

/// A part of what ListenBrainz picks for a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Recommended,
    Exploration,
    Fresh,
}

const PARTS: [Part; 3] = [Part::Recommended, Part::Exploration, Part::Fresh];
/// How often a look asks for a part that is not answered.
const TRIES: usize = 3;
/// How long before it asks again. Every part is asked once first: ListenBrainz's turn holds at three unanswered in a row, and a
/// part it answers between two tries of another ends the run.
const AGAIN_AFTER: Duration = Duration::from_secs(3);

impl Part {
    /// Its candidates' source, and its name where its picks are kept (`discover_picks`).
    fn source(self) -> &'static str {
        match self {
            Part::Recommended => "listenbrainz",
            Part::Exploration => "exploration",
            Part::Fresh => "fresh",
        }
    }

    fn words(self) -> &'static str {
        match self {
            Part::Recommended => "recommendations",
            Part::Exploration => "Weekly Exploration",
            Part::Fresh => "new releases",
        }
    }
}

/// What ListenBrainz gave a look: its picks, and what the page says of them, with the day of its last picks shown.
#[derive(Debug, Default)]
pub(super) struct Picked {
    pub(super) candidates: Vec<Candidate>,
    pub(super) notes: Vec<String>,
    pub(super) dated: Vec<DatedNote>,
}

/// A part's picks as they were answered, and when (epoch s).
type Kept = (i64, Vec<Candidate>);

/// A part ListenBrainz did not answer for: why, and the day its last picks are from, where any are shown.
#[derive(Debug)]
struct Missed {
    part: Part,
    why: String,
    from: Option<i64>,
}

/// ListenBrainz's picks for `account`, there as `user`, for a look at `at`.
pub(super) async fn picked(userdata: &Arc<UserData>, account: &AccountId, user: &str, at: i64, progress: &Progress, by: &By) -> Picked {
    let (mut answered, mut unanswered) = (Vec::new(), Vec::new());
    for (part, answer) in ask_all(user, progress, by).await {
        match answer {
            Ok(picks) => answered.push((part, picks)),
            // Switched off for everyone: it is not asked, and its picks are not shown.
            Err(e) if e.chain().any(|c| c.is::<SwitchedOff>()) => return Picked { notes: vec![format!("{}.", turn::said(&e))], ..Picked::default() },
            Err(e) => {
                tracing::warn!(target: "discover", part = part.source(), why = turn::said(&e), "ListenBrainz's picks could not be read: its last ones are shown");
                unanswered.push((part, why(&e)));
            }
        }
    }
    let mut picked = Picked::default();
    if answered.iter().any(|(part, picks)| *part == Part::Recommended && picks.is_empty()) {
        picked.notes.push("ListenBrainz has made no recommendations for you yet.".into());
    }
    let (ud, account, user) = (userdata.clone(), account.clone(), user.to_string());
    let parts: Vec<Part> = unanswered.iter().map(|(part, _)| *part).collect();
    let (answered, last) = cratarr_core::run::spawn_blocking(move || {
        let last = keep(&ud, &account, &user, at, &answered, &parts).unwrap_or_else(|e| {
            tracing::warn!(target: "discover", "ListenBrainz's picks could not be kept: {e:#}");
            parts.iter().map(|_| None).collect()
        });
        (answered, last)
    })
    .await
    .unwrap_or_default();
    let mut missed = Vec::new();
    for ((part, why), last) in unanswered.into_iter().zip(last) {
        missed.push(Missed { part, why, from: last.as_ref().map(|kept| kept.0) });
        picked.candidates.extend(last.into_iter().flat_map(|kept| kept.1));
    }
    picked.candidates.extend(answered.into_iter().flat_map(|(_, picks)| picks));
    let (notes, dated) = notes(&missed);
    picked.notes.extend(notes);
    picked.dated = dated;
    picked
}

/// Every part asked for once, then those not answered again, up to `TRIES` times in all. Never again after a limit answer, nor while
/// ListenBrainz's turn holds: that hold is then why they are missing.
async fn ask_all(user: &str, progress: &Progress, by: &By) -> Vec<(Part, Result<Vec<Candidate>>)> {
    let turn = by.outside().turn(Source::ListenBrainz);
    let mut answers = Vec::new();
    for part in PARTS {
        answers.push((part, ask(part, user, progress, by).await));
    }
    for _ in 1..TRIES {
        if !answers.iter().any(|(_, a)| worth_another(a)) {
            break;
        }
        if turn.paused_until().is_none() {
            tokio::time::sleep(AGAIN_AFTER).await;
        }
        for (part, answer) in answers.iter_mut().filter(|(_, a)| worth_another(a)) {
            *answer = match turn.paused_until() {
                Some(_) => Err(turn.paused().into()),
                None => ask(*part, user, progress, by).await,
            };
        }
    }
    answers
}

/// One part asked for: of a person ListenBrainz does not know, nothing.
async fn ask(part: Part, user: &str, progress: &Progress, by: &By) -> Result<Vec<Candidate>> {
    let answer = match part {
        Part::Recommended => from_recommended(user, progress, by.clone()).await,
        Part::Exploration => from_exploration(user, progress, by.clone()).await,
        Part::Fresh => from_fresh(user, by.clone()).await,
    };
    match answer {
        Err(e) if turn::class(&e) == Failure::NotFound => Ok(Vec::new()),
        answer => answer,
    }
}

/// Whether a part is asked for again: ListenBrainz was away (a server error, a timeout), not switched off here.
fn worth_another(answer: &Result<Vec<Candidate>>) -> bool {
    answer.as_ref().is_err_and(|e| matches!(turn::class(e), Failure::Away(_)) && !e.chain().any(|c| c.is::<SwitchedOff>()))
}

/// Why a part is missing, in the page's words: never an address, which holds the person's name there. Pure.
fn why(e: &anyhow::Error) -> String {
    match turn::class(e) {
        Failure::Paused { .. } => turn::said(e),
        Failure::Away(_) => "ListenBrainz didn't answer".into(),
        _ => "ListenBrainz's answer could not be read".into(),
    }
}

/// The parts answered kept as this look's; of each other part its last picks, where it had any. Blocking.
fn keep(userdata: &UserData, account: &AccountId, user: &str, at: i64, answered: &[(Part, Vec<Candidate>)], missed: &[Part]) -> Result<Vec<Option<Kept>>> {
    if !answered.is_empty() {
        userdata.file().write_blocking(|tx| {
            for (part, picks) in answered {
                userdata.set_discover_picks(tx, account, part.source(), user, at, &serde_json::to_string(picks)?)?;
            }
            Ok(())
        })?;
    }
    missed.iter().map(|part| last(userdata, account, user, *part)).collect()
}

/// A part's last picks for `user` there; none where it had none, or they were another person's. Blocking.
fn last(userdata: &UserData, account: &AccountId, user: &str, part: Part) -> Result<Option<Kept>> {
    let Some((at, json)) = userdata.discover_picks(account, part.source(), user)? else { return Ok(None) };
    let mut picks: Vec<Candidate> = serde_json::from_str(&json)?;
    for c in &mut picks {
        c.source = part.source();
    }
    Ok((!picks.is_empty()).then_some((at, picks)))
}

/// What the page says of the parts not answered: one note for all those missing for one reason and from one day, a part whose last
/// picks are shown with their day. Pure.
fn notes(missed: &[Missed]) -> (Vec<String>, Vec<DatedNote>) {
    let mut alike: Vec<(&Missed, Vec<Part>)> = Vec::new();
    for m in missed {
        match alike.iter_mut().find(|(one, _)| (&one.why, one.from) == (&m.why, m.from)) {
            Some((_, parts)) => parts.push(m.part),
            None => alike.push((m, vec![m.part])),
        }
    }
    let (mut notes, mut dated) = (Vec::new(), Vec::new());
    for (Missed { why, from, .. }, parts) in alike {
        let which = if parts.len() == PARTS.len() { "picks".to_string() } else { parts.iter().map(|p| p.words()).collect::<Vec<_>>().join(" and ") };
        let verb = if parts == [Part::Exploration] { "is" } else { "are" };
        match *from {
            Some(from) => dated.push(DatedNote { text: format!("{why}. Showing its {which} from"), from }),
            None => notes.push(format!("{why}. Its {which} {verb} missing.")),
        }
    }
    (notes, dated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_core::app::reach::stand_ins::Asked;
    use cratarr_outside::app::fake::Fake;
    use std::collections::HashSet;
    use std::sync::Mutex;

    const USER: &str = "someone-listening";
    const DAY: i64 = 86_400;

    /// ListenBrainz as it answers `USER` with one pick of each part, but for the paths that hold one of `failing`'s words, which
    /// answer `status`; `none`: no recommendations made yet.
    #[derive(Default)]
    struct Service {
        failing: Mutex<(u16, Vec<&'static str>)>,
        none: std::sync::atomic::AtomicBool,
    }

    impl Service {
        fn fails(&self, status: u16, words: &[&'static str]) {
            *self.failing.lock().unwrap() = (status, words.to_vec());
        }

        fn answer(&self, a: &Asked) -> (u16, String) {
            let (status, words) = self.failing.lock().unwrap().clone();
            if words.iter().any(|w| a.path.contains(w)) {
                return (status, "{\"error\": \"no\"}".into());
            }
            let named = |rec: &str, album: &str, group: &str| {
                (rec.to_string(), serde_json::json!({ "artist": { "name": "Glass Harbour" }, "release": { "name": album, "album_artist_name": "Glass Harbour", "release_group_mbid": group, "year": 2012 } }))
            };
            let body = if a.path.contains("/recommendation/") {
                if self.none.load(std::sync::atomic::Ordering::SeqCst) {
                    return (204, String::new());
                }
                serde_json::json!({ "payload": { "mbids": [{ "recording_mbid": "rec-1", "score": 0.5 }] } })
            } else if a.path.ends_with("/playlists/createdfor") {
                let made = serde_json::json!({ "additional_metadata": { "algorithm_metadata": { "source_patch": "weekly-exploration" } } });
                serde_json::json!({ "playlists": [{ "playlist": { "identifier": "https://listenbrainz.org/playlist/pl-1", "extension": { "https://musicbrainz.org/doc/jspf#playlist": made } } }] })
            } else if a.path.contains("/playlist/") {
                serde_json::json!({ "playlist": { "track": [{ "identifier": ["https://musicbrainz.org/recording/rec-2"] }] } })
            } else if a.path.contains("/metadata/recording") {
                let all = [named("rec-1", "Night Ferry", "g-1"), named("rec-2", "Low Tide", "g-2")];
                serde_json::Value::Object(all.into_iter().filter(|(rec, _)| a.query.contains(rec)).collect())
            } else {
                let out = serde_json::json!({ "release_group_mbid": "g-3", "release_name": "Harbour Lights", "artist_credit_name": "Glass Harbour", "release_date": "2026-12-01", "release_group_primary_type": "Album" });
                serde_json::json!({ "payload": { "releases": [out] } })
            };
            (200, body.to_string())
        }
    }

    /// A look's questions to ListenBrainz by `who`'s account there, at `at`: the albums picked, each with its source, and the notes,
    /// each with its day where it has one.
    async fn look(ud: &Arc<UserData>, by: &By, who: &str, at: i64) -> (HashSet<(String, &'static str)>, Vec<(String, Option<i64>)>) {
        let got = picked(ud, &AccountId::from_raw("alice"), who, at, &|_, _, _| {}, by).await;
        let notes = got.notes.into_iter().map(|text| (text, None)).chain(got.dated.into_iter().map(|n| (n.text, Some(n.from)))).collect();
        (got.candidates.into_iter().map(|c| (c.album, c.source)).collect(), notes)
    }

    fn all_three() -> HashSet<(String, &'static str)> {
        [("Night Ferry", "listenbrainz"), ("Low Tide", "exploration"), ("Harbour Lights", "fresh")].map(|(a, s)| (a.to_string(), s)).into()
    }

    /// The service, its fake and an account's empty store.
    fn service() -> (Arc<Service>, Arc<Fake>, Arc<UserData>) {
        let service = Arc::new(Service::default());
        let answers = service.clone();
        (service, Fake::new(Arc::new(move |a: &Asked| Some(answers.answer(a)))), Arc::new(UserData::open(None).unwrap()))
    }

    /// LOOK-2: one part of ListenBrainz's failing takes nothing of the others: asked again twice, then its last picks stay, with
    /// their date; the rest are today's. Never its address or the account's name there in the note.
    #[tokio::test(start_paused = true)]
    async fn a_part_that_fails_keeps_its_last_picks() {
        let (service, fake, ud) = service();
        let by = By::faked_alone(&fake);
        assert_eq!(look(&ud, &by, USER, DAY).await, (all_three(), vec![]), "every part answers");
        service.fails(502, &["/recommendation/"]);
        fake.clear();
        let (picks, notes) = look(&ud, &by, USER, 2 * DAY).await;
        assert_eq!(picks, all_three(), "its last recommendations among today's");
        assert_eq!(notes, [("ListenBrainz didn't answer. Showing its recommendations from".to_string(), Some(DAY))]);
        let asked = |word: &str| fake.asked().iter().filter(|a| a.path.contains(word)).count();
        assert_eq!((asked("/recommendation/"), asked("/playlists/createdfor"), asked("/fresh_releases")), (3, 1, 1), "asked again twice, alone");
        // The Weekly Exploration's own failing is said too, its picks two days old by now.
        service.fails(502, &["/playlists/createdfor"]);
        let (picks, notes) = look(&ud, &by, USER, 3 * DAY).await;
        assert_eq!(picks, all_three());
        assert_eq!(notes, [("ListenBrainz didn't answer. Showing its Weekly Exploration from".to_string(), Some(2 * DAY))]);
    }

    /// LOOK-2: a ListenBrainz that answers nothing is asked no more once its turn holds, and every part's last picks stay, said once
    /// in its own words: out of reach. Another account there gets none of them.
    #[tokio::test(start_paused = true)]
    async fn a_silent_listenbrainz_keeps_every_last_pick() {
        let (service, fake, ud) = service();
        let by = By::faked_alone(&fake);
        look(&ud, &by, USER, DAY).await;
        service.fails(500, &["/"]);
        fake.clear();
        let (picks, notes) = look(&ud, &by, USER, 2 * DAY).await;
        assert_eq!(picks, all_three());
        assert_eq!(notes, [("ListenBrainz could not be reached. Showing its picks from".to_string(), Some(DAY))]);
        assert_eq!(fake.count("listenbrainz"), 3, "held at the third: {:?}", fake.asked());
        let (picks, notes) = look(&ud, &by, "someone-else", 2 * DAY).await;
        assert_eq!((picks, notes), (HashSet::new(), vec![("ListenBrainz could not be reached. Its picks are missing.".to_string(), None)]));
        // The account's listening history forgotten, the picks made from it are too.
        ud.file().write_blocking(|tx| crate::discover_data::forget_looks(tx, &AccountId::from_raw("alice"))).unwrap();
        assert_eq!(look(&ud, &by, USER, 2 * DAY).await.0, HashSet::new(), "forgotten");
    }

    /// LOOK-2: a limit answer is never asked again: its turn waits, and the note says so.
    #[tokio::test(start_paused = true)]
    async fn a_limit_answer_is_not_asked_again() {
        let (service, fake, ud) = service();
        let by = By::faked_alone(&fake);
        service.fails(429, &["/fresh_releases"]);
        let (picks, notes) = look(&ud, &by, USER, DAY).await;
        assert_eq!(picks.len(), 2, "the two asked before it: {picks:?}");
        assert_eq!(notes, [("ListenBrainz asked Cratarr to wait. Its new releases are missing.".to_string(), None)]);
        assert_eq!(fake.asked().iter().filter(|a| a.path.contains("/fresh_releases")).count(), 1, "asked once");
    }

    /// LOOK-2: an empty answer is an answer: it takes the place of the last picks, which come back no more.
    #[tokio::test(start_paused = true)]
    async fn an_empty_answer_replaces_the_last_picks() {
        let (service, fake, ud) = service();
        let by = By::faked_alone(&fake);
        look(&ud, &by, USER, DAY).await;
        service.none.store(true, std::sync::atomic::Ordering::SeqCst);
        let (picks, notes) = look(&ud, &by, USER, 2 * DAY).await;
        assert!(!picks.contains(&("Night Ferry".to_string(), "listenbrainz")), "{picks:?}");
        assert_eq!(notes, [("ListenBrainz has made no recommendations for you yet.".to_string(), None)]);
        service.fails(502, &["/recommendation/"]);
        let (picks, notes) = look(&ud, &by, USER, 3 * DAY).await;
        assert!(!picks.contains(&("Night Ferry".to_string(), "listenbrainz")), "{picks:?}");
        assert_eq!(notes, [("ListenBrainz didn't answer. Its recommendations are missing.".to_string(), None)]);
    }

    /// LOOK-2, LOOK-5: a look is kept in a form 0.20.1 reads, its notes as words, so going back to it leaves the cards; the notes with a
    /// day and the nights in a row stand beside them, which it passes over.
    #[test]
    fn a_look_kept_is_read_by_the_release_before() {
        /// A look as 0.20.1 reads it.
        #[derive(Debug, serde::Deserialize)]
        struct Before {
            at: i64,
            notes: Vec<String>,
        }
        let dated = serde_json::json!([{ "text": "ListenBrainz didn't answer. Showing its picks from", "from": DAY }]);
        let look = serde_json::json!({ "at": 7, "albums": [], "notes": ["Your artists' albums could not be read."], "dated": dated, "nights": 3 });
        let kept = serde_json::to_value(serde_json::from_value::<super::super::discover::Found>(look).unwrap()).unwrap();
        assert_eq!((&kept["dated"], &kept["nights"]), (&dated, &serde_json::json!(3)), "kept: {kept}");
        let before = serde_json::from_value::<Before>(kept).map(|b| (b.at, b.notes)).map_err(|e| e.to_string());
        assert_eq!(before, Ok((7, vec!["Your artists' albums could not be read.".to_string()])));
    }
}
