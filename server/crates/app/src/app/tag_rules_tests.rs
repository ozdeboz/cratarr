//! Each library's own tag rules (GEN-DESIGN §4, OQ-GEN-22; the owner, 2026-11-20, "Per library in 0.18"), on the settings
//! store, the folder rules every reader picks from, and the readers: GEN.7 (one split, given each value's rule; readers by
//! the row's folder) and GEN.63 (a library's own rules, the default, "&" refused).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cratarr_base::app::library::folder_rules_of;
use cratarr_domain::{list_values::Alias, list_values::AMPERSAND, list_values::ARTIST_PHRASE, list_values::FEATURING};
use cratarr_store::{catalogue::FolderRules, catalogue::InUse};
use cratarr_domain::{list_values::Encoding, list_values::Rules};
use cratarr_served::serve::Serve;
use cratarr_domain::settings::LibraryKind as Kind;
use cratarr_store::{settings, settings::LibrarySetting, settings::SourceConfig};
use cratarr_domain::settings::LibraryKind;
use super::testing::{folders, path, s};
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueTracks};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use crate::app::app_serve::AppServe;

/// The install's alias of GEN.7 and GEN.62: Hip-Hop is Hip Hop.
fn hip_hop() -> Vec<Alias> {
    vec![Alias { from: s(&["Hip-Hop"]), to: "Hip Hop".into() }]
}

/// The install's encoding, which each library's tag rules start as here.
fn install_rules() -> Encoding {
    Encoding { genre_separators: s(&["/", ";", ","]), genre_keep: s(&["Drum & Bass/Jungle"]), artist_separators: s(&["/", ";"]), artist_keep: s(&["AC/DC", "30/70"]) }
}

/// The settings' libraries with their folders, as the folder rules take them (each library one folder of its own here).
fn listed<'a>(sources: &'a [SourceConfig], paths: &'a [Vec<String>]) -> Vec<(&'a Encoding, &'a [String])> {
    sources[0].libraries.0.iter().zip(paths).map(|(l, p)| (l.tag_rules.as_ref().expect("every library its own"), p.as_slice())).collect()
}

/// A settings file as 0.18 writes it (`settings::VERSION`): MUSIC, IN and ARCHIVE in Cratarr's own source, each with its own
/// copy of the install's tag rules (here named by their paths, as these tests look them up), own music, and the install's
/// one set with its alias as the default.
fn settings_018(file: &Path, libraries: &[PathBuf], own: &Path) {
    let rules = serde_json::to_value(install_rules()).unwrap();
    let library = |p: &PathBuf, kind: &str| serde_json::json!({ "id": path(p), "path": path(p), "kind": kind, "tag_rules": rules });
    let body = serde_json::json!({
        "version": settings::VERSION,
        "sources": [{
            "id": "cratarr", "kind": "cratarr", "enabled": true,
            "libraries": [library(&libraries[0], "main"), library(&libraries[1], "incoming"), library(&libraries[2], "main")],
            "values": { "folders": [path(&libraries[0]), path(&libraries[1]), path(&libraries[2])], "own_music": path(own) },
        }],
        "tag_rules": {
            "genre_separators": ["/", ";", ","], "genre_keep": ["Drum & Bass/Jungle"], "artist_separators": ["/", ";"], "artist_keep": ["AC/DC", "30/70"],
            "genre_aliases": [{ "from": ["Hip-Hop"], "to": "Hip Hop" }],
        },
    });
    std::fs::write(file, serde_json::to_vec_pretty(&body).unwrap()).unwrap();
}

/// GEN.7: each reader finds a row's rules by its folder, through the one folder rules: a library's folder its encoding,
/// own music and a library since removed the default, a value of no file the default; the aliases the install's for all.
/// Serve holds them, and a change of one library's rules changes that library's reading alone.
#[test]
fn folder_rules_pick_each_rows_library_and_the_default_for_the_rest() {
    let (root, all) = folders("gen7-folder-rules");
    let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, all.to_vec()).unwrap());
    cat.walk_all();
    let in_use: InUse = cat.folders();
    let id = |p: &Path| in_use.id_of(p).unwrap();
    let default = Encoding { genre_separators: s(&["/"]), ..Encoding::default() };
    let install = Rules { encoding: default.clone(), genre_aliases: hip_hop(), ..Rules::default() };
    let music = Encoding::default();
    let incoming = Encoding { genre_keep: s(&["Funk / Soul"]), ..Encoding::default() };
    let archive = Encoding { genre_separators: s(&[";"]), ..Encoding::default() };
    let paths: Vec<Vec<String>> = all[..3].iter().map(|p| vec![path(p)]).collect();
    let rules = folder_rules_of(install.clone(), [(&music, paths[0].as_slice()), (&incoming, paths[1].as_slice()), (&archive, paths[2].as_slice())], &in_use);
    assert_eq!(rules.encoding(id(&all[0])), &music);
    assert_eq!(rules.encoding(id(&all[1])), &incoming);
    assert_eq!(rules.encoding(id(&all[2])), &archive);
    assert_eq!(rules.encoding(id(&all[3])), &default, "own music: the default");
    assert_eq!(rules.encoding(id(&all[4])), &default, "a library since removed: the default");
    // A folder two libraries list reads by the first listed.
    let twice = folder_rules_of(install.clone(), [(&archive, paths[0].as_slice()), (&music, paths[0].as_slice())], &in_use);
    assert_eq!(twice.encoding(id(&all[0])), &archive);

    // The same value in each folder, as each reads it; the alias after the split, from the install's one list.
    let value = s(&["Drum/Bass; Hip-Hop, Funk / Soul"]);
    let read = |p: &Path| rules.values(id(p), "genre", &value);
    assert_eq!(read(&all[0]), ["Drum", "Bass", "Hip Hop", "Funk", "Soul"]);
    assert_eq!(read(&all[1]), ["Drum", "Bass", "Hip Hop", "Funk / Soul"]);
    assert_eq!(read(&all[2]), ["Drum/Bass", "Hip-Hop, Funk / Soul"]);
    assert_eq!(read(&all[3]), ["Drum", "Bass; Hip-Hop, Funk", "Soul"]);
    assert_eq!(read(&all[4]), read(&all[3]));
    // A value of no file (a request's artist): the default.
    assert_eq!(rules.install().values("albumartist", &s(&["A / B; C"])), ["A", "B", "C"]);

    // Serve holds them where it held the one set, and its check builds the served library by them (which the device index
    // and OpenSubsonic read): a change of ARCHIVE's rules changes ARCHIVE's reading alone, at the next check.
    cat.pretend_read_for_tests();
    for (n, p) in all.iter().enumerate() {
        let track = n as i64 + 1;
        cat.writer_for_tests().execute("INSERT INTO tracks (id, born) VALUES (?1, 5)", [track]).unwrap();
        cat.give_track_for_tests(id(p), "A/01.flac", track);
        let album = format!("Record {n}");
        cat.tag_for_tests(id(p), "A/01.flac", &[("title", "One"), ("artist", "The Band"), ("album", album.as_str()), ("genre", value[0].as_str())]);
    }
    let serve = Serve::open_on(None, &|_| None, cat.clone()).unwrap();
    let kinds = [Kind::Main, Kind::Incoming, Kind::Main, Kind::Own, Kind::Main];
    serve.library.set_kinds(all.iter().zip(kinds).map(|(p, k)| (id(p).number(), k)).collect());
    cat.set_folder_rules(rules);
    let in_folder = |genre: &str, p: &Path| serve.library.songs_by_genre(genre, 10, 0, Some(id(p))).unwrap().len();
    assert!(serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap());
    assert_eq!((in_folder("Drum", &all[0]), in_folder("Funk / Soul", &all[1]), in_folder("Drum/Bass", &all[2]), in_folder("Drum", &all[2])), (1, 1, 1, 0));
    assert_eq!(in_folder("Bass; Hip-Hop, Funk", &all[3]), 1, "own music by the default");
    let archive_slash = Encoding { genre_separators: s(&[";", "/"]), ..Encoding::default() };
    cat.set_folder_rules(folder_rules_of(install, [(&music, paths[0].as_slice()), (&incoming, paths[1].as_slice()), (&archive_slash, paths[2].as_slice())], &in_use));
    assert!(serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap(), "other rules: built again");
    assert_eq!((in_folder("Drum", &all[0]), in_folder("Funk / Soul", &all[1]), in_folder("Drum/Bass", &all[2]), in_folder("Drum", &all[2])), (1, 1, 0, 1), "ARCHIVE's alone changed");
    assert_eq!(in_folder("Bass; Hip-Hop, Funk", &all[3]), 1);
    std::fs::remove_dir_all(&root).ok();
}

/// A FLAC in `dir` with one track's tags, its genre `genre`, in album `album`.
fn tagged(dir: &Path, album: &str, genre: &str) -> PathBuf {
    use lofty::tag::ItemKey;
    let tags = [(ItemKey::AlbumTitle, album), (ItemKey::AlbumArtist, "The Band"), (ItemKey::TrackArtist, "The Band"), (ItemKey::TrackTitle, "One"), (ItemKey::TrackNumber, "1"), (ItemKey::Genre, genre)];
    super::testing::tagged(dir, "01 One", &tags)
}

/// GEN.7 (app): Health's rule fix splits each file by its library's rules: with the install's alias Hip-Hop → Hip Hop, a
/// MUSIC file's GENRE "Hip-Hop/Folk, World, & Country" is proposed as "Hip Hop; Folk; World; Country" (read, never applied:
/// a `fix:` plan is quiet in 0.18), and the same value in ARCHIVE's files (";" alone) is one word, so no fix is proposed.
#[test]
fn the_rule_fix_splits_by_its_librarys_rules() {
    let root = cratarr_catalogue::tags::fixtures::dir("gen7-rule-fix");
    let (music, archive) = (root.join("music"), root.join("archive"));
    let value = "Hip-Hop/Folk, World, & Country";
    let (in_music, in_archive) = (tagged(&music.join("Shore"), "Shore", value), tagged(&archive.join("Dock"), "Dock", value));
    let cat = Arc::new(cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![music, archive]).unwrap());
    cat.walk_all();
    cat.reread(&[in_music.clone(), in_archive.clone()]).unwrap();
    cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let install = Rules { genre_aliases: hip_hop(), ..Rules::default() };
    let serve = Serve::open_on(Some(&data), &|_| None, cat).unwrap();
    serve.library.set_kinds(vec![(0, Kind::Main), (1, Kind::Main)]);
    let archive_rules = Encoding { genre_separators: s(&[";"]), ..Encoding::default() };
    serve.catalogue().set_folder_rules(FolderRules::new(install, BTreeMap::from([(0, Encoding::default()), (1, archive_rules)])));
    serve.refresh(cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests())).unwrap();
    let (shore, dock) = (serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(0), "Shore").unwrap().unwrap(), serve.library.album_in(cratarr_domain::ids::FolderKey::of_row(1), "Dock").unwrap().unwrap());

    let fix = cratarr_health::app::fixes::rule_fix(&serve.library, &serve.catalogue, &shore, None).unwrap().expect("MUSIC's file: the alias names its Hip-Hop");
    let genre: Vec<(&Path, Option<&str>)> =
        fix.writes.iter().flat_map(|(p, set)| set.iter().filter(|(n, _)| *n == "genre").map(move |(_, v)| (p.as_path(), v.as_deref()))).collect();
    assert_eq!(genre, [(in_music.as_path(), Some("Hip Hop; Folk; World; Country"))]);
    assert!(fix.writes.iter().all(|(p, _)| p == &in_music), "never ARCHIVE's file");
    assert!(cratarr_health::app::fixes::rule_fix(&serve.library, &serve.catalogue, &dock, None).unwrap().is_none(), "ARCHIVE's file: one word, which no alias names");
    let listed = cratarr_health::app::fixes::ruled_albums(&serve.library, &serve.catalogue).unwrap();
    assert!(listed.contains(&shore) && !listed.contains(&dock), "{listed:?}");
    // Never "& Country" in any proposal.
    assert!(!format!("{:?}{:?}", fix.writes, fix.why).contains("& Country"));
    std::fs::remove_dir_all(&root).ok();
}

/// The server's crates' production code, each file with its path from the crates' folder (the module trees': a test module is a
/// test whatever its name, `code::walk`).
pub(super) fn sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    cratarr_test_utils::code::walk(&crates)
        .unwrap()
        .into_iter()
        .map(|(p, code)| (p.strip_prefix(&crates).unwrap().to_string_lossy().replace('\\', "/"), code))
        .collect()
}

/// GEN.7 (kind 6): one split function on every path that turns a words field into words, given the rule of where the value
/// was written, and every reader of a file's tags taking the folder rules, never the one set.
#[test]
fn words_fields_have_one_splitter_given_its_rule() {
    let code = sources();
    assert!(code.len() > 100, "{} files", code.len());
    for (file, text) in &code {
        // Never a second splitter of words fields: a split on ';', ',' and '/' of its own (0.17's crate facts), nor any split
        // of characters beside a words field's name. (MusicBrainz's ids and a file's labels split so; they are no words.)
        assert!(!text.contains("split([';', ',', '/'])"), "{file}: a words field split its own way");
        for (n, line) in text.lines().enumerate() {
            let field = ["\"genre\"", "\"style\"", "\"mood\"", "\"grouping\""].iter().any(|f| line.contains(f));
            assert!(!(field && line.contains(".split([")), "{file}:{}: {line}", n + 1);
            // Never normalise's split given the genre separators: genres go by the one split, the owner's exceptions first.
            assert!(!(line.contains("genre_separators") && line.contains("normalise::split")), "{file}:{}: {line}", n + 1);
            assert!(!(line.contains("genre_separators") && line.contains(" split(") && !line.contains("genres::split")), "{file}:{}: {line}", n + 1);
        }
    }
    // The one split takes the separators and the keep list as its inputs, and reads no constant of them.
    let genres = cratarr_test_utils::code::file(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/src/genres.rs")).unwrap();
    assert!(genres.contains("pub fn split(value: &str, separators: &[String], keep: &[String]) -> Vec<String>"));
    assert!(!genres.contains("SEPARATORS"));
    // Each found by its function wherever it stands: a move changes files, never the functions (0.20's one landing).
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    // The server's sources walked once (what `code::functions` walks), each head then found among them.
    let all: Vec<(PathBuf, String)> = cratarr_test_utils::code::server_sources(&crates).unwrap().iter().flat_map(|src| cratarr_test_utils::code::walk(src).unwrap()).collect();
    let function = |head: &str| {
        let found: Vec<(&PathBuf, String)> = all.iter().flat_map(|(f, text)| cratarr_test_utils::code::functions_in(text, head).into_iter().map(move |t| (f, t))).collect();
        assert_eq!(found.len(), 1, "{head}: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
        found.into_iter().next().unwrap().1
    };
    // A words field's words: the one split, by the library's encoding (the rule in the core since 0.19's "List values split").
    assert!(function("fn words(&self, value: &str)").contains("cratarr_rules::genres::split(value, &self.genre_separators, &self.genre_keep)"));
    // The services' stored words (GEN.4): the one split, by each service's shipped rule, as the store reads them; a typed word
    // (GEN.25): the one split with no separators, the owner's exceptions alone.
    assert!(function("fn said_words(s: &Said)").contains("genres::split(&s.word, &genres::rules::separators(s.source.rule()), &[])"), "the services' words");
    assert!(function("fn typed_words(w: &str)").contains("genres::split(w, &genres::rules::separators(genres::rules::TYPED), &[])"), "a typed word");
    let rule = function("fn rule(self) -> &'static [&'static str]");
    for (source, name) in [("Discogs", "DISCOGS"), ("Musicbrainz", "MUSICBRAINZ"), ("Lastfm", "LASTFM"), ("Bandcamp", "BANDCAMP"), ("Audiomuse", "AUDIOMUSE")] {
        assert!(rule.contains(&format!("Source::{source} => genres::rules::{name},")), "{source}'s rule");
    }
    // Each reader of a file's tags takes the folder rules and picks by the row's folder: (its item, what it holds).
    for (head, takes) in [
        ("fn read_crate_facts(db: &Connection, folders: &InUse, rules: &FolderRules,", "rules: &FolderRules,"),
        ("fn read_crate_facts(db: &Connection,", "let encoding = rules.encoding(FolderKey::of_row(place.0));"),
        ("fn artists(&self, rules: &FolderRules, field: &str)", "rules: &FolderRules,"),
        ("fn song<'a>(row: &'a ServedRow, folder: FolderKey, rules: &FolderRules) -> Song<'a>", "rules: &FolderRules)"),
        ("fn song<'a>(row: &'a ServedRow,", "rules.values(folder, \"genre\""),
        ("fn library_stats(rows: &[TrackRow], rules: &FolderRules,", "rules: &FolderRules,"),
        ("fn proximity(rows: &[TrackRow], rules: &FolderRules,", "rules: &FolderRules,"),
        ("fn credited_aside(catalogue:", "rules.values(FolderKey::of_row(*folder), from,"),
        ("fn ruled_albums(library:", "parts_of(rules.encoding(FolderKey::of_row(folder)), rules.install(),"),
        ("fn rule_fix(library:", "let encoding = rules.encoding(FolderKey::of_row(track.place.0));"),
        ("fn build(&self, want: Option<&str>, without: &[String], period: Period,", "self.lib.folder_rules()"),
        // A value of no file: the default.
        ("fn record_of_album_in(catalogue:", "folder_rules().install().values(\"albumartist\""),
    ] {
        assert!(function(head).contains(takes), "{head}: {takes}");
    }
    // None takes the one set, a reader's `rules: &Rules`, wherever it stands (the privacy check's own `Rules<'_>` is no set).
    for (file, text) in &code {
        let one_set = text.match_indices("rules: &Rules").any(|(at, m)| !text[at + m.len()..].starts_with('<'));
        assert!(!one_set && !text.contains("rules: &crate::catalogue::Rules"), "{file} reads by the one set");
    }
}

/// The settings as 0.18 left them, and the folders' paths: (root, the folders, the settings as read).
fn as_018(name: &str) -> (PathBuf, [PathBuf; 5], settings::Saved) {
    let (root, all) = folders(name);
    let file = root.join("settings.json");
    settings_018(&file, &all[..3], &root.join("own"));
    let saved = settings::load(&file).unwrap().unwrap();
    (root, all, saved)
}

/// A save of `drafts` as Settings makes it: checked (`merge`), each library its tag rules (`fill_tag_rules`).
fn saved_as(before: &[SourceConfig], drafts: Vec<SourceConfig>, default: &Encoding) -> Result<Vec<SourceConfig>, cratarr_core::settings::ChangeError> {
    let mut merged = cratarr_base::app::settings::merge(before, drafts)?;
    settings::fill_tag_rules(&mut merged, before, default);
    Ok(merged)
}

/// GEN.63: a library's tag rules are its own: an edit of one changes no other, nor the default; the default is for new
/// libraries (as it stands when one is added) and own music (and a folder no library holds); the artists' encoding moves
/// with the genres'; the aliases stay the install's.
#[test]
fn a_librarys_tag_rules_are_its_own_and_the_default_is_for_new_libraries_and_own_music() {
    let (root, all, saved) = as_018("gen63-own-rules");
    let before = saved.sources.clone();
    let library = |sources: &[SourceConfig], p: &Path| sources[0].libraries.get(&path(p)).unwrap().tag_rules.clone().unwrap();
    let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, all.to_vec()).unwrap();
    let id = |p: &Path| cat.folders().id_of(p).unwrap();
    let rules_of = |install: &Rules, sources: &[SourceConfig]| {
        let paths: Vec<Vec<String>> = sources[0].libraries.0.iter().map(|l| vec![l.id.clone()]).collect();
        folder_rules_of(install.clone(), listed(sources, &paths), &cat.folders())
    };

    // (1) ARCHIVE's genre separators ";" alone, its artists' its own too.
    let mut drafts = before.clone();
    let archive = drafts[0].libraries.0.iter_mut().find(|l| l.id == path(&all[2])).unwrap();
    archive.tag_rules = Some(Encoding { genre_separators: s(&[";"]), artist_separators: s(&[";"]), artist_keep: s(&["Cos/Mes"]), ..install_rules() });
    let after = saved_as(&before, drafts, &saved.tag_rules.encoding).unwrap();
    assert_eq!(library(&after, &all[2]).genre_separators, [";"]);
    assert_eq!((library(&after, &all[2]).artist_separators, library(&after, &all[2]).artist_keep), (s(&[";"]), s(&["Cos/Mes"])));
    assert_eq!((library(&after, &all[0]), library(&after, &all[1])), (install_rules(), install_rules()), "MUSIC's and IN's unchanged");
    let rules = rules_of(&saved.tag_rules, &after);
    let rows = [
        ("Funk / Soul; Electronic", &["Funk / Soul", "Electronic"][..]),
        ("Jazz/Rock/Folk, World, & Country", &["Jazz/Rock/Folk, World, & Country"][..]),
        ("Drum/Bass; Jazz", &["Drum/Bass", "Jazz"][..]),
        ("RnB/Swing; Jazz", &["R&B", "New Jack Swing", "Jazz"][..]),
    ];
    for (value, archive_reads) in rows {
        assert_eq!(rules.values(id(&all[2]), "genre", &s(&[value])), archive_reads, "ARCHIVE: GEN.3's column");
        assert_eq!(rules.values(id(&all[0]), "genre", &s(&[value])), rules.values(id(&all[1]), "genre", &s(&[value])));
        assert_eq!(rules.values(id(&all[0]), "genre", &s(&[value])), FolderRules::from(saved.tag_rules.clone()).values(id(&all[0]), "genre", &s(&[value])), "MUSIC reads as before");
    }
    assert_eq!(rules.encoding(id(&all[3])), &install_rules(), "the default unchanged");

    // (2) The default "/" alone: own music and a library since removed read by it; no library's own changes.
    let default = Encoding { genre_separators: s(&["/"]), ..install_rules() };
    assert_eq!(default.check(), Ok(()));
    let install = Rules { encoding: default.clone(), ..saved.tag_rules.clone() };
    let again = saved_as(&after, after.clone(), &default).unwrap();
    assert_eq!(again, after, "the default's edit changes no library's own");
    let rules = rules_of(&install, &again);
    for p in [&all[3], &all[4]] {
        assert_eq!(rules.values(id(p), "genre", &s(&["Electronic; Downtempo/Ambient"])), ["Electronic; Downtempo", "Ambient"], "{}", p.display());
    }
    assert_eq!(rules.values(id(&all[0]), "genre", &s(&["Electronic; Downtempo/Ambient"])), ["Electronic", "Downtempo", "Ambient"]);

    // (3) NEW starts from the default as it stood when it was added; a later change of the default leaves it as it was.
    let new = root.join("new");
    let mut drafts = again.clone();
    drafts[0].libraries.0.push(LibrarySetting::new(path(&new), LibraryKind::Main));
    let with_new = saved_as(&again, drafts, &default).unwrap();
    assert_eq!(library(&with_new, &new), default);
    let later = Encoding { genre_separators: s(&[";"]), ..default.clone() };
    let after_later = saved_as(&with_new, with_new.clone(), &later).unwrap();
    assert_eq!(library(&after_later, &new), default, "NEW as it was");
    // A library sent with no rules of its own (an older page) keeps its saved ones.
    let mut bare = after_later.clone();
    bare[0].libraries.0.iter_mut().for_each(|l| l.tag_rules = None);
    assert_eq!(saved_as(&after_later, bare, &later).unwrap(), after_later);

    // The aliases are the install's: a library sent with aliases keeps none of them.
    let sent: LibrarySetting = serde_json::from_value(serde_json::json!({ "id": "x", "kind": "main", "tag_rules": { "genre_separators": [";"], "genre_aliases": [{ "from": ["a"], "to": "b" }] } })).unwrap();
    let back = serde_json::to_value(&sent).unwrap();
    assert!(back["tag_rules"].get("genre_aliases").is_none(), "{back}");
    std::fs::remove_dir_all(&root).ok();
}

/// GEN.63 (4), the app's part: "&" is no genre separator. A library's or the default's genre separators holding it are
/// refused with the reason, by the settings' check and by a save, and nothing is saved.
#[tokio::test]
async fn ampersand_is_no_genre_separator() {
    let (root, all, saved) = as_018("gen63-ampersand");
    for separators in [&["&"][..], &["/", "&"], &[" & ", ";"], &["&;"]] {
        assert_eq!(Encoding { genre_separators: s(separators), ..Encoding::default() }.check(), Err(AMPERSAND), "{separators:?}");
        let mut drafts = saved.sources.clone();
        drafts[0].libraries.0[2].tag_rules = Some(Encoding { genre_separators: s(separators), ..install_rules() });
        let refused = saved_as(&saved.sources, drafts, &saved.tag_rules.encoding).unwrap_err();
        assert!(refused.to_string().contains(AMPERSAND), "{refused}");
    }
    // Changed by design (GEN.63, the credit model, 2026-11-21 14:24): "&" is a credit's printed phrase, no artist separator.
    assert_eq!(Encoding { artist_separators: s(&["&"]), ..Encoding::default() }.check(), Err(ARTIST_PHRASE), "a credit's phrase, kept as printed");

    // Through the settings' save, as the page's: refused, and the rules before stay.
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let dir = data.to_string_lossy().into_owned();
    let cfg = cratarr_core::config::Config::from_lookup(|k| (k == "CRATARR_DATA_DIR").then(|| dir.clone())).unwrap();
    std::fs::create_dir_all(all[0].join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
    let app = crate::app::App::new(cfg, settings::Saved { music_folder: Some(path(&all[0])), ..Default::default() }, settings::Origin::Env, None, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(Some(&data.join("catalogue.sqlite"))), cratarr_store::userdata::open_steps::testing::for_tests()).await.unwrap();
    let before = app.settings.tag_rules();
    let with = Rules { encoding: Encoding { genre_separators: s(&["/", "&"]), ..Encoding::default() }, ..Rules::default() };
    let refused = app.settings.save(Vec::new(), Some(with), None, None, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err();
    assert!(refused.to_string().contains(AMPERSAND), "{refused}");
    let mut draft = saved.sources[0].clone();
    draft.libraries.0[0].tag_rules = Some(Encoding { genre_separators: s(&["&"]), ..Encoding::default() });
    let refused = app.settings.save(vec![draft], None, None, None, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err();
    assert!(refused.to_string().contains(AMPERSAND), "{refused}");
    assert_eq!(app.settings.tag_rules(), before);
    assert!(!data.join("settings.json").exists(), "nothing saved");
    std::fs::remove_dir_all(&root).ok();
}

/// GEN.63 (5), the app's part (the credit model, 2026-11-21 14:24): a library's artist separators, and the default's, are
/// list separators only, "/" and ";". A credit's printed phrases ("&", "and", "x", "with", "vs.", ",") and the Featuring
/// words ("feat.", "ft.", "featuring") are refused, each with its reason, by the check and by a save; nothing is saved, and
/// "/" and ";" are.
#[tokio::test]
async fn artist_separators_are_list_separators_only() {
    let (root, all, saved) = as_018("gen63-artist-separators");
    let refused_as = [
        (&["&"][..], ARTIST_PHRASE),
        (&["and"], ARTIST_PHRASE),
        (&["x"], ARTIST_PHRASE),
        (&["with"], ARTIST_PHRASE),
        (&["vs."], ARTIST_PHRASE),
        (&[","], ARTIST_PHRASE),
        (&["/", ";", "&"], ARTIST_PHRASE),
        (&["feat."], FEATURING),
        (&["ft."], FEATURING),
        (&["featuring"], FEATURING),
        (&["/", "Feat."], FEATURING),
    ];
    for (separators, why) in refused_as {
        assert_eq!(Encoding { artist_separators: s(separators), ..Encoding::default() }.check(), Err(why), "{separators:?}");
        let mut drafts = saved.sources.clone();
        drafts[0].libraries.0[2].tag_rules = Some(Encoding { artist_separators: s(separators), ..install_rules() });
        let refused = saved_as(&saved.sources, drafts, &saved.tag_rules.encoding).unwrap_err();
        assert!(refused.to_string().contains(why), "{refused}");
    }
    for fine in [&["/", ";"][..], &["/"], &[";"], &[]] {
        assert_eq!(Encoding { artist_separators: s(fine), ..Encoding::default() }.check(), Ok(()), "{fine:?}: list separators");
    }

    // Through the settings' save, as the page's: the default's and a library's refused, the rules before kept; "/" and ";" saved.
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let dir = data.to_string_lossy().into_owned();
    let cfg = cratarr_core::config::Config::from_lookup(|k| (k == "CRATARR_DATA_DIR").then(|| dir.clone())).unwrap();
    std::fs::create_dir_all(all[0].join(cratarr_playlists::playlists::PLAYLIST_DIR)).unwrap();
    let app = crate::app::App::new(cfg, settings::Saved { music_folder: Some(path(&all[0])), ..Default::default() }, settings::Origin::Env, None, cratarr_discography::discography_catalogue::open_steps::testing::open_as_top(Some(&data.join("catalogue.sqlite"))), cratarr_store::userdata::open_steps::testing::for_tests()).await.unwrap();
    let before = app.settings.tag_rules();
    let with = Rules { encoding: Encoding { artist_separators: s(&["/", "x"]), ..Encoding::default() }, ..Rules::default() };
    let refused = app.settings.save(Vec::new(), Some(with), None, None, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err();
    assert!(refused.to_string().contains(ARTIST_PHRASE), "{refused}");
    let mut draft = saved.sources[0].clone();
    draft.libraries.0[0].tag_rules = Some(Encoding { artist_separators: s(&["feat."]), ..Encoding::default() });
    let refused = app.settings.save(vec![draft], None, None, None, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap_err();
    assert!(refused.to_string().contains(FEATURING), "{refused}");
    assert_eq!(app.settings.tag_rules(), before);
    assert!(!data.join("settings.json").exists(), "nothing saved");
    let with = Rules { encoding: Encoding { artist_separators: s(&["/", ";"]), ..Encoding::default() }, ..Rules::default() };
    app.settings.save(Vec::new(), Some(with), None, None, None, &cratarr_domain::serve::who::Acting::Cratarr).await.unwrap();
    assert_eq!(app.settings.tag_rules().encoding.artist_separators, s(&["/", ";"]), "the list separators are saved");
    std::fs::remove_dir_all(&root).ok();
}
