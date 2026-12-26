//! A track's analysis.
pub mod batch;
pub mod rhythm;

pub fn loudness() -> u8 {
    rhythm::beat()
}

fn kept_for_the_pass() {}
