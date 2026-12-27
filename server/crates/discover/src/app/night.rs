//! Discover's look by itself, every night (LOOK-5): the library's artists' lists of albums that are due, many more than a look somebody
//! waits for reads, then a look for each account that opens Discover. One job, behind every other question at each source's pace, held
//! by "Pause background reading". It asks Bandcamp nothing (BC-1): the account's next open reads the pages it left (`start_pages`).

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use cratarr_core::run::clock::Clock;
use cratarr_core::run::job::Job;
use cratarr_discography::app::discography_db::DiscographyDb;
use cratarr_domain::ids::AccountId;
use cratarr_domain::lookups::{Looked, NightEnds, night_ends, night_looks};
use cratarr_index::serve::library::Library;
use cratarr_listening::app::lastfm::Progress;
use cratarr_outside::app::musicbrainz::PATIENCE;
use cratarr_outside::app::outside::{By, Source};
use cratarr_records::app::artists::ArtistInfo;
use cratarr_store::app::switches;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

use super::discover::{MbAlbum, OwnArtist, discographies, look, own, who};
use super::owed::{asked, switched_off, theirs_runs};
use crate::discover_data::DiscoverData;

/// The job's kind (`cratarr_runner::kinds`), a schedule's.
pub const KIND: &str = "discover:night";
/// How often it is seen whether the night looks for anyone: an account whose look a source did not answer in is tried again then.
pub const EVERY: Duration = Duration::from_secs(30 * 60);

/// What the night's looks read and write, as a look somebody begins.
#[derive(Clone)]
pub struct Looks {
    pub library: Arc<Library>,
    pub catalogue: Arc<Catalogue>,
    pub userdata: Arc<UserData>,
    pub data_dir: Option<PathBuf>,
    pub records: Arc<DiscographyDb>,
    pub artists: Option<Arc<ArtistInfo>>,
    /// The accounts there are now.
    pub accounts: Arc<dyn Fn() -> Vec<AccountId> + Send + Sync>,
    /// Where an account is, for its night: seconds east of UTC.
    pub zone: fn(&AccountId) -> i64,
    /// The time its night goes by.
    pub clock: Clock,
}

/// What MusicBrainz said tonight of the records on the cards, by release group.
type Heard = Mutex<HashMap<String, MbAlbum>>;

/// One account's look by night, as the look itself needs it.
pub struct Night<'a> {
    /// When the look it takes the place of was made: it is kept over that one alone (`keep_found`).
    pub(super) over: i64,
    /// How many nights in a row, this one too.
    pub(super) nights: u32,
    /// When it asks no more: six, where the account is.
    until: i64,
    clock: Clock,
    heard: &'a Heard,
}

impl Night<'_> {
    /// Whether the look asks for no more records: the night is over, or it is held (`held`).
    pub(super) fn over(&self, by: &By) -> bool {
        self.clock.now_secs() >= self.until || held(by)
    }

    /// What MusicBrainz says of a release group's releases, each asked once a night whoever's cards show it.
    pub(super) async fn asked(&self, group: &str, by: &By) -> Result<MbAlbum> {
        let known = self.heard.lock().unwrap_or_else(|p| p.into_inner()).get(group).cloned();
        if let Some(mb) = known {
            return Ok(mb);
        }
        let mb = asked(group, by).await?;
        self.heard.lock().unwrap_or_else(|p| p.into_inner()).insert(group.to_string(), mb.clone());
        Ok(mb)
    }
}

/// Whether a night's look ends here: background reading is paused, or MusicBrainz's turn holds longer than a question waits.
pub(super) fn held(by: &By) -> bool {
    let waits = cratarr_core::app::moment::now_secs() + PATIENCE.as_secs() as i64;
    switches::background_paused() || by.outside().turn(Source::MusicBrainz).paused_until().is_some_and(|until| until > waits)
}

impl Looks {
    /// The accounts the night looks for now, each with its last look. Blocking.
    fn due(&self, now: i64) -> Result<Vec<(AccountId, Looked)>> {
        let mut due = Vec::new();
        for account in (self.accounts)() {
            if let Some(last) = self.userdata.discover_looked(&account)?
                && night_looks(last, now, (self.zone)(&account))
            {
                due.push((account, last));
            }
        }
        Ok(due)
    }

    /// The library's artists, those most played by any of these accounts first, each once.
    async fn everyones(&self, accounts: &[(AccountId, Looked)]) -> Result<Vec<OwnArtist>> {
        let mut all = Vec::new();
        for (account, _) in accounts {
            all.extend(own(&self.library, &self.userdata, self.catalogue.clone(), account.as_str()).await?.1);
        }
        all.sort_by_key(|a| Reverse(a.plays));
        let mut seen = HashSet::new();
        all.retain(|a| a.mbid.as_ref().is_some_and(|m| seen.insert(m.clone())));
        Ok(all)
    }

    /// The night's looks for these accounts, each with the look it had: the artists' lists that are due, until four, then each account
    /// in turn, until six, but one whose own look runs. A look a source does not answer in leaves the last one, and the others go on.
    pub async fn go(&self, accounts: Vec<(AccountId, Looked)>, job: Job, step: &Progress) -> Result<()> {
        let by = By::background(self.records.outside(), &job);
        let now = self.clock.now_secs();
        let ends: Vec<NightEnds> = accounts.iter().map(|(account, _)| night_ends(now, (self.zone)(account))).collect();
        // Where the accounts' nights differ, the first to end: every one's look keeps its two hours.
        let lists = ends.iter().map(|e| e.lists).min().unwrap_or(now);
        let artists = self.everyones(&accounts).await?;
        let (_, read) = discographies(&self.userdata, &artists, usize::MAX, &|| self.clock.now_secs() >= lists, step, &by).await?;
        let (heard, mut looked) = (Heard::default(), 0);
        for (n, ((account, last), ends)) in accounts.iter().zip(&ends).enumerate() {
            step("Looking for music", n as u64, Some(accounts.len() as u64));
            if theirs_runs(account) || self.clock.now_secs() >= ends.looks {
                continue;
            }
            let (ud, a) = (self.userdata.clone(), account.clone());
            let who = cratarr_core::run::spawn_blocking(move || who(&ud, a.as_str())).await??;
            let night = Night { over: last.at, nights: last.nights + 1, until: ends.looks, clock: self.clock, heard: &heard };
            let made = look(&self.library, &self.catalogue, &self.userdata, &self.data_dir, &self.records, self.catalogue.clone(), account.as_str(), &who, self.artists.clone(), &|_, _, _| {}, job, Some(night));
            match made.await {
                Ok(_) => looked += 1,
                Err(e) => tracing::info!(target: "discover", reason = %format!("{e:#}"), "a look by night not made: the last one stands"),
            }
        }
        let records = heard.lock().unwrap_or_else(|p| p.into_inner()).len();
        tracing::info!(target: "discover", accounts = accounts.len(), looked, artists = read, records, "Discover's looks by night");
        Ok(())
    }
}

/// The night, a schedule on the runner: a round where it is night for an account that opens Discover and its last look is old enough
/// (`lookups::night_looks`).
pub fn start(looks: Looks) {
    let nightly = looks.clone();
    let due = move || {
        let looks = nightly.clone();
        async move {
            let accounts = cratarr_core::run::spawn_blocking(move || looks.due(looks.clock.now_secs())).await.ok()?.ok()?;
            (!accounts.is_empty()).then(|| (KIND.to_string(), accounts))
        }
    };
    let work = move |accounts, running: Arc<cratarr_runner::Running>| {
        let looks = looks.clone();
        async move {
            let job = *running.job();
            looks.go(accounts, job, &move |name: &str, n: u64, of: Option<u64>| running.step(name, n, of)).await
        }
    };
    let when = cratarr_runner::When::every(EVERY).spread().paused(switched_off).background();
    if let Err(e) = cratarr_runner::runner().every_with(KIND, when, due, work) {
        tracing::warn!(target: "discover", "Discover's looks by night: not scheduled: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::discover::{Found, keep_found};
    use super::*;
    use crate::discover_data::DiscoverData;

    /// LOOK-5: a look by night is kept in place of the look it began from, and of its own as it fills in; never over one made since,
    /// nor where the account's history was forgotten meanwhile. Somebody's look is kept over any.
    #[tokio::test]
    async fn a_night_keeps_nothing_over_another_look() {
        let ud = Arc::new(UserData::open(None).unwrap());
        let alice = AccountId::from_raw("alice");
        let kept = || ud.discover_found(&alice).unwrap().map(|(at, _)| at);
        let look = async |at: i64, over: Option<i64>| keep_found(&ud, "alice", &Found { at, ..Found::default() }, over).await.is_ok();
        assert_eq!((look(9, Some(5)).await, kept()), (false, None), "forgotten: not put back");
        assert_eq!((look(5, None).await, kept()), (true, Some(5)), "somebody's");
        assert_eq!((look(9, Some(5)).await, kept()), (true, Some(9)), "the night's, over it");
        assert_eq!((look(9, Some(9)).await, kept()), (true, Some(9)), "and over its own");
        assert_eq!((look(12, Some(5)).await, kept()), (false, Some(9)), "another was made since");
        assert_eq!((look(7, None).await, kept()), (true, Some(7)), "somebody's, over any");
    }
}
