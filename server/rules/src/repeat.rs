//! Repeat (decision 0033, amended 2026-12-21; MORE-8, MORE-9): the queue goes round, its next round waiting one ahead in a lane of
//! its own, and the round played making way, so the queue keeps its length. Every player asks it here, after a track began, after an
//! edit, and when repeat goes on or off; what it does with the answer is its own.

use crate::radio::{AUTOPLAY_LOW, Queued};
use crate::{Lane, Placed, PlayNow};

/// What repeat changes of `queue` with the track at `playing` playing, as places in it and `at`, where that one plays; none where
/// nothing changes. A place named a second time is a copy, with an entry of its own: the round ahead, made now.
///
/// - Off: the round ahead goes.
/// - The first track of the round ahead plays, none of this round's own to come: the round played makes way, all of it, and the
///   round ahead is the queue's own.
/// - Fewer than [`AUTOPLAY_LOW`] tracks to come before it: the round ahead is made, the queue's own tracks once each in the order the
///   queue holds them. Those added by hand play once; Radio's inserts are made anew for each round.
/// - `changed`, an edit moved, added or took out one of the queue's own: a round ahead that waits is made again. Else it stays as it
///   is, so a track taken out of it, or a shuffle of it, holds.
/// - A track of the round ahead moved up plays while this round's own are to come: the round ahead is made again, whole.
pub fn repeat_round(queue: &[Queued], playing: usize, on: bool, changed: bool) -> Option<PlayNow> {
    let lane = |i: usize| queue[i].lane;
    let now = queue.get(playing)?.lane;
    let begins = on && now == Lane::Repeat && !queue[playing..].iter().any(|t| t.lane == Lane::Own);
    // The round played makes way: from the playing track on, what waited its queue's own now.
    let first = if begins { playing } else { 0 };
    let kept = |i: usize| Placed { from: i, lane: if begins && lane(i) == Lane::Repeat { Lane::Own } else { lane(i) } };
    let mut order: Vec<Placed> = (first..queue.len()).map(kept).collect();
    let at = playing - first;
    let waits = order[at + 1..].iter().filter(|p| p.lane == Lane::Repeat).count();
    let to_come = order.len() - at - 1;
    let make = on && if waits == 0 { to_come < AUTOPLAY_LOW } else { changed || now == Lane::Repeat };
    let round = if make { once_each(queue, &order) } else { Vec::new() };
    if !on || !round.is_empty() {
        let mut i = 0;
        order.retain(|p| {
            i += 1;
            i <= at + 1 || p.lane != Lane::Repeat
        });
    }
    order.extend(round.into_iter().map(|from| Placed { from, lane: Lane::Repeat }));
    // The round ahead made again as it was: nothing changed.
    let as_was = |(i, p): (usize, &Placed)| p.from == i || (lane(i) == Lane::Repeat && same_track(&queue[p.from], &queue[i]));
    let same = !begins && order.len() == queue.len() && order.iter().enumerate().all(as_was);
    (!same).then_some(PlayNow { order, at })
}

/// One track of the album or playlist: who it is, and its place there (a playlist may hold one track twice).
fn same_track(a: &Queued, b: &Queued) -> bool {
    a.key == b.key && a.place == b.place
}

/// The queue's own tracks of `order` once each, as places in `queue`: one played again (a tap on it) is in the round once.
fn once_each(queue: &[Queued], order: &[Placed]) -> Vec<usize> {
    let mut seen = std::collections::HashSet::new();
    order.iter().filter(|p| p.lane == Lane::Own && seen.insert((queue[p.from].key.as_str(), queue[p.from].place))).map(|p| p.from).collect()
}

/// Where Previous goes on the queue's first track under repeat: its last own one (the 2026-10-16 amendment's rule 5). None elsewhere,
/// or with no other.
pub fn repeat_previous(lanes: &[Lane], playing: usize) -> Option<usize> {
    lanes.iter().rposition(|&l| l == Lane::Own).filter(|&last| playing == 0 && last > 0)
}

/// Whether a person is asked before the queue fills itself again (MORE-9): `to_come` tracks left after the playing one once the edit is
/// made, `fills`: repeat or Autoplay on.
pub fn asks_before_filling(to_come: usize, fills: bool) -> bool {
    fills && to_come == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A queue in short: `a1` an own track (a letter and its place there), `a1*` in the round ahead, `+x` added by hand, `~x` Radio's.
    fn queue(text: &str) -> Vec<Queued> {
        let track = |w: &str| match w.split_at(1) {
            ("+", x) => Queued { key: x.into(), place: None, lane: Lane::Next },
            ("~", x) => Queued { key: x.into(), place: None, lane: Lane::Radio },
            _ => {
                let own = w.trim_end_matches('*');
                Queued { key: own.into(), place: own[1..].parse().ok(), lane: if own == w { Lane::Own } else { Lane::Repeat } }
            }
        };
        text.split_whitespace().map(track).collect()
    }

    /// The queue repeat makes, in the same words, its playing track in brackets; the queue as it was where nothing changes.
    fn after(text: &str, playing: usize, on: bool, changed: bool) -> String {
        let q = queue(text);
        let same = PlayNow { order: q.iter().enumerate().map(|(i, t)| Placed { from: i, lane: t.lane }).collect(), at: playing };
        let r = repeat_round(&q, playing, on, changed).unwrap_or(same);
        let mut named = std::collections::HashSet::new();
        assert!(r.order.iter().all(|p| named.insert(p.from) || p.lane == Lane::Repeat), "a place named again is a copy, in the lane");
        let word = |(i, p): (usize, &Placed)| {
            let key = &q[p.from].key;
            let w = match p.lane {
                Lane::Next => format!("+{key}"),
                Lane::Radio => format!("~{key}"),
                Lane::Repeat => format!("{key}*"),
                _ => key.clone(),
            };
            if i == r.at { format!("[{w}]") } else { w }
        };
        r.order.iter().enumerate().map(word).collect::<Vec<_>>().join(" ")
    }

    /// MORE-8's example: the last track plays, and its round waits marked after it; that begins, and the round played makes way, so the
    /// queue is as long as it was. Red first: no round at all.
    #[test]
    fn a_round_waits_ahead_and_the_one_played_makes_way() {
        for (queue, playing, then, why) in [
            ("a1 a2 a3 a4 a5 a6", 2, "a1 a2 [a3] a4 a5 a6", "three to come: not yet"),
            ("a1 a2 a3 a4 a5 a6", 5, "a1 a2 a3 a4 a5 [a6] a1* a2* a3* a4* a5* a6*", "the last plays"),
            ("a1 a2 a3 a4 a5 a6", 3, "a1 a2 a3 [a4] a5 a6 a1* a2* a3* a4* a5* a6*", "as early as Autoplay asks, for no gap"),
            ("a1 a2 a3 a4 a5 a6 a1* a2* a3* a4* a5* a6*", 5, "a1 a2 a3 a4 a5 [a6] a1* a2* a3* a4* a5* a6*", "made once"),
            ("a1 a2 a3 a4 a5 a6 a1* a2* a3* a4* a5* a6*", 6, "[a1] a2 a3 a4 a5 a6", "1 of 6, none ahead yet"),
            ("a1 a1*", 1, "[a1] a1*", "one track goes round too"),
            ("a1 a2 +x a3 ~r a3*", 4, "a1 a2 +x a3 [~r] a3*", "a round cut by hand stays as it is"),
            ("a2 a1 a1", 2, "a2 a1 [a1] a2* a1*", "one played again is in the round once"),
            ("a1 +x a2 ~r", 3, "a1 +x a2 [~r] a1* a2*", "neither those added by hand nor Radio's come again"),
            ("+x +y", 1, "+x [+y]", "nothing of its own: nothing to repeat"),
            ("a1 a2* a3 a4 a5", 1, "a1 [a2*] a3 a4 a5", "one of the round ahead plays by itself, three to come: not yet"),
        ] {
            assert_eq!(after(queue, playing, true, false), then, "{why}");
        }
    }

    /// A queue that stands as repeat wants it is left alone, so no player takes an edit: the round ahead made again as it was is none. A
    /// round that begins is one though its order stays, its tracks the queue's own now; and so are one track's two places in a playlist,
    /// the other way round.
    #[test]
    fn a_queue_as_repeat_wants_it_is_left_alone() {
        let made = |text: &str, playing, changed| repeat_round(&queue(text), playing, true, changed).is_some();
        assert!(!made("a1 a2 a3 a4 a5 a6", 2, false), "three to come");
        assert!(!made("a1 a2 a3 a1* a2* a3*", 1, true), "made again as it was");
        assert!(made("a1 a3 a2 a1* a2* a3*", 1, true), "moved");
        assert!(made("a1* a2* a3* a4* a5*", 0, false), "a round begins");
        let place = |place, lane| Queued { key: "a".into(), place: Some(place), lane };
        assert!(repeat_round(&[place(1, Lane::Own), place(2, Lane::Own), place(2, Lane::Repeat), place(1, Lane::Repeat)], 0, true, true).is_some());
    }

    /// Off takes the round ahead out and nothing else, and with repeat off no round is made.
    #[test]
    fn repeat_off_takes_out_the_round_ahead() {
        assert_eq!(after("a1 a2 a1* a2*", 1, false, false), "a1 [a2]");
        assert_eq!(after("a1 a2", 1, false, true), "a1 [a2]");
        assert_eq!(repeat_round(&[], 0, true, false), None);
    }

    /// The round ahead copies the queue as it stands: made again when one of the queue's own moved, came or went; one shuffled, or with a
    /// track taken out of it, holds. A track of it moved up plays with this round's own still to come: nothing makes way, and the round
    /// ahead is whole again.
    #[test]
    fn the_round_ahead_is_the_queue_as_it_stands() {
        assert_eq!(after("a1 a2 a4 a3 a1* a2* a3* a4*", 1, true, true), "a1 [a2] a4 a3 a1* a2* a4* a3*", "moved");
        assert_eq!(after("a1 a2 a3 a1* a2* a3* a4*", 1, true, true), "a1 [a2] a3 a1* a2* a3*", "taken out");
        assert_eq!(after("a1 a2 a3 a3* a1* a2*", 2, true, false), "a1 a2 [a3] a3* a1* a2*", "shuffled");
        assert_eq!(after("a1 a2 a3 a1* a3*", 2, true, false), "a1 a2 [a3] a1* a3*", "one taken out of it");
        assert_eq!(after("a1 a2 a2* a3 a1* a3*", 2, true, false), "a1 a2 [a2*] a3 a1* a2* a3*", "moved up");
    }

    /// The round ahead stays last: Add to queue goes before it. A tap on a track of it plays the round from there, those passed at its
    /// end, so the round is whole. A shuffle mixes it, the one way to hear another order next. Red first: it is a lane no edit knows.
    #[test]
    fn edits_know_the_round_ahead() {
        use Lane::{Own, Repeat};
        assert_eq!(crate::add_place(&[Own, Own, Repeat, Repeat], Some(0), crate::ByHand::Last), 2);
        let tapped = crate::play_queued(&[Own, Own, Repeat, Repeat, Repeat], Some(1), &[0, 3], 500).unwrap();
        assert_eq!((tapped.order.iter().map(|p| p.from).collect::<Vec<_>>(), tapped.at), (vec![0, 1, 3, 4, 2], 2));
        let mut rng = crate::Rng::seeded(4);
        let last_plays = crate::shuffle_order(&[Own, Repeat, Repeat, Repeat, Repeat, Repeat, Repeat], Some(0), &mut rng).expect("something to mix");
        assert_ne!(last_plays, [1, 2, 3, 4, 5, 6]);
        let mixed = crate::shuffle_order(&[Own, Own, Own, Repeat, Repeat, Repeat], Some(0), &mut rng).expect("something to mix");
        let sorted = |part: &[usize]| {
            let mut part = part.to_vec();
            part.sort_unstable();
            part
        };
        assert_eq!((sorted(&mixed[..2]), sorted(&mixed[2..])), (vec![1, 2], vec![3, 4, 5]), "each its own part");
    }

    /// Either part of a queue is mixed where two of it are to come, and one of each is nothing to mix. A tap on a track of the round
    /// ahead leaves out what was passed of the queue's own, and one on the queue's own what was passed of the round.
    #[test]
    fn the_round_ahead_is_mixed_and_tapped_by_itself() {
        use Lane::{Own, Repeat};
        let mixes = |lanes: &[Lane]| crate::shuffle_order(lanes, Some(0), &mut crate::Rng::seeded(3)).is_some();
        assert!([&[Own, Own, Own][..], &[Own, Repeat, Repeat], &[Own, Own, Own, Repeat], &[Own, Own, Repeat, Repeat]].into_iter().all(mixes));
        assert!(![&[Own, Own, Repeat][..], &[Own, Repeat], &[Own, Own], &[Own]].into_iter().any(mixes));
        let tapped = |lanes: &[Lane], playing: usize, at: usize| crate::play_queued(lanes, Some(playing), &[at], 500).unwrap().order.iter().map(|p| p.from).collect::<Vec<_>>();
        assert_eq!(tapped(&[Own, Repeat, Own, Repeat, Repeat], 1, 4), [0, 1, 4, 3], "the playing one is never passed");
        assert_eq!(tapped(&[Own, Repeat, Own], 0, 2), [0, 2]);
        assert_eq!(tapped(&[Own, Lane::Next, Own], 1, 2), [0, 1, 2], "nor is one added by hand that plays");
        assert_eq!(tapped(&[Own, Own], 0, 2), [0, 2, 1], "a place past the end is a track of its own");
    }

    #[test]
    fn previous_on_the_first_goes_to_the_last_of_the_queues_own() {
        let lanes = [Lane::Own, Lane::Own, Lane::Own, Lane::Last, Lane::Repeat];
        assert_eq!((repeat_previous(&lanes, 0), repeat_previous(&lanes, 1)), (Some(2), None));
        assert_eq!(repeat_previous(&[Lane::Own, Lane::Repeat], 0), None, "the only one");
    }

    #[test]
    fn a_person_is_asked_only_where_the_queue_would_fill_itself_again() {
        let asks = [(0, true, true), (0, false, false), (1, true, false)];
        assert!(asks.iter().all(|&(to_come, fills, asks)| asks_before_filling(to_come, fills) == asks));
    }
}
