//! What the playlist service asks of Crates, below them both (OWN-1 S5, ports in base): the favourites' changes Crates logs. Crates
//! implements it and hands it over as it is made (`CrateService::new`).

/// The favourites' changes Cratarr made itself, as Crates logs them (`crates::favourite_changed`): what the playlist service's kept
/// favourites add to the media server's last answer.
pub trait FavouriteChanges: Send + Sync {
    /// The number of the latest change: an answer asked for now holds every change up to it.
    fn made(&self) -> u64;
    /// An answer from `source` for `account` holds that account's changes up to `upto`: those are no longer needed.
    fn held(&self, account: Option<&cratarr_domain::ids::AccountId>, source: &str, upto: u64);
    /// `account`'s changes on `source` after number `after`, oldest first: (track id, favourite now).
    fn since(&self, account: Option<&cratarr_domain::ids::AccountId>, source: &str, after: u64) -> Vec<(String, bool)>;
}
