//! The sign-in's failed tries (decision 0039), kept by the accounts while the server runs (decision 0115 point 7): a client or an
//! account that failed too often waits, on the sign-in page and in a Subsonic app alike.

use std::collections::HashMap;
use std::sync::Mutex;

/// Failed sign-ins counted over this long, per client and per account; at [LIMIT] more wait.
pub const WINDOW: i64 = 15 * 60;
const LIMIT: usize = 10;

/// Failed sign-ins over the last [WINDOW], per client and per account (the last [LIMIT] of each).
#[derive(Default)]
pub struct Throttle {
    failed: Mutex<HashMap<String, Vec<i64>>>,
}

impl Throttle {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<i64>>> {
        self.failed.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Seconds until `keys` may try again; none: now.
    pub fn wait(&self, keys: &[String], now: i64) -> Option<i64> {
        let mut failed = self.lock();
        failed.retain(|_, times| {
            times.retain(|t| now - t < WINDOW);
            !times.is_empty()
        });
        keys.iter().filter_map(|k| failed.get(k)).filter(|t| t.len() >= LIMIT).map(|t| (t[t.len() - LIMIT] + WINDOW - now).max(1)).max()
    }

    pub fn failed(&self, keys: &[String], now: i64) {
        let mut failed = self.lock();
        for k in keys {
            let times = failed.entry(k.clone()).or_default();
            times.push(now);
            if times.len() > LIMIT {
                times.remove(0);
            }
        }
    }

    pub fn succeeded(&self, keys: &[String]) {
        let mut failed = self.lock();
        for k in keys {
            failed.remove(k);
        }
    }
}
