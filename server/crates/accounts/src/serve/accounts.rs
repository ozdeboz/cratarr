//! Who may sign in, and what a request signs in as (decisions 0039, 0040, 0043, 0051): the users, their signed-in devices, the
//! directory asked first, and the sign-in page's failed tries. One owner's state, opened once by the top and handed to whoever
//! asks who is who.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use cratarr_core::serve::now;
use cratarr_domain::ids::AccountId;
use cratarr_domain::serve::who;

use super::ldap;
use super::users::{Refusal, User, Users};
use crate::sessions::Sessions;
use crate::throttle::Throttle;

/// What the top does for an account new here, from the directory or made by hand: told its name, once, as it is made (0101 point 6).
pub type NewAccount = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Accounts {
    pub users: Arc<Users>,
    /// Signed-in devices (decision 0039), the API keys, and whether a sign-in is required.
    pub sessions: Arc<Sessions>,
    /// A directory (LDAP) asked first at sign-in (decision 0040).
    pub directory: ldap::Directory,
    /// The sign-in page's failed tries.
    pub throttle: Throttle,
    new_account: NewAccount,
}

impl Accounts {
    /// The logins in the data folder (`None`: in memory). Those of `CRATARR_SUBSONIC_USER` and `CRATARR_SUBSONIC_PASSWORD` are made
    /// at start. `new_account`: what the top does for an account new here from the directory (decision 0115 point 6).
    pub fn open(data_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>, new_account: NewAccount) -> Result<Self> {
        let users = Arc::new(Users::open(data_dir)?);
        let sessions = Arc::new(Sessions::open(data_dir.map(|d| d.join("sessions.sqlite")).as_deref())?);
        // No word on the requirement: on, whatever else the folder holds (decision 0043, amended). Off is only what
        // Settings says with the password: a file lost from a restore, or deleted as corrupt, must not open the server to
        // anyone as its owner. With accounts here it is lost, not new, and its keys with it: say so, as every client is
        // refused from now on.
        if sessions.required().is_none() {
            sessions.set_required(true)?;
            if !users.names().is_empty() {
                tracing::warn!(target: "signin", "sessions.sqlite says nothing of the sign-in: required, and the keys it held are gone");
            }
        }
        // The environment makes the account. Its password from then on is what the account says: set here at every start, one changed
        // in Account came back.
        if let (Some(u), Some(p)) = (env("CRATARR_SUBSONIC_USER"), env("CRATARR_SUBSONIC_PASSWORD"))
            && !u.trim().is_empty()
            && !p.is_empty()
            && users.get(u.trim()).is_none_or(|u| u.password.is_empty())
        {
            users.set(u.trim(), &p)?;
        }
        let directory = ldap::Directory::open(data_dir)?;
        Ok(Self { users, sessions, directory, throttle: Default::default(), new_account })
    }

    /// A new account made here by an administrator (`Users::create`), told to the top as one from the directory is: everyone else's
    /// own music starts off for it either way (0101 point 6).
    pub fn create(&self, name: &str, password: &str, admin: bool) -> std::result::Result<User, Refusal> {
        let made = self.users.create(name, password, admin)?;
        (self.new_account)(&made.name);
        Ok(made)
    }

    /// The account a user name and password sign in as on the sign-in page (decision 0039). The one place an account
    /// is checked: the directory (LDAP), when one is set, is asked first (decision 0040), Cratarr's own accounts staying
    /// the fallback.
    pub async fn sign_in(&self, name: &str, password: &str) -> Option<String> {
        // The directory's members are Cratarr's users (decision 0051): an account made at the first sign-in, brought back
        // if it had left, an administrator as the directory says, with the display name it gives; asked only of an active
        // one when the directory was unreachable. Cratarr's own account of the same name (not from the directory) is that
        // account.
        let account = |a: &str, said: Option<ldap::Said>| self.directory_account(a, said);
        if let Some(account) = self.directory.sign_in(name, password, &account, now()).await {
            return Some(account);
        }
        // All a directory's account holds here is its app password, for OpenSubsonic apps: never a way past the directory
        // that just said no, or a password changed there goes on working, and one a third-party app leaked signs in as an
        // administrator. Refused after the check, so how long it takes tells nothing (`Users::sign_in`).
        let directory_on = self.directory.config().enabled;
        self.users.sign_in(name, password).filter(|u| !(directory_on && u.directory)).map(|u| u.name)
    }

    /// The account a name the directory answered for signs in as (`said`; none: asked of a kept one while it was unreachable): made
    /// at its first sign-in, brought back if it had left, an administrator as the directory says (decision 0051).
    pub fn directory_account(&self, a: &str, said: Option<ldap::Said>) -> Option<String> {
        match said {
            Some(said) => {
                let new = self.users.get(a).is_none();
                match self.users.from_directory(a, said.admin, said.display_name.as_deref()) {
                    Ok(u) => {
                        if new {
                            (self.new_account)(&u.name);
                        }
                        u.active.then_some(u.name)
                    }
                    Err(e) => {
                        tracing::warn!(target: "signin", user = %a, "the account from the directory could not be kept: {e:#}");
                        None
                    }
                }
            }
            None => self.users.get(a).filter(|u| u.active).map(|u| u.name),
        }
    }

    /// Whether `password` is `account`'s, for what asks for it again (`access::reauthenticate`): whether it signs in as that
    /// account by any name it goes by. A session knows the account, and the directory may know it by another name; and a
    /// name may sign in as another account than the one of its name, whose password this is not.
    pub async fn password_of(&self, account: &str, password: &str) -> bool {
        for name in self.directory.names_of(account) {
            if self.sign_in(&name, password).await.as_deref() == Some(account) {
                return true;
            }
        }
        false
    }

    /// The account `asking` acts for, as `Acting::account` says for who acts (a handler's `Ctx` hands its own).
    ///
    /// I2.2's red: the request's account is an id from here on, not a name to pass about as a String:
    ///
    /// ```compile_fail
    /// # fn f(s: &cratarr_accounts::serve::accounts::Accounts, w: &cratarr_domain::serve::who::Who) {
    /// let name: Option<String> = s.user_for(Some(w));
    /// # }
    /// ```
    ///
    /// and as an AccountId it is:
    ///
    /// ```
    /// # fn f(s: &cratarr_accounts::serve::accounts::Accounts, w: &cratarr_domain::serve::who::Who) {
    /// let account: Option<cratarr_domain::ids::AccountId> = s.user_for(Some(w));
    /// # }
    /// ```
    pub fn user_for(&self, asking: Option<&who::Who>) -> Option<AccountId> {
        match asking {
            Some(w) => who::Acting::of(w).account().cloned(),
            None if !self.sign_in_required() => self.users.owner().map(AccountId::from_raw),
            None => None,
        }
    }

    /// Whether every request needs a sign-in now (decision 0043): when switched on, and once there is an account to
    /// sign in with.
    pub fn sign_in_required(&self) -> bool {
        self.sessions.required().unwrap_or(false) && !self.users.names().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::ldap::{Config, testing::config};

    #[tokio::test]
    async fn a_directory_account_s_app_password_signs_in_to_no_page_while_the_directory_is_on() {
        let s = Accounts::open(None, &|_| None, Arc::new(|_| {})).unwrap();
        s.users.set("me", "pw").unwrap();
        s.users.from_directory("ann", true, None).unwrap();
        s.users.set_app_password("ann", "for-apps").unwrap();
        // Nothing listens on port 1: the directory says no, however it says it.
        s.directory.set_config(Config { url: "ldap://127.0.0.1:1".into(), ..config() }).unwrap();
        assert_eq!(s.sign_in("ann", "for-apps").await, None);
        assert_eq!(s.sign_in("me", "pw").await.as_deref(), Some("me"), "Cratarr's own accounts stay the fallback");
        assert!(s.users.check(Some("ann"), None, None, Some("for-apps")).is_ok(), "her apps still sign in with it");
        s.directory.set_config(Config { enabled: false, ..config() }).unwrap();
        assert_eq!(s.sign_in("ann", "for-apps").await.as_deref(), Some("ann"), "no directory: it is all she has");
    }

    /// 0101 point 6: an account new here is told to the top once, as it is made, whether the directory signed it in or an administrator
    /// made it by hand; one refused is told to no one.
    #[test]
    fn a_new_account_is_told_to_the_top_whichever_way_it_came() {
        let told = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let t = told.clone();
        let s = Accounts::open(None, &|_| None, Arc::new(move |a: &str| t.lock().unwrap().push(a.to_string()))).unwrap();
        let said = || Some(ldap::Said { admin: false, display_name: None });
        s.create("ann", "a-test-password", false).unwrap();
        s.directory_account("robin", said());
        s.directory_account("robin", said());
        assert!(s.create("Ann", "a-test-password", false).is_err(), "the name is taken");
        assert_eq!(*told.lock().unwrap(), ["ann", "robin"]);
    }
}
