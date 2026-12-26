//! A counted play against the players' one table (shared/rules.json's `plays`), as the app's and the page's tests check theirs.

use cratarr_rules::plays;
use serde_json::Value;

fn table() -> Value {
    let r: Value = serde_json::from_str(include_str!("../../../shared/rules.json")).unwrap();
    r["plays"].clone()
}

#[test]
fn four_minutes_is_the_tables() {
    assert_eq!(table()["count_most_ms"].as_f64(), Some(plays::COUNT_MOST_MS));
}

/// H1–H6: what a stretch of playing adds; a seek and a pause add nothing of their own.
#[test]
fn what_is_heard_is_the_tables() {
    for c in table()["heard"].as_array().unwrap() {
        let row = c["row"].as_str().unwrap();
        let ms = |k: &str| c[k].as_f64().unwrap();
        assert_eq!(plays::heard_ms(ms("from_ms"), ms("to_ms"), ms("wall_ms")), ms("heard_ms"), "{row}");
    }
}

/// C1–C8: half the track or four minutes, whichever comes first.
#[test]
fn what_counts_is_the_tables() {
    for c in table()["counts"].as_array().unwrap() {
        let row = c["row"].as_str().unwrap();
        assert_eq!(plays::counts(c["listened_ms"].as_f64().unwrap(), c["length_ms"].as_f64()), c["counts"].as_bool().unwrap(), "{row}");
    }
}

/// S1–S4: a hearing's samples (position, clock) folded, then counted.
#[test]
fn a_hearing_is_the_tables() {
    for c in table()["listen"].as_array().unwrap() {
        let row = c["row"].as_str().unwrap();
        let samples: Vec<(f64, f64)> = c["samples"].as_array().unwrap().iter().map(|s| (s[0].as_f64().unwrap(), s[1].as_f64().unwrap())).collect();
        let listened: f64 = samples.windows(2).map(|w| plays::heard_ms(w[0].0, w[1].0, w[1].1 - w[0].1)).sum();
        assert_eq!(listened, c["listened_ms"].as_f64().unwrap(), "{row}: listened");
        assert_eq!(plays::counts(listened, c["length_ms"].as_f64()), c["counts"].as_bool().unwrap(), "{row}: counts");
    }
}

/// Not a number in, nothing heard: a clock or a position not known adds no listening.
#[test]
fn nothing_known_adds_nothing() {
    assert_eq!(plays::heard_ms(f64::NAN, 1000.0, 1000.0), 0.0);
    assert_eq!(plays::heard_ms(0.0, 1000.0, f64::NAN), 0.0);
}
