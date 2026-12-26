//! The one Undo over the owners (decision 0026), the top's (OWN-1: one unit of work over the playlists, Crates and the everywhere
//! list): a change's token undone here, its change put back by the owner that made it (`reverse_playlists`, `reverse_crates`), its
//! redo kept.

use cratarr_domain::can::Viewer;
use cratarr_domain::change::{Scope as UndoScope, undoer};
use cratarr_core::app::error::ToggleError;
use cratarr_store::journal::{Change, EventId};

use super::App;

impl App {
    /// Undo a change by its token (decision 0026): only while what it left is still there (else "It changed since",
    /// and nothing is undone), and only once. Returns the redo's token: the undo is a change of its own.
    pub async fn undo_change(&self, token: &str, acting: &cratarr_domain::serve::who::Acting) -> Result<Option<String>, ToggleError> {
        let gone = || ToggleError::Refused("That can no longer be undone.".into());
        let id: EventId = token.strip_prefix('c').and_then(|n| n.parse().ok()).ok_or_else(gone)?;
        let (change, undone, account) = self.journal.change(id)?.ok_or_else(gone)?;
        self.may_undo_change(account.as_deref(), acting)?;
        if undone || !self.journal.write_blocking(|tx| self.journal.claim_change(tx, id, cratarr_core::app::library::epoch_now()))? {
            return Err(ToggleError::Refused("That was undone already.".into()));
        }
        match self.reverse_change(change, account.as_deref(), acting).await {
            // Kept as every change is (`PlaylistService::keep`): one home for the token's form.
            Ok(redo) => Ok(self.playlists.keep(redo, acting)),
            Err(e) => {
                if let Err(j) = self.journal.write_blocking(|tx| self.journal.release_change(tx, id)) {
                    tracing::warn!("journal: {j:#}");
                }
                Err(e)
            }
        }
    }

    /// One's own changes only (decision 0051), by the one rule of who may undo (GF; PK7 (d)): refused in words, the refusal
    /// logged as a right's. `account`: the change's, as the journal names it.
    fn may_undo_change(&self, account: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<(), ToggleError> {
        // The journal names the first administrator's as none, so their maker is the owner's name.
        let maker = account.map(str::to_string).or_else(|| self.served.as_ref().and_then(|s| s.accounts.users.owner()));
        // Who asks (`requests_base::viewer`); with no library of Cratarr's own (a test's app), Cratarr's own work.
        let viewer = self.served.as_deref().map_or_else(Viewer::cratarr, |serve| cratarr_base::app::requests_base::viewer(&serve.accounts, acting));
        if let Err(words) = undoer(&viewer, maker.as_deref(), UndoScope::Account, false) {
            tracing::info!(target: "rights", account = %viewer.account, words, "a playlist's undo refused");
            return Err(ToggleError::Forbidden(words.into()));
        }
        Ok(())
    }

    /// Put back what a change replaced, by the owner whose change it is (each checks that everything the change left is still
    /// there). Returns the change that undoes this undo.
    async fn reverse_change(&self, change: Change, account: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Result<Change, ToggleError> {
        match change {
            change @ (Change::Texts { .. } | Change::Created { .. } | Change::Deleted { .. } | Change::Renamed { .. } | Change::Spoken { .. }) => {
                self.playlists.reverse_playlists(change, account, acting).await
            }
            change @ (Change::Crate { .. } | Change::LeftOut { .. } | Change::Excluded { .. } | Change::Added { .. } | Change::ArtistOut { .. }) => {
                self.crates.reverse_crates(change, account, acting).await
            }
            // What 0.18's step could not read by id (UPG.3, T-DC3-19): refused in words, its entry kept.
            Change::Stale { .. } => Err(ToggleError::Refused("That can no longer be undone.".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::filter_builds_tests::fixture_app;
    use cratarr_domain::serve::who::Acting;
    use cratarr_core::app::error::ToggleError;

    /// An account as its request acts, signed in.
    fn acting(name: &str) -> Acting {
        Acting::Account { account: cratarr_domain::ids::AccountId::from_raw(name), admin: false, scope: cratarr_domain::serve::who::Scope::Full, home: true }
    }

    fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|l| l.to_string()).collect()
    }

    /// The token's own rules (decision 0026): a change undone once, its Undo answering a redo that is a change of its own, and a
    /// token the journal does not hold undoing nothing. What each owner puts back is its own tests' (`reverse_playlists`,
    /// `reverse_crates`).
    #[tokio::test]
    async fn an_undo_is_undone_by_its_redo_and_happens_only_once() {
        let app = fixture_app("undo-once").await;
        let store = app.playlists.stores().store_for(None).unwrap();
        app.playlists.create_with("Chill", &lines(&["A/1.mp3", "A/2.mp3"]), &Acting::Cratarr).await.unwrap();
        let edited = app.playlists.edit("Chill", &lines(&["A/1.mp3", "A/2.mp3"]), &lines(&["A/2.mp3"]), &[], &Acting::Cratarr).await.unwrap().unwrap();
        let redo = app.undo_change(&edited, &Acting::Cratarr).await.unwrap().expect("its redo");
        assert_eq!(store.text("Chill").await.as_deref(), Some("A/1.mp3\nA/2.mp3\n"), "the edit undone");
        let again = app.undo_change(&edited, &Acting::Cratarr).await;
        assert!(matches!(&again, Err(ToggleError::Refused(w)) if w == "That was undone already."), "{again:?}");
        app.undo_change(&redo, &Acting::Cratarr).await.unwrap();
        assert_eq!(store.text("Chill").await.as_deref(), Some("A/2.mp3\n"), "redone, as a change of its own");
        for token in ["c999", "nonsense"] {
            let gone = app.undo_change(token, &Acting::Cratarr).await;
            assert!(matches!(&gone, Err(ToggleError::Refused(w)) if w == "That can no longer be undone."), "{token}: {gone:?}");
        }
    }

    /// PK7 (T-DC1b-8) (d) and (e), the token's: alice's change is hers alone to undo (bob's replay refused, "That isn't yours to
    /// undo."), and only while the journal keeps it (a day on, "That can no longer be undone.").
    #[tokio::test]
    async fn only_its_maker_undoes_a_change_and_only_while_it_is_kept() {
        let app = fixture_app("undo-maker").await;
        // Users beside the administrator `root`, each with every right of the Users panel: their changes named as theirs.
        let serve = app.served.clone().expect("Cratarr's own library");
        serve.accounts.users.from_directory("root", true, None).unwrap();
        for u in ["alice", "bob"] {
            serve.accounts.users.from_directory(u, false, None).unwrap();
        }
        app.playlists.create("Drive", &acting("alice")).await.unwrap();
        let drive = app.playlists.id_of_name("Drive", &acting("alice")).unwrap();
        let t1 = app.playlists.set_entries(&drive, &[], &lines(&["A/1.mp3"]), &acting("alice")).await.unwrap().unwrap();
        let replayed = app.undo_change(&t1, &acting("bob")).await;
        assert!(matches!(&replayed, Err(ToggleError::Forbidden(w)) if w == "That isn't yours to undo."), "(d) {replayed:?}");
        app.journal.write_blocking(|tx| app.journal.record_change(tx, cratarr_core::app::library::epoch_now() + cratarr_store::journal::CHANGE_SECS + 1, &cratarr_store::journal::Change::Excluded { before: Vec::new(), after: Vec::new() }, None)).unwrap();
        let late = app.undo_change(&t1, &acting("alice")).await;
        assert!(matches!(&late, Err(ToggleError::Refused(w)) if w == "That can no longer be undone."), "(e) {late:?}");
    }

    /// A refused Undo gives its change back (its claim in the journal released): tried again once what the change left is there
    /// again, it puts it back.
    #[tokio::test]
    async fn a_refused_undo_can_be_tried_again() {
        let app = fixture_app("undo-again").await;
        let one = lines(&["A/1.mp3"]);
        app.playlists.create_with("Chill", &one, &Acting::Cratarr).await.unwrap();
        let cleared = app.playlists.edit("Chill", &one, &[], &[], &Acting::Cratarr).await.unwrap().unwrap();
        // Another device (or a sync) changes it meanwhile.
        let store = app.playlists.stores().store_for(None).unwrap();
        let nine = lines(&["B/9.mp3"]);
        store.set_entries_if("Chill", &[], &nine).await.unwrap();
        let refused = app.undo_change(&cleared, &Acting::Cratarr).await;
        assert!(matches!(&refused, Err(ToggleError::Refused(w)) if w == "It changed since; nothing was undone."), "{refused:?}");
        store.set_entries_if("Chill", &nine, &[]).await.unwrap();
        app.undo_change(&cleared, &Acting::Cratarr).await.unwrap();
        assert_eq!(store.entries("Chill").await.unwrap(), one, "a refused undo can be tried again");
    }

    /// UPG.3 (T-DC3-19): a change 0.18's step could not read by id is refused in words at the top, and kept: asked again, the
    /// same words, never "undone already".
    #[tokio::test]
    async fn a_stale_change_is_refused_in_words_and_kept() {
        let app = fixture_app("undo-stale").await;
        let stale = cratarr_store::journal::Change::Stale { was: serde_json::json!({ "kind": "texts", "changes": [{ "playlist": "Chill" }] }) };
        let token = app.playlists.keep(stale, &Acting::Cratarr).expect("kept");
        for _ in 0..2 {
            let refused = app.undo_change(&token, &Acting::Cratarr).await;
            assert!(matches!(&refused, Err(ToggleError::Refused(w)) if w == "That can no longer be undone."), "{refused:?}");
        }
    }
}
