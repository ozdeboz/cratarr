//! Health's words that a fix and a length's file read too, below Incoming (moved from `app::health`, which keeps their names):
//! a short file's slack and cause, a length as a clock, a finding's short name.

/// A finding's short name, by its key (the breadcrumb's; its title stays the sentence): a fix plan's sheet's too.
pub fn name_of(key: &str) -> &'static str {
    match key {
        "files:broken" => "Unreadable files",
        "files:damaged_tag" => "Damaged tags",
        "files:no_tags" => "Untagged files",
        "files:no_length" => "Files without a length",
        "files:length-misread" => "Lengths read wrong",
        "files:length-guessed" => "Lengths guessed",
        "files:cut-short" => "Cut-off files",
        "files:sound-breaks" => "Sound breaking off",
        "library:cover" => "Missing covers",
        "library:year" => "Missing years",
        "library:genre" => "Missing genres",
        "library:album-artist" => "Missing album artists",
        "library:artist-ids" => "Artist ids to settle",
        "library:artists-alike" => "Artists perhaps one",
        "library:incomplete" => "Records missing tracks",
        "library:references" => "References",
        "library:missing" => "Missing music",
        "library:ids-lost" => "Lost track ids",
        "library:held" => "Held libraries",
        "library:facts-failing" => "Crate facts failing",
        "changes:stuck" => "Stuck changes",
        "library:rules" => "Named otherwise by a rule",
        "incoming:upgrades" => "Quality replacements",
        "incoming:duplicates" => "Duplicates",
        "incoming:failed" => "Failed conversions",
        "incoming:not-moved" => "Records not moved",
        "incoming:arrived" => "Arrived",
        "incoming:conversions-set-aside" | "incoming:conversions-frozen" => "Conversion queue",
        "requests:fetcher-down" => "Fetchers out of reach",
        "playlists:missing" => "Missing tracks",
        // No tool names in the names (the owner, 2026-10-26).
        "analysis:audiomuse" => "AudioMuse",
        "servers:lidarr" | "servers:lidarr-refused" | "servers:lidarr-root" => "Lidarr",
        "requests:nothing-fetches" => "Wants nothing fetches",
        "sign-in:refused" => "Refused requests",
        "sign-in:throttled" => "Throttled sign-ins",
        "server:runaway" => "Runaway client",
        "server:slow" => "Slow responses",
        "server:settings-file" => "Settings",
        "server:short-of-space" => "Short of space",
        "requests:waiting" => "Requests",
        "requests:short" => "Wants arrived short",
        "requests:soulseek-set-aside" | "requests:soulseek-frozen" => "Soulseek queue",
        k if k.starts_with("files:") => "File problems",
        k if k.starts_with("servers:") => "Unreachable server",
        k if k.starts_with("players:held:") => "Held plays",
        k if k.starts_with("players:away:") => "Silent player",
        k if k.starts_with("players:stuck:") => "Stopped player",
        k if k.ends_with(":check") => "Check failed",
        _ => "Finding",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys with a name of their own.
    const NAMED: [&str; 46] = [
        "files:broken", "files:damaged_tag", "files:no_tags", "files:no_length", "files:length-misread", "files:length-guessed",
        "files:cut-short", "files:sound-breaks", "library:cover", "library:year", "library:genre", "library:album-artist",
        "library:artist-ids", "library:artists-alike", "library:incomplete", "library:references", "library:missing",
        "library:ids-lost", "library:held", "library:facts-failing", "changes:stuck", "library:rules", "incoming:upgrades",
        "incoming:duplicates", "incoming:failed", "incoming:not-moved", "incoming:arrived", "incoming:conversions-set-aside",
        "incoming:conversions-frozen", "requests:fetcher-down", "playlists:missing", "analysis:audiomuse", "servers:lidarr",
        "servers:lidarr-refused", "servers:lidarr-root", "requests:nothing-fetches", "sign-in:refused", "sign-in:throttled",
        "server:runaway", "server:slow", "server:settings-file", "server:short-of-space", "requests:waiting", "requests:short",
        "requests:soulseek-set-aside", "requests:soulseek-frozen",
    ];

    /// A key whose row went would be named by its prefix, or as any finding.
    #[test]
    fn each_key_is_named_by_a_row_of_its_own() {
        for key in NAMED {
            let prefix = key.split_once(':').unwrap().0;
            assert_ne!(name_of(key), name_of(&format!("{prefix}:no-such")), "{key}");
        }
    }

    #[test]
    fn a_key_with_no_row_is_named_by_its_prefix_or_its_end() {
        assert_eq!(["files:no-such", "servers:jellyfin"].map(name_of), ["File problems", "Unreachable server"]);
        let players = ["players:held:Hall", "players:away:Hall", "players:stuck:Hall"].map(name_of);
        assert_eq!(players, ["Held plays", "Silent player", "Stopped player"]);
        assert_eq!(["library:check", "library:no-such"].map(name_of), ["Check failed", "Finding"]);
    }
}
