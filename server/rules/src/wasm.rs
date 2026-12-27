//! The page's way in (the 0075 spike, the owner 2026-10-30): plain exports, no bindings to generate, no imports. Three
//! modules from this one crate: `rules.wasm`, the brake (feature `wasm-brake`), small and loaded with the page;
//! `matcher.wasm`, the matcher (feature `wasm-matcher`), fetched when the page is idle; `index.wasm`, the library on the
//! device (feature `wasm-index`), fetched when the page first syncs or reads it (scripts/rules-wasm.sh).

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn brake_length_ms(v0: f64, to: f64, brake_ms: f64) -> f64 {
    crate::brake::length_ms(v0, to, brake_ms)
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn brake_v(v0: f64, to: f64, length: f64, t: f64) -> f64 {
    crate::brake::v(v0, to, length, t)
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn brake_way(v0: f64, to: f64, length: f64, t: f64) -> f64 {
    crate::brake::way(v0, to, length, t)
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn brake_accel(v0: f64, to: f64, length: f64, t: f64) -> f64 {
    crate::brake::accel(v0, to, length, t)
}

// Levelling (SCENARIOS-TP18): plain numbers in and out. A dB not known is NaN; booleans are 0 or 1. The page compares the
// neighbours' album ids itself (an id's equality, not a rule) and hands this the facts.
#[cfg(feature = "wasm-brake")]
fn level_of(track: f64, album: f64, album_wise: u32, typical: u32) -> crate::level::Level {
    use crate::level::{Downs, Unknown};
    let known = |x: f64| (!x.is_nan()).then_some(x);
    let unknown = if typical != 0 { Unknown::Typical } else { Unknown::Untouched };
    crate::level::level(Downs { track: known(track), album: known(album) }, album_wise != 0, unknown)
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn level_factor(track: f64, album: f64, album_wise: u32, typical: u32) -> f64 {
    level_of(track, album, album_wise, typical).factor
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn level_shown_db(track: f64, album: f64, album_wise: u32, typical: u32) -> f64 {
    level_of(track, album, album_wise, typical).shown_db
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn level_known(track: f64, album: f64, album_wise: u32, typical: u32) -> u32 {
    u32::from(level_of(track, album, album_wise, typical).known)
}

/// `has_album`: the playing track has an album; `prev_of`/`next_of`: that neighbour is there, of the same album id, and no lane's.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn level_album_wise(has_album: u32, prev_of: u32, next_of: u32, shuffled: u32) -> u32 {
    use crate::level::Neighbour;
    let a = (has_album != 0).then_some("a");
    let n = |of: u32| (of != 0).then_some(Neighbour { album: a, lane: false });
    u32::from(crate::level::album_wise(a, n(prev_of), n(next_of), shuffled != 0))
}

// A counted play (decision 0022, amended): plain numbers in and out, a length not known NaN (`counts` takes a length that is
// not finite as not known), a boolean 0 or 1; in tests too.
#[cfg(any(test, feature = "wasm-brake"))]
#[unsafe(no_mangle)]
pub extern "C" fn play_heard_ms(from_ms: f64, to_ms: f64, wall_ms: f64) -> f64 {
    crate::plays::heard_ms(from_ms, to_ms, wall_ms)
}

#[cfg(any(test, feature = "wasm-brake"))]
#[unsafe(no_mangle)]
pub extern "C" fn play_counts(listened_ms: f64, length_ms: f64) -> u32 {
    u32::from(crate::plays::counts(listened_ms, Some(length_ms)))
}

/// The counted play as the page asks it, through its exports: the players' one table (shared/rules.json's `plays`) answered as
/// the rule answers it, a length not known handed over as NaN.
#[cfg(test)]
mod play_exports {
    fn table(part: &str) -> Vec<serde_json::Value> {
        let rules: serde_json::Value = serde_json::from_str(include_str!("../../../shared/rules.json")).unwrap();
        rules["plays"][part].as_array().unwrap().clone()
    }

    /// H1–H6: what a stretch of playing adds, through `play_heard_ms`.
    #[test]
    fn the_page_hears_what_the_table_hears() {
        for c in table("heard") {
            let ms = |k: &str| c[k].as_f64().unwrap();
            assert_eq!(super::play_heard_ms(ms("from_ms"), ms("to_ms"), ms("wall_ms")), ms("heard_ms"), "{}", c["row"]);
        }
    }

    /// C1–C8: half the track or four minutes, through `play_counts`: 1 counts, 0 not.
    #[test]
    fn the_page_counts_what_the_table_counts() {
        for c in table("counts") {
            let length = c["length_ms"].as_f64().unwrap_or(f64::NAN);
            assert_eq!(super::play_counts(c["listened_ms"].as_f64().unwrap(), length), u32::from(c["counts"].as_bool().unwrap()), "{}", c["row"]);
        }
    }

    /// The one case the table cannot hold, JSON having no NaN: a position not known hears nothing.
    #[test]
    fn a_position_not_known_hears_nothing() {
        assert_eq!(super::play_heard_ms(f64::NAN, 1_000.0, 2_000.0), 0.0);
    }
}

#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn level_switch_ms() -> u32 {
    crate::level::SWITCH_MS
}

// Where tracks added by hand go (decision 0033, amended): the queue's lanes as one byte each, written by the page into room it
// asks for (`queue_alloc`) and frees after the call (`queue_free`, the same length). 0 the queue's own, 1 added by hand,
// 2 Radio's, 3 Autoplay's, anything else a lane not known here.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn queue_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` and `len` as `queue_alloc` gave them, once.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn queue_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(ptr, len)) });
    }
}

/// The place [`crate::add_place`] gives: `current` the playing track's place, below 0 when nothing plays; `last` 1 for Add to
/// queue, 0 for Play next.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn add_place(ptr: *const u8, len: usize, current: i32, last: u32) -> u32 {
    use crate::ByHand;
    let by = if last != 0 { ByHand::Last } else { ByHand::Next };
    crate::add_place(&lanes_of(ptr, len), usize::try_from(current).ok(), by) as u32
}

/// The most tracks a queue holds ([`crate::QUEUE_MOST`]): a Play over it lets the oldest played go.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn queue_most() -> u32 {
    crate::QUEUE_MOST as u32
}

/// Whether a counted play scrobbles ([`crate::scrobble::scrobbles`]): heard and length in milliseconds, below 0 where not known; 1 or 0.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn scrobbles(heard_ms: i64, length_ms: i64) -> u32 {
    let secs = |ms: i64| (ms >= 0).then(|| ms as f64 / 1000.0);
    u32::from(crate::scrobble::scrobbles(secs(heard_ms), secs(length_ms)))
}

/// The scrobble floor as the page asks it (decision 0091), through `scrobbles` itself: every row of the one table
/// (tests/vectors/scrobbles.json, the server's and the page's) answered in milliseconds, below 0 where not known, 1 or 0. Pins
/// the export's own part, never the rule's: a not-known heard plays as the rule's None, 0 ms heard is heard (the row at the
/// edge of `>= 0`), and milliseconds become seconds by dividing (a row heard in part, a row of 30 s).
#[cfg(all(test, feature = "wasm-brake"))]
mod scrobble_export {
    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        heard_ms: i64,
        length_ms: i64,
        expected: bool,
    }

    #[test]
    fn the_page_scrobbles_what_the_table_scrobbles() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("../tests/vectors/scrobbles.json")).unwrap();
        assert!(cases.iter().any(|c| c.heard_ms == 0), "the table holds a row at 0 ms heard");
        for c in cases {
            assert_eq!(super::scrobbles(c.heard_ms, c.length_ms), u32::from(c.expected), "{}", c.name);
        }
    }
}

/// Where a track tapped in the queue plays ([`crate::jump_place`]): `current` the playing track's place, below 0 when none.
/// Below 0 for a played one, or any in a queue that ended: it plays again as a new entry (SCENARIOS-PB PB.14).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn jump_place(current: i32, target: u32, len: u32) -> i32 {
    crate::jump_place(usize::try_from(current).ok(), target as usize, len as usize).map_or(-1, |to| to as i32)
}

/// The lanes the page wrote at `ptr`, one byte each.
#[cfg(feature = "wasm-brake")]
fn lanes_of(ptr: *const u8, len: usize) -> Vec<crate::Lane> {
    use crate::Lane;
    let bytes = if ptr.is_null() || len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(ptr, len) } };
    bytes
        .iter()
        .map(|b| match b {
            0 => Lane::Own,
            1 => Lane::Next,
            2 => Lane::Radio,
            3 => Lane::Autoplay,
            5 => Lane::Last,
            6 => Lane::Repeat,
            _ => Lane::Other,
        })
        .collect()
}

/// The queue [`crate::play_now`] makes, as room the page frees (`queue_free(ptr, 4 × (2 + 2 × count))`): little-endian u32s,
/// the count, the place that starts, then each track's place before and its lane (the bytes `queue_alloc`'s lanes use).
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn play_now(ptr: *const u8, len: usize, current: i32, added: u32, start: u32, most: u32) -> *mut u8 {
    answer_of(&crate::play_now(&lanes_of(ptr, len), usize::try_from(current).ok(), added as usize, start as usize, most as usize))
}

/// The queue a row's tap makes of a track already in it ([`crate::play_queued`], SCENARIOS-PB PB.11): `matches` its places,
/// little-endian u32s at `at` (`count` of them, in room from `queue_alloc`). Its answer as `play_now`'s; null when the rule
/// leaves it to `play_now` (nothing playing, not queued).
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0); `at` room for `count` u32s, written (or `count` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn play_queued(ptr: *const u8, len: usize, current: i32, at: *const u8, count: usize, most: u32) -> *mut u8 {
    let bytes = if at.is_null() || count == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(at, 4 * count) } };
    let matches: Vec<usize> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).collect();
    crate::play_queued(&lanes_of(ptr, len), usize::try_from(current).ok(), &matches, most as usize).map_or(core::ptr::null_mut(), |made| answer_of(&made))
}

/// The queue a Play makes in place of the one playing ([`crate::play_replace`], SCENARIOS-PB): `keep` 1 keeps the tracks
/// added by hand still to come, 0 clears them. Its answer as `play_now`'s.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn play_replace(ptr: *const u8, len: usize, current: i32, added: u32, start: u32, keep: u32, most: u32) -> *mut u8 {
    let lanes = lanes_of(ptr, len);
    answer_of(&crate::play_replace(&lanes, usize::try_from(current).ok(), added as usize, start as usize, keep != 0, most as usize))
}

/// What repeat changes of the queue ([`crate::repeat::repeat_round`]): `tracks` each track's number, little-endian u32s in room from
/// `queue_alloc`, one track of the album or playlist having one number wherever it stands; `on` and `changed` 0 or 1. Its answer as
/// `play_now`'s, a place named a second time a copy; null where nothing changes.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0); `tracks` room for `len` u32s, written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn repeat_round(ptr: *const u8, len: usize, tracks: *const u8, playing: u32, on: u32, changed: u32) -> *mut u8 {
    let bytes = if tracks.is_null() || len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(tracks, 4 * len) } };
    let number = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let queued = |(lane, b): (crate::Lane, &[u8])| crate::radio::Queued { key: String::new(), place: Some(number(b)), lane };
    let queue: Vec<_> = lanes_of(ptr, len).into_iter().zip(bytes.chunks_exact(4)).map(queued).collect();
    crate::repeat::repeat_round(&queue, playing as usize, on != 0, changed != 0).map_or(core::ptr::null_mut(), |made| answer_of(&made))
}

/// Where Previous goes on the queue's first track under repeat ([`crate::repeat::repeat_previous`]); below 0 for nowhere of its own.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn repeat_previous(ptr: *const u8, len: usize, playing: u32) -> i32 {
    crate::repeat::repeat_previous(&lanes_of(ptr, len), playing as usize).map_or(-1, |at| at as i32)
}

/// Whether a person is asked before the queue fills itself again ([`crate::repeat::asks_before_filling`]): 1 yes, 0 no.
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub extern "C" fn asks_before_filling(to_come: u32, fills: u32) -> u32 {
    u32::from(crate::repeat::asks_before_filling(to_come as usize, fills != 0))
}

/// The page's items in the one order ([`crate::lists::order_items`]): `by` 0 the artist, 1 the title, 2 the list's own value; `down` 1
/// turned round. Each item in turn: its value (a byte: 0 none, 1 a number, 2 a text), its artist, its year, its title and its id (a
/// byte: 0 none, 1 there), a text its length and UTF-8, a number its eight bytes, little-endian throughout. Its answer the items'
/// places as u32s, as many as came, in room the page frees (`queue_free(ptr, 4 × count)`); null where it cannot be read.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn order_items(ptr: *const u8, len: usize, by: u32, down: u32) -> *mut u8 {
    let bytes = if ptr.is_null() || len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(ptr, len) } };
    let by = match by {
        0 => crate::lists::By::Artist,
        1 => crate::lists::By::Title,
        _ => crate::lists::By::Value,
    };
    let Some(items) = items_of(bytes) else { return core::ptr::null_mut() };
    let places: Vec<u8> = crate::lists::order_items(by, down != 0, &items).into_iter().flat_map(|p| (p as u32).to_le_bytes()).collect();
    Box::into_raw(places.into_boxed_slice()) as *mut u8
}

/// The items `order_items` was handed; none where the bytes end within one.
#[cfg(feature = "wasm-brake")]
fn items_of(mut bytes: &[u8]) -> Option<Vec<crate::lists::Item>> {
    fn taken<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, rest) = b.split_at_checked(n)?;
        *b = rest;
        Some(head)
    }
    fn number(b: &mut &[u8]) -> Option<f64> {
        Some(f64::from_le_bytes(taken(b, 8)?.try_into().ok()?))
    }
    fn text(b: &mut &[u8]) -> Option<String> {
        let n = u32::from_le_bytes(taken(b, 4)?.try_into().ok()?) as usize;
        Some(String::from_utf8_lossy(taken(b, n)?).into_owned())
    }
    /// A value where its byte says it is there.
    fn where_said<T>(b: &mut &[u8], read: fn(&mut &[u8]) -> Option<T>) -> Option<Option<T>> {
        if taken(b, 1)?[0] == 0 { Some(None) } else { read(b).map(Some) }
    }
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let b = &mut bytes;
        let (mut said, mut value) = (None, None);
        match taken(b, 1)?[0] {
            0 => {}
            1 => value = Some(number(b)?),
            _ => said = Some(text(b)?),
        }
        out.push(crate::lists::Item { text: said, number: value, artist: where_said(b, text)?, year: where_said(b, number)?, title: where_said(b, text)?, id: where_said(b, text)? });
    }
    Some(out)
}

/// Repeat and the one order as the page asks them, through these exports and in room of its own: each answers as the rule does, null
/// and below 0 where it has nothing to say.
#[cfg(all(test, feature = "wasm-brake"))]
mod queue_and_order_exports {
    use crate::Lane;
    use crate::radio::Queued;

    /// `ask`ed with `bytes` in room of the page's, the room freed after.
    fn with_room<T>(bytes: &[u8], ask: impl FnOnce(*const u8, usize) -> T) -> T {
        let room = super::queue_alloc(bytes.len());
        // SAFETY: the room is as long as `bytes`, and freed once with that length.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), room, bytes.len()) };
        let said = ask(room, bytes.len());
        unsafe { super::queue_free(room, bytes.len()) };
        said
    }

    /// The `count` words of an answer, its room freed.
    fn words(answer: *mut u8, count: usize) -> Vec<u32> {
        // SAFETY: an answer of `count` u32s, freed once.
        let bytes = unsafe { core::slice::from_raw_parts(answer, 4 * count) }.to_vec();
        unsafe { super::queue_free(answer, 4 * count) };
        bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
    }

    /// How many words a queue's answer holds: its count and place, then two a track.
    fn long(answer: *mut u8) -> usize {
        // SAFETY: an answer's first word is its count.
        2 + 2 * unsafe { answer.cast::<u32>().read_unaligned() } as usize
    }

    /// Queues in the page's bytes: 0 the queue's own, 1 added by hand, 6 the round ahead; each with its track's number.
    const QUEUES: [&[(u8, u32)]; 4] = [
        &[(0, 1), (0, 2), (1, 9), (0, 3)],
        &[(0, 1), (0, 2), (6, 1), (6, 2)],
        &[(0, 2), (0, 1), (6, 1), (6, 2)],
        &[(0, 1), (6, 1)],
    ];

    #[test]
    fn the_page_repeats_as_the_rule_does() {
        let lane = |b: u8| [Lane::Own, Lane::Next, Lane::Radio, Lane::Autoplay, Lane::Other, Lane::Last, Lane::Repeat][usize::from(b)];
        let (mut made, mut nothing) = (0, 0);
        for queue in QUEUES {
            let lanes: Vec<u8> = queue.iter().map(|q| q.0).collect();
            let numbers: Vec<u8> = queue.iter().flat_map(|q| q.1.to_le_bytes()).collect();
            let of: Vec<Queued> = queue.iter().map(|&(b, n)| Queued { key: String::new(), place: Some(n), lane: lane(b) }).collect();
            for (playing, on, changed) in (0..queue.len()).flat_map(|p| [(p, 0, 0), (p, 1, 0), (p, 1, 1), (p, 0, 1)]) {
                let said = with_room(&lanes, |l, len| with_room(&numbers, |n, _| unsafe { super::repeat_round(l, len, n, playing as u32, on, changed) }));
                let rule = crate::repeat::repeat_round(&of, playing, on != 0, changed != 0);
                assert_eq!(said.is_null(), rule.is_none(), "{queue:?} at {playing}, on {on}, changed {changed}");
                let Some(rule) = rule else {
                    nothing += 1;
                    continue;
                };
                let answer = words(said, long(said));
                assert_eq!((answer[0] as usize, answer[1] as usize), (rule.order.len(), rule.at));
                let placed: Vec<(usize, Lane)> = answer[2..].chunks_exact(2).map(|w| (w[0] as usize, lane(w[1] as u8))).collect();
                assert_eq!(placed, rule.order.iter().map(|p| (p.from, p.lane)).collect::<Vec<_>>());
                made += 1;
            }
        }
        assert!(made > 5 && nothing > 5, "both answers met: {made} made, {nothing} nothing");
        // No numbers handed over, or no queue: nothing to repeat, and nothing read.
        assert!(with_room(&[0, 0], |l, len| unsafe { super::repeat_round(l, len, core::ptr::null(), 0, 1, 0) }).is_null());
        assert!(unsafe { super::repeat_round(core::ptr::null(), 0, core::ptr::null(), 0, 1, 0) }.is_null());
    }

    #[test]
    fn the_page_goes_back_and_is_asked_as_the_rule_says() {
        let back = |lanes: &[u8], playing| with_room(lanes, |l, len| unsafe { super::repeat_previous(l, len, playing) });
        assert_eq!([back(&[0, 0, 0, 5, 6], 0), back(&[0, 0, 0, 5, 6], 1), back(&[0, 6], 0)], [2, -1, -1]);
        assert_eq!([(0, 1), (0, 0), (1, 1)].map(|(to_come, fills)| super::asks_before_filling(to_come, fills)), [1, 0, 0]);
    }

    /// An item as the page writes it (web/src/lib/wasm/order.ts): its value, then its artist, year, title and id, each where it is there.
    fn written(item: &serde_json::Value, value: &serde_json::Value) -> Vec<u8> {
        let text = |t: &str| [&(t.len() as u32).to_le_bytes(), t.as_bytes()].concat();
        let field = |v: &serde_json::Value| match v {
            serde_json::Value::String(t) => [vec![1], text(t)].concat(),
            serde_json::Value::Number(n) => [vec![1], n.as_f64().unwrap().to_le_bytes().to_vec()].concat(),
            _ => vec![0],
        };
        let first = match value {
            serde_json::Value::String(t) => [vec![2], text(t)].concat(),
            other => field(other),
        };
        [first, field(&item["artist"]), field(&item["year"]), field(&item["title"]), field(&item["id"])].concat()
    }

    /// The shared vectors (shared/order-vectors.json), each order asked in the page's bytes; bytes that end within an item are not read.
    #[test]
    fn the_page_orders_what_the_vectors_order() {
        let vectors: serde_json::Value = serde_json::from_str(include_str!("../../../shared/order-vectors.json")).unwrap();
        let ordered = |bytes: &[u8], count: usize, by: u32, down: u32| {
            let answer = with_room(bytes, |p, len| unsafe { super::order_items(p, len, by, down) });
            (!answer.is_null()).then(|| words(answer, count))
        };
        for case in vectors["cases"].as_array().unwrap() {
            let items = case["items"].as_array().unwrap();
            for asked in case["orders"].as_array().unwrap() {
                let field = asked["field"].as_str().unwrap();
                let by = ["artist", "title"].iter().position(|f| *f == field).unwrap_or(2) as u32;
                let bytes: Vec<u8> = items.iter().flat_map(|i| written(i, if by == 2 { &i[field] } else { &serde_json::Value::Null })).collect();
                let at = ordered(&bytes, items.len(), by, u32::from(asked["down"].as_bool().unwrap())).unwrap();
                let ids: Vec<&serde_json::Value> = at.iter().map(|i| &items[*i as usize]["id"]).collect();
                assert_eq!(ids, asked["ids"].as_array().unwrap().iter().collect::<Vec<_>>(), "{} {field}", case["name"]);
            }
        }
        // A text of the list's own is read as one, beside an item without any.
        let own = |id: &str, value: serde_json::Value| written(&serde_json::json!({ "id": id }), &value);
        let three = [own("a", serde_json::Value::Null), own("b", "Zeal".into()), own("c", "Ebb".into())].concat();
        assert_eq!(ordered(&three, 3, 2, 0), Some(vec![2, 1, 0]));
        let whole = own("b", "Zeal".into());
        assert_eq!((1..whole.len()).filter(|&n| ordered(&whole[..n], 1, 2, 0).is_some()).count(), 0, "cut short");
        // Nothing handed over: nothing in order, and nothing read.
        assert_eq!(ordered(&[], 0, 1, 0), Some(vec![]));
        assert!(words(unsafe { super::order_items(core::ptr::null(), 7, 0, 0) }, 0).is_empty());
    }
}

/// How many tracks added by hand a Play's sheet asks about ([`crate::added_waiting`]): `current` below 0 when none plays.
///
/// # Safety
/// `ptr` and `len` room from `queue_alloc`, its bytes written (or `len` 0).
#[cfg(feature = "wasm-brake")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn added_waiting(ptr: *const u8, len: usize, current: i32) -> u32 {
    crate::added_waiting(&lanes_of(ptr, len), usize::try_from(current).ok()) as u32
}

/// A queue made, as room the page frees: the count, the place that starts, each track's place before and its lane's byte.
#[cfg(feature = "wasm-brake")]
fn answer_of(made: &crate::PlayNow) -> *mut u8 {
    use crate::Lane;
    let byte = |l: Lane| match l {
        Lane::Own => 0u32,
        Lane::Next => 1,
        Lane::Radio => 2,
        Lane::Autoplay => 3,
        Lane::Other => 4,
        Lane::Last => 5,
        Lane::Repeat => 6,
    };
    let words = [made.order.len() as u32, made.at as u32].into_iter().chain(made.order.iter().flat_map(|p| [p.from as u32, byte(p.lane)]));
    let bytes: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
    Box::into_raw(bytes.into_boxed_slice()) as *mut u8
}

#[cfg(feature = "wasm-matcher")]
mod matcher_exports {
    // The matcher (0.12: one matcher, the owner 2026-10-30): JSON over the module's memory, no bindings. The page asks for
    // room (`matcher_alloc`), writes UTF-8 JSON there, and frees it after the call (`matcher_free`, the same length); an
    // index lives here under its handle until `matcher_drop`. A query's answer is room the page frees: a little-endian u32
    // length, then that many bytes of UTF-8 JSON (`matcher_free(ptr, 4 + length)`).

    use crate::matcher::{Index, json};
    use std::sync::{Mutex, MutexGuard};

    /// The indexes made, by handle − 1; a dropped one leaves its place free.
    static INDEXES: Mutex<Vec<Option<Index>>> = Mutex::new(Vec::new());

    fn indexes() -> MutexGuard<'static, Vec<Option<Index>>> {
        INDEXES.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The bytes the page wrote at `ptr` (`len` of them).
    unsafe fn input<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
        if ptr.is_null() || len == 0 { &[] } else { unsafe { core::slice::from_raw_parts(ptr, len) } }
    }

    /// Room for `len` bytes, zeroed.
    #[unsafe(no_mangle)]
    pub extern "C" fn matcher_alloc(len: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
    }

    /// Frees room from `matcher_alloc` or a query's answer: its pointer and its whole length.
    ///
    /// # Safety
    /// `ptr` and `len` as given out here, once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn matcher_free(ptr: *mut u8, len: usize) {
        if !ptr.is_null() {
            drop(unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(ptr, len)) });
        }
    }

    /// An index of `{names:[{text, aliases?}]}`: its handle (from 1), or 0 for JSON not of that shape.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn matcher_index(ptr: *const u8, len: usize) -> u32 {
        let Some(names) = json::parse(unsafe { input(ptr, len) }).as_ref().and_then(json::names_of) else {
            return 0;
        };
        let index = Index::new(names);
        let mut all = indexes();
        let slot = match all.iter().position(Option::is_none) {
            Some(free) => {
                all[free] = Some(index);
                free
            }
            None => {
                all.push(Some(index));
                all.len() - 1
            }
        };
        slot as u32 + 1
    }

    /// A query `{q, limit}` asked of an index: its hits `[{i, score, how}]`, best first, behind their length (see above);
    /// null for an unknown handle or input that is not JSON.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn matcher_query(handle: u32, ptr: *const u8, len: usize) -> *mut u8 {
        let Some(ask) = json::parse(unsafe { input(ptr, len) }) else {
            return core::ptr::null_mut();
        };
        let (q, limit) = json::ask_of(&ask);
        let all = indexes();
        let Some(Some(index)) = (handle as usize).checked_sub(1).and_then(|i| all.get(i)) else {
            return core::ptr::null_mut();
        };
        let body = json::hits(&index.query(&q, limit));
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body.as_bytes());
        Box::into_raw(out.into_boxed_slice()) as *mut u8
    }

    /// A genre's other names (`aliases::genre`: the built-in groups the server's search reads too), for the page's searches of
    /// words (one way to match words, 0.19): the word as UTF-8 in, a JSON list of strings out behind its length (as a query's
    /// answer); an empty list for a word in no group, or bytes that are not UTF-8.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn matcher_genre_aliases(ptr: *const u8, len: usize) -> *mut u8 {
        let word = core::str::from_utf8(unsafe { input(ptr, len) }).unwrap_or("");
        let body = json::strings(&crate::matcher::aliases::genre(word));
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body.as_bytes());
        Box::into_raw(out.into_boxed_slice()) as *mut u8
    }

    /// A record's score for the page's Best match (`json::rank_of`: the one rank search scores library records by), `{text, words}`
    /// as UTF-8 JSON in; -1 for JSON not of that shape (every rank is 0 or more).
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn matcher_rank(ptr: *const u8, len: usize) -> f32 {
        json::rank_of(unsafe { input(ptr, len) }).unwrap_or(-1.0)
    }

    /// Lets an index go.
    #[unsafe(no_mangle)]
    pub extern "C" fn matcher_drop(handle: u32) {
        let mut all = indexes();
        if let Some(slot) = (handle as usize).checked_sub(1).and_then(|i| all.get_mut(i)) {
            *slot = None;
        }
    }
}

// The library on a device (PREVIEW2's D14): bytes in and out over the module's memory, as the matcher's are. An instance holds one
// index and one set of sounds at most, and neither unless asked: WebAssembly's memory never shrinks, so the page lets a whole
// instance go to give it back. `facts`, `Alike` and Radio's index are made only once something asks what a device answers for itself
// (`device_open`, `index::device`), and go with the instance.
#[cfg(feature = "wasm-index")]
mod index_exports {
    use crate::index::device::Device;
    use crate::index::find::{Ask, Finder};
    use crate::index::sync::{ANEW_AFTER_MS, COVERS_VERSION, FIRST_AFTER_MS, Mobile, Network, Outcome, Part, Step, covers_rev, ended};
    use crate::index::{Changes, Index, MARKS_VERSION, Marks, Refused, SOUNDS_VERSION, SoundChanges, Sounds, VERSION};
    use std::sync::{Arc, Mutex, MutexGuard};

    static INDEX: Mutex<Option<Arc<Index>>> = Mutex::new(None);
    static SOUNDS: Mutex<Option<Sounds>> = Mutex::new(None);
    /// What a search reads of the index held: made at the first search, let go with any change to it. Never by its rev: another
    /// account's stands at the same one.
    static FINDER: Mutex<Option<Finder>> = Mutex::new(None);
    static MARKS: Mutex<Option<Marks>> = Mutex::new(None);
    /// What the page asks of a device, once it was opened (`device_open`).
    static DEVICE: Mutex<Option<Device>> = Mutex::new(None);
    /// Where the covers last taken stand: their frames are the page's, and only this is the crate's.
    static COVERS: Mutex<f64> = Mutex::new(-1.0);
    /// The version the last refusal found, and the one this module reads.
    static VERSIONS: Mutex<(u32, u32)> = Mutex::new((0, 0));

    fn held<T>(slot: &'static Mutex<T>) -> MutexGuard<'static, T> {
        slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `index` is the one held from now on. What was made over the one before goes with it: its finder, a device opened over it (which
    /// would answer from what is no longer held, and keep it in memory), and the account's own loaded beside it, which a page loads
    /// again for the one now held (audit/OFFLINE-REVIEW.md, finding 5).
    fn hold(index: Index) {
        *held(&DEVICE) = None;
        *held(&MARKS) = None;
        *held(&INDEX) = Some(index.into());
        *held(&FINDER) = None;
    }

    /// The bytes the page wrote at `ptr` (`len` of them).
    unsafe fn input<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
        if ptr.is_null() || len == 0 { &[] } else { unsafe { core::slice::from_raw_parts(ptr, len) } }
    }

    /// What the page frees, as a query's answer is: a little-endian u32 length, then that many bytes.
    fn answer(body: &[u8]) -> *mut u8 {
        let mut out = Vec::with_capacity(4 + body.len());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        Box::into_raw(out.into_boxed_slice()) as *mut u8
    }

    /// 0: taken. Else why not: 1 another version (`refused_found`, `refused_wants`), 2 damaged, 3 not where it stands, 4 naming
    /// what it does not hold. What was held stays as it was.
    fn said(r: Result<(), Refused>) -> u32 {
        match r {
            Ok(()) => 0,
            Err(Refused::Version { found, wants }) => {
                *held(&VERSIONS) = (found, wants);
                1
            }
            Err(Refused::Damaged) => 2,
            Err(Refused::Rev { .. }) => 3,
            Err(Refused::Unknown { .. }) => 4,
        }
    }

    /// Room for `len` bytes, zeroed.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_alloc(len: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
    }

    /// Frees room from `index_alloc` or an answer: its pointer and its whole length.
    ///
    /// # Safety
    /// `ptr` and `len` as given out here, once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn index_free(ptr: *mut u8, len: usize) {
        if !ptr.is_null() {
            drop(unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(ptr, len)) });
        }
    }

    /// The version this module reads, of an index and of the sounds.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_version() -> u32 {
        VERSION
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn sounds_version() -> u32 {
        SOUNDS_VERSION
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn refused_found() -> u32 {
        held(&VERSIONS).0
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn refused_wants() -> u32 {
        held(&VERSIONS).1
    }

    /// An index from its bytes: `said`'s answer.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn index_load(ptr: *const u8, len: usize) -> u32 {
        said(Index::load(unsafe { input(ptr, len) }).map(hold))
    }

    /// The feed's bytes applied to the index held: `said`'s answer. A device opened over it goes first, as over any other index held
    /// (`hold`): it would answer from the index before, and while it held it, applying would copy the whole index.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn index_apply(ptr: *const u8, len: usize) -> u32 {
        let changes = match Changes::load(unsafe { input(ptr, len) }) {
            Ok(changes) => changes,
            Err(why) => return said(Err(why)),
        };
        *held(&DEVICE) = None;
        match held(&INDEX).as_mut() {
            Some(index) => {
                *held(&FINDER) = None;
                said(Arc::make_mut(index).apply(&changes))
            }
            None => 3,
        }
    }

    /// The index held, as bytes; null where none is.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_save() -> *mut u8 {
        held(&INDEX).as_ref().map_or(core::ptr::null_mut(), |index| answer(&index.save()))
    }

    /// Where the index held stands; -1 where none is.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_rev() -> f64 {
        held(&INDEX).as_ref().map_or(-1.0, |index| index.rev() as f64)
    }

    /// How many tracks it holds.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_tracks() -> u32 {
        held(&INDEX).as_ref().map_or(0, |index| index.tracks() as u32)
    }

    /// Every library and record, as JSON (`Index::list_json`); null where no index is held.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_list() -> *mut u8 {
        held(&INDEX).as_ref().map_or(core::ptr::null_mut(), |index| answer(index.list_json().as_bytes()))
    }

    /// A record and its tracks, as JSON (`Index::record_json`); null where it is not held.
    #[unsafe(no_mangle)]
    pub extern "C" fn index_record(id: f64) -> *mut u8 {
        held(&INDEX).as_ref().and_then(|index| index.record_json(id as i64)).map_or(core::ptr::null_mut(), |json| answer(json.as_bytes()))
    }

    /// What a search finds, as JSON (`Index::found_json`), from an ask as JSON (`Ask::read`); null where no index is held, or the ask
    /// cannot be read.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn index_find(ptr: *const u8, len: usize) -> *mut u8 {
        let Some(ask) = Ask::read(unsafe { input(ptr, len) }) else {
            return core::ptr::null_mut();
        };
        let index = held(&INDEX);
        let Some(index) = index.as_ref() else {
            return core::ptr::null_mut();
        };
        let mut finder = held(&FINDER);
        answer(index.found_json(finder.get_or_insert_with(|| index.finder()), &ask).as_bytes())
    }

    /// An artist as their panel shows them, as JSON (`Index::artist_json`), from an ask naming them as its `q`; null where nobody goes by
    /// that name.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn index_artist(ptr: *const u8, len: usize) -> *mut u8 {
        let Some(ask) = Ask::read(unsafe { input(ptr, len) }) else {
            return core::ptr::null_mut();
        };
        held(&INDEX).as_ref().and_then(|index| index.artist_json(&ask.q, &ask.without)).map_or(core::ptr::null_mut(), |json| answer(json.as_bytes()))
    }

    /// The sounds from their bytes: `said`'s answer.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sounds_load(ptr: *const u8, len: usize) -> u32 {
        said(Sounds::load(unsafe { input(ptr, len) }).map(|sounds| *held(&SOUNDS) = Some(sounds)))
    }

    /// The feed's bytes applied to the sounds held: `said`'s answer.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sounds_apply(ptr: *const u8, len: usize) -> u32 {
        let changes = match SoundChanges::load(unsafe { input(ptr, len) }) {
            Ok(changes) => changes,
            Err(why) => return said(Err(why)),
        };
        match held(&SOUNDS).as_mut() {
            Some(sounds) => said(sounds.apply(&changes)),
            None => 3,
        }
    }

    /// The sounds held, as bytes; null where none are.
    #[unsafe(no_mangle)]
    pub extern "C" fn sounds_save() -> *mut u8 {
        held(&SOUNDS).as_ref().map_or(core::ptr::null_mut(), |sounds| answer(&sounds.save()))
    }

    /// Where the sounds held stand; -1 where none are.
    #[unsafe(no_mangle)]
    pub extern "C" fn sounds_rev() -> f64 {
        held(&SOUNDS).as_ref().map_or(-1.0, |sounds| sounds.rev() as f64)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn marks_version() -> u32 {
        MARKS_VERSION
    }

    /// An account's own from its bytes: `said`'s answer.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn marks_load(ptr: *const u8, len: usize) -> u32 {
        said(Marks::load(unsafe { input(ptr, len) }).map(|marks| *held(&MARKS) = Some(marks)))
    }

    /// When the account's own held were worked out (epoch s); -1 where none are.
    #[unsafe(no_mangle)]
    pub extern "C" fn marks_at() -> f64 {
        held(&MARKS).as_ref().map_or(-1.0, |marks| marks.at() as f64)
    }

    /// What a device answers for itself made ready over the index, the sounds and the account's own held: 1 where there is no index
    /// to answer from. An account with nothing kept yet is one with nothing set.
    #[unsafe(no_mangle)]
    pub extern "C" fn device_open() -> u32 {
        let Some(index) = held(&INDEX).clone() else { return 1 };
        let marks = held(&MARKS).take().unwrap_or_default();
        *held(&DEVICE) = Some(Device::new(index, held(&SOUNDS).as_ref(), &marks));
        // They are the device's facts now: a second copy of the sounds is what the tablet could not hold.
        *held(&SOUNDS) = None;
        0
    }

    /// What is asked, as JSON (`Device::ask`): the answer as JSON, null where it has none.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn device_ask(ptr: *const u8, len: usize) -> *mut u8 {
        let Ok(asked) = std::str::from_utf8(unsafe { input(ptr, len) }) else { return core::ptr::null_mut() };
        held(&DEVICE).as_mut().and_then(|d| d.ask(asked)).map_or(core::ptr::null_mut(), |json| answer(json.as_bytes()))
    }

    /// `index::sync`'s state from the page's numbers: `tried` below zero for none.
    fn state(whole: u32, stopped: u32, lost: u32, failed: u32, tried: f64, started: f64) -> Part {
        Part { whole: whole != 0, stopped: stopped != 0, lost, failed, tried: (tried >= 0.0).then_some(tried as i64), started: started as i64 }
    }

    /// What to do now (`Part::step`). `network`: 0 free, 1 metered, 2 off; `mobile`: 0 unasked, 1 yes, 2 no; `told`: 1 when its feed may be asked. Its answer: a time to wait
    /// for (ms), or below zero: -1 stopped, -2 rest, -3 ask, -4 whole, -5 changes.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_step(whole: u32, stopped: u32, lost: u32, failed: u32, tried: f64, started: f64, network: u32, mobile: u32, told: u32, now: f64) -> f64 {
        let network = [Network::Free, Network::Metered][..].get(network as usize).copied().unwrap_or(Network::Off);
        let mobile = [Mobile::Unasked, Mobile::Yes][..].get(mobile as usize).copied().unwrap_or(Mobile::No);
        match state(whole, stopped, lost, failed, tried, started).step(network, mobile, told != 0, now as i64) {
            Step::Wait(until) => until as f64,
            Step::Stopped => -1.0,
            Step::Rest => -2.0,
            Step::Ask => -3.0,
            Step::Whole => -4.0,
            Step::Changes => -5.0,
        }
    }

    /// What to do now with an account's own (`Part::step_stale`): as `sync_step`, `took` when it was last taken, below zero for never.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_step_stale(whole: u32, stopped: u32, lost: u32, failed: u32, tried: f64, started: f64, network: u32, mobile: u32, took: f64, now: f64) -> f64 {
        let network = [Network::Free, Network::Metered][..].get(network as usize).copied().unwrap_or(Network::Off);
        let mobile = [Mobile::Unasked, Mobile::Yes][..].get(mobile as usize).copied().unwrap_or(Mobile::No);
        match state(whole, stopped, lost, failed, tried, started).step_stale(network, mobile, (took >= 0.0).then_some(took as i64), now as i64) {
            Step::Wait(until) => until as f64,
            Step::Stopped => -1.0,
            Step::Rest => -2.0,
            Step::Ask => -3.0,
            Step::Whole => -4.0,
            Step::Changes => -5.0,
        }
    }

    /// How long after a start the first fetch waits (ms): the page looks then, not to load this module sooner.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_first_after() -> f64 {
        FIRST_AFTER_MS as f64
    }

    /// Hidden this long (ms), a device coming back has started again.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_anew_after() -> f64 {
        ANEW_AFTER_MS as f64
    }

    /// Whether a part lost this many times in a row says it is paused.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_paused(lost: u32) -> u32 {
        u32::from(Part { lost, ..Part::default() }.paused())
    }

    /// An ending as `sync_after` numbers it.
    fn number(outcome: Outcome) -> u32 {
        match outcome {
            Outcome::Took => 0,
            Outcome::Lost => 1,
            Outcome::Failed => 2,
            Outcome::StartAgain => 3,
            Outcome::Version => 4,
        }
    }

    /// How an answer ended a fetch (`sync::ended`), as `sync_after` numbers it, or 5 where it brought bytes to take. `status` below
    /// 0: no answer came.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_answer(status: i32, whole: u32) -> u32 {
        ended(u16::try_from(status).ok(), whole != 0).map_or(5, number)
    }

    /// The version of covers this module reads.
    #[unsafe(no_mangle)]
    pub extern "C" fn covers_version() -> u32 {
        COVERS_VERSION
    }

    /// Where the covers last taken stand; -1 where none were.
    #[unsafe(no_mangle)]
    pub extern "C" fn covers_rev_taken() -> f64 {
        *held(&COVERS)
    }

    /// Covers' head, taken if it reads.
    fn head_of(bytes: &[u8]) -> Result<(), Refused> {
        covers_rev(bytes).map(|rev| *held(&COVERS) = rev as f64)
    }

    /// Bytes just fetched whole, held if they can be: how that ended (`Outcome::of_whole`), as `sync_after` numbers it. `kind`: 0 the
    /// index, 1 the sounds, 2 the covers, by their head alone, 3 the account's own.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sync_take_whole(kind: u32, ptr: *const u8, len: usize) -> u32 {
        let bytes = unsafe { input(ptr, len) };
        number(match kind {
            0 => Outcome::of_whole(&Index::load(bytes).map(hold)),
            1 => Outcome::of_whole(&Sounds::load(bytes).map(|sounds| *held(&SOUNDS) = Some(sounds))),
            3 => Outcome::of_whole(&Marks::load(bytes).map(|marks| *held(&MARKS) = Some(marks))),
            _ => Outcome::of_whole(&head_of(bytes)),
        })
    }

    /// A feed applied to what is kept, the result held if it can be: how that ended (`Outcome::of_changes`), as `sync_after` numbers
    /// it. `kind` as `sync_take_whole`'s: for the covers `feed` is the feed's head, and nothing is kept.
    ///
    /// # Safety
    /// `kept` holds `kept_len` bytes, and `feed` `feed_len`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sync_take_changes(kind: u32, kept: *const u8, kept_len: usize, feed: *const u8, feed_len: usize) -> u32 {
        let (kept, feed) = unsafe { (input(kept, kept_len), input(feed, feed_len)) };
        number(match kind {
            0 => {
                let applied = Index::load(kept).and_then(|mut index| Changes::load(feed).and_then(|c| index.apply(&c)).map(|()| index));
                Outcome::of_changes(&applied.map(hold))
            }
            1 => {
                let applied = Sounds::load(kept).and_then(|mut sounds| SoundChanges::load(feed).and_then(|c| sounds.apply(&c)).map(|()| sounds));
                Outcome::of_changes(&applied.map(|sounds| *held(&SOUNDS) = Some(sounds)))
            }
            _ => Outcome::of_changes(&head_of(feed)),
        })
    }

    /// How a part stands after a fetch (`Part::after`), or at a start (`Part::anew`, `Part::anew_by_another`). `outcome`: 0 took, 1 lost,
    /// 2 failed, 3 start again, 4 another version, 5 a start, 6 a start over what another version kept. Its answer in bits: 1 whole,
    /// 2 stopped, then lost from bit 8 and failed from bit 16.
    #[unsafe(no_mangle)]
    pub extern "C" fn sync_after(whole: u32, stopped: u32, lost: u32, failed: u32, outcome: u32) -> u32 {
        let ended = [Outcome::Took, Outcome::Lost, Outcome::Failed, Outcome::StartAgain, Outcome::Version][..].get(outcome as usize).copied();
        let s = state(whole, stopped, lost, failed, -1.0, 0.0);
        let s = match ended {
            Some(o) => s.after(o, 0),
            None if outcome == 5 => s.anew(0),
            None => s.anew_by_another(0),
        };
        u32::from(s.whole) | u32::from(s.stopped) << 1 | s.lost.min(255) << 8 | s.failed.min(255) << 16
    }

    /// A credit as one text (`names::credit_text`, NAMES.24's one formatter, CRED.27), from `{"entries": [{"name": …, "phrase": …}]}`
    /// as JSON, each entry's phrase printed after it; null where it cannot be read.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn credit_text(ptr: *const u8, len: usize) -> *mut u8 {
        #[derive(serde::Deserialize)]
        struct Entry {
            name: String,
            #[serde(default)]
            phrase: Option<String>,
        }
        #[derive(serde::Deserialize)]
        struct Credit {
            entries: Vec<Entry>,
        }
        let Ok(c) = serde_json::from_slice::<Credit>(unsafe { input(ptr, len) }) else { return core::ptr::null_mut() };
        let entries: Vec<(&str, Option<&str>)> = c.entries.iter().map(|e| (e.name.as_str(), e.phrase.as_deref())).collect();
        answer(crate::names::credit_text(&entries).as_bytes())
    }

    /// A track's title as shown beside its credit (`names::title_shown`, CRED.28), from `{"title": …, "featured": [names]}` as
    /// JSON: the bracket naming a guest the credit features goes, every other part stays; null where it cannot be read.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn title_shown(ptr: *const u8, len: usize) -> *mut u8 {
        #[derive(serde::Deserialize)]
        struct Asked {
            title: String,
            #[serde(default)]
            featured: Vec<String>,
        }
        let Ok(a) = serde_json::from_slice::<Asked>(unsafe { input(ptr, len) }) else { return core::ptr::null_mut() };
        let featured: Vec<&str> = a.featured.iter().map(String::as_str).collect();
        answer(crate::names::title_shown(&a.title, &featured).as_bytes())
    }

    /// The one order (`lists::order`, LK5; LO1: the Library orders through it, as the device does), from `{"field": …, "down": …,
    /// "items": [facts]}` as JSON (`lists::OrderAsked`): the items' places in their order as a JSON array; null where it cannot be
    /// read or no list orders by the field.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn order(ptr: *const u8, len: usize) -> *mut u8 {
        let Ok(asked) = serde_json::from_slice::<crate::lists::OrderAsked>(unsafe { input(ptr, len) }) else { return core::ptr::null_mut() };
        asked.answer().and_then(|places| serde_json::to_vec(&places).ok()).map_or(core::ptr::null_mut(), |json| answer(&json))
    }

    /// Whether a record (or a track) is on (`lists::record_on`, LC9), from `{"libraries": [keys] | null, "off": [keys]}` as JSON
    /// (`lists::RecordOnAsked`): 1 on, 0 off, 2 where it cannot be read.
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn record_on(ptr: *const u8, len: usize) -> u32 {
        serde_json::from_slice::<crate::lists::RecordOnAsked>(unsafe { input(ptr, len) }).map_or(2, |asked| u32::from(asked.answer()))
    }

    /// A device's copy of 0.17's filters as 0.18 keeps them (`lists::filters_018`, UG1): from the copy's `filters` (`{<key>:
    /// {conditions, on}}`) as JSON, `{"filters": {<place>: {conditions, on}}, "dropped": [...]}`; null where it cannot be read. The
    /// 0.18 page reads a 0.17 copy through it once, as the step moved the account's (one rule, T-DC1b-32).
    ///
    /// # Safety
    /// `ptr` holds `len` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn filters_018(ptr: *const u8, len: usize) -> *mut u8 {
        let Ok(old) = serde_json::from_slice::<std::collections::BTreeMap<String, crate::lists::Filter<serde_json::Value>>>(unsafe { input(ptr, len) }) else {
            return core::ptr::null_mut();
        };
        serde_json::to_vec(&crate::lists::filters_018(old)).map_or(core::ptr::null_mut(), |json| answer(&json))
    }

    /// The page's two asks of the one order and the one record-on rule (LO1, LK5, LC9), through the exports as the page calls them:
    /// the shared vectors' every case answered as `lists` answers it. Red first: neither was exported (the page kept its own four
    /// collations and `recordOn`).
    #[cfg(test)]
    mod tests {
        use super::*;
        use serde::Deserialize;

        /// The page's call: its JSON written into room the module gave, the answer read back by its length and freed.
        fn asked(json: &serde_json::Value, call: unsafe extern "C" fn(*const u8, usize) -> *mut u8) -> Option<serde_json::Value> {
            let bytes = json.to_string().into_bytes();
            let room = index_alloc(bytes.len());
            unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), room, bytes.len()) };
            let out = unsafe { call(room, bytes.len()) };
            unsafe { index_free(room, bytes.len()) };
            if out.is_null() {
                return None;
            }
            let len = u32::from_le_bytes(unsafe { core::slice::from_raw_parts(out, 4) }.try_into().unwrap()) as usize;
            let body = unsafe { core::slice::from_raw_parts(out.add(4), len) }.to_vec();
            unsafe { index_free(out, 4 + len) };
            Some(serde_json::from_slice(&body).unwrap())
        }

        fn on(json: &serde_json::Value) -> u32 {
            let bytes = json.to_string().into_bytes();
            let room = index_alloc(bytes.len());
            unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), room, bytes.len()) };
            let got = unsafe { record_on(room, bytes.len()) };
            unsafe { index_free(room, bytes.len()) };
            got
        }

        #[derive(Deserialize)]
        struct Vectors {
            cases: Vec<Case>,
        }

        #[derive(Deserialize)]
        struct Case {
            name: String,
            items: Vec<serde_json::Value>,
            orders: Vec<Order>,
        }

        #[derive(Deserialize)]
        struct Order {
            field: String,
            down: bool,
            ids: Vec<String>,
        }

        #[derive(Deserialize)]
        struct OnCase {
            name: String,
            libraries: Option<Vec<String>>,
            off: Vec<String>,
            on: bool,
        }

        #[test]
        fn the_page_asks_the_one_order_and_the_one_record_on_rule_through_the_wasm() {
            let v: Vectors = serde_json::from_str(include_str!("../../../shared/order-vectors.json")).unwrap();
            for case in &v.cases {
                for o in &case.orders {
                    let ask = serde_json::json!({ "field": o.field, "down": o.down, "items": case.items });
                    let way = if o.down { "down" } else { "up" };
                    let places = asked(&ask, order).unwrap_or_else(|| panic!("{} {} {way}: no answer from the export", case.name, o.field));
                    let ids: Vec<&str> = places.as_array().unwrap().iter().map(|p| case.items[p.as_u64().unwrap() as usize]["id"].as_str().unwrap()).collect();
                    assert_eq!(ids, o.ids, "{} {} {way}", case.name, o.field);
                }
            }
            assert_eq!(asked(&serde_json::json!({ "field": "nonsense", "items": [] }), order), None, "an order no list has");
            assert_eq!(asked(&serde_json::json!("not an ask"), order), None, "what cannot be read");
            let cases: Vec<OnCase> = serde_json::from_str(include_str!("../tests/vectors/record_on.json")).unwrap();
            for c in &cases {
                assert_eq!(on(&serde_json::json!({ "libraries": c.libraries, "off": c.off })), u32::from(c.on), "{}", c.name);
            }
            assert_eq!(on(&serde_json::json!({ "off": [] })), 1, "LC9 (d): a list entry with no library at all is on");
            assert_eq!(on(&serde_json::json!(7)), 2, "what cannot be read");
        }

        /// UG1's device half, the rules side: a device's 0.17 copy (the Given's, as `cratarr-prefs` and `PAGE_PREFS<who>` hold it)
        /// read through the export lands where the step lands the account's: on its places, the stale `crate` dropped and named.
        /// Red first: the copy came back as it was.
        #[test]
        fn a_017_filter_copy_is_read_into_018s_places_through_the_wasm() {
            let copy = serde_json::json!({
                "library": { "conditions": [{ "axis": "type", "not": false, "value": { "kind": "any_of", "values": ["album"] } }], "on": ["favourites", "here"] },
                "playlists": { "conditions": [], "on": ["mine"] },
                "playlist": { "conditions": [], "on": ["unplayed"] },
                "discover": { "conditions": [], "on": ["no-monitored", "no-library-artists"] },
                "spotify": { "conditions": [], "on": ["no-in", "no-partly"] },
                "crate": { "conditions": [], "on": [] },
            });
            let got = asked(&copy, filters_018).expect("an answer from the export");
            let places: Vec<&str> = got["filters"].as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(places, ["discover", "library", "playlist", "playlists", "spotify"], "{got}");
            assert_eq!(got["filters"]["library"]["on"], serde_json::json!(["favourites", "here"]));
            assert_eq!(got["dropped"], serde_json::json!([{ "key": "crate" }]), "the stale key named");
            let old = serde_json::from_value(copy).unwrap();
            assert_eq!(got, serde_json::to_value(crate::lists::filters_018::<serde_json::Value>(old)).unwrap(), "the step's own rule");
            assert_eq!(asked(&serde_json::json!("not a copy"), filters_018), None, "what cannot be read");
        }
    }
}

// A crate's records kept apart (0.13, one spread: the page's own copy goes): numbers in and out, the page giving each
// record a small number. `spread_alloc` room for `n` of them, `spread_order` the places in their play order (room the
// page frees with `spread_free`, as it frees its own).
#[cfg(feature = "wasm-spread")]
mod spread_exports {
    /// Room for `n` numbers (u32), zeroed.
    #[unsafe(no_mangle)]
    pub extern "C" fn spread_alloc(n: u32) -> *mut u32 {
        Box::into_raw(vec![0u32; n as usize].into_boxed_slice()).cast::<u32>()
    }

    /// Frees room from `spread_alloc` or an order from `spread_order`: its pointer and its length.
    ///
    /// # Safety
    /// `ptr` and `n` as given out here, once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn spread_free(ptr: *mut u32, n: u32) {
        if !ptr.is_null() {
            drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, n as usize)) });
        }
    }

    /// `n` records' keys at `keys` in their order: their places in play order (`crate::spread`), `n` of them.
    ///
    /// # Safety
    /// `keys` holds `n` numbers (room from `spread_alloc`).
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn spread_order(keys: *const u32, n: u32, gap: u32) -> *mut u32 {
        let keys = unsafe { std::slice::from_raw_parts(keys, n as usize) };
        let order: Vec<u32> = crate::spread(keys, gap as usize).into_iter().map(|i| i as u32).collect();
        Box::into_raw(order.into_boxed_slice()).cast::<u32>()
    }
}

