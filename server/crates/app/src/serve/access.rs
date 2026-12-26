//! Tests' server with an account of its own, for the tests of the routes above (the API's).

/// Test helpers, for the tests of the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::sync::Arc;

    use cratarr_served::serve::Serve;

    pub fn served(required: bool) -> Arc<Serve> {
        let s = Serve::open(None, &|_| None).unwrap();
        s.accounts.users.set("me", "pw").unwrap();
        s.accounts.sessions.set_required(required).unwrap();
        s
    }
}
