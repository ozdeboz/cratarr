//! Tests: O6c, the readers' one check (originals, works, Discover's pages). A background read under a busy MusicBrainz is asked
//! as the gate's rule says (5 refusals, each hold waited out) and is told the pause at the 5th, with no wait of the reader's own
//! after it: its once-more is a page's and a person's (the owner's sync 2026-10-25), not the background's.

use std::time::Duration;

use cratarr_outside::app::outside::{Outside, Source};
use cratarr_core::app::reach::stand_ins::{Asked, StandIns};
use cratarr_store::app::switches::{BACKGROUND, MUSICBRAINZ, TEST_STATE, set_for_tests};

/// `read`, a background read of MusicBrainz (its web service's own address where `ws`), made while MusicBrainz answers busy each
/// time: told the pause after the gate's five refusals, the last no less than `pause` before it ends.
#[allow(clippy::await_holding_invalid_type, reason = "the tests share the switches' state: one test at a time (TEST_STATE), until G4 removes it")]
pub async fn waits_only_the_gates_refusals<T>(ws: bool, pause: Duration, read: impl Future<Output = anyhow::Result<T>>) {
    let one = TEST_STATE.write().await;
    let (reading, on) = (set_for_tests(&one, BACKGROUND, true), set_for_tests(&one, MUSICBRAINZ, true));
    let last = std::sync::Arc::new(std::sync::Mutex::new(None::<tokio::time::Instant>));
    let seen = last.clone();
    let stand = StandIns::set(std::sync::Arc::new(move |_: &Asked| {
        *seen.lock().unwrap() = Some(tokio::time::Instant::now());
        // MusicBrainz's busy answer, its body as recorded (the stand-in had sent none).
        Some(cratarr_core::app::recorded::answered("musicbrainz/busy"))
    }))
    .await;
    let stand = if ws { stand.with_musicbrainz_ws() } else { stand };
    Outside::for_tests().turn(Source::MusicBrainz).lift(None);
    let read = read.await;
    let done = tokio::time::Instant::now();
    Outside::for_tests().turn(Source::MusicBrainz).lift(None);
    set_for_tests(&one, BACKGROUND, reading);
    set_for_tests(&one, MUSICBRAINZ, on);
    assert!(read.is_err_and(|e| e.is::<cratarr_outside::app::turn::Paused>()), "told the pause");
    assert_eq!(stand.count(Source::MusicBrainz.name()), 5, "the gate's five refusals, no more");
    let last = last.lock().unwrap().expect("asked");
    assert!(done - last < pause, "no wait of its own after the gate's last refusal: {:?}", done - last);
}
