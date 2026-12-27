//! One search, structured (decision 0072): a query read one way, on the server as in the browser (web/src/lib/core/search.ts,
//! both held to web/tests/fixtures/search-words.json), and answered by kind, deep, in one shape (`app::search`).
//!
//! A query's words: Unicode NFKD (a full-width letter, a ligature, a Roman numeral made plain), combining marks dropped
//! (as the library's FTS tables' `remove_diacritics 2`), case folded, everything but letters and digits a space between
//! words. No operators: quotes and FTS syntax are words like any other.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use cratarr_rules::matcher;
use cratarr_rules::matcher::aliases;
// The order results come in, the rules crate's: a device with no Cratarr to ask finds in the same one (`index::find`).
use cratarr_rules::matcher::rank;

/// The words of a query, as every search reads them (the rules crate's `matcher::words`, 0.12).
pub fn words(q: &str) -> Vec<String> {
    matcher::words(q)
}

/// The words an outside source is asked for: as [`words`] reads them, but initials written with points are the one word a source keeps
/// them as ("R.E.M." is "rem"), where letter by letter they find anything.
pub fn asked(q: &str) -> Vec<String> {
    let initials = |w: &str| {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        let parts: Vec<&str> = bare.split('.').collect();
        parts.iter().all(|p| p.chars().count() == 1 && p.chars().all(char::is_alphabetic)).then(|| parts.concat())
    };
    q.split_whitespace().flat_map(|w| words(&initials(w).unwrap_or_else(|| w.to_string()))).collect()
}

/// How an album an outside source found stands for a query's words, by its artist and title together, the higher the better: one that
/// holds every word (1 and up, the closer the higher, as [`rank`] has it, its artist or its title first), else the part of the words it
/// holds. One that holds none is a source's match inside what its answer doesn't show (a catalogue number, a credit).
pub fn standing(artist: &str, title: &str, words: &[String]) -> f32 {
    let ways = [format!("{artist} {title}"), format!("{title} {artist}")];
    if let Some(whole) = ways.iter().filter(|w| typos(w, words).is_some()).map(|w| rank(w, words, 0, 1)).reduce(f32::max) {
        return 1.0 + whole;
    }
    let have = self::words(&ways[0]);
    words.iter().filter(|w| have.iter().any(|h| matcher::meet(w, h).is_some())).count() as f32 / words.len().max(1) as f32
}

/// How many of a query's words an album's artist and title hold together: every one where [`standing`] has it so.
pub fn words_held(artist: &str, title: &str, words: &[String]) -> usize {
    (standing(artist, title, words).min(1.0) * words.len() as f32).round() as usize
}

/// The query with the points inside its words left out ("r.e.m. live" is "rem live"), where it has any: a source that keeps the points
/// apart reads another word in each letter.
pub fn run_together(q: &str) -> Option<String> {
    let bare = |w: &str| w.trim_matches('.').replace('.', "");
    let pointed = |w: &&str| w.trim_matches('.').contains('.') && bare(w).chars().all(char::is_alphabetic);
    q.split_whitespace().any(|w| pointed(&w)).then(|| q.split_whitespace().map(|w| if pointed(&w) { bare(w) } else { w.to_string() }).collect::<Vec<_>>().join(" "))
}

/// How a query's words may be split between an artist and a title, the likeliest first: one word of artist before the title, one after
/// it, two before, two after; four ways at most, and none for a word alone.
pub fn splits(words: &[String]) -> Vec<(String, String)> {
    let parts = |artist: &[String], title: &[String]| (artist.join(" "), title.join(" "));
    (1..words.len()).flat_map(|n| [parts(&words[..n], &words[n..]), parts(&words[words.len() - n..], &words[..words.len() - n])]).take(4).collect()
}

/// How many of a source's rows (each its artist and title) hold every word of a query, and the place of the first that does, from 1 in
/// the source's own order: what the log says of a search, which never says its words.
pub fn whole_among<'a>(rows: impl Iterator<Item = (&'a str, &'a str)>, words: &[String]) -> (usize, Option<usize>) {
    let at: Vec<usize> = rows.enumerate().filter(|(_, (artist, title))| standing(artist, title, words) >= 1.0).map(|(i, _)| i + 1).collect();
    (at.len(), at.first().copied())
}

/// `rows` with the best for a query first ([`standing`], each row's artist and title by `names`), those that stand alike as they came.
pub fn best_first<T>(rows: Vec<T>, words: &[String], names: impl Fn(&T) -> (&str, &str)) -> Vec<T> {
    let stand = |r: &T| {
        let (artist, title) = names(r);
        standing(artist, title, words)
    };
    let mut all: Vec<(f32, T)> = rows.into_iter().map(|r| (stand(&r), r)).collect();
    all.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    all.into_iter().map(|(_, r)| r).collect()
}

/// Whether a text holds every word, each as a word or a word's start, or with the typos it may have (0.9.7, `typos`),
/// read as the query is (for what the FTS tables do not hold: playlists' and crates' names, genres); or (0.12: one
/// matcher, the owner 2026-10-30) whether the rules crate's matcher finds it at all: separators don't count ("hiphop"
/// finds Hip Hop), aliases, trigrams for what is alike beyond the typos (`matcher::score`, its floor keeping nonsense
/// out).
pub fn matches(text: &str, words: &[String]) -> bool {
    !words.is_empty() && (typos(text, words).is_some() || matcher::score(&words.join(" "), text).is_some())
}

/// Whether a name or one of its aliases holds the words (0.12: one matcher, genre aliases): as
/// `matches` for its name, and the matcher's for the name with its aliases ("dnb" finds Drum and Bass, `How::Alias`).
pub fn matches_name(name: &matcher::Name, words: &[String]) -> bool {
    matches(&name.text, words) || (!name.aliases.is_empty() && !words.is_empty() && matcher::score_name(&words.join(" "), name).is_some())
}

/// Where a name found by one of its aliases ranks (`rank_name`): above every start and every name holding the words
/// as whole words, below the name itself.
const ALIAS_RANK: f32 = 4.9;

/// `rank` for a name with its aliases (0.12: one matcher, genre aliases): by its own name as `rank`
/// has it; a name all of one of its aliases (`How::Alias`) at `ALIAS_RANK`, as the matcher puts an alias right after
/// the name itself; an alias begun or alike as the matcher's trigrams rank (from 0.5, by its score).
pub fn rank_name(name: &matcher::Name, words: &[String], at: usize, of: usize) -> f32 {
    let r = rank(&name.text, words, at, of);
    if name.aliases.is_empty() || r >= ALIAS_RANK {
        return r;
    }
    let order = 0.09 * (1.0 - at as f32 / of.max(1) as f32);
    match matcher::score_name(&words.join(" "), name) {
        Some((_, matcher::How::Alias)) => r.max(ALIAS_RANK + order),
        Some((s, _)) => r.max(0.5 + 0.4 * s + order),
        None => r,
    }
}

/// The other names genres go by (0.12: one matcher, genre aliases): the rules crate's hand-kept list
/// (`aliases::GENRES`; the owner, 2026-10-30: no reading of MusicBrainz's website, the list extended when a gap is
/// found). Each genre asked keeps its aliases here; only the library's genres are asked (by search, the words' kinds
/// and the page).
#[derive(Default)]
pub struct GenreAliases {
    of: HashMap<String, Arc<[String]>>,
}

impl GenreAliases {
    /// A genre's aliases, by the genre as written in the library; none for a genre in no group.
    pub fn of(&mut self, genre: &str) -> Arc<[String]> {
        if let Some(a) = self.of.get(genre) {
            return a.clone();
        }
        let a: Arc<[String]> = aliases::genre(genre).into();
        self.of.insert(genre.to_string(), a.clone());
        a
    }

    /// A genre as the matcher takes it: its name with its aliases.
    pub fn name(&mut self, genre: &str) -> matcher::Name {
        matcher::Name { text: genre.to_string(), aliases: self.of(genre).to_vec() }
    }

    /// The library's genres (`genres`, as written there) with their aliases, those with none left out: what the page's
    /// matcher is given (`GET /api/genres/aliases`).
    pub fn library<'a>(&mut self, genres: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        for g in genres {
            let a = self.of(g);
            if !a.is_empty() {
                out.insert(g.to_string(), a.to_vec());
            }
        }
        out
    }
}

/// The server's genre aliases, each library genre's worked out once.
static GENRE_ALIASES: Mutex<Option<GenreAliases>> = Mutex::new(None);

fn genre_aliases<T>(f: impl FnOnce(&mut GenreAliases) -> T) -> T {
    let mut g = GENRE_ALIASES.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(GenreAliases::default))
}

/// A genre of the library as the matcher takes it (0.12): its name with the other names it goes by.
pub fn genre_name(genre: &str) -> matcher::Name {
    genre_aliases(|g| g.name(genre))
}

/// Genres of the library with their aliases, those with none left out (`GenreAliases::library`).
pub fn library_genre_aliases<'a>(genres: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, Vec<String>> {
    genre_aliases(|g| g.library(genres))
}

/// How many typos a query's word may have (0.9.7, the owner: "make it great"; Meilisearch's measure): none under five
/// letters, one from five, two from nine; none in a word with a figure (a year, a catalogue number). The rules crate's
/// (0.12), as the web's lib/core/search.ts (the shared examples, web/tests/fixtures/search-typos.json).
pub fn typo_budget(w: &str) -> usize {
    matcher::typo_budget(w)
}

/// How a query's word meets a text's word (the rules crate's `matcher::meet`): whole or as its start, no typos; else,
/// within its typos and its first letter right, the word or its start with that many; none where it does not.
pub fn meet(w: &str, h: &str) -> Option<usize> {
    matcher::meet(w, h)
}

/// The typos a text needs to hold every word (the rules crate's `matcher::typos`): each word by its best meeting with
/// the text's words, or (0.12) the words run together meeting the text's letters from one of its words on; none where
/// neither meets.
pub fn typos(text: &str, words: &[String]) -> Option<usize> {
    matcher::typos(text, words)
}

/// Every index term a query's word meets with typos (`meet`), the fewest first, at most `TYPO_TERMS`: what the FTS
/// query adds for it (`fts_with`). `terms` are the index's terms beginning with the word's first letter.
///
/// The library's FTS tables hold words, so through them a word is found as a word, a word's start or one of its typo
/// terms only; separators and trigram likeness (a query "hiphop" for an artist "Hip Hop Orchestra", "lofi" for an album
/// "Lo-Fi Beats", "xadiohead" for Radiohead) come from the trigram tables beside them (0.12: one matcher, search in
/// general; `trigram_query`), by the names' own letters: artists' and albums' names, tracks' titles. What is still
/// missing there: a track found by its artist's or album's name spelled otherwise (the trigram tables hold titles
/// only), and aliases (a genre's are matched in memory with the genres' names, `matches_name` with `genre_name`, 0.12;
/// the library's other names have none).
pub fn typo_terms<'a>(w: &str, terms: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    if typo_budget(w) == 0 {
        return Vec::new();
    }
    let mut found: Vec<(usize, &str)> = terms.into_iter().filter(|t| !t.starts_with(w)).filter_map(|t| Some((meet(w, t)?, t))).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    found.into_iter().take(TYPO_TERMS).map(|(_, t)| t.to_string()).collect()
}

/// The index terms a word may stand for with typos, at most.
pub const TYPO_TERMS: usize = 24;

/// The query for the library's trigram tables (0.12: one matcher, search in general): every trigram of the words'
/// letters run together (`matcher::letters` of the query, as the tables hold each name's), any of them, so a name is a
/// candidate however it is spelled or spaced and with typos ("radiohed" shares five of its six with Radiohead), the
/// tables' bm25 putting those sharing more, and rarer, first; the matcher judges them. None under three letters: a
/// trigram table finds nothing shorter.
pub fn trigram_query(words: &[String]) -> Option<String> {
    let letters: Vec<char> = words.concat().chars().collect();
    if letters.len() < 3 {
        return None;
    }
    let mut grams: Vec<String> = Vec::new();
    for t in letters.windows(3) {
        let g: String = t.iter().collect();
        if !grams.contains(&g) {
            grams.push(g);
        }
    }
    Some(grams.iter().map(|g| format!("\"{g}\"")).collect::<Vec<_>>().join(" OR "))
}

/// The FTS5 query for these words with their typos (`typo_terms`, by word): every word, as a word, a word's start or
/// one of its terms with typos.
pub fn fts_with(words: &[String], typo: &[Vec<String>]) -> Option<String> {
    (!words.is_empty()).then(|| {
        words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let more: String = typo.get(i).into_iter().flatten().filter(|t| !t.contains('"')).map(|t| format!(" OR \"{t}\"")).collect();
                format!("(\"{w}\" OR \"{w}\"*{more})")
            })
            .collect::<Vec<_>>()
            .join(" AND ")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
        use cratarr_rules::{matcher::closeness, matcher::rank};

    #[derive(serde::Deserialize)]
    struct TypoExample {
        q: String,
        text: String,
        typos: Option<usize>,
    }

    #[test]
    fn typos_are_allowed_as_the_pages_allow_them() {
        // The examples the web's lib/core/search.ts is held to as well.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../web/tests/fixtures/search-typos.json");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("the shared examples ({}): {e}; run with the repository mounted", path.display()));
        let examples: Vec<TypoExample> = serde_json::from_str(&text).unwrap();
        assert!(examples.len() >= 10);
        for e in examples {
            assert_eq!(typos(&e.text, &words(&e.q)), e.typos, "{:?} in {:?}", e.q, e.text);
        }
    }

    #[test]
    fn a_word_with_typos_adds_its_terms_to_the_index_query() {
        let w = words("radiohed");
        let terms = typo_terms(&w[0], ["radiohead", "radio", "rainbows", "radiohed"]);
        assert_eq!(terms, ["radiohead"], "its typos only; begun already, it is found as a start");
        assert_eq!(fts_with(&w, &[terms]).as_deref(), Some("(\"radiohed\" OR \"radiohed\"* OR \"radiohead\")"));
        assert!(typo_terms("ros", ["rose"]).is_empty(), "no typos in a short word");
        let with = rank("Radiohead", &w, 0, 1);
        assert!(with > 1.0 && with < rank("Radiohed", &w, 0, 1) && with > rank("Thom Yorke", &w, 0, 1), "below a direct hit, above a deep one");
        assert!(rank("Kraftwerk", &words("kraftwrek"), 0, 1) > rank("Kraftwerk", &words("kraftwrekk"), 0, 1), "fewer typos first");
    }

    #[derive(serde::Deserialize)]
    struct Example {
        q: String,
        words: Vec<String>,
    }

    #[test]
    fn a_query_is_read_as_the_pages_read_it() {
        // The examples the web's lib/core/search.ts is held to as well (decision 0072).
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../web/tests/fixtures/search-words.json");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("the shared examples ({}): {e}; run with the repository mounted", path.display()));
        let examples: Vec<Example> = serde_json::from_str(&text).unwrap();
        assert!(examples.len() >= 10);
        for e in examples {
            assert_eq!(words(&e.q), e.words, "{:?}", e.q);
        }
    }

    #[test]
    fn the_fts_query_wants_every_word_whole_or_begun_and_nothing_else() {
        assert_eq!(fts_with(&words("Björk Post"), &[]).as_deref(), Some("(\"bjork\" OR \"bjork\"*) AND (\"post\" OR \"post\"*)"));
        assert_eq!(fts_with(&words("\" *"), &[]), None);
    }

    #[test]
    fn the_trigram_query_asks_for_any_trigram_of_the_letters_run_together() {
        // 0.12: separators don't count ("Hip-Hop" is hiphop), each trigram once, nothing under three letters.
        assert_eq!(trigram_query(&words("Hip-Hop")).as_deref(), Some("\"hip\" OR \"iph\" OR \"pho\" OR \"hop\""));
        assert_eq!(trigram_query(&words("lo fi")).as_deref(), Some("\"lof\" OR \"ofi\""));
        assert_eq!(trigram_query(&words("aaaa")).as_deref(), Some("\"aaa\""));
        assert_eq!(trigram_query(&words("Björk")).as_deref(), Some("\"bjo\" OR \"jor\" OR \"ork\""));
        assert_eq!(trigram_query(&words("dub")).as_deref(), Some("\"dub\""));
        assert_eq!(trigram_query(&words("a b")), None);
        assert_eq!(trigram_query(&words("\" *")), None);
    }

    #[test]
    fn a_text_holds_the_words_as_words_or_their_starts_in_any_order() {
        assert!(matches("Sigur Rós", &words("ros sig")) && !matches("Sigur Rós", &words("rosa")));
    }

    #[test]
    fn a_genre_is_found_by_its_aliases_and_ranks_below_its_own_name() {
        // 0.12: one matcher, genre aliases (the hand-kept list).
        let mut seed = GenreAliases::default();
        let dnb = seed.name("Drum and Bass");
        let q = words("dnb");
        assert!(!matches("Drum and Bass", &q) && matches_name(&dnb, &q) && !matches_name(&dnb, &words("jazz")));
        assert_eq!(matcher::score_name("dnb", &dnb).map(|s| s.1), Some(matcher::How::Alias));
        let alias = rank_name(&dnb, &q, 0, 1);
        assert!(alias > rank("Drum and Bass Classics", &words("drum"), 0, 1) && alias < rank("DnB", &q, 0, 1), "{alias}");
        assert!(matches_name(&seed.name("R&B"), &words("rnb")));
        assert!(!matches_name(&seed.name("Dub"), &q) && seed.of("Dub").is_empty());
        assert_eq!(rank_name(&seed.name("Dub"), &words("dub"), 0, 1), rank("Dub", &words("dub"), 0, 1), "its own name as ever");
    }

    /// By the place its source gave it, up to 0.09: the first of one all of it, the second of two half.
    #[test]
    fn an_alias_ranks_by_its_place_and_one_only_begun_by_its_score() {
        let near = |got: f32, want: f32| assert!((got - want).abs() < 1e-5, "{got}, not {want}");
        let dnb = genre_name("Drum and Bass");
        near(rank_name(&dnb, &words("dnb"), 0, 1), 4.99);
        near(rank_name(&dnb, &words("dnb"), 1, 2), 4.945);
        let (score, how) = matcher::score_name("dn", &dnb).unwrap();
        assert!(how > matcher::How::Alias && score < 1.0, "{how:?} {score}");
        near(rank_name(&dnb, &words("dn"), 0, 1), 0.59 + 0.4 * score);
    }

    #[test]
    fn the_servers_genres_go_by_the_lists_aliases() {
        let aliases = vec!["Rhythm and Blues".to_string(), "RnB".to_string()];
        assert_eq!(library_genre_aliases(["R&B", "Jazz"]), BTreeMap::from([("R&B".to_string(), aliases.clone())]));
        assert_eq!(genre_name("R&B"), matcher::Name { text: "R&B".into(), aliases });
    }

    #[test]
    fn a_word_may_have_typos_by_its_length_and_none_with_a_figure() {
        assert_eq!(["rose", "radio", "radiohead", "radio1997"].map(typo_budget), [0, 1, 2, 0]);
    }

    #[test]
    fn the_page_gets_the_aliases_of_the_librarys_genres_only() {
        // `GET /api/genres/aliases`: the library's genres as written there; one in no group is left out, and a genre the
        // library lacks is never there (its aliases with it).
        let mut g = GenreAliases::default();
        let library = g.library(["Drum & Bass", "R&B", "Jazz"]);
        assert_eq!(library.keys().collect::<Vec<_>>(), ["Drum & Bass", "R&B"]);
        assert_eq!(library["Drum & Bass"], ["Drum and Bass", "Drum 'n' Bass", "DnB", "D&B"]);
        assert_eq!(library["R&B"], ["Rhythm and Blues", "RnB"]);
        assert!(!library.contains_key("Drum and Bass") && !library.contains_key("Jazz"));
        assert!(GenreAliases::default().library(["Jazz", "Shoegaze"]).is_empty(), "no genre of the list: nothing");
    }

    #[test]
    fn separators_dont_count_and_the_matcher_finds_what_typos_miss() {
        // 0.12: one matcher (the rules crate's). "hiphop" is all of Hip Hop, a direct hit; Trip Hop is not found.
        let q = words("hiphop");
        assert!(matches("Hip Hop", &q) && matches("Hip-Hop", &q) && !matches("Trip Hop", &q));
        assert_eq!(closeness("Hip Hop", &q), 3);
        assert_eq!(closeness("Hip Hop Classics", &words("hiph")), 1);
        assert!(rank("Hip Hop", &q, 0, 1) > 3.0);
        assert!(matches("Lofi", &words("lo fi")) && matches("Drum and Bass", &words("drumandbass")));
        // A wrong first letter is beyond the typos but within the trigrams: found, ranked below every typo hit and
        // above what is found through what it holds.
        let x = words("xadiohead");
        assert_eq!(typos("Radiohead", &x), None);
        assert!(matches("Radiohead", &x));
        let r = rank("Radiohead", &x, 0, 1);
        assert!(r > 0.5 && r < 1.0 && r < rank("Radiohead", &words("radiohed"), 0, 1) && r > rank("Thom Yorke", &x, 0, 1), "{r}");
    }

    /// What an outside source is asked for: initials written with points as the one word it keeps them as, anything else as it stands.
    #[test]
    fn initials_with_points_are_one_word_for_a_source() {
        for (q, asks) in [
            ("R.E.M.", "rem"),
            ("(R.E.M.) live", "rem live"),
            ("m.o.r. nlp", "mor nlp"),
            ("U.K", "uk"),
            ("a", "a"),
            ("R.2.D.2", "r 2 d 2"),
            ("St. Vincent", "st vincent"),
            ("No.1", "no 1"),
            ("Hip-Hop", "hip hop"),
            ("...", ""),
        ] {
            assert_eq!(asked(q).join(" "), asks, "{q}");
        }
    }

    /// An album found outside stands by the words its artist and title hold: every one, by the search's own order from 1 up; a part of
    /// them, that part; none, nothing.
    #[test]
    fn an_album_stands_by_the_words_it_holds() {
        let of = |q: &str| standing("Kanka", "Speakers Speak", &words(q));
        for q in ["kanka", "kanka speakers", "speakers speak", "speakers speak kanka"] {
            let whole = rank("Kanka Speakers Speak", &words(q), 0, 1).max(rank("Speakers Speak Kanka", &words(q), 0, 1));
            assert_eq!(of(q), 1.0 + whole, "{q}");
            assert!(of(q) > 1.0, "{q}");
        }
        assert_eq!([of("kanka live berlin vol"), of("rowan fell")], [0.25, 0.0]);
        let held = |q: &str| words_held("Kanka", "Speakers Speak", &words(q));
        assert_eq!([held("kanka speakers"), held("kanka speak berlin"), held("kanka live berlin"), held("rowan fell")], [2, 2, 1, 0]);
    }

    #[test]
    fn points_inside_a_word_are_left_out() {
        for (q, then) in [
            ("r.e.m. live", Some("rem live")),
            ("live r.e.m", Some("live rem")),
            ("m.o.r. vol.2", Some("mor vol.2")),
            ("live", None),
            ("Dr. Dre", None),
            ("vol.2", None),
            ("...", None),
        ] {
            assert_eq!(run_together(q).as_deref(), then, "{q}");
        }
    }

    #[test]
    fn a_querys_words_are_split_between_artist_and_title() {
        let of = |q: &str| splits(&words(q)).into_iter().map(|(artist, title)| format!("{artist}|{title}")).collect::<Vec<_>>().join(", ");
        assert_eq!(of("a"), "");
        assert_eq!(of("a b"), "a|b, b|a");
        assert_eq!(of("a b c"), "a|b c, c|a b, a b|c, b c|a");
        assert_eq!(of("a b c d"), "a|b c d, d|a b c, a b|c d, c d|a b", "four at most");
    }

    /// The rows that hold every word, counted and the first one's place, from 1; and the best first, those alike as they came.
    #[test]
    fn the_rows_that_hold_a_query_are_counted_and_put_first() {
        let rows = [("Rowan Fell", "Quiet Lanes"), ("Kanka", "Speakers"), ("Kanka", "Live"), ("Rowan Fell", "Neap")];
        let whole = |q: &str| whole_among(rows.iter().copied(), &words(q));
        assert_eq!([whole("kanka"), whole("rowan"), whole("neap"), whole("mina orr")], [(2, Some(2)), (2, Some(1)), (1, Some(4)), (0, None)]);
        assert_eq!(best_first(rows.to_vec(), &words("kanka live"), |r| *r), [rows[2], rows[1], rows[0], rows[3]]);
    }
}
