//! The library (decision 0011): the servers in use and where their music lies, the folders behind the libraries in
//! use, the Music folder's playlist store and the catalogue. The other services read it; changes to the servers go
//! through `switch_to`, one at a time.

pub fn epoch_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
