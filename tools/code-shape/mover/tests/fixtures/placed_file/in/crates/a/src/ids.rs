//! The served forms, moved under b's ids.
/// A record's served id.
pub fn record(n: u32) -> String {
    let n = n + super::three();
    format!("al-{n}")
}
