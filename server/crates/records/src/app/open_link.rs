//! A record opened by a Discogs reference alone, as a link pasted in search names it (the owner, 2026-12-26: "pasting discogs url
//! should open like bandcamp"): a release's or a master's number, no names. One nothing here holds is asked of Discogs in a job
//! (SRC-1), for its names, and its record made with it (Q33: kept at open); a name read out of the link would be a guess.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::ids::served as ids;
use cratarr_outside::app::{outside::By, outside::Outside, references_turn::SwitchedOff};
use cratarr_store::{catalogue::Catalogue, userdata::UserData};

use super::labels::Opened;

/// The open's question of Discogs on the runner: one Cratarr-owned job a reference, keyed by it, whoever pastes it.
pub const KIND: &str = "record:open";

/// The job that asks Discogs for `r` begun, or the one running joined: its task, followed by `account`, whose result names the record
/// (`{ record }`). Discogs switched off is asked nothing (SRC-3), and says so.
pub fn begin(catalogue: Arc<Catalogue>, userdata: Arc<UserData>, outside: Arc<Outside>, r: Ref, account: &str) -> Result<cratarr_runner::Task> {
    if !cratarr_store::app::switches::is_on(cratarr_store::app::switches::DISCOGS) {
        return Err(SwitchedOff("Discogs").into());
    }
    let key = format!("{}/{}", r.kind, r.value);
    match cratarr_runner::runner().begin_keyed(KIND, &key, None) {
        Ok(handle) => {
            cratarr_runner::jobs::run(Arc::new(handle), move |running| job(catalogue, userdata, outside, r, *running.job())).map_err(anyhow::Error::msg)?;
        }
        // Pasted already, by whoever: joined, not doubled.
        Err(Ok(_)) => {}
        Err(Err(words)) => bail!(words),
    }
    cratarr_runner::runner().follow(KIND, &key, account).context("The task went missing.")
}

async fn job(catalogue: Arc<Catalogue>, userdata: Arc<UserData>, outside: Arc<Outside>, r: Ref, job: cratarr_core::run::job::Job) -> Result<Value> {
    // Its question is its job's (OS2), asked for someone, so the pause never stops one midway.
    let said = super::discogs::said_of(&super::discogs::Discogs::with(userdata), &r, By::job(&outside, &job)).await?;
    let opened = said.as_ref().and_then(|v| opened_as(&r, v)).with_context(|| format!("Discogs has no such {}", r.kind))?;
    let record = cratarr_core::run::spawn_blocking(move || record_of(&catalogue, &opened)).await??.context("Discogs gave no title for it")?;
    Ok(serde_json::json!({ "record": ids::record(record) }))
}

/// What Discogs' answer for `r` opens as: its title, its artists as Discogs joins them, its year, and a release's master beside it.
/// None without a title. Pure.
fn opened_as(r: &Ref, v: &Value) -> Option<Opened> {
    let number = |v: &Value| v.as_u64().filter(|n| *n > 0);
    let title = v["title"].as_str().map(str::trim).filter(|t| !t.is_empty())?.to_string();
    let asked = r.value.parse().ok();
    let (master, release) = if r.kind == "master" { (asked, None) } else { (number(&v["master_id"]), asked) };
    let artists: Vec<(&str, &str)> =
        v["artists"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str().filter(|n| !n.trim().is_empty())?, a["join"].as_str().unwrap_or_default()))).collect();
    let year = number(&v["year"]).and_then(|y| i32::try_from(y).ok());
    Some(Opened { discogs_master: master, discogs_release: release, title, artist: cratarr_domain::identity::discogs_line(&artists), year, ..Opened::default() })
}

/// The record it opens: one here that holds its release, or its master, as it is; else the one made now. Blocking.
fn record_of(cat: &Catalogue, o: &Opened) -> Result<Option<i64>> {
    match super::labels::held_by(cat, o)? {
        Some(here) => Ok(Some(here)),
        None => super::labels::open_record(cat, o),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An unofficial release has no master and opens all the same; a release's master goes with it; a master is no release. One
    /// artist's namesake mark stays for the open to read; several are joined as Discogs joins them, their marks aside.
    #[test]
    fn what_discogs_says_is_what_opens() {
        let of = |kind: &str, v: Value| opened_as(&Ref::new("discogs", kind, "7"), &v).map(|o| (o.discogs_master, o.discogs_release, o.title, o.artist, o.year));
        let two = json!([{ "name": "Pale Harbour (3)", "join": "," }, { "name": "Glass Pier", "join": "Feat." }, { "name": "Low Harbour (2)", "join": "" }]);
        assert_eq!(
            of("release", json!({ "title": " Night Ferry ", "year": 1999, "artists": [{ "name": "Kite Theory (2)", "join": "" }] })),
            Some((None, Some(7), "Night Ferry".into(), "Kite Theory (2)".into(), Some(1999)))
        );
        assert_eq!(of("release", json!({ "title": "Tides", "master_id": 9, "year": 0, "artists": two })), Some((Some(9), Some(7), "Tides".into(), "Pale Harbour, Glass Pier Feat. Low Harbour".into(), None)));
        assert_eq!(of("master", json!({ "title": "Tides", "main_release": 8 })), Some((Some(7), None, "Tides".into(), String::new(), None)));
        assert_eq!(of("release", json!({ "title": "" })), None);
        assert_eq!(of("release", json!({ "message": "Release not found." })), None);
    }
}
