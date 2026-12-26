//! The tests of requests's methods on the user data, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_store::userdata::UserData;
    use crate::app::requests_data::UserDataRequests;

    /// A request of `user`'s for Air's `album` at `at`, its status `status`, nothing answered yet.
    fn request(user: &str, album: &str, at: i64, status: &str) -> Request {
        Request {
            record: None,
            id: 0,
            user: AccountId::from_raw(user) /* I2: store next */,
            album_key: cratarr_domain::ids::AlbumKey::from_raw(format!("rg-{album}")),
            artist_key: "air".into(),
            release_group: Some(format!("rg-{album}")),
            album: album.into(),
            artist: "Air".into(),
            year: None,
            cover: None,
            at,
            status: status.into(),
            reason: None,
            decided_by: None,
            decided_at: None,
            fetched: None,
        }
    }

    #[test]
    fn requests_keep_who_asked_their_status_and_who_answered() {
        let u = UserData::open(None).unwrap();
        let r = |user: &str, album: &str, at: i64| Request { year: Some(1998), ..request(user, album, at, "pending") };
        let a = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "Moon Safari", 1))).unwrap();
        let b = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("you", "Talkie Walkie", 2))).unwrap();
        assert_eq!(u.requests(None, Some("pending"), 10).unwrap().len(), 2);
        assert_eq!(u.requests(None, None, 10).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), vec![b, a], "newest first");
        assert_eq!(u.requests(Some(&AccountId::from_raw("me")), None, 10).unwrap().len(), 1, "each account its own");
        assert!(u.file().write_blocking(|ud_tx| u.set_request_status(ud_tx, b, "pending", "declined", Some("Not on Soulseek"), Some(&AccountId::from_raw("admin")))).unwrap());
        assert!(!u.file().write_blocking(|ud_tx| u.set_request_status(ud_tx, b, "pending", "approved", None, Some(&AccountId::from_raw("admin")))).unwrap(), "answered meanwhile: the first answer stays");
        let d = u.request(b).unwrap().unwrap();
        assert_eq!((d.status.as_str(), d.reason.as_deref(), d.decided_by.as_deref()), ("declined", Some("Not on Soulseek"), Some("admin")));
        assert!(d.decided_at.is_some());
        assert_eq!(u.requests(None, Some("pending"), 10).unwrap().iter().map(|r| r.id).collect::<Vec<_>>(), vec![a]);
        u.file().write_blocking(|ud_tx| u.set_request_fetched(ud_tx, a, "Lidarr is looking for it")).unwrap();
        assert_eq!(u.request(a).unwrap().unwrap().fetched.as_deref(), Some("Lidarr is looking for it"));
        assert!(u.request(99).unwrap().is_none());
    }

    /// Issue #2: the page's totals count every request, past any list's cap; a list reads on from the last request shown (a cursor,
    /// never an offset): newest first by time then id, so a request at the same second as the cursor is neither skipped nor shown
    /// twice, and one asked for meanwhile moves nothing.
    #[test]
    fn requests_count_whole_and_read_on_by_cursor() {
        let u = UserData::open(None).unwrap();
        let r = request;
        let me = AccountId::from_raw("me");
        let a = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "One", 1, "pending"))).unwrap();
        let b = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "Two", 2, "approved"))).unwrap();
        let c = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "Three", 2, "pending"))).unwrap();
        let d = u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "Four", 3, "declined"))).unwrap();
        u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("you", "Five", 4, "pending"))).unwrap();
        assert_eq!(u.request_count(Some(&me), None).unwrap(), 4, "all the account's");
        assert_eq!(u.request_count(Some(&me), Some("pending")).unwrap(), 2, "the account's waiting");
        assert_eq!(u.request_count(None, Some("pending")).unwrap(), 3, "everyone's waiting");
        let ids = |rs: Vec<Request>| rs.iter().map(|r| r.id).collect::<Vec<_>>();
        assert_eq!(ids(u.requests_before(Some(&me), None, 2, None).unwrap()), vec![d, c], "the newest two");
        // One asked for meanwhile, newer than all: the next page is the same.
        u.file().write_blocking(|ud_tx| u.add_request(ud_tx, &r("me", "Six", 5, "pending"))).unwrap();
        assert_eq!(ids(u.requests_before(Some(&me), None, 2, Some(c)).unwrap()), vec![b, a], "older than the last shown: b at c's second");
        assert_eq!(ids(u.requests_before(Some(&me), None, 2, Some(a)).unwrap()), Vec::<i64>::new(), "the end");
        assert_eq!(ids(u.requests_before(None, Some("pending"), 10, Some(c)).unwrap()), vec![a], "a status's list reads on as well");
    }
}
