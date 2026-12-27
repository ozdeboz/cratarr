//! A device answering for itself, for the app (PREVIEW2's D18 to D20): `index::device` through UniFFI, so a crate, a Sounds like and a
//! pick are the page's answer with no page open, and what a player decides of its queue, as `radio` says it. Kotlin decides nothing
//! here: it hands in what it keeps and does what it is told.

use std::sync::{Arc, Mutex};

use cratarr_rules::index::device::Device;
use cratarr_rules::index::{Index, Marks, Sounds};
use cratarr_rules::radio::{self, KeptTrack, Queued};
use cratarr_rules::{Lane, Rng};

/// What the app asks of what it keeps, held in memory for as long as it asks: see `DeviceAnswers.kt`.
#[derive(uniffi::Object)]
pub struct RulesDevice(Mutex<Device>);

#[uniffi::export]
impl RulesDevice {
    /// What is asked, as JSON (`Device::ask`): the answer as JSON, none where it has none.
    pub fn ask(&self, asked: String) -> Option<String> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).ask(&asked)
    }
}

/// A device over what is kept; none where the index cannot be read. Sounds and an account's own are read if they can be: without them
/// it answers what it can.
#[uniffi::export]
pub fn device_open(index: Vec<u8>, sounds: Option<Vec<u8>>, own: Option<Vec<u8>>) -> Option<Arc<RulesDevice>> {
    let index = Index::load(&index).ok()?;
    let sounds = sounds.and_then(|bytes| Sounds::load(&bytes).ok());
    let marks = own.and_then(|bytes| Marks::load(&bytes).ok()).unwrap_or_default();
    Some(Arc::new(RulesDevice(Mutex::new(Device::new(index, sounds.as_ref(), &marks)))))
}

/// Which lane a queue's track lies in: Play next's and Add to queue's each their own (SCENARIOS-PB), repeat's round ahead its own
/// (MORE-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueLane {
    Own,
    Next,
    Last,
    Radio,
    Autoplay,
    Repeat,
}

impl From<QueueLane> for Lane {
    fn from(lane: QueueLane) -> Self {
        match lane {
            QueueLane::Own => Self::Own,
            QueueLane::Next => Self::Next,
            QueueLane::Last => Self::Last,
            QueueLane::Radio => Self::Radio,
            QueueLane::Autoplay => Self::Autoplay,
            QueueLane::Repeat => Self::Repeat,
        }
    }
}

/// A track of a queue, as Repeat reads it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QueueTrack {
    pub key: String,
    pub place: Option<u32>,
    pub lane: QueueLane,
}

impl From<QueueTrack> for Queued {
    fn from(t: QueueTrack) -> Self {
        Self { key: t.key, place: t.place, lane: t.lane.into() }
    }
}

/// A track kept on the device.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct KeptPick {
    pub key: String,
    pub artist: Option<String>,
}

/// How many tracks Autoplay appends.
#[uniffi::export]
pub fn autoplay_batch() -> u32 {
    radio::AUTOPLAY_BATCH as u32
}

/// Whether Autoplay asks now.
#[uniffi::export]
pub fn autoplay_due(count: u32, playing: u32) -> bool {
    radio::autoplay_due(count as usize, playing as usize)
}

/// Where Radio's inserts go for the track at `playing`; none where they would not.
#[uniffi::export]
pub fn radio_place(lanes: Vec<QueueLane>, playing: u32) -> Option<u32> {
    let lanes: Vec<Lane> = lanes.into_iter().map(Into::into).collect();
    radio::radio_place(&lanes, playing as usize).map(|at| at as u32)
}

/// Where a track tapped in the queue plays (`rules::jump_place`): `current` the playing track's place, below 0 when none,
/// the queue's length when it ended. None for a played one, or any in a queue that ended: it plays again as a new entry,
/// as [`play_queued`] arranges it (the queue's past only grows, SCENARIOS-PB PB.14).
#[uniffi::export]
pub fn jump_place(current: i32, target: u32, len: u32) -> Option<u32> {
    cratarr_rules::jump_place(usize::try_from(current).ok(), target as usize, len as usize).map(|at| at as u32)
}

/// The queue a Play now makes, as places: each a place in the queue or, from its length on, the track played again;
/// `at` the one that starts.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QueuePlay {
    pub order: Vec<u32>,
    pub at: u32,
}

/// A row's Play now of a track already in the queue, or a played one tapped (`rules::play_queued`, SCENARIOS-PB PB.11):
/// `matches` its places (the same source and id), `current` as [`jump_place`]'s. None with nothing playing or no match.
#[uniffi::export]
pub fn play_queued(lanes: Vec<QueueLane>, current: i32, matches: Vec<u32>) -> Option<QueuePlay> {
    let lanes: Vec<Lane> = lanes.into_iter().map(Into::into).collect();
    let matches: Vec<usize> = matches.into_iter().map(|m| m as usize).collect();
    let made = cratarr_rules::play_queued(&lanes, usize::try_from(current).ok(), &matches, cratarr_rules::QUEUE_MOST)?;
    Some(QueuePlay { order: made.order.into_iter().map(|p| p.from as u32).collect(), at: made.at as u32 })
}

/// A Play that replaces the queue (`rules::play_replace`, SCENARIOS-PB): the new queue as places, each a place in `lanes`
/// or, from its length on, one of the `added` tracks played. Those from `start` on, the first starting; the tracks added by
/// hand still to come kept with `keep`, each in its place (where no sheet can show, PB.10). `current` the playing track's
/// place, below 0 when none.
#[uniffi::export]
pub fn play_replace(lanes: Vec<QueueLane>, current: i32, added: u32, start: u32, keep: bool) -> Vec<u32> {
    let lanes: Vec<Lane> = lanes.into_iter().map(Into::into).collect();
    let made = cratarr_rules::play_replace(&lanes, usize::try_from(current).ok(), added as usize, start as usize, keep, cratarr_rules::QUEUE_MOST);
    made.order.into_iter().map(|p| p.from as u32).collect()
}

/// Shuffle, once (`rules::shuffle_order`): the tracks to come after the one at `playing`, as places in the queue; none with nothing to
/// mix.
#[uniffi::export]
pub fn shuffle_order(lanes: Vec<QueueLane>, playing: u32, draw: u64) -> Option<Vec<u32>> {
    let lanes: Vec<Lane> = lanes.into_iter().map(Lane::from).collect();
    let order = cratarr_rules::shuffle_order(&lanes, Some(playing as usize), &mut Rng::seeded(draw))?;
    Some(order.into_iter().map(|i| i as u32).collect())
}

/// A track of the queue repeat makes: its place before (a second time: a copy, with an entry of its own), and whether it waits in the
/// round ahead now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoundTrack {
    pub from: u32,
    pub waits: bool,
}

/// The queue repeat makes: its tracks, and the place of the one that plays.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct QueueRound {
    pub order: Vec<RoundTrack>,
    pub at: u32,
}

/// What repeat changes of the queue (`rules::repeat::repeat_round`, MORE-8): asked after a track began, after an edit (`changed`: one
/// of the queue's own tracks moved, came or went) and when repeat goes on or off. None where nothing changes. A track that waited and
/// waits no more is the queue's own now; every other keeps its lane.
#[uniffi::export]
pub fn repeat_round(queue: Vec<QueueTrack>, playing: u32, on: bool, changed: bool) -> Option<QueueRound> {
    let queue: Vec<Queued> = queue.into_iter().map(Queued::from).collect();
    let made = cratarr_rules::repeat::repeat_round(&queue, playing as usize, on, changed)?;
    let order = made.order.into_iter().map(|p| RoundTrack { from: p.from as u32, waits: p.lane == Lane::Repeat }).collect();
    Some(QueueRound { order, at: made.at as u32 })
}

/// Where Previous goes on the queue's first track under repeat (`rules::repeat::repeat_previous`); none for nowhere of its own.
#[uniffi::export]
pub fn repeat_previous(lanes: Vec<QueueLane>, playing: u32) -> Option<u32> {
    let lanes: Vec<Lane> = lanes.into_iter().map(Into::into).collect();
    cratarr_rules::repeat::repeat_previous(&lanes, playing as usize).map(|at| at as u32)
}

/// Whether a person is asked before the queue fills itself again (`rules::repeat::asks_before_filling`, MORE-9).
#[uniffi::export]
pub fn asks_before_filling(to_come: u32, fills: bool) -> bool {
    cratarr_rules::repeat::asks_before_filling(to_come as usize, fills)
}

/// What comes next with no index on the device, as places in `kept`.
#[uniffi::export]
pub fn picks_from_kept(kept: Vec<KeptPick>, queued: Vec<String>, artists: Vec<String>, any: bool, count: u32, draw: u64) -> Vec<u32> {
    let kept: Vec<KeptTrack> = kept.into_iter().map(|t| KeptTrack { key: t.key, artist: t.artist }).collect();
    radio::from_kept(&kept, &queued, &artists, any, count as usize, &mut Rng::seeded(draw)).into_iter().map(|i| i as u32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &[u8] = include_bytes!("../../rules/tests/vectors/index/whole.bin");
    const SOUNDS: &[u8] = include_bytes!("../../rules/tests/vectors/index/sounds.bin");

    #[test]
    fn a_device_opens_on_what_is_kept_and_on_nothing_else() {
        assert!(device_open(WHOLE.to_vec(), Some(SOUNDS.to_vec()), None).is_some());
        assert!(device_open(WHOLE.to_vec(), Some(vec![1, 2, 3]), Some(vec![4])).is_some(), "without what cannot be read");
        assert!(device_open(vec![1, 2, 3], None, None).is_none(), "no index, nothing to answer from");
    }

    #[test]
    fn what_is_asked_goes_through_as_it_is() {
        let device = device_open(WHOLE.to_vec(), None, None).unwrap();
        assert_eq!(device.ask(r#"{"ask":"rows","id":"genre:none","offset":0,"limit":1,"now":1}"#.to_string()).map(|a| a.contains("\"total\":0")), Some(true));
        assert_eq!(device.ask("not json".to_string()), None);
    }

    #[test]
    fn a_queue_goes_by_the_rules_crates_word() {
        assert!(autoplay_due(3, 0));
        assert!(!autoplay_due(4, 0));
        assert_eq!(autoplay_batch(), 5);
        assert_eq!(radio_place(vec![QueueLane::Own, QueueLane::Next, QueueLane::Own], 0), Some(2));
        assert_eq!(radio_place(vec![QueueLane::Own, QueueLane::Radio], 0), None);
        // A Play from Android replaces the queue, keeping what was added by hand, each in its place (SCENARIOS-PB PB.10):
        // Play next's right after the first track played, Add to queue's after the rest.
        let added = vec![QueueLane::Own, QueueLane::Next, QueueLane::Own, QueueLane::Last];
        assert_eq!(play_replace(added.clone(), 0, 2, 0, true), [4, 1, 5, 3]);
        assert_eq!(play_replace(added, 0, 2, 0, false), [4, 5]);
        let at_the_end = vec![QueueLane::Own, QueueLane::Next, QueueLane::Last];
        assert_eq!(play_replace(at_the_end, 0, 3, 0, true), [3, 1, 4, 5, 2], "the album's last track: X, then Y after the album");
        assert_eq!(play_replace(vec![QueueLane::Own, QueueLane::Next], -1, 3, 1, true), [3, 4], "nothing playing: the tracks alone");
        // A shuffle leaves the playing track and those added by hand, and mixes the queue's own and repeat's round apart.
        let lanes = [QueueLane::Own, QueueLane::Next, QueueLane::Own, QueueLane::Own, QueueLane::Own, QueueLane::Repeat, QueueLane::Repeat];
        let mixed = shuffle_order(lanes.to_vec(), 0, 11).unwrap();
        let sorted = |places: &[u32]| places.iter().copied().collect::<std::collections::BTreeSet<u32>>().into_iter().collect::<Vec<u32>>();
        assert_eq!((mixed[0], sorted(&mixed[1..4]), sorted(&mixed[4..])), (1, vec![2, 3, 4], vec![5, 6]), "{mixed:?}");
        assert_eq!(shuffle_order(vec![QueueLane::Own, QueueLane::Next, QueueLane::Own], 0, 1), None, "one of its own to come");
        // Repeat's round ahead, made and begun (MORE-8), Previous on the first, and who is asked (MORE-9).
        let track = |key: &str, lane| QueueTrack { key: key.into(), place: None, lane };
        let made = repeat_round(vec![track("a", QueueLane::Own)], 0, true, false).unwrap();
        assert_eq!((made.order, made.at), (vec![RoundTrack { from: 0, waits: false }, RoundTrack { from: 0, waits: true }], 0));
        let begun = repeat_round(vec![track("a", QueueLane::Own), track("a", QueueLane::Repeat)], 1, true, false).unwrap();
        assert_eq!((begun.order[0].clone(), begun.at), (RoundTrack { from: 1, waits: false }, 0));
        assert_eq!(repeat_previous(vec![QueueLane::Own, QueueLane::Own], 0), Some(1));
        assert!(asks_before_filling(0, true) && !asks_before_filling(1, true));
        let kept = vec![KeptPick { key: "a".into(), artist: Some("X".into()) }, KeptPick { key: "b".into(), artist: Some("Y".into()) }];
        assert_eq!(picks_from_kept(kept, vec!["a".into()], vec![], false, 5, 1), [1]);
    }

    #[test]
    fn the_queues_past_only_grows_through_the_bridge() {
        // SCENARIOS-PB PB.11, PB.14 (the owner, 2026-12-18): a played entry, or any in a queue that ended, has no place to
        // jump to; the app plays it again as a new entry, as play_queued arranges it.
        assert_eq!(jump_place(2, 0, 5), None, "a played entry");
        assert_eq!(jump_place(2, 2, 5), Some(2), "the playing one restarts in place");
        assert_eq!(jump_place(2, 4, 5), Some(3), "a later one moves to right after the playing one");
        assert_eq!(jump_place(5, 4, 5), None, "a queue that ended");
        let own = vec![QueueLane::Own; 5];
        assert_eq!(play_queued(own.clone(), 1, vec![3]), Some(QueuePlay { order: vec![0, 1, 3, 4], at: 2 }), "ahead: what lay between goes");
        assert_eq!(play_queued(own.clone(), 2, vec![0]), Some(QueuePlay { order: vec![0, 1, 2, 5, 3, 4], at: 3 }), "played: a new entry after the playing one");
        assert_eq!(play_queued(own.clone(), 5, vec![1]), Some(QueuePlay { order: vec![0, 1, 2, 3, 4, 5], at: 5 }), "ended: after all it played");
        assert_eq!(play_queued(own.clone(), 2, vec![2]), Some(QueuePlay { order: vec![0, 1, 2, 3, 4], at: 2 }), "the playing one restarts");
        assert_eq!(play_queued(own.clone(), 2, vec![]), None, "not queued: as play now");
        assert_eq!(play_queued(own, -1, vec![1]), None, "nothing playing");
    }
}
