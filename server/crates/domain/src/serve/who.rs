//! Who a request is for (decision 0051, several users): the account signed in, whether it is an administrator, and how
//! far the way it came in may go. The access check (`access::require`) puts it in the request; who acts (`Acting`) is handed by
//! name to everything that reads an account (SCENARIOS-S3 A2), never read from the task. The task carries only the log's asker.

/// How far a request may go: a sign-in goes everywhere its account may; an API key reads, or reads and controls the
/// players, as it was made to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Full,
    Control,
    Read,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub user: String,
    pub admin: bool,
    pub scope: Scope,
    /// Whether the request came from the home network (`serve::proxy::at_home`): another user's shared device is
    /// theirs to use from there only (`app::playon`).
    pub home: bool,
}

/// Who acts (0.19, SCENARIOS-S3 A1): an account, or Cratarr's own work; never missing, so no reader works out what none means.
/// Handed by name to what reads it (A2), never read from the task. While signing in is off, the access check makes it the owner's
/// account, there alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acting {
    /// A request's account: signed in, or by a key.
    Account { account: crate::ids::AccountId, admin: bool, scope: Scope, home: bool },
    /// Cratarr's own work (a pass, a schedule, a job, a signed link), named where it starts. What each reader gives it is said at
    /// that reader's `match` (A3: the players, every one; an account's own data, none).
    Cratarr,
}

impl Acting {
    /// The account whose own data this reads (its plays, stars, crates): none for Cratarr's own work, which has none.
    pub fn account(&self) -> Option<&crate::ids::AccountId> {
        match self {
            Acting::Account { account, .. } => Some(account),
            Acting::Cratarr => None,
        }
    }

    /// The account a request's `Who` acts as.
    pub fn of(who: &Who) -> Self {
        Acting::Account { account: crate::ids::AccountId::from_raw(who.user.clone()), admin: who.admin, scope: who.scope, home: who.home }
    }
}

/// Who asks when no one is signed in: the log's word.
pub const NOT_SIGNED_IN: &str = "not signed in";

#[cfg(test)]
mod tests {
    use super::*;

    /// A3 (SCENARIOS-S3, the owner 2026-11-29: its own identity, not the first administrator's): Cratarr's own work reads no
    /// account's own data, an account reads its own; and whether signing in is on or off is no question here, as `account` is
    /// handed no server. While it is off a request is the owner's account at the access check (`access::identify`).
    #[test]
    fn a_requests_account_is_its_users_and_cratarrs_own_work_has_none() {
        let who = Who { user: "ada".into(), admin: false, scope: Scope::Read, home: true };
        assert_eq!(Acting::of(&who).account(), Some(&crate::ids::AccountId::from_raw("ada".to_string())));
        assert_eq!(Acting::Cratarr.account(), None);
    }
}
