//! The served forms, moved under b's ids.
/// A record's served id.
pub fn record(n: u32) -> String {
    let n = n + fix_a::three();
    format!("al-{n}")
}
