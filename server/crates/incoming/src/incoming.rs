//! What Keep and Replace do with an Incoming album, worked out before anything moves: Replace's pairing of old tracks with new
//! files, Keep's names by the library's template. Pure logic over plain descriptions of albums; where the descriptions come from
//! (the catalogue, the source) is the caller's business. Whether a copy is better than the library's is the copies' rule
//! (`serve::copies::against`, C37b: the verdicts by name went).

/// The folder names in `music/parent`, for `follow_spelling`. Hidden folders are not candidates.
pub fn folders_in(music: &std::path::Path, parent: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(music.join(parent)) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| !n.starts_with('.'))
        .collect()
}
