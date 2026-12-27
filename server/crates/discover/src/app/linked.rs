//! Discover's cards on Bandcamp through their artists' own accounts (LOOK-4, BC-2): a card MusicBrainz links no page of takes the one
//! its artist's linked account lists by its title (`cratarr_domain::listed_pages`). Never Bandcamp's search, never an artist by their
//! name. An artist's list here is the one their page keeps ("Not in your library"), read again a month later, by that page or a look;
//! a new artist's is their account's page, read at most once a day (BC-3).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::Result;
use cratarr_discography::discography_catalogue::CatalogueArtists;
use cratarr_domain::ids::{AlbumKey, ArtistId, served};
use cratarr_domain::listed_pages::{Titled, pages};
use cratarr_listening::app::lastfm::Progress;
use cratarr_outside::app::outside::{By, Source, Why};
use cratarr_outside::bandcamp::Bandcamp;
use cratarr_outside::bandcamp_ids::album_page;
use cratarr_records::app::records_catalogue::RecordsCatalogue;
use cratarr_store::catalogue::Catalogue;
use cratarr_store::userdata::UserData;

use crate::bandcamp_found::UserDataBandcampFound;

use super::discover::{ArtistAsked, BegunFor, Link, Suggestion, is_listen_link, read_linked};

/// How many artists' lists a look reads, those of the best cards first; the rest have their turn in the next ones.
const LISTS_PER_LOOK: usize = 25;

/// A card with no page yet: its place in the look, and what names its artist: the artists here it credits, their MusicBrainz id, the
/// account of one new to the library.
struct Open {
    place: usize,
    here: Vec<String>,
    mbid: Option<String>,
    account: Option<String>,
}

/// An artist linked to an account on Bandcamp, and the places of their cards with no page yet.
struct Linked {
    account: Account,
    cards: Vec<usize>,
}

#[derive(Clone)]
pub(super) enum Account {
    /// An artist's here, and when their list was last read.
    Here(Arc<ArtistAsked>, Option<i64>),
    /// A new artist's, by its page as MusicBrainz links it.
    New(String),
}

/// An account's albums, each its title and its page.
pub(super) type List = Vec<(String, String)>;

/// Each card with no page on Bandcamp given the one its artist's linked account lists by its title. How many it gave.
pub(super) async fn paged(cards: &mut [Suggestion], cat: &Arc<Catalogue>, told: Option<&BegunFor>, progress: &Progress, by: &By) -> Result<usize> {
    let open = cards.iter().enumerate().filter(|(_, s)| s.bandcamp.is_none());
    let open: Vec<Open> = open.map(|(place, s)| Open { place, here: s.credited.iter().filter_map(|a| a.id.clone()).collect(), mbid: s.artist_mbid.clone(), account: s.artist_bandcamp.clone() }).collect();
    let c = cat.clone();
    let linked = cratarr_core::run::spawn_blocking(move || linked_of(&c, &open)).await??;
    let mut read = 0;
    for l in &linked {
        // By night no list is read, only those kept are looked in (BC-1).
        if by.why() == Why::Background || read == LISTS_PER_LOOK || by.outside().turn(Source::Bandcamp).paused_until().is_some() {
            break;
        }
        progress("Reading artists' Bandcamp pages", read as u64, None);
        match &l.account {
            Account::Here(artist, read_at) => read += usize::from(read_linked(cat, told, artist, *read_at, by.clone()).await),
            Account::New(page) if Bandcamp::listed_today(page, by).is_none() => {
                read += 1;
                if let Err(e) = Bandcamp::get().account_albums(page, by.clone()).await {
                    tracing::info!(target: "discover", "a new artist's Bandcamp page not read: {e:#}");
                }
            }
            Account::New(_) => {}
        }
    }
    let (c, asker, accounts) = (cat.clone(), by.clone(), linked.iter().map(|l| l.account.clone()).collect::<Vec<_>>());
    let lists = cratarr_core::run::spawn_blocking(move || accounts.iter().map(|a| listed(&c, &asker, a)).collect::<Result<Vec<List>>>()).await??;
    let gave: Vec<usize> = linked.iter().zip(lists).flat_map(|(l, list)| give(cards, &l.cards, &list)).collect();
    if let Some(told) = told {
        remember(told.userdata.clone(), cards, &gave).await?;
    }
    tracing::info!(target: "discover", linked = linked.len(), read, gave = gave.len(), "pages for cards from their artists' Bandcamp accounts");
    Ok(gave.len())
}

/// The pages the cards at `gave` took by their titles, kept by their release groups: beside one such a page is a guess, for whoever
/// opens or wants the record (BC-2, `bandcamp_guessed`). A card with no release group is known by its page alone.
async fn remember(userdata: Arc<UserData>, cards: &[Suggestion], gave: &[usize]) -> Result<()> {
    let page = |card: &Suggestion| Some((AlbumKey::group(card.release_group.as_deref()?), album_page(card.bandcamp.as_deref()?)?));
    let found: Vec<(AlbumKey, String)> = gave.iter().filter_map(|i| page(&cards[*i])).collect();
    if found.is_empty() {
        return Ok(());
    }
    let at = cratarr_core::app::moment::now_secs();
    cratarr_core::run::spawn_blocking(move || {
        let ud = &userdata;
        ud.file().write_blocking(|tx| found.iter().try_for_each(|(album, page)| ud.set_bandcamp_found(tx, album, at, Some(page))))
    })
    .await?
}

/// The linked artists of these cards, in the cards' order, each once: by the ids a card credits, else its artist's MusicBrainz id, else
/// the account of an artist new to the library. Blocking.
fn linked_of(cat: &Catalogue, open: &[Open]) -> Result<Vec<Linked>> {
    let mut linked: Vec<Linked> = Vec::new();
    // Each artist looked at, by their id here or their account's page: their place in `linked`, none where they have no account.
    let mut places: HashMap<String, Option<usize>> = HashMap::new();
    for card in open {
        let mut artists = card.here.clone();
        if let Some(mbid) = card.mbid.as_deref().filter(|_| artists.is_empty()) {
            artists.extend(cat.library_artist_of(Some(mbid), "")?.map(served::artist));
        }
        if artists.is_empty() {
            artists.extend(card.account.clone());
        }
        for artist in artists {
            let place = match places.get(&artist) {
                Some(place) => *place,
                None => {
                    let place = account_of(cat, &artist)?.map(|account| {
                        linked.push(Linked { account, cards: Vec::new() });
                        linked.len() - 1
                    });
                    places.insert(artist, place);
                    place
                }
            };
            if let Some(place) = place {
                linked[place].cards.push(card.place);
            }
        }
    }
    Ok(linked)
}

/// The account of an artist here (`ar-<n>`), where they are linked to one; of any other, the page given. Blocking.
pub(super) fn account_of(cat: &Catalogue, artist: &str) -> Result<Option<Account>> {
    let Some(id) = served::artist_number(artist) else { return Ok(Some(Account::New(artist.to_string()))) };
    let Some((name, refs)) = cat.artist_known(ArtistId::from_raw(id))? else { return Ok(None) };
    let read_at = refs.iter().filter(|(r, _)| r.source == "bandcamp" && r.kind == "artist").find_map(|(_, row)| row.read_at);
    let asked = ArtistAsked::of(id, name, refs);
    Ok((!asked.ids_at("bandcamp").is_empty()).then(|| Account::Here(Arc::new(asked), read_at)))
}

/// An account's albums as kept: an artist's here with their rows, a new one's as its page listed them today. Blocking.
pub(super) fn listed(cat: &Catalogue, by: &By, account: &Account) -> Result<List> {
    Ok(match account {
        Account::Here(artist, _) => {
            let rows = cat.artist_rows(ArtistId::from_raw(artist.id))?.into_iter().filter(|r| r.reference.source == "bandcamp");
            rows.map(|r| (r.title, r.reference.value)).collect()
        }
        Account::New(page) => Bandcamp::listed_today(page, by).unwrap_or_default().into_iter().map(|a| (a.title, a.page)).collect(),
    })
}

/// The pages of one account's `list` given to its artist's cards at `places`, but those another card has already; which cards. Pure.
fn give(cards: &mut [Suggestion], places: &[usize], list: &List) -> Vec<usize> {
    let had: HashSet<&str> = cards.iter().filter_map(|s| s.bandcamp.as_deref()).collect();
    let free: Vec<&(String, String)> = list.iter().filter(|(_, page)| !had.contains(page.as_str())).collect();
    let open: Vec<usize> = places.iter().copied().filter(|i| cards[*i].bandcamp.is_none()).collect();
    let records: Vec<Titled> = open.iter().map(|i| Titled { title: &cards[*i].album, kind: cards[*i].kind.as_deref() }).collect();
    let titles: Vec<&str> = free.iter().map(|(title, _)| title.as_str()).collect();
    let found: Vec<(usize, String)> = open.iter().zip(pages(&records, &titles)).filter_map(|(i, page)| Some((*i, free[page?].1.clone()))).collect();
    for (i, page) in &found {
        let links = &mut cards[*i].links;
        let at = links.iter().position(is_listen_link).unwrap_or(links.len());
        links.insert(at, Link { name: "Bandcamp".into(), url: page.clone() });
        cards[*i].bandcamp = Some(page.clone());
    }
    found.into_iter().map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue::identity::Ref;
    use cratarr_core::app::reach::stand_ins::Asked;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueReferences};
    use cratarr_outside::app::fake::Fake;
    use cratarr_outside::app::outside::Source;
    use std::time::Duration;

    /// Accounts on Bandcamp, each its host and the albums its home page lists: anything else is not there, MusicBrainz's links too.
    fn accounts(all: Vec<(String, Vec<&'static str>)>) -> Arc<Fake> {
        Fake::new(Arc::new(move |a: &Asked| {
            let account = all.iter().find(|(host, _)| a.host == *host && a.path == "/");
            Some(account.map_or((404, String::new()), |(_, titles)| {
                let items: String = titles.iter().map(|t| format!("<li><a href=\"/album/{}\"><p class=\"title\">{t}</p></a></li>", t.to_lowercase().replace(' ', "-"))).collect();
                (200, format!("<ol id=\"music-grid\">{items}</ol>"))
            }))
        }))
    }

    /// An artist here, linked to `account` where one is given: their id as served.
    fn artist(cat: &Catalogue, name: &str, account: Option<&str>) -> String {
        let id = served::artist(cat.file().write_blocking(|tx| cat.artist_for(tx, name)).unwrap());
        if let Some(host) = account {
            let page = Ref::new("bandcamp", "artist", &format!("https://{host}"));
            assert!(cat.file().write_blocking(|tx| cat.set_reference(tx, &id, &page, "link")).unwrap());
        }
        id
    }

    /// A card of `album` with no page yet, by the artist here with `id`, or by one new to the library with an account at `new`.
    fn card(album: &str, id: Option<&str>, new: Option<&str>) -> Suggestion {
        let credited: Vec<_> = id.map(|id| serde_json::json!({ "mbid": format!("of {id}"), "id": id, "name": "An Artist" })).into_iter().collect();
        serde_json::from_value(serde_json::json!({
            "key": AlbumKey::of(None, id.or(new).unwrap_or("nobody"), album).as_str(), "album": album, "artist": "An Artist", "artist_key": "an artist", "kind": "Album",
            "links": [{ "name": "Last.fm", "url": "https://www.last.fm" }, { "name": "Search YouTube", "url": "https://www.youtube.com/results" }], "new_artist": new.is_some(), "why": [],
            "credited": credited, "artist_bandcamp": new.map(|host| format!("https://{host}")),
        }))
        .unwrap()
    }

    /// The cards' pages after a look at `cat`'s artists, and how many it says it gave.
    async fn look(cat: &Arc<Catalogue>, by: &By, cards: &[Suggestion]) -> (Vec<Option<String>>, usize) {
        let mut cards = cards.to_vec();
        let gave = paged(&mut cards, cat, None, &|_, _, _| {}, by).await.unwrap();
        for c in cards.iter().filter(|c| c.bandcamp.is_some()) {
            let links: Vec<&str> = c.links.iter().map(|l| l.name.as_str()).collect();
            assert_eq!(links, ["Last.fm", "Bandcamp", "Search YouTube"], "{}: linked too", c.album);
        }
        (cards.into_iter().map(|c| c.bandcamp).collect(), gave)
    }

    /// LOOK-4: a card takes its page from its artist's linked account by its title, an artist's here or a new one's; none is taken where
    /// the account lists no such title, nor for an artist with no account linked, of whom nothing is asked. A second look asks nothing
    /// again. Never Bandcamp's search.
    #[tokio::test(start_paused = true)]
    async fn a_card_takes_the_page_its_artists_account_lists() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let fake = accounts(vec![("kitetheory.bandcamp.com".into(), vec!["Night Walks", "Answered"]), ("glassharbour.bandcamp.com".into(), vec!["Slow Boat"])]);
        let by = By::faked(&fake);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let (kite, tape) = (artist(&cat, "Kite Theory", Some("kitetheory.bandcamp.com")), artist(&cat, "Tape Club", None));
        let cards = [
            card("Night Walks", Some(&kite), None),
            card("Pier", Some(&kite), None),
            card("Answered", Some(&tape), None),
            card("Slow Boat", None, Some("glassharbour.bandcamp.com")),
            card("Night Walks", None, None),
        ];
        let (night, slow) = ("https://kitetheory.bandcamp.com/album/night-walks", "https://glassharbour.bandcamp.com/album/slow-boat");
        let pages = [Some(night), None, None, Some(slow), None].map(|p| p.map(String::from)).to_vec();
        for _ in 0..2 {
            assert_eq!(look(&cat, &by, &cards).await, (pages.clone(), 2));
        }
        let asked: Vec<String> = fake.asked().into_iter().filter(|a| a.source == "bandcamp").map(|a| format!("{}{}", a.host, a.path)).collect();
        assert_eq!(asked, ["kitetheory.bandcamp.com/", "glassharbour.bandcamp.com/"], "each account once, and nothing else");
        // The page a card of theirs has already is no other card's.
        let mut had = cards.clone();
        had[1].bandcamp = Some(night.to_string());
        had[1].links.insert(1, super::super::discover::Link { name: "Bandcamp".into(), url: night.into() });
        assert_eq!(look(&cat, &by, &had).await.0[..2], [None, Some(night.to_string())]);
    }

    /// LOOK-4: a look reads so many artists' lists, the first cards' first; the next look reads the rest. None while Bandcamp's turn
    /// holds.
    #[tokio::test(start_paused = true)]
    async fn a_look_reads_so_many_accounts() {
        let _state = cratarr_records::app::references::TestState::set().await;
        let hosts: Vec<String> = (0..LISTS_PER_LOOK + 5).map(|n| format!("artist{n}.bandcamp.com")).collect();
        let fake = accounts(hosts.iter().map(|h| (h.clone(), vec!["Night Walks"])).collect());
        let by = By::faked(&fake);
        let cat = Arc::new(Catalogue::open(None).unwrap());
        let cards: Vec<Suggestion> = hosts.iter().enumerate().map(|(n, h)| card("Night Walks", Some(&artist(&cat, &format!("Artist {n}"), Some(h))), None)).collect();
        let held = By::faked(&fake);
        held.outside().turn(Source::Bandcamp).hold_for(Duration::from_secs(3600));
        assert_eq!((look(&cat, &held, &cards).await.1, fake.count("bandcamp")), (0, 0), "nothing asked while its turn holds");
        assert_eq!(look(&cat, &by, &cards).await.1, LISTS_PER_LOOK);
        assert_eq!(fake.count("bandcamp"), LISTS_PER_LOOK);
        assert_eq!(look(&cat, &by, &cards).await.1, cards.len());
    }
}
