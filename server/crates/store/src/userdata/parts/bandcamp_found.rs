/// A MusicBrainz id's shape (so it can go into an address as it is).
pub fn is_mbid(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}
