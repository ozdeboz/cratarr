//! A Cratarr library by its folder's id for life (CU17, SCENARIOS-LB §1): `folders.home`, as decimal text ("3"; its key
//! `cratarr/3`), never its path. What a start reads of a source's settings to place its libraries and give their folders ids.

use crate::settings::SourceConfig;

/// Whether a library's key is an id already (decimal text), not the path a page names a library it adds by.
pub fn is_id(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit())
}

/// The folders a source of Cratarr's own names that need an id at a start: its libraries' paths (`path`; an id is never read as one,
/// SRV-9), its chosen folders, and each account's own-music folder on the disk.
pub fn named_folders(cfg: &SourceConfig) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |p: &str| {
        let p = p.trim_end_matches('/').to_string();
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    };
    for p in cfg.libraries.0.iter().filter_map(|l| l.path.as_deref()) {
        add(p);
    }
    for f in cratarr_core::source::list(&cfg.values, "folders") {
        add(&f);
    }
    if let Some(own) = cfg.own_music() {
        let mut found: Vec<String> = std::fs::read_dir(&own)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).map(|p| p.display().to_string()).collect())
            .unwrap_or_default();
        found.sort();
        for f in found {
            add(&f);
        }
    }
    out
}

/// Each library of Cratarr's own where its settings place it: (its id, its path). A start moves a folder there where the catalogue
/// has it elsewhere (a start cut between a Change folder's save and its move, CU17).
pub fn placed_at(cfg: &SourceConfig) -> Vec<(i64, String)> {
    cfg.libraries.0.iter().filter_map(|l| Some((l.id.parse().ok()?, l.path.clone()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SRV-9: a start names a library's folder by its `path`, as 0.18 writes it, never by an id that is a path (0.17's), which no
    /// file 0.20 opens holds.
    #[test]
    fn a_start_never_reads_a_library_id_as_its_path() {
        let source: SourceConfig = serde_json::from_value(serde_json::json!({
            "id": "cratarr", "kind": "cratarr",
            "libraries": [{ "id": "/old", "kind": "main" }, { "id": "4", "path": "/new/", "kind": "main" }],
        }))
        .unwrap();
        assert_eq!(named_folders(&source), ["/new"]);
    }
}
