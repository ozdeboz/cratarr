//! Time as the server's work takes it (PRF-1, PRF-2; decision 0114): a `Clock` handed to what uses it, never reached for
//! through a global, a thread-local or an environment variable. The real clock is the system's epoch and the runtime's own
//! time. A test's clock stands at the moment it names and moves only as its own runtime's time does (a paused runtime's
//! `tokio::time::advance`): so it is that test's alone, a wait on it ends when the test moves time past it and never before,
//! and every run of the test sees the same moments in the same order.

use std::time::Duration;

use tokio::time::Instant;

/// The server's time: the system's, or a test's.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    given: Option<Given>,
}

/// A test's clock: its epoch at `from`, the runtime's instant it was made at.
#[derive(Debug, Clone, Copy)]
struct Given {
    epoch_ms: i64,
    from: Instant,
}

impl Clock {
    /// The system's clock.
    pub fn real() -> Self {
        Clock { given: None }
    }

    /// A test's clock at `epoch_secs` now, in the runtime it is made in, moving as that runtime's time moves.
    pub fn at(epoch_secs: i64) -> Self {
        Clock { given: Some(Given { epoch_ms: epoch_secs * 1000, from: Instant::now() }) }
    }

    /// Milliseconds since 1970 on this clock.
    pub fn now_ms(&self) -> i64 {
        match self.given {
            Some(g) => g.epoch_ms + Instant::now().saturating_duration_since(g.from).as_millis() as i64,
            None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
        }
    }

    /// Seconds since 1970 on this clock.
    pub fn now_secs(&self) -> i64 {
        self.now_ms().div_euclid(1000)
    }

    /// The epoch second an instant of the runtime falls at on this clock.
    pub fn epoch_at(&self, at: Instant) -> i64 {
        let now = Instant::now();
        let ahead = at.saturating_duration_since(now).as_millis() as i64 - now.saturating_duration_since(at).as_millis() as i64;
        (self.now_ms() + ahead).div_euclid(1000)
    }

    /// A wait of `d` on this clock.
    pub async fn sleep(&self, d: Duration) {
        tokio::time::sleep(d).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDNIGHT: i64 = 1_800_000_000 - 1_800_000_000 % 86_400;
    const NOON: i64 = MIDNIGHT + 12 * 3600;

    #[tokio::test(start_paused = true)]
    async fn a_tests_clock_stands_where_it_was_set_and_moves_as_its_runtime_does() {
        let clock = Clock::at(NOON);
        assert_eq!(clock.now_secs(), NOON);
        assert_eq!(clock.now_ms(), NOON * 1000);
        tokio::time::advance(Duration::from_millis(29_500)).await;
        assert_eq!(clock.now_secs(), NOON + 29, "moved by the test, and only by it");
        assert_eq!(clock.now_ms(), NOON * 1000 + 29_500);
        assert_eq!(clock.epoch_at(Instant::now() + Duration::from_secs(60)), NOON + 89);
    }

    #[tokio::test(start_paused = true)]
    async fn a_wait_on_a_tests_clock_ends_when_the_test_moves_past_it() {
        let clock = Clock::at(MIDNIGHT);
        let waited = tokio::spawn(async move {
            clock.sleep(Duration::from_secs(30)).await;
            clock.now_secs()
        });
        // Its wait begun before the test moves time: a spawned task runs at the test's first yield.
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(29)).await;
        assert!(!waited.is_finished(), "29 of its 30 seconds");
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(waited.await.unwrap(), MIDNIGHT + 30);
    }

    /// PRF-1: two tests in one process, one at midnight and one at noon, at once: each sees its own clock.
    #[test]
    fn two_tests_at_once_each_see_their_own_clock() {
        let run = |at: i64, by: u64| {
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
                rt.block_on(async move {
                    let clock = Clock::at(at);
                    tokio::time::advance(Duration::from_secs(by)).await;
                    clock.now_secs()
                })
            })
        };
        let (midnight, noon) = (run(MIDNIGHT, 5), run(NOON, 7));
        assert_eq!(midnight.join().unwrap(), MIDNIGHT + 5);
        assert_eq!(noon.join().unwrap(), NOON + 7);
    }

    #[test]
    fn the_real_clock_is_the_systems() {
        let system = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!((Clock::real().now_secs() - system).abs() <= 1);
        assert!((Clock::default().now_secs() - system).abs() <= 1, "the default is the real one");
    }
}
