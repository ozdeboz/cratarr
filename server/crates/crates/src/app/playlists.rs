//! Playlists (decision 0011): the Music folder's playlist files, edits and repairs, Play, and telling the servers
//! about changes. The crates are over this service (`crates`, SP3-U): it keeps their stores, the favourites heard, and the
//! journal with the Undo of every change, the playlists' and the crates' alike.

use cratarr_domain::ids::AccountId;
use std::sync::Arc;

use anyhow::Result;

use cratarr_core::app::error::ToggleError;
use std::collections::HashMap;

use crate::crates;
use cratarr_store::journal::Change;
use cratarr_index::index_data::IndexData;

/// Each account's crates (decision 0051: one's own, not shared): the first administrator's in `crates.json` as
/// before, another's in `users/<account>/crates.json`. One store each, as each keeps its crates in memory.
pub struct CrateStores {
    data_dir: Option<String>,
    first: Arc<crates::CrateStore>,
    others: std::sync::Mutex<HashMap<String, Arc<crates::CrateStore>>>,
    /// Cratarr's own library, whose change log is told each account's crates' changes (SCENARIOS-DC1b CT6).
    userdata: Option<Arc<cratarr_store::userdata::UserData>>,
    accounts: Option<Arc<cratarr_accounts::serve::accounts::Accounts>>,
}

/// What tells the change log of `account`'s crates' changes (CT6): a `crate` row each, under the account's name (the first
/// administrator's under theirs), as `changes_since` reads them for the account asking. None without Cratarr's own library.
fn crate_teller(userdata: Option<&Arc<cratarr_store::userdata::UserData>>, accounts: Option<&Arc<cratarr_accounts::serve::accounts::Accounts>>, account: Option<&str>) -> Option<crates::Teller> {
    let userdata = userdata?.clone();
    let accounts = accounts?.clone();
    let account = account.map(str::to_string);
    Some(Arc::new(move |told: Vec<(String, cratarr_domain::live::Told)>| {
        let user = account.clone().or_else(|| accounts.users.owner()).unwrap_or_default();
        let rows: Vec<(String, cratarr_index::change_log::Op)> =
            told.into_iter().map(|(id, t)| (id, cratarr_index::change_log::Op::of(t == cratarr_domain::live::Told::Changed))).collect();
        if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.crates_changed(ud_tx, &AccountId::from_raw(user.clone()) /* I2: playlists next */, &rows)) {
            tracing::warn!(target: "server", account = %user, reason = %format!("{e:#}"), "a crate's change was not logged");
        }
    }))
}

impl CrateStores {
    /// Each account's crates' stores under `data_dir` (none: in memory): made and held by Crates (`CrateService::new`, OWN-1 S5).
    pub fn new(data_dir: Option<&str>, userdata: Option<Arc<cratarr_store::userdata::UserData>>, accounts: Option<Arc<cratarr_accounts::serve::accounts::Accounts>>) -> Self {
        let first = Arc::new(crates::CrateStore::new(data_dir));
        if let Some(t) = crate_teller(userdata.as_ref(), accounts.as_ref(), None) {
            first.tell_by(t);
        }
        Self { data_dir: data_dir.map(str::to_string), first, others: Default::default(), userdata, accounts }
    }

    /// The first administrator's store.
    pub fn first(&self) -> &Arc<crates::CrateStore> {
        &self.first
    }

    pub fn of(&self, account: Option<&str>) -> Result<Arc<crates::CrateStore>, ToggleError> {
        let Some(account) = account else { return Ok(self.first.clone()) };
        if !cratarr_playlists::playlists::account_folder_ok(account) {
            return Err(ToggleError::Refused(format!("{account} cannot name a folder for its crates.")));
        }
        let mut others = self.others.lock().unwrap_or_else(|p| p.into_inner());
        let store = others.entry(account.to_string()).or_insert_with(|| {
            let store = Arc::new(crates::CrateStore::of_account(self.data_dir.as_deref(), &AccountId::from_raw(account) /* I2: playlists next */));
            if let Some(t) = crate_teller(self.userdata.as_ref(), self.accounts.as_ref(), Some(account)) {
                store.tell_by(t);
            }
            store
        });
        Ok(store.clone())
    }

    /// Every account's store and whose it is (`None`: the first administrator's), one nobody has opened since the start too: its
    /// file is all there is of it, and it must read as the others do once someone does.
    pub fn every(&self) -> Vec<(Option<String>, Arc<crates::CrateStore>)> {
        let users = self.data_dir.iter().filter_map(|d| std::fs::read_dir(std::path::Path::new(d).join("users")).ok()).flatten().flatten();
        for account in users.filter_map(|u| u.file_name().into_string().ok()) {
            // A folder no account could have: nothing can open it.
            let _ = self.of(Some(&account));
        }
        let others = self.others.lock().unwrap_or_else(|p| p.into_inner());
        std::iter::once((None, self.first.clone())).chain(others.iter().map(|(account, store)| (Some(account.clone()), store.clone()))).collect()
    }

    /// A crate change of the one Undo (`Change::Crate`, `LeftOut`, `Excluded`, `Added`) put back in `account`'s crates, after checking
    /// it is as the change left it, as Crates' part of the Undo asks it (`CrateService::reverse_crates`, OWN-1 S5): what it answers
    /// is the change that redoes it.
    pub async fn reverse(&self, change: Change, account: Option<&str>) -> Result<Change, ToggleError> {
        let changed = || ToggleError::Refused(cratarr_domain::change::said::CHANGED_SINCE.into());
        match change {
            Change::Crate { before, after } => {
                let Some(id) = after.as_ref().or(before.as_ref()).map(|c| c.id.clone()) else { return Err(changed()) };
                let crates = self.of(account)?;
                if crates.list().await?.into_iter().find(|c| c.id == id) != after {
                    return Err(changed());
                }
                match &before {
                    Some(b) => crates.put(b.clone()).await.map_err(ToggleError::Refused)?,
                    None => {
                        crates.delete(&cratarr_domain::ids::CrateId::from_raw(id)).await?;
                    }
                }
                Ok(Change::Crate { before: after, after: before })
            }
            Change::LeftOut { crate_id, before, after } => {
                let crates = self.of(account)?;
                if crates.left_out(&crate_id).await? != after {
                    return Err(changed());
                }
                crates.set_left_out(&crate_id, before.clone()).await?;
                Ok(Change::LeftOut { crate_id, before: after, after: before })
            }
            Change::Excluded { before, after } => {
                let crates = self.of(account)?;
                if crates.excluded().await? != after {
                    return Err(changed());
                }
                crates.set_excluded(before.clone()).await?;
                Ok(Change::Excluded { before: after, after: before })
            }
            Change::Added { crate_id, before, after } => {
                let crates = self.of(account)?;
                if crates.added(&crate_id).await? != after {
                    return Err(changed());
                }
                crates.set_added(&crate_id, before.clone()).await?;
                Ok(Change::Added { crate_id, before: after, after: before })
            }
            // Not a crate's: nothing of Crates' to put back.
            _ => Err(changed()),
        }
    }
}

#[cfg(test)]
mod left_out_tests {
    use super::*;

    /// A take names no account: an account's crates are followed whether anyone opened them since the start or not, and a folder
    /// no account could have is left. With no data folder, the stores open are all there is.
    #[test]
    fn every_store_is_the_first_the_open_ones_and_those_only_on_disk() {
        let dir = std::env::temp_dir().join(format!("cratarr-every-store-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        for folder in ["users/ann", "users/.hidden", "users/bob"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let stores = CrateStores::new(dir.to_str(), None, None);
        stores.of(Some("cy")).unwrap();
        let mut accounts: Vec<Option<String>> = stores.every().into_iter().map(|(a, _)| a).collect();
        accounts.sort();
        assert_eq!(accounts, [None, Some("ann".to_string()), Some("bob".to_string()), Some("cy".to_string())]);
        let first = stores.every().into_iter().find(|(a, _)| a.is_none()).unwrap().1;
        assert!(Arc::ptr_eq(&first, &stores.first), "the store in use, or its memory would go on saying what the file no longer does");
        assert!(Arc::ptr_eq(&stores.every().into_iter().find(|(a, _)| a.as_deref() == Some("cy")).unwrap().1, &stores.of(Some("cy")).unwrap()));
        std::fs::remove_dir_all(&dir).ok();

        let memory = CrateStores::new(None, None, None);
        memory.of(Some("ann")).unwrap();
        assert_eq!(memory.every().len(), 2);
    }
}

