//! Cratarr's own objectives (0.20's production observability, A5): what it answers is measured in memory, per route template, in
//! 5-minute buckets for the last hour, and judged here over two windows, the hour and the last 5 minutes. An objective missed
//! over the hour is breached; missed over the last 5 minutes alone it is burning; else ok. Each verdict carries its value, its
//! window and its top offenders (route, count, the last cause and id). A background pass is judged by how long since it last
//! finished against its gap. The defaults are one table ([`DEFAULTS`]); the router keeps the buckets, `/api/health/objectives`
//! answers the verdicts, and Home Assistant alerts on them (nas-infra decision 0002).

/// A bucket's length, and the hour the buckets cover.
pub const BUCKET_SECS: i64 = 300;
pub const HOUR_SECS: i64 = 3_600;

/// A duration's histogram: the upper bounds in ms; a last count for any answer above the highest.
pub const BOUNDS_MS: [u64; 7] = [50, 100, 250, 500, 1_000, 2_000, 5_000];
pub const SLOTS: usize = BOUNDS_MS.len() + 1;

/// The objectives' defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Defaults {
    /// Error answers (5xx) at most this share, in thousandths of the answers.
    pub errors_most_per_mille: u64,
    /// A window with fewer answers than this is not judged (a quiet night's one error is no 50%).
    pub least_requests: u64,
    /// The 95th percentile of the timed answers' durations at most this.
    pub p95_most_ms: u64,
    /// Top offenders named per verdict.
    pub offenders: usize,
    /// A pass late by up to its gap is burning (one run missed); later than this many gaps, breached (missed in a row).
    pub passes_late_to_breach: i64,
}

pub const DEFAULTS: Defaults = Defaults { errors_most_per_mille: 10, least_requests: 20, p95_most_ms: 2_000, offenders: 3, passes_late_to_breach: 2 };

/// Routes whose answers last as long as the listener keeps them (streams, event feeds, a listen-in, a download): never timed.
pub const UNTIMED: [&str; 8] =
    ["/api/stream/", "/api/events", "/listen.wav", "/listen.pcm", "/rest/stream", "/rest/download", "/download/", "/api/diagnostics/download"];

/// Whether a route template's answers are timed.
pub fn timed_route(route: &str) -> bool {
    !UNTIMED.iter().any(|u| route.contains(u))
}

/// One route template's answers in one bucket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bucket {
    /// The bucket's start, in seconds since the epoch: a multiple of [`BUCKET_SECS`].
    pub start: i64,
    pub route: String,
    pub requests: u64,
    pub errors: u64,
    /// Answers by duration, as [`BOUNDS_MS`] slots them.
    pub durations: [u64; SLOTS],
    /// The last error answer's cause and the id it was about, if any.
    pub last_error: Option<(String, Option<String>)>,
}

/// An objective's verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Burning,
    Breached,
}

/// The runbook an objective's verdict names (SRV-8: each alert names one kept in the repo), by its key. Home Assistant's own
/// alert, Cratarr unheard, names "unreachable": no verdict of Cratarr's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runbook {
    Errors,
    Slow,
    BackgroundLate,
}

impl Runbook {
    /// Its key, as the route answers it and the runbook's file is named.
    pub fn key(self) -> &'static str {
        match self {
            Runbook::Errors => "errors",
            Runbook::Slow => "slow",
            Runbook::BackgroundLate => "background-late",
        }
    }
}

/// A route behind a verdict: how many of its answers missed, and the last cause and id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offender {
    pub route: String,
    pub count: u64,
    pub last_cause: Option<String>,
    pub last_id: Option<String>,
}

/// An objective judged: its verdict, its value (thousandths for errors, ms for the p95, seconds for a pass) over its window,
/// its top offenders, and the runbook it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub verdict: Verdict,
    pub value: u64,
    pub window_secs: i64,
    pub offenders: Vec<Offender>,
    pub runbook: Runbook,
}

/// The buckets of the window `secs` long ending at `now`: each that ends after the window starts.
fn window(buckets: &[Bucket], now: i64, secs: i64) -> Vec<&Bucket> {
    buckets.iter().filter(|b| b.start + BUCKET_SECS > now - secs).collect()
}

/// The routes with the most missed answers in `w` (`missed` of a bucket), at most `most`, the most first (a tie by route); each
/// with the last cause and id its buckets kept, where `causes`.
fn offenders(w: &[&Bucket], missed: impl Fn(&Bucket) -> u64, causes: bool, most: usize) -> Vec<Offender> {
    let mut by_route: Vec<Offender> = Vec::new();
    let mut last_at: Vec<i64> = Vec::new();
    for b in w {
        let count = missed(b);
        if count == 0 {
            continue;
        }
        let at = match by_route.iter().position(|o| o.route == b.route) {
            Some(at) => at,
            None => {
                by_route.push(Offender { route: b.route.clone(), count: 0, last_cause: None, last_id: None });
                last_at.push(i64::MIN);
                by_route.len() - 1
            }
        };
        by_route[at].count += count;
        if let Some((cause, id)) = b.last_error.as_ref().filter(|_| causes && b.start > last_at[at]) {
            (by_route[at].last_cause, by_route[at].last_id, last_at[at]) = (Some(cause.clone()), id.clone(), b.start);
        }
    }
    by_route.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.route.cmp(&b.route)));
    by_route.truncate(most);
    by_route
}

/// The share of error answers in `w`, in thousandths, and the answers it is of.
fn error_share(w: &[&Bucket]) -> (u64, u64) {
    let (n, e) = w.iter().fold((0, 0), |(n, e), b| (n + b.requests, e + b.errors));
    ((e * 1_000).checked_div(n).unwrap_or(0), n)
}

/// The timed answers' 95th percentile in `w` (the upper bound of its slot; `u64::MAX` above the highest), and the answers.
fn p95(w: &[&Bucket]) -> (u64, u64) {
    let mut slots = [0u64; SLOTS];
    for b in w.iter().filter(|b| timed_route(&b.route)) {
        for (s, n) in slots.iter_mut().zip(b.durations) {
            *s += n;
        }
    }
    let n: u64 = slots.iter().sum();
    let need = (95 * n).div_ceil(100);
    let mut so_far = 0;
    for (i, count) in slots.iter().enumerate() {
        so_far += count;
        if n > 0 && so_far >= need {
            return (BOUNDS_MS.get(i).copied().unwrap_or(u64::MAX), n);
        }
    }
    (0, n)
}

/// One objective over the hour, then the last bucket's 5 minutes: missed over the hour, breached; over the 5 minutes alone,
/// burning; else ok with the hour's value. A window with fewer answers than the least is not judged.
fn judge(
    buckets: &[Bucket],
    now: i64,
    d: &Defaults,
    measure: impl Fn(&[&Bucket]) -> (u64, u64),
    most: u64,
    missed: impl Fn(&Bucket) -> u64,
    causes: bool,
) -> Judged {
    let mut hour = None;
    for (verdict, secs) in [(Verdict::Breached, HOUR_SECS), (Verdict::Burning, BUCKET_SECS)] {
        let w = window(buckets, now, secs);
        let (value, n) = measure(&w);
        hour.get_or_insert(value);
        if n >= d.least_requests && value > most {
            return Judged { verdict, value, window_secs: secs, offenders: offenders(&w, &missed, causes, d.offenders), runbook: Runbook::Errors };
        }
    }
    Judged { verdict: Verdict::Ok, value: hour.unwrap_or(0), window_secs: HOUR_SECS, offenders: Vec::new(), runbook: Runbook::Errors }
}

/// The error answers' objective over `buckets` at `now`.
pub fn errors(buckets: &[Bucket], now: i64, d: &Defaults) -> Judged {
    judge(buckets, now, d, error_share, d.errors_most_per_mille, |b| b.errors, true)
}

/// The timed answers' p95 objective over `buckets` at `now`; an offender's count is its timed answers over the most.
pub fn slow(buckets: &[Bucket], now: i64, d: &Defaults) -> Judged {
    let over = |b: &Bucket| -> u64 {
        if !timed_route(&b.route) {
            return 0;
        }
        b.durations.iter().enumerate().filter(|(i, _)| BOUNDS_MS.get(*i).is_none_or(|bound| *bound > d.p95_most_ms)).map(|(_, n)| n).sum()
    };
    Judged { runbook: Runbook::Slow, ..judge(buckets, now, d, p95, d.p95_most_ms, over, false) }
}

/// A background pass: its gap, when it last finished (none yet: since the server started).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    pub gap_secs: i64,
    pub last_done: Option<i64>,
    pub started: i64,
}

/// A pass's objective: ok within its gap, burning late, breached beyond [`Defaults::passes_late_to_breach`] gaps.
pub fn pass(p: &Pass, now: i64, d: &Defaults) -> Judged {
    let since = now - p.last_done.unwrap_or(p.started);
    let verdict = if since <= p.gap_secs {
        Verdict::Ok
    } else if since <= d.passes_late_to_breach * p.gap_secs {
        Verdict::Burning
    } else {
        Verdict::Breached
    };
    Judged { verdict, value: u64::try_from(since).unwrap_or(0), window_secs: p.gap_secs, offenders: Vec::new(), runbook: Runbook::BackgroundLate }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000 * BUCKET_SECS + 100;

    /// `n` answers to `route` in the bucket `ago` buckets before the current one, `errors` of them 5xx, each taking `ms`.
    fn bucket(route: &str, ago: i64, n: u64, errors: u64, ms: u64) -> Bucket {
        let mut durations = [0; SLOTS];
        durations[BOUNDS_MS.iter().position(|b| ms <= *b).unwrap_or(BOUNDS_MS.len())] = n;
        let last_error = (errors > 0).then(|| (format!("{route} failed"), Some(format!("al-{ago}"))));
        Bucket { start: (NOW / BUCKET_SECS - ago) * BUCKET_SECS, route: route.into(), requests: n, errors, durations, last_error }
    }

    #[test]
    fn streams_and_feeds_are_never_timed() {
        for route in ["/api/stream/{source}/{id}", "/api/events/players", "/api/groups/{leader}/listen.wav", "/rest/stream.view", "/download/track"] {
            assert!(!timed_route(route), "{route}");
        }
        assert!(timed_route("/api/records/{id}") && timed_route("/rest/getAlbum.view"));
    }

    #[test]
    fn errors_under_the_share_are_ok() {
        let buckets = [bucket("/api/a", 0, 500, 1, 10), bucket("/api/a", 5, 500, 4, 10)];
        assert_eq!(errors(&buckets, NOW, &DEFAULTS).verdict, Verdict::Ok);
    }

    #[test]
    fn errors_over_the_share_for_the_hour_breach_it() {
        let buckets = [bucket("/api/a", 6, 100, 3, 10), bucket("/api/b", 3, 100, 0, 10)];
        let j = errors(&buckets, NOW, &DEFAULTS);
        assert_eq!((j.verdict, j.value, j.window_secs), (Verdict::Breached, 15, HOUR_SECS));
        assert_eq!(j.offenders, [Offender { route: "/api/a".into(), count: 3, last_cause: Some("/api/a failed".into()), last_id: Some("al-6".into()) }]);
    }

    #[test]
    fn errors_over_the_share_in_the_last_minutes_alone_burn() {
        // The hour: 6 of 1 000, under 1%. The last 5 minutes (the current bucket and the one before it): 6 of 40.
        let buckets = [bucket("/api/a", 8, 960, 0, 10), bucket("/api/b", 0, 40, 6, 10)];
        let j = errors(&buckets, NOW, &DEFAULTS);
        assert_eq!((j.verdict, j.value, j.window_secs), (Verdict::Burning, 150, BUCKET_SECS));
        assert_eq!(j.offenders.len(), 1);
    }

    #[test]
    fn a_quiet_window_is_not_judged() {
        let buckets = [bucket("/api/a", 0, 19, 19, 10)];
        assert_eq!(errors(&buckets, NOW, &DEFAULTS).verdict, Verdict::Ok);
    }

    #[test]
    fn a_bucket_older_than_the_hour_is_not_counted() {
        let buckets = [bucket("/api/a", 13, 100, 100, 10), bucket("/api/a", 1, 100, 0, 10)];
        assert_eq!(errors(&buckets, NOW, &DEFAULTS).verdict, Verdict::Ok);
    }

    #[test]
    fn the_top_offenders_are_the_most_missed_routes_three_at_most() {
        let buckets = [
            bucket("/api/a", 2, 50, 5, 10),
            bucket("/api/b", 2, 50, 9, 10),
            bucket("/api/c", 2, 50, 7, 10),
            bucket("/api/d", 2, 50, 1, 10),
            bucket("/api/b", 4, 50, 2, 10),
        ];
        let routes: Vec<(String, u64)> = errors(&buckets, NOW, &DEFAULTS).offenders.into_iter().map(|o| (o.route, o.count)).collect();
        assert_eq!(routes, [("/api/b".to_string(), 11), ("/api/c".to_string(), 7), ("/api/a".to_string(), 5)]);
    }

    #[test]
    fn a_slow_hour_breaches_the_p95_and_streams_do_not_count() {
        // 95 of 100 timed answers within 2 s: the p95's slot is 2 000 ms, met. Five more above 2 s make it 5 000 ms.
        let met = [bucket("/api/a", 3, 95, 0, 1_500), bucket("/api/a", 4, 5, 0, 4_000), bucket("/api/stream/{source}/{id}", 3, 500, 0, 60_000)];
        assert_eq!(slow(&met, NOW, &DEFAULTS).verdict, Verdict::Ok);
        let missed = [bucket("/api/a", 3, 90, 0, 1_500), bucket("/api/b", 4, 10, 0, 4_000)];
        let j = slow(&missed, NOW, &DEFAULTS);
        assert_eq!((j.verdict, j.value, j.window_secs), (Verdict::Breached, 5_000, HOUR_SECS));
        assert_eq!(j.offenders, [Offender { route: "/api/b".into(), count: 10, last_cause: None, last_id: None }]);
    }

    #[test]
    fn a_slow_last_few_minutes_burn() {
        // The hour: 30 of 1 030 above 5 s, under 5%: its p95 is 100 ms. The last 5 minutes: all 30.
        let buckets = [bucket("/api/a", 6, 1_000, 0, 80), bucket("/api/b", 0, 30, 0, 9_000)];
        let j = slow(&buckets, NOW, &DEFAULTS);
        assert_eq!((j.verdict, j.value, j.window_secs), (Verdict::Burning, u64::MAX, BUCKET_SECS));
    }

    #[test]
    fn each_verdict_names_its_runbook() {
        let pass_of = Pass { gap_secs: 1_800, last_done: Some(0), started: 0 };
        let named = [errors(&[], 0, &DEFAULTS).runbook, slow(&[], 0, &DEFAULTS).runbook, pass(&pass_of, 0, &DEFAULTS).runbook];
        assert_eq!(named.map(Runbook::key), ["errors", "slow", "background-late"]);
    }

    #[test]
    fn a_pass_is_ok_in_its_gap_burning_late_and_breached_beyond_twice_it() {
        let p = |last_done| Pass { gap_secs: 600, last_done, started: NOW - 10_000 };
        let at = |p: &Pass| {
            let j = pass(p, NOW, &DEFAULTS);
            (j.verdict, j.value, j.window_secs)
        };
        assert_eq!(at(&p(Some(NOW - 600))), (Verdict::Ok, 600, 600));
        assert_eq!(at(&p(Some(NOW - 601))), (Verdict::Burning, 601, 600));
        assert_eq!(at(&p(Some(NOW - 1_201))), (Verdict::Breached, 1_201, 600));
        // Never finished since the server started: counted from the start.
        assert_eq!(at(&Pass { gap_secs: 600, last_done: None, started: NOW - 300 }), (Verdict::Ok, 300, 600));
    }
}
