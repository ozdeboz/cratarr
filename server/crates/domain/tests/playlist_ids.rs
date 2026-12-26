//! A playlist's id is a type of its own (0.19's first half, SCENARIOS-S3 I6): `PlaylistId` (`ids.rs`), `pl-` and 12 hex digits,
//! its row's, kept through a rename (decision 0101). What else names a playlist is not one:
//! - the store's playlists (its `Store`, with the sync's `Keys` beside it) are reached by their name: no function's parameter there
//!   is called `id` and typed as text (the sync's own `Keys` keeps its text: it is the sync's);
//! - the database reaches a row by its id: no public function of the user data's playlists takes a parameter called `id` as
//!   text, and the id a name leads to is a `PlaylistId`;
//! - a key (`Store::key`) is the id, or the name of one never made: a `PlaylistKey` that says which;
//! - what is asked of the playlists (a `pl-` id, a name, `owner/name`) is a `PlaylistRef`, read once where it is reached.

use std::path::{Path, PathBuf};

/// Each part's code is found by a function of its own, wherever a move puts its file ([`production`]): the store's playlists,
/// the user data's (its methods, and its free functions with `keep`: one file, or two once its methods are a trait's), and the
/// playlists' service.
const STORE: &str = "fn playlist_stats(playlists: &[(&str";
const USER_DATA: [&str; 2] = ["fn playlist_id(&self, owner: &AccountId, name: &str)", "fn keep(tx: &Transaction<'_>, id: &PlaylistId"];
const SERVICE: &str = "fn playlist_stats(&self, acting";

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The production code of the file holding the one function `head` opens (`code::functions`): its file found, never named.
fn production(head: &str) -> String {
    let found = cratarr_test_utils::code::functions(crates(), head).unwrap();
    assert_eq!(found.len(), 1, "{head}: {:?}", found.iter().map(|(f, _)| f).collect::<Vec<_>>());
    cratarr_test_utils::code::production(&cratarr_test_utils::code::whole(&found[0].0).unwrap())
}

/// A playlist's id taken as text in `code`'s functions' parameters.
fn bare(code: &str) -> Vec<String> {
    cratarr_test_utils::code::parameters(code).into_iter().flat_map(|p| cratarr_test_utils::code::bare_strings(&format!("{p},"), &["id"])).collect()
}

/// `code`'s public functions' signatures, from each `fn ` to its body: a `pub fn`'s, and a method's (`&self`, `&mut self`),
/// which a trait's says with no `pub` and is as public as its trait.
fn public(code: &str) -> String {
    code.match_indices("fn ")
        .filter(|(at, _)| {
            let rest = &code[at + 3..];
            let params = &rest[rest.find('(').unwrap_or(rest.len())..];
            let word = !code[..*at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            word && (code[..*at].ends_with("pub ") || params.starts_with("(&self") || params.starts_with("(&mut self"))
        })
        .map(|(at, _)| &code[at..at + code[at..].find('{').unwrap_or(code.len() - at)])
        .collect::<Vec<_>>()
        .join("\n")
}

/// The functions of `userdata/playlists.rs` the 0.20 move makes public, as a caller in another crate reaches them: `keep`,
/// which the import of playlists' files calls from the app.
const MADE_PUBLIC: [&str; 1] = ["keep"];

/// `name`'s signature in `code`: from its `fn ` to its body.
fn signature(code: &str, name: &str) -> String {
    let at = code.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("fn {name}"));
    code[at..at + code[at..].find('{').unwrap_or(code.len() - at)].to_string()
}

/// `code` without the sync's `Keys` as the store's owner gives them (the sync's trait, which keeps its text).
fn without_sync_keys(code: &str) -> String {
    let at = code.find("impl crate::sync_state::Keys for OwnerKeys").expect("the owner's keys");
    let end = at + code[at..].find("\n}\n").expect("their end") + 3;
    format!("{}{}", &code[..at], &code[end..])
}

#[test]
fn the_store_reaches_its_playlists_by_name() {
    let left = bare(&without_sync_keys(&production(STORE)));
    assert!(left.is_empty(), "a name called an id: {left:?}");
}

#[test]
fn the_database_reaches_a_row_by_its_id() {
    let mut code = production(USER_DATA[0]);
    let free = production(USER_DATA[1]);
    if free != code {
        code += &free;
    }
    let left: Vec<String> = bare(&public(&code)).into_iter().chain(MADE_PUBLIC.iter().flat_map(|f| bare(&signature(&code, f)))).collect();
    assert!(left.is_empty(), "a row's id taken as text: {left:?}");
    assert!(code.contains("fn playlist_id(&self, owner: &AccountId, name: &str) -> Result<Option<PlaylistId>>"), "the id a name leads to");
}

#[test]
fn a_key_says_whether_its_playlist_was_made() {
    assert!(production(STORE).contains("pub fn key(&self, name: &str) -> PlaylistKey {"));
}

#[test]
fn what_is_asked_is_read_once() {
    let code = production(SERVICE);
    assert!(!code.contains("is_id("), "an id's shape read again");
    assert_eq!(code.matches("PlaylistRef::parse(").count(), 1, "read where it is reached");
}

#[test]
fn a_public_functions_parameters_are_read() {
    // A trait's method says no `pub` and is as public as its trait (0.20's move makes the user data's methods a trait's).
    let code = "fn inner(id: &str) {}\npub fn outer(&self, id: &str, n: i64) -> bool {\n    true\n}\npub fn typed(id: &PlaylistId) {}\n    fn named<'a>(&self, owner: &str, id: String) -> bool { true }\nfn kept(&mut self, id: Option<&str>) {}";
    assert_eq!(bare(&public(code)), ["id: &str", "id: String", "id: Option<&str>"]);
}
