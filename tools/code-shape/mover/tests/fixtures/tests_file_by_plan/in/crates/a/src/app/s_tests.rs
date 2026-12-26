//! The app's tests, in a file of their own.

const BASE: u32 = 1;

/// Two: going to b.
fn helper() -> u32 {
    BASE + 1
}

/// The job's: going to b.
#[test]
fn goes() {
    assert_eq!(super::job::found(), helper());
}

/// Staying.
#[test]
fn stays() {
    assert_eq!(1 + 1, 2);
}
