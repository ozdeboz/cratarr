//! Crate a.

pub mod folders;
/// b's folder, judged.
pub fn judged() -> u8 {
    crate::folders::judge(fix_b::folders::IN)
}
