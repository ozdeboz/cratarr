//! a's address book.

/// Kept in a.
pub fn kept() -> u32 {
    1
}

/// The service's address, where no test runs.
#[cfg(not(test))]
pub fn address() -> String {
    "https://example.org/ws".to_string()
}

/// The tests' own address: they never reach the service.
#[cfg(test)]
pub fn address() -> String {
    "http://127.0.0.1:9/ws".to_string()
}
