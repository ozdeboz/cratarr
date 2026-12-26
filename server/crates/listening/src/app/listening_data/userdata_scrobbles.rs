//! What the trait's methods from `store`'s `userdata::scrobbles` read of their own file, as it held it.

#[cfg(test)]
use cratarr_domain::ids::AccountId;

#[cfg(test)]
use cratarr_store::userdata::UserData;

/// Last.fm takes a scrobble at most 14 days late; ListenBrainz any time.
pub const LASTFM_LATEST_SECS: i64 = 14 * 24 * 3600;
/// How far ahead of the server's clock a device's play may say it was (clocks differ a little).
pub const AHEAD_SECS: i64 = 300;
/// At most this many plays in one hand-over.
pub const MOST: usize = 500;

/// Where an account's plays are scrobbled from (decision 0091).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "ScrobbleWay"))]
#[cfg_attr(test, ts(export))]
pub enum Way {
    /// Each device tells the services itself; the server holds no keys for the account.
    Device,
    /// The server sends, signed in once for all devices (decision 0068).
    Server,
}

/// A play of another server's track, handed over by a device (`POST /api/scrobbles`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Named {
    /// The device's id for the play (decision 0087), kept per account so it is queued once ("now playing" has none).
    #[serde(default, skip_serializing)]
    pub id: String,
    /// When it was heard (epoch s).
    #[serde(default, skip_serializing)]
    pub at: i64,
    pub artist: String,
    pub title: String,
    #[serde(default)]
    pub album: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<u64>,
    /// The recording's MusicBrainz id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mbid: Option<String>,
}

/// What became of a hand-over.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Handed {
    /// Queued now.
    pub queued: usize,
    /// Handed over before: queued once already.
    pub again: usize,
    /// Never sendable: no artist or title, or heard in the future.
    pub refused: usize,
}

/// SQL true where account `?1` scrobbles from each device (its setting, or no setting and no service connected).
pub(super) const FROM_DEVICE: &str = "coalesce(
    (SELECT json_extract(settings, '$.scrobble') FROM user_settings WHERE user = ?1),
    CASE WHEN EXISTS (SELECT 1 FROM scrobble_target WHERE user = ?1) THEN 'server' ELSE 'device' END) = 'device'";

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_index::index_data::IndexData;
    use crate::app::listening_data::{UserDataPlays, UserDataScrobbles};

    fn play(id: &str, at: i64) -> Named {
        Named { id: id.into(), at, artist: "Air".into(), title: "Talisman".into(), album: "Moon Safari".into(), album_artist: None, duration_secs: Some(256), mbid: None }
    }

    fn settings(u: &UserData, user: &str, s: serde_json::Value) {
        let (base, _) = u.settings_of(&AccountId::from_raw(user) /* I2: store next */).unwrap();
        u.file().write_blocking(|ud_tx| u.put_settings(ud_tx, &AccountId::from_raw(user) /* I2: store next */, base, &s)).unwrap().unwrap();
    }

    #[test]
    fn an_account_scrobbles_from_its_devices_unless_it_has_a_service_on_the_server_or_chose_so() {
        let u = UserData::open(None).unwrap();
        assert_eq!(u.scrobble_way(&AccountId::from_raw("me")).unwrap(), Way::Device, "a new account: the private choice");
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me", "{}")).unwrap();
        assert_eq!(u.scrobble_way(&AccountId::from_raw("me")).unwrap(), Way::Server, "a service connected before: its scrobbling goes on");
        settings(&u, "me", serde_json::json!({ "scrobble": "device" }));
        assert_eq!(u.scrobble_way(&AccountId::from_raw("me")).unwrap(), Way::Device, "chosen");
        settings(&u, "me", serde_json::json!({ "scrobble": "server" }));
        assert_eq!(u.scrobble_way(&AccountId::from_raw("me")).unwrap(), Way::Server);
    }

    #[test]
    fn a_hand_over_queues_each_play_once_per_service_and_last_fm_only_within_its_14_days() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me", "{}")).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "lastfm", "me", "{}")).unwrap();
        let now = 2_000_000_000;
        let old = now - LASTFM_LATEST_SECS - 60;
        let mut nameless = play("c", now);
        nameless.title = " ".into();
        let h = u.file().write_blocking(|ud_tx| u.hand_over(ud_tx, &AccountId::from_raw("me"), &[play("a", now - 60), play("b", old), nameless, play("d", now + AHEAD_SECS + 1)], now)).unwrap();
        assert_eq!(h, Handed { queued: 2, again: 0, refused: 2 });
        let due = u.due_scrobbles(i64::MAX, 10).unwrap();
        let to: Vec<(&str, i64)> = due.iter().map(|q| (q.target.as_str(), q.at)).collect();
        assert_eq!(to.len(), 3, "a to both, b to ListenBrainz only: {to:?}");
        assert!(to.contains(&("listenbrainz", old)) && !to.contains(&("lastfm", old)));
        let named: Named = serde_json::from_str(due[0].named.as_deref().unwrap()).unwrap();
        assert_eq!((named.artist.as_str(), named.title.as_str()), ("Air", "Talisman"));
        assert_eq!(u.file().write_blocking(|ud_tx| u.hand_over(ud_tx, &AccountId::from_raw("me"), &[play("a", now - 60)], now)).unwrap(), Handed { queued: 0, again: 1, refused: 0 }, "sent again: once");
        assert_eq!(u.due_scrobbles(i64::MAX, 10).unwrap().len(), 3);
        assert_eq!(u.file().write_blocking(|ud_tx| u.hand_over(ud_tx, &AccountId::from_raw("you"), &[play("a", now - 60)], now)).unwrap().queued, 1, "ids are per account");
    }

    #[test]
    fn a_counted_play_is_queued_through_the_server_and_not_from_the_device_but_counted_either_way() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me", "{}")).unwrap();
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-1", "pid1"), "al-1", &[], &cratarr_store::userdata::parts::annotations::Heard::counted(500))).unwrap());
        assert_eq!(u.due_scrobbles(i64::MAX, 10).unwrap().len(), 1, "through the server");
        settings(&u, "me", serde_json::json!({ "scrobble": "device" }));
        assert!(u.file().write_blocking(|ud_tx| u.record(ud_tx, &AccountId::from_raw("me"), ("tr-2", "pid2"), "al-1", &[], &cratarr_store::userdata::parts::annotations::Heard::counted(600))).unwrap());
        assert_eq!(u.due_scrobbles(i64::MAX, 10).unwrap().len(), 1, "from the device: nothing new for the server to send");
        assert_eq!(u.play_stats(&AccountId::from_raw("me"), &["tr-2".to_string()]).unwrap().get("tr-2"), Some(&(1, Some(600))), "still counted");
    }

    #[test]
    fn switched_to_the_device_nothing_new_is_queued_and_the_keys_go_once_the_queue_is_sent() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "listenbrainz", "me", "{}")).unwrap();
        u.file().write_blocking(|ud_tx| u.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), "lastfm", "me", "{}")).unwrap();
        u.file().write_blocking(|ud_tx| u.hand_over(ud_tx, &AccountId::from_raw("me"), &[play("a", 1_000)], 2_000)).unwrap();
        settings(&u, "me", serde_json::json!({ "scrobble": "device" }));
        assert!(u.file().write_blocking(|ud_tx| u.keys_sent(ud_tx)).unwrap().is_empty(), "two plays still to go");
        let lb: Vec<i64> = u.due_scrobbles(i64::MAX, 10).unwrap().iter().filter(|q| q.target == "listenbrainz").map(|q| q.id).collect();
        u.file().write_blocking(|ud_tx| u.scrobbled(ud_tx, &lb)).unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.keys_sent(ud_tx)).unwrap(), vec![("me".to_string(), "listenbrainz".to_string())]);
        assert_eq!(u.scrobble_targets(&AccountId::from_raw("me")).unwrap().len(), 1, "Last.fm's keys wait for its play");
        let due = u.due_scrobbles(i64::MAX, 10).unwrap().iter().map(|q| q.id).collect::<Vec<_>>();
        u.file().write_blocking(|ud_tx| u.scrobbled(ud_tx, &due)).unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.keys_sent(ud_tx)).unwrap().len(), 1);
        assert!(u.scrobble_targets(&AccountId::from_raw("me")).unwrap().is_empty(), "the keys gone for good");
        assert_eq!(u.scrobble_way(&AccountId::from_raw("me")).unwrap(), Way::Device);
    }
}
