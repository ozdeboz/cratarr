//! Sources saved from the Settings page, in `CRATARR_DATA_DIR/settings.json`. Once the file holds sources it is the
//! whole truth; until then one Jellyfin source is made from the `JELLYFIN_*` environment variables (first run).
//! Secrets are never sent to the page, and a saved secret is only reused while the fields it is bound to stay the
//! same. See decisions 0004, 0005 and 0009.

use cratarr_domain::ids::AccountId;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use cratarr_core::source::{self, Values};
use cratarr_core::settings::ChangeError;
use cratarr_domain::settings::LibraryKind;
use cratarr_domain::settings::Quality;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct SourceConfig {
    /// Stable within this install; short, lowercase.
    pub id: String,
    /// Which plugin (`source::KINDS`).
    pub kind: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Its libraries in use, in order (0101 point 1).
    #[serde(default)]
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "Vec<LibrarySetting>"))]
    pub libraries: Libraries,
    #[serde(default)]
    // Each a string or a list of them: what the plugin's fields declare, the rest dropped (`merge`).
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "Record<string, string | Array<string>>"))]
    pub values: Values,
}

fn yes() -> bool {
    true
}

/// Cratarr's own source's value for the own-music folder (0101 point 9): one administrator's setting, a subfolder per
/// account in it.
pub const OWN_MUSIC: &str = "own_music";

/// Cratarr's own source's value for the accounts own music is switched off for (0.17, the owner: "own music per account, on or
/// off"), by name: none of it is theirs, so no Your music and nothing added to it. Absent: on for everyone.
pub const OWN_MUSIC_OFF: &str = "own_music_off";

/// The viewer's own music, as it is named (the owner, 2026-11-04); anyone else's is "<account>'s music".
pub const YOUR_MUSIC: &str = "Your music";

impl SourceConfig {
    /// The own-music folder: Cratarr's own source's, where one is set.
    pub fn own_music(&self) -> Option<std::path::PathBuf> {
        (self.kind == cratarr_core::source::CRATARR).then(|| source::text(&self.values, OWN_MUSIC).map(std::path::PathBuf::from)).flatten()
    }

    /// Whether `account` has own music: an own-music folder set, and not switched off for it (`OWN_MUSIC_OFF`).
    pub fn own_music_on(&self, account: &AccountId) -> bool {
        self.own_music().is_some() && !source::list(&self.values, OWN_MUSIC_OFF).iter().any(|a| a == account.as_str())
    }
}

/// A library of a server as Cratarr uses it (0101 point 1: no roles), with its own settings (decision 0034). The list's
/// order is the default: the first main library takes every fallback. A library not in the list is not used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct LibrarySetting {
    /// The server's id of it. For Cratarr's own, its folder's id for life (`folders.home`) as decimal text, "3" (CU17, R2: a path
    /// until 0.17); its key `cratarr/3`.
    pub id: String,
    /// Where a library of Cratarr's own lies (CU17): its folder's path, which Change folder sets; none for another server's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The path the page opened it with (CU17, LI12): a save moves a library only where `path` is not this. From the page only,
    /// never saved.
    #[serde(default, skip_serializing)]
    pub was: Option<String>,
    pub kind: LibraryKind,
    /// An Incoming library's fetcher, whose records come into it (decision 0096: one library per fetcher; [`FETCHERS`]):
    /// "soulseek", Cratarr fetching from Soulseek itself (0.15; the owner, 2026-11-03: its own Incoming library, not
    /// Lidarr's), or "lidarr", where Lidarr's imports land.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "\"lidarr\" | \"soulseek\" | null"))]
    pub fetcher: Option<String>,
    /// An Incoming library's Keep by default (0101 point 2: Incoming's setting), a main library of the list; none: the
    /// first main library. A user's request goes into the requester's own music whatever this says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_to: Option<String>,
    /// Its name as Cratarr shows it (the owner, 2026-11-02: a name of one's own, the folder's until then); none: the
    /// server's (a folder of Cratarr's own: the folder's name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its albums' dot, "#rrggbb"; none: the palette's, in turn (`colour_among`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// Its quality limit on the way in (decision 0096's amendment); none: its kind's (`LibraryKind::quality`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    /// How its files write several values in one tag (GEN-DESIGN §4, OQ-GEN-22: its tag rules, its own since 0.18). Every
    /// library in a saved file holds one: a save gives a new library the default as it stands then (`fill_tag_rules`). None
    /// only on the way in, from a page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_rules: Option<cratarr_domain::list_values::Encoding>,
}

impl LibrarySetting {
    /// A library of `kind` with nothing of its own set.
    pub fn new(id: impl Into<String>, kind: LibraryKind) -> Self {
        Self { id: id.into(), path: None, was: None, kind, fetcher: None, keep_to: None, name: None, colour: None, quality: None, tag_rules: None }
    }
}

/// Each library of `sources` without tag rules of its own gets them (OQ-GEN-22): the same library's in `saved` (a page
/// that sent none kept them), else a copy of `default` as it stands now, so a later change of the default leaves it as it
/// was (GEN.63).
pub fn fill_tag_rules(sources: &mut [SourceConfig], saved: &[SourceConfig], default: &cratarr_domain::list_values::Encoding) {
    for s in sources.iter_mut() {
        let before = saved.iter().find(|x| x.id == s.id && x.kind == s.kind);
        for l in s.libraries.0.iter_mut().filter(|l| l.tag_rules.is_none()) {
            let kept = before.and_then(|b| b.libraries.get(&l.id)).and_then(|b| b.tag_rules.clone());
            l.tag_rules = Some(kept.unwrap_or_else(|| default.clone()));
        }
    }
}

/// A server's libraries in use, in order (0101 point 1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Libraries(pub Vec<LibrarySetting>);

/// The fetchers a library may be fetched into by (decision 0099's amendment, the owner 2026-11-03: siblings).
pub const FETCHERS: [&str; 2] = ["lidarr", "soulseek"];

/// The colours a library other than the primary gets until one is chosen, in turn.
pub const PALETTE: [&str; 6] = ["#e0a23a", "#5b8def", "#d4567f", "#3fae9a", "#9a6fdc", "#c8743c"];

impl Libraries {
    /// One of the list.
    pub fn get(&self, id: &str) -> Option<&LibrarySetting> {
        self.0.iter().find(|l| l.id == id)
    }

    /// The ids of those of `kind`, in the list's order.
    pub fn of(&self, kind: LibraryKind) -> impl Iterator<Item = &str> {
        self.0.iter().filter(move |l| l.kind == kind).map(|l| l.id.as_str())
    }

    /// The quality limit a move into `library` follows: its own, else its kind's; none for a library not listed.
    pub fn quality_of(&self, library: &str) -> Quality {
        self.get(library).map_or(Quality::None, |l| l.quality.unwrap_or(l.kind.quality()))
    }

    /// The dot of `library`'s albums (`colour_among`).
    pub fn colour_of(&self, library: &str) -> Option<String> {
        colour_among(self.0.iter().map(|l| (l.id.as_str(), l.kind)), library, self.get(library).and_then(|l| l.colour.as_deref()))
    }

    /// `library`'s own name, if one was given (`placement::place` names it so wherever it shows).
    pub fn name_of(&self, library: &str) -> Option<String> {
        self.get(library).and_then(|l| l.name.clone())
    }

    /// The Incoming library `fetcher` fetches into.
    pub fn fetched_by(&self, fetcher: &str) -> Option<&str> {
        self.0.iter().find(|l| l.kind == LibraryKind::Incoming && l.fetcher.as_deref() == Some(fetcher)).map(|l| l.id.as_str())
    }
}

/// The dot of `library`'s albums among the libraries in use (`used`: in order, with their kinds; 0101 point 1: every
/// library has one, the page showing it while the viewer has two or more on): its own colour (`own`), else the
/// palette's in turn, Incoming's first (as before 0.16), then the main libraries', then own music's. None for a library
/// not in use.
pub fn colour_among<'a>(used: impl Iterator<Item = (&'a str, LibraryKind)>, library: &str, own: Option<&str>) -> Option<String> {
    let rank = |k: LibraryKind| match k {
        LibraryKind::Incoming => 0,
        LibraryKind::Main => 1,
        LibraryKind::Own => 2,
    };
    let mut order: Vec<(&str, LibraryKind)> = used.collect();
    order.sort_by_key(|(_, k)| rank(*k));
    let i = order.iter().position(|(id, _)| *id == library)?;
    Some(own.map_or_else(|| PALETTE[i % PALETTE.len()].to_string(), str::to_string))
}

/// The most a library's name holds.
pub const NAME_MOST: usize = 80;

/// "#rrggbb", lower case.
pub fn valid_colour(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// The file as 0.18's start writes it and later versions keep it (`VERSION`); an older one is refused (`load`, SRV-9).
#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    sources: Vec<SourceConfig>,
    #[serde(default)]
    music_folder: Option<String>,
    #[serde(default)]
    tag_rules: cratarr_domain::list_values::Rules,
    #[serde(default)]
    lidarr: Option<LidarrConfig>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lidarr_removed: bool,
    #[serde(default = "default_trash_days")]
    trash_days: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    naming: Option<String>,
}

/// How long a deleted album can still be brought back, until Settings says otherwise.
pub const DEFAULT_KEEP_DAYS: u32 = 14;

fn default_trash_days() -> u32 {
    DEFAULT_KEEP_DAYS
}

/// Lidarr, which Incoming asks to stop fetching an album it deleted. Optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct LidarrConfig {
    pub url: String,
    /// Secret: never sent to the page; reused only while the address stays the same.
    #[serde(default)]
    pub api_key: String,
    /// Switched on (the owner, 2026-10-24: every connection has its switch); off, Cratarr does not use it.
    #[serde(default = "switched_on")]
    // A draft from the page may leave it out: switched on.
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "Option<bool>", optional))]
    pub enabled: bool,
    /// What Discover's Want adds an album with, as Seerr asks of each server (the owner, 2026-10-24): Lidarr's
    /// quality and metadata profiles and its root folder (which decides where it lands: Incoming's). None: as the
    /// artists Lidarr has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_profile: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata_profile: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_folder: Option<String>,
}

fn switched_on() -> bool {
    true
}

/// Everything the Settings page saves.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub sources: Vec<SourceConfig>,
    /// Where the Music libraries were last found, as Cratarr sees it: used until the servers answer.
    pub music_folder: Option<String>,
    /// How tag values are split when read (decision 0008).
    pub tag_rules: cratarr_domain::list_values::Rules,
    pub lidarr: Option<LidarrConfig>,
    /// The environment holds a Lidarr, and Settings said none: it stays out at the next start (`lidarr_at_start`).
    pub lidarr_removed: bool,
    /// How long albums deleted from Incoming stay in the trash.
    pub trash_days: u32,
    /// How Keep and Replace name albums in Music (decision 0013), as a template string. `None`: the one the library
    /// already follows.
    pub naming: Option<String>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            music_folder: None,
            tag_rules: Default::default(),
            lidarr: None,
            lidarr_removed: false,
            trash_days: default_trash_days(),
            naming: None,
        }
    }
}

/// Cratarr's folders, as found behind the libraries in use (decision 0009).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    /// The first main library's folder (0101 point 1: the list's first takes every fallback): playlists' lines are made
    /// from it (the catalogue's folder 0).
    pub music: Option<String>,
    /// The other main libraries' folders, in the list's order (0101 point 1: main libraries are equal).
    pub more_main: Vec<String>,
    /// Each account's own music (0101 point 9).
    pub own: Vec<String>,
    /// Where the Incoming libraries' files are, when Cratarr can see them.
    pub incoming: Vec<String>,
}

impl Folders {
    /// The main libraries' first, in order, then own music's and Incoming's: the catalogue's folders.
    pub fn all(&self) -> Vec<String> {
        self.music.iter().chain(&self.more_main).chain(&self.own).chain(&self.incoming).cloned().collect()
    }
}

/// Where the sources came from, shown on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "SettingsOrigin"))]
#[cfg_attr(test, ts(export))]
pub enum Origin {
    File,
    Env,
}

/// What was saved; `None` when nothing was saved yet. A file 0.18 never wrote (one with no version, the first format, or a
/// version before [`VERSION`]) is refused with what to do (SRV-9): 0.20 opens only what a 0.18.x Cratarr left.
pub fn load(path: &Path) -> Result<Option<Saved>> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
    };
    let json: serde_json::Value = serde_json::from_str(&text).with_context(|| format!("{} is not JSON", path.display()))?;
    let version = json.get("version").and_then(serde_json::Value::as_u64);
    if version.is_none_or(|v| v < u64::from(VERSION)) {
        let was = version.map_or("no version".to_string(), |v| format!("version {v}"));
        anyhow::bail!("{} was written before 0.18 ({was}): start this data folder on 0.18.x once, then on this version (SRV-9)", path.display());
    }
    let mut f: File = serde_json::from_value(json).with_context(|| format!("{} has an unexpected shape", path.display()))?;
    // A library a file names without tag rules of its own (written by hand) gets the install's, as a save gives a new one.
    fill_tag_rules(&mut f.sources, &[], &f.tag_rules.encoding);
    Ok(Some(Saved {
        sources: f.sources,
        music_folder: f.music_folder,
        tag_rules: f.tag_rules,
        lidarr: f.lidarr,
        lidarr_removed: f.lidarr_removed,
        trash_days: f.trash_days,
        naming: f.naming,
    }))
}

/// The file's version as written now (`File`): 6, each library of Cratarr's own by its folder's id for life with its path (CU17,
/// R1), as 0.18's start wrote it.
pub const VERSION: u32 = 6;

/// The own-music folder as Settings keeps it in the data folder `data` (0101 point 9).
pub fn own_music(data: &Path) -> Option<PathBuf> {
    let saved = load(&data.join("settings.json")).ok().flatten()?;
    saved.sources.iter().find_map(SourceConfig::own_music)
}

/// Write atomically (temporary file, then rename), readable by the owner only: it holds secrets.
pub fn save(path: &Path, saved: &Saved) -> Result<()> {
    let body = File {
        version: VERSION,
        sources: saved.sources.clone(),
        music_folder: saved.music_folder.clone(),
        tag_rules: saved.tag_rules.clone(),
        lidarr: saved.lidarr.clone(),
        lidarr_removed: saved.lidarr_removed,
        trash_days: saved.trash_days,
        naming: saved.naming.clone(),
    };
    cratarr_core::fs::write_private(path, &serde_json::to_string_pretty(&body)?)
}

/// First run: one Jellyfin source from `JELLYFIN_URL`, `JELLYFIN_API_KEY` and the optional `CRATARR_PLAYER_CLIENT`;
/// nothing when `JELLYFIN_URL` is unset.
pub fn from_env(env: &dyn Fn(&str) -> Option<String>) -> Vec<SourceConfig> {
    let get = |k: &str| env(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let Some(url) = get("JELLYFIN_URL") else { return Vec::new() };
    let mut values = Values::new();
    values.insert("url".into(), url.into());
    for (key, var) in [("api_key", "JELLYFIN_API_KEY"), ("player", "CRATARR_PLAYER_CLIENT")] {
        if let Some(v) = get(var) {
            values.insert(key.into(), v.into());
        }
    }
    vec![SourceConfig { id: "jellyfin".into(), kind: "jellyfin".into(), enabled: true, libraries: Libraries::default(), values }]
}

/// Lidarr from `LIDARR_URL` and `LIDARR_API_KEY` (until one is saved); nothing unless both are set.
pub fn lidarr_from_env(env: &dyn Fn(&str) -> Option<String>) -> Option<LidarrConfig> {
    let get = |k: &str| env(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    Some(LidarrConfig { url: get("LIDARR_URL")?, api_key: get("LIDARR_API_KEY")?, enabled: true, ..Default::default() })
}

/// The Lidarr a start goes by: the one saved, else the environment's, unless Settings took that out. A blank address saves as none,
/// so without this word the environment would undo it at every start.
pub fn lidarr_at_start(saved: &Saved, env: &dyn Fn(&str) -> Option<String>) -> Option<LidarrConfig> {
    saved.lidarr.clone().or_else(|| if saved.lidarr_removed { None } else { lidarr_from_env(env) })
}

/// Whether what a save leaves of Lidarr is the environment's taken out: none, where the environment holds one.
pub fn lidarr_removed(saved: Option<&LidarrConfig>, env: &dyn Fn(&str) -> Option<String>) -> bool {
    saved.is_none() && lidarr_from_env(env).is_some()
}

/// Check the Lidarr from the page against the saved one: a blank address removes it; a blank key keeps the saved
/// key while the address stays the same (the rule of `merge`).
pub fn merge_lidarr(saved: Option<&LidarrConfig>, draft: LidarrConfig) -> Result<Option<LidarrConfig>, ChangeError> {
    let url = draft.url.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        return Ok(None);
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(ChangeError::Invalid("Lidarr: the address must start with http:// or https://".into()));
    }
    let key = draft.api_key.trim().to_string();
    let with = LidarrConfig { enabled: draft.enabled, quality_profile: draft.quality_profile, metadata_profile: draft.metadata_profile, root_folder: draft.root_folder.clone(), ..Default::default() };
    if !key.is_empty() {
        return Ok(Some(LidarrConfig { url, api_key: key, ..with }));
    }
    match saved.filter(|s| !s.api_key.is_empty()) {
        Some(s) if s.url == url => Ok(Some(LidarrConfig { url, api_key: s.api_key.clone(), ..with })),
        Some(_) => Err(ChangeError::SecretNeeded { name: "Lidarr".into(), field: "address".into(), secret: "API key".into() }),
        None => Err(ChangeError::Invalid("Lidarr: the API key is required".into())),
    }
}

/// Test helpers, for this module's tests and `merge`'s, moved up to the crates above with it (SPLIT-PLAN P2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_domain::settings::LibraryKind;

    /// The libraries `entries`, each by its id and kind, the rest of each its default.
    pub fn list(entries: &[(&str, LibraryKind)]) -> Libraries {
        Libraries(entries.iter().map(|(id, k)| LibrarySetting::new(*id, *k)).collect())
    }

    /// A Jellyfin source `id` at `url`, playing as Finamp, with the API key `key` where one is given.
    pub fn jf(id: &str, url: &str, key: Option<&str>) -> SourceConfig {
        let mut values = Values::new();
        values.insert("url".into(), url.into());
        values.insert("player".into(), "Finamp".into());
        if let Some(k) = key {
            values.insert("api_key".into(), k.into());
        }
        SourceConfig { id: id.into(), kind: "jellyfin".into(), enabled: true, libraries: Libraries::default(), values }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{jf, list};
    use super::*;
    use std::collections::HashMap;
    use cratarr_core::settings::ChangeError;
    use cratarr_domain::settings::LibraryKind;
    use cratarr_domain::settings::Quality;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| m.get(k).cloned()
    }

    /// As a file read holds them: each library with tag rules of its own (here the default's, as a save gives them).
    fn read_list(entries: &[(&str, LibraryKind)]) -> Libraries {
        Libraries(list(entries).0.into_iter().map(|l| LibrarySetting { tag_rules: Some(Default::default()), ..l }).collect())
    }

    #[test]
    fn a_library_follows_its_kind_until_it_has_its_own_settings() {
        let mut r = list(&[("m", LibraryKind::Main), ("i1", LibraryKind::Incoming), ("i2", LibraryKind::Incoming)]);
        assert_eq!(r.quality_of("m"), Quality::Cd);
        assert_eq!(r.quality_of("i1"), Quality::None);
        assert_eq!(r.quality_of("unused"), Quality::None);
        assert_eq!(r.colour_of("m").as_deref(), Some(PALETTE[2]), "a main library has one too, after Incoming's");
        assert_eq!(r.colour_of("i1").as_deref(), Some(PALETTE[0]));
        assert_eq!(r.colour_of("i2").as_deref(), Some(PALETTE[1]));
        assert_eq!(r.colour_of("unused"), None);
        r.0[1].quality = Some(Quality::Hr48);
        r.0[1].colour = Some("#112233".into());
        assert_eq!(r.quality_of("i1"), Quality::Hr48);
        assert_eq!(r.colour_of("i1").as_deref(), Some("#112233"));
        // As saved: only what was set, in the list's order.
        assert_eq!(
            serde_json::to_value(&r).unwrap(),
            serde_json::json!([{ "id": "m", "kind": "main" }, { "id": "i1", "kind": "incoming", "colour": "#112233", "quality": "hr48" }, { "id": "i2", "kind": "incoming" }])
        );
        // Own music after the main libraries, in the palette's turn.
        let used = [("m", LibraryKind::Main), ("o", LibraryKind::Own), ("i", LibraryKind::Incoming)];
        assert_eq!(colour_among(used.into_iter(), "o", None).as_deref(), Some(PALETTE[2]));
        assert_eq!(LibraryKind::Own.quality(), Quality::Cd);
    }

    #[test]
    fn a_quality_limit_is_written_as_the_limit() {
        let l = LibrarySetting { quality: Some(Quality::None), ..LibrarySetting::new("m", LibraryKind::Main) };
        assert_eq!(serde_json::to_value(&l).unwrap(), serde_json::json!({ "id": "m", "kind": "main", "quality": "none" }));
        assert_eq!(Quality::None.limit(), None);
        assert_eq!(Quality::Hr96.limit().map(|l| (l.bits, l.rate)), Some((24, 96_000)));
        assert_eq!(Quality::Cd.limit(), Some(cratarr_domain::convert::CD));
    }

    #[test]
    fn the_environment_gives_one_jellyfin_source() {
        let env = env_of(&[("JELLYFIN_URL", "http://jf:8096"), ("JELLYFIN_API_KEY", "k"), ("JELLYFIN_USER_ID", "u"), ("CRATARR_PLAYER_CLIENT", "Finamp")]);
        let s = from_env(&env);
        assert_eq!(s.len(), 1);
        assert_eq!(source::text(&s[0].values, "api_key"), Some("k"));
        assert_eq!(source::text(&s[0].values, "player"), Some("Finamp"));
        assert_eq!(source::text(&s[0].values, "user"), None, "JELLYFIN_USER_ID is no longer read");
        assert!(from_env(&env_of(&[])).is_empty());
    }

    /// Settings' word stands: a Lidarr removed there stays removed at every start, however the environment reads, and one saved
    /// afterwards counts as any other. The environment holding none says nothing of a later one.
    #[test]
    fn a_lidarr_removed_in_settings_stays_removed_whatever_the_environment_says() {
        let env = env_of(&[("LIDARR_URL", "http://lidarr:8686"), ("LIDARR_API_KEY", "k")]);
        let none = env_of(&[]);
        let d = std::env::temp_dir().join(format!("cratarr-lidarr-removed-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("settings.json");
        assert!(lidarr_at_start(&Saved::default(), &env).is_some(), "the environment's, until Settings says");
        let removed = Saved { lidarr_removed: lidarr_removed(None, &env), ..Saved::default() };
        save(&file, &removed).unwrap();
        let read = load(&file).unwrap().unwrap();
        assert!(read.lidarr_removed && lidarr_at_start(&read, &env).is_none(), "taken out, across a restart");
        let saved = LidarrConfig { url: "http://other:8686".into(), api_key: "k2".into(), enabled: true, ..Default::default() };
        assert!(!lidarr_removed(Some(&saved), &env), "one saved takes the mark away");
        assert!(!lidarr_removed(None, &none), "a save with nothing to take out marks nothing");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn lidarr_keeps_its_key_only_for_the_same_address() {
        let saved = LidarrConfig { url: "http://lidarr:8686".into(), api_key: "k".into(), enabled: true, ..Default::default() };
        let draft = |url: &str, key: &str| LidarrConfig { url: url.into(), api_key: key.into(), enabled: true, ..Default::default() };
        assert_eq!(merge_lidarr(Some(&saved), draft("http://lidarr:8686/", "")).unwrap(), Some(saved.clone()));
        assert!(matches!(merge_lidarr(Some(&saved), draft("http://evil:8686", "")), Err(ChangeError::SecretNeeded { .. })));
        assert_eq!(merge_lidarr(Some(&saved), draft("http://new:8686", "k2")).unwrap().unwrap().api_key, "k2");
        assert_eq!(merge_lidarr(Some(&saved), draft(" ", "")).unwrap(), None, "a blank address removes it");
        assert!(merge_lidarr(None, draft("http://lidarr:8686", "")).is_err(), "a new one needs its key");
        assert!(merge_lidarr(None, draft("lidarr:8686", "k")).is_err());
        let env = env_of(&[("LIDARR_URL", "http://lidarr:8686"), ("LIDARR_API_KEY", "k")]);
        assert_eq!(lidarr_from_env(&env), Some(saved));
        assert_eq!(lidarr_from_env(&env_of(&[("LIDARR_URL", "http://lidarr:8686")])), None);
    }

    fn dir() -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cratarr-settings-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_file_round_trips_owner_only() {
        let d = dir();
        let path = d.join("settings.json");
        assert_eq!(load(&path).unwrap(), None);
        let s = vec![jf("jellyfin", "http://jf:8096", Some("k"))];
        let mut s = s;
        s[0].libraries = read_list(&[("m", LibraryKind::Main), ("i1", LibraryKind::Incoming), ("i2", LibraryKind::Incoming)]);
        let lidarr = Some(LidarrConfig { url: "http://lidarr:8686".into(), api_key: "k".into(), enabled: true, ..Default::default() });
        let saved = Saved {
            sources: s,
            music_folder: Some("/music".into()),
            tag_rules: Default::default(),
            lidarr,
            lidarr_removed: false,
            trash_days: 30,
            naming: Some(cratarr_domain::naming::DEFAULT.into()),
        };
        save(&path, &saved).unwrap();
        assert_eq!(load(&path).unwrap(), Some(saved));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(!d.join("settings.json.tmp").exists());
        std::fs::remove_dir_all(&d).ok();
    }

    /// SRV-9: a file 0.18 never wrote (the flat format, or a version before 6) is refused with what to do, never read as
    /// another shape: 0.20 opens only what a 0.18.x Cratarr left.
    #[test]
    fn a_file_from_before_0_18_is_refused() {
        let d = dir();
        let path = d.join("settings.json");
        for (old, text) in [
            ("flat", r#"{"CRATARR_PLAYER_CLIENT":"Kodi"}"#),
            ("version 3", r#"{"version":3,"sources":[{"id":"cratarr","kind":"cratarr","libraries":{"music":["/m"]}}]}"#),
            ("version 4", r#"{"version":4,"sources":[{"id":"cratarr","kind":"cratarr","libraries":[{"id":"/m","kind":"main"}]}]}"#),
        ] {
            std::fs::write(&path, text).unwrap();
            let read = load(&path);
            assert!(read.as_ref().is_err_and(|e| format!("{e:#}").contains("0.18")), "{old}: refused, saying 0.18: {:?}", read.map(|s| s.is_some()));
        }
        std::fs::write(&path, r#"{"version":6,"sources":[{"id":"cratarr","kind":"cratarr","libraries":[{"id":"1","path":"/m","kind":"main"}]}]}"#).unwrap();
        assert_eq!(load(&path).unwrap().unwrap().sources[0].libraries.0[0].path.as_deref(), Some("/m"), "0.18's own reads");
        std::fs::remove_dir_all(&d).ok();
    }
}
