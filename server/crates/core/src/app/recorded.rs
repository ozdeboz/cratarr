//! Real answers recorded once from the outside services (the server's `tests/fixtures/recorded`, its `recorded.tsv` saying what was
//! asked and when; the owner, 2026-12-14): a stand-in written from a service's reference is checked against what the service sends,
//! so the two never drift apart unseen. Beside the stand-ins (`reach::stand_ins`), for every crate's tests.
//!
//! A stand-in's answer is shaped as the recording when every field it sends is one the recording has, of the same JSON kind (a
//! string, a number, true or false, null, a list, an object), each of its list's items shaped as one of the recording's items. It
//! may leave fields out: Cratarr reads only some. A field recorded as null may be of any kind (a recording shows one value, and a
//! service gives null for some), and one sent as null may stand where a string, a number or true or false was recorded (a
//! service's own null for what it lacks: TheAudioDB's record has the biographies of the languages it lacks null); a map keyed by
//! ids (`KEYED`) has its entries read beside the recorded entries, value by value.

use serde_json::Value;

use super::reach::stand_ins::Asked;

/// Where the recordings are kept: the server's tests' fixtures.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/recorded");

/// The recorded answer's body at `file` (under `tests/fixtures/recorded`, without its `.json`), as JSON.
pub fn recorded(file: &str) -> Value {
    let at = std::path::Path::new(FIXTURES).join(format!("{file}.json"));
    let text = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

/// The recorded answer's body at `file` as JSON, where one is recorded (`recorded`'s); none where none is.
pub fn recording(file: &str) -> Option<Value> {
    std::path::Path::new(FIXTURES).join(format!("{file}.json")).exists().then(|| recorded(file))
}

/// The recorded answer at `file` as a stand-in gives it: its last status (after any redirect), and its body as sent (JSON, or a
/// page's HTML).
pub fn answered(file: &str) -> (u16, String) {
    let at = std::path::Path::new(FIXTURES).join(file);
    let read = |ext: &str| std::fs::read_to_string(at.with_extension(ext)).unwrap_or_else(|e| panic!("{}.{ext}: {e}", at.display()));
    let headers = read("headers");
    let status = headers.lines().filter(|l| l.starts_with("HTTP/")).filter_map(|l| l.split_whitespace().nth(1)?.parse().ok()).next_back();
    let body = if at.with_extension("html").exists() { read("html") } else { read("json") };
    (status.unwrap_or_else(|| panic!("{}.headers: a status", at.display())), body)
}

/// The release MusicBrainz is asked with everything a record's card reads (its lookup's `inc`).
const EVERYTHING: &str = "recordings+recording-level-rels+work-rels+work-level-rels+artist-credits+artist-rels+url-rels+genres+release-groups+release-group-level-rels+labels";

/// The recording an answer to `asked`, of `status`, is read beside: its question's form, as the recordings are named (each the
/// exact question Cratarr asks, its `inc` and its kind of query). None for a question no recording shows: a keyed service's, a
/// picture, a form of question not recorded.
pub fn form_of(asked: &Asked, status: u16) -> Option<&'static str> {
    let query = asked.query.replace("%2B", "+").replace("%2b", "+");
    let field = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    let path = asked.path.as_str();
    match asked.source {
        "musicbrainz" => musicbrainz_form(path, status, field),
        "coverartarchive" if status == 200 && path.matches('/').count() == 2 => {
            if path.starts_with("/release-group/") {
                Some("coverartarchive/release-group")
            } else {
                path.starts_with("/release/").then_some("coverartarchive/release")
            }
        }
        "listenbrainz" if status == 200 && path == "/similar-artists/json" => Some("listenbrainz/similar-artists"),
        "theaudiodb" if status == 200 && path.ends_with("/artist-mb.php") => Some("theaudiodb/artist-by-musicbrainz-id"),
        "theaudiodb" if status == 200 && path.ends_with("/search.php") => Some("theaudiodb/artist-search"),
        "bandcamp" if status == 200 && path.starts_with("/album/") => Some("bandcamp/album-page"),
        "wikimedia" if status == 200 && path.starts_with("/wiki/Special:EntityData/") => Some("wikimedia/wikidata-entity"),
        "wikimedia" if status == 200 && path == "/w/api.php" && field("prop") == Some("imageinfo") => Some("wikimedia/commons-imageinfo"),
        _ => None,
    }
}

/// `form_of`'s for MusicBrainz: busy, a search's by whether it found anything, a release not found, a lookup's by its
/// entity and `inc`; none for an outage or a form not recorded.
fn musicbrainz_form<'q>(path: &str, status: u16, field: impl Fn(&str) -> Option<&'q str>) -> Option<&'static str> {
    let inc = field("inc").unwrap_or("");
    let rest = path.strip_prefix("/ws/2/")?;
    if status == 503 {
        return Some("musicbrainz/busy");
    }
    if status >= 500 {
        // Failing, not answering (a test's stand-in on purpose): an outage has no recording to be held to.
        return None;
    }
    let (entity, one) = rest.split_once('/').map_or((rest, false), |(e, _)| (e, true));
    if !one && field("query").is_some() {
        // A search answers 200 always: what it finds, or nothing.
        return match (entity, status == 200) {
            ("artist", true) => Some("musicbrainz/artist-search"),
            ("artist", false) => Some("musicbrainz/artist-search-finding-nothing"),
            ("label", true) => Some("musicbrainz/label-search"),
            ("label", false) => Some("musicbrainz/label-search-finding-nothing"),
            ("release", true) => Some("musicbrainz/release-search"),
            ("release", false) => Some("musicbrainz/release-search-finding-nothing"),
            ("release-group", true) => Some("musicbrainz/release-group-search"),
            ("release-group", false) => Some("musicbrainz/release-group-search-finding-nothing"),
            _ => None,
        };
    }
    match status {
        404 => return Some("musicbrainz/release-not-found"),
        200 => {}
        _ => return None,
    }
    match (entity, one, inc) {
        ("release", true, "release-groups") => Some("musicbrainz/release-inc-release-groups"),
        ("release", true, "recordings+artist-credits+release-groups") => Some("musicbrainz/release-inc-recordings-artist-credits-release-groups"),
        ("release", true, EVERYTHING) => Some("musicbrainz/release-inc-everything-a-card-reads"),
        ("artist", true, "") => Some("musicbrainz/artist"),
        ("artist", true, "url-rels") => Some("musicbrainz/artist-inc-url-rels"),
        ("artist", true, "artist-rels+aliases") => Some("musicbrainz/artist-inc-artist-rels-aliases"),
        ("label", true, "url-rels") => Some("musicbrainz/label-inc-url-rels"),
        ("release-group", true, "url-rels") => Some("musicbrainz/release-group-inc-url-rels"),
        ("release", false, "media+url-rels") if field("release-group").is_some() => Some("musicbrainz/releases-of-a-group"),
        ("release", false, "release-groups+artist-credits+url-rels") if field("label").is_some() => Some("musicbrainz/releases-of-a-label"),
        ("release-group", false, "genres+url-rels") if field("artist").is_some() => Some("musicbrainz/release-groups-of-an-artist"),
        _ => None,
    }
}

/// The form's other recording, of the same status, where the service finds nothing: TheAudioDB answers 200 either way (`artists`
/// null). An answer shaped as the one or the same as the other is the service's (the same: its null says nothing of a kind).
fn finding_nothing(file: &str) -> Option<&'static str> {
    match file {
        "theaudiodb/artist-by-musicbrainz-id" => Some("theaudiodb/artist-by-an-unknown-musicbrainz-id"),
        "theaudiodb/artist-search" => Some("theaudiodb/artist-search-finding-nothing"),
        _ => None,
    }
}

/// A page's parts Cratarr reads as JSON, by name: Bandcamp's album data (its `data-tralbum` attribute, HTML-escaped) and the
/// page's own description (schema.org's, its ld+json script). Only the parts the page has.
fn page_parts(page: &str) -> Vec<(&'static str, Value)> {
    let tralbum = page.split_once("data-tralbum=\"").and_then(|(_, rest)| rest.split_once('"')).map(|(raw, _)| {
        raw.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
    });
    let described = page
        .split_once("application/ld+json")
        .and_then(|(_, rest)| rest.split_once('>'))
        .and_then(|(_, rest)| rest.split_once("</script>"))
        .map(|(json, _)| json.to_string());
    [("data-tralbum", tralbum), ("ld+json", described)]
        .into_iter()
        .filter_map(|(name, text)| Some((name, serde_json::from_str(&text?).ok()?)))
        .collect()
}

/// Where a stand-in's answer to `asked` (`status`, `body` in `Answer`'s form) is unlike the service's recorded answer to its form
/// of question: its status, then its body's shape (an empty body read as none: null; a page's by the parts it has), each place
/// said with the question. None where no recording shows the question, or the answer is a picture.
pub fn unlike_answer(asked: &Asked, status: u16, body: &str) -> Vec<String> {
    let Some(file) = form_of(asked, status) else { return Vec::new() };
    let page = std::path::Path::new(FIXTURES).join(format!("{file}.html"));
    if !page.exists() && !std::path::Path::new(FIXTURES).join(format!("{file}.json")).exists() {
        return Vec::new();
    }
    let body = match body.split_once('\n') {
        Some((line, rest)) if line.get(..12).is_some_and(|h| h.eq_ignore_ascii_case("retry-after:")) => rest,
        _ => body,
    };
    let (real_status, real_body) = answered(file);
    let mut out = Vec::new();
    if real_status != status {
        out.push(format!("status {status} sent, {real_status} recorded"));
    }
    let said = |out: Vec<String>| out.into_iter().map(|d| format!("{} {}?{} ({file}): {d}", asked.source, asked.path, asked.query)).collect();
    if page.exists() {
        let real = page_parts(&real_body);
        for (name, made) in page_parts(body) {
            let recorded = real.iter().find(|(n, _)| *n == name).map(|(_, v)| v).unwrap_or_else(|| panic!("{file}.html: its {name}"));
            out.extend(unlike(&made, recorded).into_iter().map(|d| format!("the page's {name}{d}")));
        }
        return said(out);
    }
    let made = if body.trim().is_empty() {
        Value::Null
    } else {
        match serde_json::from_str(body) {
            Ok(v) => v,
            Err(_) => return out,
        }
    };
    let shape = unlike(&made, &recorded(file));
    if !shape.is_empty() && !finding_nothing(file).is_some_and(|nothing| made == recorded(nothing)) {
        out.extend(shape.into_iter().map(|d| if d.starts_with(':') { format!("the answer{d}") } else { d }));
    }
    said(out)
}

/// MusicBrainz's own answer where it has nothing for `asked`, as recorded: a search's empty list (200), else its not-found (404).
pub fn nothing(asked: &Asked) -> (u16, String) {
    match form_of(asked, 404) {
        Some(file) if file.ends_with("-finding-nothing") => answered(file),
        _ => answered("musicbrainz/release-not-found"),
    }
}

/// Where `made` is not shaped as `real`: each place's path and what differs; none where it is.
pub fn unlike(made: &Value, real: &Value) -> Vec<String> {
    let mut out = Vec::new();
    differ(made, real, "", &mut out);
    out
}

/// The JSON kind of `v`, as the differences say it.
fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// The maps an answer keys by an id (Wikidata's entities, Commons' pages), by where they are: another id's entry is read beside the
/// recorded entries, value by value.
const KEYED: &[&str] = &[".entities", ".query.pages"];

fn differ(made: &Value, real: &Value, at: &str, out: &mut Vec<String>) {
    match (made, real) {
        // A field recorded as null says nothing of its kind; one sent as null where a plain value was recorded, the service's null.
        (_, Value::Null) | (Value::Null, Value::String(_) | Value::Number(_) | Value::Bool(_)) => {}
        (Value::Object(m), Value::Object(r)) if KEYED.contains(&at) => {
            let here = format!("{at}.<id>");
            for value in m.values() {
                if let Some(first) = r.values().next()
                    && r.values().all(|recorded| !unlike(value, recorded).is_empty())
                {
                    differ(value, first, &here, out);
                }
            }
        }
        (Value::Object(m), Value::Object(r)) => {
            for (key, value) in m {
                match r.get(key) {
                    Some(recorded) => differ(value, recorded, &format!("{at}.{key}"), out),
                    None => out.push(format!("{at}.{key}: sent, never in the recording")),
                }
            }
        }
        (Value::Array(m), Value::Array(r)) => {
            for (i, item) in m.iter().enumerate() {
                let here = format!("{at}[{i}]");
                if r.is_empty() {
                    out.push(format!("{here}: the recording's list is empty"));
                } else if r.iter().all(|recorded| !unlike(item, recorded).is_empty()) {
                    let mut first = Vec::new();
                    differ(item, &r[0], &here, &mut first);
                    out.extend(first);
                }
            }
        }
        (m, r) if kind(m) == kind(r) => {}
        (m, r) => out.push(format!("{at}: {} sent, {} recorded", kind(m), kind(r))),
    }
}

#[test]
fn a_field_the_recording_lacks_or_of_another_kind_is_unlike_it() {
    let real = serde_json::json!({ "id": 7, "images": [{ "types": ["Front"], "front": true }] });
    assert!(unlike(&serde_json::json!({ "images": [{ "front": false }] }), &real).is_empty(), "fewer fields, the same kinds");
    assert_eq!(unlike(&serde_json::json!({ "id": "7" }), &real), [".id: a string sent, a number recorded"]);
    assert_eq!(unlike(&serde_json::json!({ "images": [{ "back": true }] }), &real), [".images[0].back: sent, never in the recording"]);
}

#[test]
fn a_recorded_null_says_nothing_of_its_kind() {
    let real = serde_json::json!({ "aliases": [{ "name": "Porti", "type": null }] });
    assert!(unlike(&serde_json::json!({ "aliases": [{ "name": "PH", "type": "Search hint" }] }), &real).is_empty(), "a string where null was recorded");
}

#[test]
fn a_null_sent_for_a_plain_value_is_the_services_own_but_never_for_a_list_or_an_object() {
    let real = serde_json::json!({ "artists": [{ "strBiography": "A band", "intFormedYear": 1991, "relations": [], "life-span": {} }] });
    assert!(unlike(&serde_json::json!({ "artists": [{ "strBiography": null, "intFormedYear": null }] }), &real).is_empty());
    assert_eq!(unlike(&serde_json::json!({ "artists": [{ "relations": null, "life-span": null }] }), &real), [
        ".artists[0].life-span: null sent, an object recorded",
        ".artists[0].relations: null sent, a list recorded",
    ]);
}

#[test]
fn an_id_keyed_map_is_read_value_by_value() {
    let real = serde_json::json!({ "entities": { "Q191352": { "id": "Q191352", "labels": {} } }, "query": { "pages": { "4711": { "title": "File:a.jpg" } } } });
    let made = serde_json::json!({ "entities": { "Q361": { "id": "Q361" } }, "query": { "pages": { "1": { "title": "File:b.jpg" } } } });
    assert!(unlike(&made, &real).is_empty(), "another id's entity and page, shaped as the recorded ones");
    assert_eq!(unlike(&serde_json::json!({ "entities": { "Q361": { "id": 361 } } }), &real), [".entities.<id>.id: a number sent, a string recorded"]);
}

#[cfg(test)]
fn ask(source: &'static str, path: &str, query: &str) -> Asked {
    Asked { source, method: "GET".into(), host: String::new(), path: path.into(), query: query.into(), body: String::new(), authorization: None, scope: None, job: false }
}

#[test]
fn a_question_is_read_beside_the_recording_of_its_form() {
    let artist = "/ws/2/artist/8f6bd1e4-fbe1-4f50-aa9b-94c450ec0f11";
    assert_eq!(form_of(&ask("musicbrainz", artist, "inc=url-rels&fmt=json"), 200), Some("musicbrainz/artist-inc-url-rels"));
    assert_eq!(form_of(&ask("musicbrainz", artist, "fmt=json"), 200), Some("musicbrainz/artist"));
    assert_eq!(form_of(&ask("musicbrainz", artist, "inc=artist-rels+url-rels&fmt=json"), 200), None, "a form not recorded");
    assert_eq!(form_of(&ask("musicbrainz", "/ws/2/release-group", "artist=x&type=album%7Cep&inc=genres%2Burl-rels&fmt=json"), 200), Some("musicbrainz/release-groups-of-an-artist"));
    assert_eq!(form_of(&ask("musicbrainz", "/ws/2/artist", "query=artist%3A%22a%22&fmt=json&limit=3"), 404), Some("musicbrainz/artist-search-finding-nothing"));
    assert_eq!(form_of(&ask("discogs", "/releases/1", ""), 200), None, "a keyed service's");
}

#[test]
fn a_service_failing_has_no_recording_to_be_held_to() {
    // A test's stand-in failing on purpose (a 500: the service not answering) is an outage, never the service's nothing.
    let search = ask("musicbrainz", "/ws/2/artist", "query=artist%3A%22a%22&fmt=json&limit=3");
    assert_eq!(form_of(&search, 500), None, "a search failing is no search finding nothing");
    assert_eq!(form_of(&ask("musicbrainz", "/ws/2/artist/a1", "fmt=json"), 500), None, "a lookup failing");
    assert!(unlike_answer(&search, 500, "{}").is_empty());
}

#[test]
fn an_answer_unlike_its_recording_says_where() {
    let lookup = ask("musicbrainz", "/ws/2/artist/a1", "fmt=json");
    assert_eq!(unlike_answer(&lookup, 200, r#"{"id":"a1","name":"A","relations":[]}"#), ["musicbrainz /ws/2/artist/a1?fmt=json (musicbrainz/artist): .relations: sent, never in the recording"]);
    assert_eq!(unlike_answer(&lookup, 404, ""), ["musicbrainz /ws/2/artist/a1?fmt=json (musicbrainz/release-not-found): the answer: null sent, an object recorded"]);
    let search = ask("musicbrainz", "/ws/2/artist", "query=artist%3A%22a%22&fmt=json&limit=3");
    assert_eq!(unlike_answer(&search, 404, ""), [
        "musicbrainz /ws/2/artist?query=artist%3A%22a%22&fmt=json&limit=3 (musicbrainz/artist-search-finding-nothing): status 404 sent, 200 recorded",
        "musicbrainz /ws/2/artist?query=artist%3A%22a%22&fmt=json&limit=3 (musicbrainz/artist-search-finding-nothing): the answer: null sent, an object recorded",
    ]);
    let (status, body) = nothing(&search);
    assert!(unlike_answer(&search, status, &body).is_empty(), "MusicBrainz's own nothing");
    let (status, body) = nothing(&lookup);
    assert!(unlike_answer(&lookup, status, &body).is_empty());
}

#[test]
fn a_page_is_read_by_its_parts_and_finding_nothing_by_the_services_own_answer() {
    let artist = ask("theaudiodb", "/api/v1/json/123/artist-mb.php", "i=a1");
    assert!(unlike_answer(&artist, 200, r#"{"artists":null}"#).is_empty(), "TheAudioDB's own nothing, a 200");
    assert!(unlike_answer(&artist, 200, r#"{"artists":[{"strArtist":"A","strArtistThumb":"https://example.org/a.jpg"}]}"#).is_empty());
    assert_eq!(unlike_answer(&artist, 200, r#"{"artists":[{"strArtist":7}]}"#), [
        "theaudiodb /api/v1/json/123/artist-mb.php?i=a1 (theaudiodb/artist-by-musicbrainz-id): .artists[0].strArtist: a number sent, a string recorded",
    ]);
    let album = ask("bandcamp", "/album/a", "");
    let (status, page) = answered("bandcamp/album-page");
    assert!(unlike_answer(&album, status, &page).is_empty(), "the recorded page itself");
    let fewer = r#"<html><body><script data-tralbum="{&quot;artist&quot;:&quot;A&quot;}"></script></body></html>"#;
    assert!(unlike_answer(&album, 200, fewer).is_empty(), "a page with fewer parts and fields");
    assert_eq!(unlike_answer(&album, 200, r#"<script data-tralbum="{&quot;artist&quot;:[]}"></script>"#), [
        "bandcamp /album/a? (bandcamp/album-page): the page's data-tralbum.artist: a list sent, a string recorded",
    ]);
}
