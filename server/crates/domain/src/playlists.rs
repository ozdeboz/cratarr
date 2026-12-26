//! The playlists (decisions 0012, 0101): kept in the user data (`crate::userdata::playlists`), each one's `.m3u` copy
//! written out after every change into a folder of its own, never read back. Until 0.15 they were `.m3u` files in
//! Music's playlist folder; those are brought in once (`import`) and left where they are.
use std::path::Path;

/// Where an entry leads when its own file went, or no longer holds its track, as a copy that left its record takes tracks of
/// its own: its track's line now (decision 0101 point 11: an entry is its track). None while its file is there holding it, or
/// where its track has none. Blocking.
/// A playlist's lines in one reading, line for line: as kept (`kept`: what an edit names, and the playlist it expects), and as
/// they play now (`now`, an entry whose file went at where its track's file is, `led_to`). What every client shows is `now`: the
/// page, the player and a Subsonic app alike (truth principle).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    pub kept: Vec<String>,
    pub now: Vec<String>,
}

/// `target` as a path relative to the folder `base` ("../lidarr-music/A/01.flac").
pub fn relative_to(base: &Path, target: &Path) -> Option<String> {
    let (b, t): (Vec<_>, Vec<_>) = (base.components().collect(), target.components().collect());
    let common = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), b.len() - common).collect();
    parts.extend(t[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_relative_to_the_music_folder() {
        assert_eq!(relative_to(Path::new("/media/Music"), Path::new("/media/lidarr-music/X/01.flac")).as_deref(), Some("../lidarr-music/X/01.flac"));
        assert_eq!(relative_to(Path::new("/media/Music"), Path::new("/media/Music/A/01.mp3")).as_deref(), Some("A/01.mp3"));
    }
}
