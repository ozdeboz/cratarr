//! Who a request is for (decision 0051, several users): the account signed in, whether it is an administrator, and how
//! far the way it came in may go. The access check (`access::require`) puts it in the request; who acts (`Acting`) is handed by
//! name to everything that reads an account (SCENARIOS-S3 A2), never read from the task. The task carries only the log's asker.

use std::future::Future;

/// Who asked, as the log names them (SCENARIOS-LOG): never a secret. The access check (`access::require`) names it around each
/// request and on its answer (an extension, for the request layer outside it); a job begun in the request is begun by it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Asker {
    /// An account's name, "key <name>", or "not signed in".
    pub who: String,
    /// What asked: a sign-in's device ("Firefox on Windows"), a key's name, else the client's address.
    pub device: String,
}

tokio::task_local! {
    static ASKER: Asker;
}

/// Runs `f` with the request's asker named.
pub async fn asked_by<F: Future>(asker: Asker, f: F) -> F::Output {
    ASKER.scope(asker, f).await
}

/// Who asked the running request; `None` outside one.
pub fn asker() -> Option<Asker> {
    ASKER.try_with(Clone::clone).ok()
}

#[cfg(test)]
mod tests {
    use cratarr_domain::serve::who::Acting;
    use cratarr_domain::serve::who::Scope;
    use cratarr_domain::serve::who::Who;

    /// A1 (red first): who acts is an account or Cratarr itself, never none; Cratarr's own work reads no account's own data.
    #[test]
    fn who_acts_is_an_account_or_cratarr() {
        let bo = Who { user: "bo".into(), admin: false, scope: Scope::Control, home: false };
        let acting = Acting::of(&bo);
        assert_eq!(acting.account().map(|a| a.as_str()), Some("bo"));
        assert!(matches!(acting, Acting::Account { admin: false, scope: Scope::Control, home: false, .. }));
        assert_eq!(Acting::Cratarr.account(), None, "Cratarr's own work: no account's data");
    }
}
