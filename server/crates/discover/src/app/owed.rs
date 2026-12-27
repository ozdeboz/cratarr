//! What MusicBrainz owes Discover's cards (LOOK-1): a look asks it, record by record, for each card's tracks, length and pages
//! elsewhere. What was learnt of a record stays on its card until it is answered again; a record not answered is owed, marked so
//! on the card, and asked again by a job of its own.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use cratarr_domain::failures::Failure;
use cratarr_domain::ids::{AccountId, AlbumKey};
use cratarr_domain::lookups::answers_nothing;
use cratarr_outside::app::outside::{By, Outside};
use cratarr_outside::app::turn;
use cratarr_store::app::switches;
use cratarr_store::userdata::UserData;

use super::discover::{Found, KEEP_EVERY, LISTEN_STEP, MbAlbum, Suggestion, is_listen_link, listen_links, mb_urls, on_bandcamp};
use crate::discover_data::DiscoverData;

/// The job's kind (`cratarr_runner::kinds`), a schedule's.
pub const KIND: &str = "discover:owed";
/// How often what is owed is asked again: MusicBrainz's trouble lasts minutes or hours, a look comes once a day.
pub const EVERY: Duration = Duration::from_secs(15 * 60);

/// What MusicBrainz says of a release group's releases; of one it does not have, nothing: an answer too, so it is not owed.
pub(super) async fn asked(group: &str, by: &By) -> Result<MbAlbum> {
    match mb_urls(group, by.clone()).await {
        Err(e) if turn::class(&e) == Failure::NotFound => Ok(MbAlbum::default()),
        answer => answer,
    }
}

/// The cards of the account's last look, by their keys: what was learnt of each. Read as kept, its pages too where a switch hides
/// them now. Blocking.
pub(super) fn learnt(userdata: &UserData, account: &AccountId) -> Result<HashMap<AlbumKey, Suggestion>> {
    let Some((_, json)) = userdata.discover_found(account)? else { return Ok(HashMap::new()) };
    let found: Found = serde_json::from_str(&json)?;
    Ok(found.albums.into_iter().map(|s| (s.key.clone(), s)).collect())
}

/// A new look's card before MusicBrainz is asked for it: what the look before learnt of its record (`was`) where this one has
/// nothing better, and owed until it is answered. Pure.
pub(super) fn carried(card: &mut Suggestion, was: Option<&Suggestion>) {
    card.owed = card.release_group.is_some();
    if let Some(was) = was {
        card.bandcamp = card.bandcamp.take().or_else(|| was.bandcamp.clone());
        card.kind = card.kind.take().or_else(|| was.kind.clone());
        card.listeners = card.listeners.or(was.listeners);
        (card.track_count, card.length_secs) = (was.track_count, was.length_secs);
        if card.genres.is_empty() {
            card.genres = was.genres.clone();
        }
        if card.new_artist {
            (card.artist_photo, card.artist_albums, card.artist_bandcamp) = (was.artist_photo, was.artist_albums, was.artist_bandcamp.clone());
        }
        card.links.extend(was.links.iter().filter(|l| is_listen_link(l)).cloned());
    }
    if !card.links.iter().any(is_listen_link) {
        let page: Vec<String> = card.bandcamp.iter().cloned().collect();
        card.links.extend(listen_links(&page, &card.artist, &card.album));
    }
}

/// A card's record answered: its tracks, its length and its pages elsewhere as MusicBrainz has them now, a Bandcamp page known
/// already kept (BC-2: MusicBrainz's link alone gives one). Owed no more. Pure.
pub(super) fn answered(card: &mut Suggestion, mut mb: MbAlbum) {
    if card.bandcamp.is_none() {
        card.bandcamp = mb.bandcamp;
    }
    (card.track_count, card.length_secs) = (mb.tracks, mb.length_secs);
    if let Some(p) = &card.bandcamp {
        mb.urls.insert(0, p.clone());
    }
    card.links.retain(|l| !is_listen_link(l));
    card.links.extend(listen_links(&mb.urls, &card.artist, &card.album));
    card.owed = false;
}

/// The records a look asked for and got no answer about, by why; and how many of them the last ones in a row were.
#[derive(Debug, Default)]
pub(super) struct Unanswered {
    why: BTreeMap<String, usize>,
    in_a_row: usize,
}

impl Unanswered {
    pub(super) fn heard(&mut self, e: &anyhow::Error) {
        *self.why.entry(turn::said(e)).or_default() += 1;
        self.in_a_row += 1;
    }

    /// A record was answered.
    pub(super) fn answered(&mut self) {
        self.in_a_row = 0;
    }

    /// Whether MusicBrainz answers nothing now, so no record after this one would be answered either.
    pub(super) fn nothing(&self) -> bool {
        answers_nothing(self.in_a_row)
    }

    /// One line of the log for a look of these cards: how many are owed, those not asked for any more too, and why. None where every
    /// one asked for was answered.
    pub(super) fn say(&self, cards: &[Suggestion]) {
        if self.why.is_empty() {
            return;
        }
        let (owed, of) = (cards.iter().filter(|s| s.owed).count(), cards.len());
        let why = self.why.iter().map(|(why, n)| format!("{why} ({n})")).collect::<Vec<_>>().join(", ");
        tracing::warn!(target: "discover", owed, of, why, "MusicBrainz did not answer for some of the look's records: what was learnt of them stays, and they are asked again");
    }
}

/// What a round of the job came to: the records answered, those still owed, and why the last of these was not answered.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Round {
    pub answered: usize,
    pub owed: usize,
    pub why: Option<String>,
}

/// The records owed on any account's kept look asked again, each once whoever's cards show it, and what is answered kept on every
/// card of it. The round ends where MusicBrainz answers none; the rest stay owed. An account whose look runs is left to it.
pub async fn ask_owed(userdata: &Arc<UserData>, by: &By, step: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<Round> {
    let ud = userdata.clone();
    let (accounts, groups) = cratarr_core::run::spawn_blocking(move || owed_now(&ud)).await??;
    let total = groups.len();
    let mut round = Round { owed: total, ..Round::default() };
    let (mut heard, mut unanswered) = (HashMap::new(), 0);
    for (n, group) in groups.into_iter().enumerate() {
        step(n as u64, total as u64);
        match asked(&group, by).await {
            Ok(mb) => {
                heard.insert(group, mb);
                (round.answered, round.owed, unanswered) = (round.answered + 1, round.owed - 1, 0);
            }
            Err(e) => {
                unanswered += 1;
                round.why = Some(turn::said(&e));
                // Its turn holds, or it answers nothing: no record after this one would be answered either.
                if answers_nothing(unanswered) || matches!(turn::class(&e), Failure::Paused { .. }) {
                    break;
                }
            }
        }
        if heard.len() >= KEEP_EVERY {
            keep(userdata, &accounts, std::mem::take(&mut heard)).await?;
        }
    }
    keep(userdata, &accounts, heard).await?;
    Ok(round)
}

/// The accounts whose kept look has records owed, but those whose look runs now, and the release groups owed, each once. Blocking.
fn owed_now(userdata: &UserData) -> Result<(Vec<AccountId>, Vec<String>)> {
    let accounts: Vec<AccountId> = userdata.discover_owed()?.into_iter().filter(|a| !looks_now(a)).collect();
    let (mut seen, mut groups) = (HashSet::new(), Vec::new());
    for a in &accounts {
        let Some((_, json)) = userdata.discover_found(a)? else { continue };
        let found: Found = serde_json::from_str(&json)?;
        groups.extend(found.albums.into_iter().filter(|s| s.owed).filter_map(|s| s.release_group).filter(|g| seen.insert(g.clone())));
    }
    Ok((accounts, groups))
}

/// What Discover says of a kept look while records on its `cards` are owed (LOOK-1): nothing while a look asks for them itself
/// (`looks`), nor with MusicBrainz switched off (`on`), when nothing follows. Pure.
pub(super) fn follows(cards: &[Suggestion], looks: bool, on: bool) -> Option<String> {
    let owed = on && !looks && cards.iter().any(|s| s.owed);
    owed.then(|| "MusicBrainz didn't answer for every album. The missing tracks and links follow by themselves.".to_string())
}

/// Whether a look of the account runs now, its own or the night's: it asks for its records itself, and keeps its own list as it ends.
pub(super) fn looks_now(account: &AccountId) -> bool {
    theirs_runs(account) || cratarr_runner::runner().running(super::night::KIND, super::night::KIND).is_some()
}

/// Whether a look the account began runs now.
pub(super) fn theirs_runs(account: &AccountId) -> bool {
    cratarr_runner::runner().of(account.as_str()).iter().any(|t| t.kind == super::discover::KIND && t.finished.is_none())
}

/// What was heard of these release groups kept on the accounts' cards of them, each list read and written as one change.
async fn keep(userdata: &Arc<UserData>, accounts: &[AccountId], heard: HashMap<String, MbAlbum>) -> Result<()> {
    if heard.is_empty() {
        return Ok(());
    }
    let (ud, accounts) = (userdata.clone(), accounts.to_vec());
    cratarr_core::run::spawn_blocking(move || {
        ud.file().write_blocking(|tx| {
            for a in &accounts {
                let Some((at, json)) = ud.discover_found_in(tx, a)? else { continue };
                let mut found: Found = serde_json::from_str(&json)?;
                for card in found.albums.iter_mut().filter(|s| s.owed) {
                    if let Some(mb) = card.release_group.as_ref().and_then(|g| heard.get(g)) {
                        answered(card, mb.clone());
                    }
                }
                on_bandcamp(&mut found.albums);
                ud.set_discover_found(tx, a, at, &serde_json::to_string(&found)?)?;
            }
            Ok(())
        })
    })
    .await?
}

/// MusicBrainz switched off: nothing is asked again until it is on.
pub(super) fn switched_off() -> bool {
    !switches::is_on(switches::MUSICBRAINZ)
}

/// The job, a schedule on the runner: a round where a kept look has records owed, behind every other question to MusicBrainz.
pub fn start(userdata: Arc<UserData>, outside: Arc<Outside>) {
    let ud = userdata.clone();
    let due = move || {
        let ud = ud.clone();
        async move {
            let owed = cratarr_core::run::spawn_blocking(move || ud.discover_owed()).await.ok()?.ok()?;
            owed.iter().any(|a| !looks_now(a)).then(|| (KIND.to_string(), ()))
        }
    };
    let work = move |(), job: Arc<cratarr_runner::Running>| {
        let (ud, by) = (userdata.clone(), By::background(&outside, job.job()));
        async move {
            let round = ask_owed(&ud, &by, &|done, total| job.step(LISTEN_STEP, done, Some(total))).await?;
            let Round { answered, owed, why } = &round;
            tracing::info!(target: "discover", answered, owed, why = why.as_deref().unwrap_or_default(), "MusicBrainz asked again for the records it owed");
            Ok(())
        }
    };
    let when = cratarr_runner::When::every(EVERY).spread().paused(switched_off).background().asks_again();
    if let Err(e) = cratarr_runner::runner().every_with(KIND, when, due, work) {
        tracing::warn!(target: "discover", "what MusicBrainz owes: not scheduled: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::discover::{Found, Suggestion};
    use crate::discover_data::DiscoverData;
    use cratarr_core::app::reach::stand_ins::Asked;
    use cratarr_domain::ids::{AccountId, AlbumKey};
    use cratarr_outside::app::fake::Fake;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// LOOK-1: a kept look with a record owed says that the rest follows; not while a look asks for it itself, nor with MusicBrainz
    /// switched off, and no more once every record is answered.
    #[test]
    fn a_look_says_that_what_is_owed_follows() {
        let card = |owed: bool| Suggestion { owed, ..serde_json::from_value(card(FERRY, "Night Ferry", None)).unwrap() };
        let said = |owed: &[bool], looks: bool, on: bool| follows(&owed.iter().map(|o| card(*o)).collect::<Vec<_>>(), looks, on);
        let words = "MusicBrainz didn't answer for every album. The missing tracks and links follow by themselves.";
        assert_eq!(said(&[false, true], false, true).as_deref(), Some(words));
        assert_eq!((said(&[false, true], true, true), said(&[false, true], false, false), said(&[false, false], false, true)), (None, None, None));
    }

    /// LOOK-5: MusicBrainz answers nothing once three records in a row were not answered; one answered between them counts from none.
    #[test]
    fn three_in_a_row_not_answered_is_nothing_answered() {
        let mut heard = Unanswered::default();
        let mut after = |answered: bool| {
            if answered {
                heard.answered();
            } else {
                heard.heard(&anyhow::anyhow!("no answer"));
            }
            heard.nothing()
        };
        assert_eq!([false, false, true, false, false, false].map(&mut after), [false, false, false, false, false, true]);
    }

    const FERRY: &str = "00000000-0000-4000-8000-0000000000e1";
    const TIDE: &str = "00000000-0000-4000-8000-0000000000e2";
    const PAGE: &str = "https://glassharbour.bandcamp.com/album/night-ferry";

    /// A card of release group `group`, owed, as a look keeps it: `tracks` learnt of it by an earlier look.
    fn card(group: &str, album: &str, tracks: Option<u32>) -> serde_json::Value {
        serde_json::json!({
            "key": AlbumKey::of(Some(group), "Glass Harbour", album).as_str(), "album": album, "artist": "Glass Harbour", "artist_key": "glass harbour",
            "release_group": group, "links": [{ "name": "Search YouTube", "url": "https://www.youtube.com/results" }], "new_artist": true, "why": [],
            "track_count": tracks, "owed": true,
        })
    }

    /// `account`'s look kept with these cards.
    fn looked(ud: &UserData, account: &str, cards: &[serde_json::Value]) {
        let found = serde_json::json!({ "at": 7, "albums": cards, "notes": [] });
        serde_json::from_value::<Found>(found.clone()).expect("a look as it is kept");
        ud.file().write_blocking(|tx| ud.set_discover_found(tx, &AccountId::from_raw(account), 7, &found.to_string())).unwrap();
    }

    /// `account`'s kept card of `group`.
    fn kept(ud: &UserData, account: &str, group: &str) -> Suggestion {
        let (at, json) = ud.discover_found(&AccountId::from_raw(account)).unwrap().expect("a look kept");
        assert_eq!(at, 7, "the look's own time, left alone");
        serde_json::from_str::<Found>(&json).unwrap().albums.into_iter().find(|s| s.release_group.as_deref() == Some(group)).expect("the card")
    }

    /// A release group's releases as MusicBrainz lists them: one, of three tracks, with its page on Bandcamp.
    fn released() -> (u16, String) {
        let release = serde_json::json!({
            "id": "00000000-0000-4000-8000-0000000000f1", "status": "Official", "media": [{ "track-count": 3 }],
            "relations": [{ "type": "bandcamp", "url": { "resource": PAGE } }],
        });
        (200, serde_json::json!({ "release-count": 1, "release-offset": 0, "releases": [release] }).to_string())
    }

    /// LOOK-1: the records owed are asked again, each once for every account that has it, and what is answered is kept on their
    /// cards. One MusicBrainz is too busy for stays owed with what was learnt of it, and the next round asks for it alone.
    #[tokio::test]
    async fn a_record_not_answered_is_asked_again() {
        let ud = Arc::new(UserData::open(None).unwrap());
        looked(&ud, "alice", &[card(FERRY, "Night Ferry", None), card(TIDE, "Low Tide", Some(9))]);
        looked(&ud, "bob", &[card(FERRY, "Night Ferry", None)]);
        let busy = Arc::new(AtomicBool::new(true));
        let fake = Fake::new(Arc::new({
            let busy = busy.clone();
            move |a: &Asked| {
                let refused = busy.load(Ordering::SeqCst) && a.query.contains(TIDE);
                Some(if refused { (503, "Retry-After: 1\n{\"error\": \"busy\"}".to_string()) } else { released() })
            }
        }));
        let by = By::faked_alone(&fake);
        let round = ask_owed(&ud, &by, &|_, _| {}).await.unwrap();
        assert_eq!(round, Round { answered: 1, owed: 1, why: Some("MusicBrainz asked Cratarr to wait".into()) });
        for account in ["alice", "bob"] {
            let ferry = kept(&ud, account, FERRY);
            assert_eq!((ferry.track_count, ferry.bandcamp.as_deref(), ferry.owed), (Some(3), Some(PAGE), false), "{account}'s card");
            let names: Vec<&str> = ferry.links.iter().map(|l| l.name.as_str()).collect();
            assert_eq!(names, ["Bandcamp", "Search YouTube"], "{account}'s links, each once");
        }
        assert_eq!((kept(&ud, "alice", TIDE).track_count, kept(&ud, "alice", TIDE).owed), (Some(9), true), "what was learnt stays");
        assert_eq!(fake.count("musicbrainz"), 2, "each record once, whoever has it: {:?}", fake.asked());
        busy.store(false, Ordering::SeqCst);
        fake.clear();
        let round = ask_owed(&ud, &by, &|_, _| {}).await.unwrap();
        assert_eq!((round, fake.count("musicbrainz")), (Round { answered: 1, owed: 0, why: None }, 1), "the one left alone");
        assert_eq!((kept(&ud, "alice", TIDE).track_count, kept(&ud, "alice", TIDE).owed), (Some(3), false));
    }

    /// LOOK-1: a MusicBrainz that answers nothing ends the round after a few questions, never one for each record owed.
    #[tokio::test]
    async fn a_round_ends_where_musicbrainz_answers_nothing() {
        let ud = Arc::new(UserData::open(None).unwrap());
        let groups: Vec<String> = (0..9).map(|n| format!("00000000-0000-4000-8000-00000000010{n}")).collect();
        looked(&ud, "alice", &groups.iter().map(|g| card(g, g, Some(9))).collect::<Vec<_>>());
        let fake = Fake::new(Arc::new(|_: &Asked| Some((500, String::new()))));
        let round = ask_owed(&ud, &By::faked_alone(&fake), &|_, _| {}).await.unwrap();
        assert_eq!((round.answered, round.owed), (0, 9), "{round:?}");
        assert!((1..=3).contains(&fake.count("musicbrainz")), "{:?}", fake.asked());
        assert!(groups.iter().all(|g| kept(&ud, "alice", g).owed), "each still owed");
    }
}
