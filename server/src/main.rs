use cratarr_analyses::analysis;
use cratarr_api::{api, idempotent, mcp, serve};
use cratarr_app::{app, fixtures};
use cratarr_store::settings;
use cratarr_core::{config, diagnostics, memwatch, run};
use cratarr_runner as runner;
use cratarr_playing::snapcast;
#[cfg(test)]
use cratarr_base::source;
// The journal is the server's (`Serve.journal`): only the tests' harnesses open one of their own by its module.
#[cfg(test)]
use cratarr_store::journal;
// What the route sweep's tests (whole_router.rs) name besides.
#[cfg(test)]
use cratarr_outside::bandcamp;

use std::io::{Read, Write};
use std::time::Duration;

use anyhow::{Context, Result};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// `cratarr-server --healthcheck`: for the container's health check (the image has no curl). Exit code 0 when
/// the local server answers its health endpoint with 200, where its bind says it listens (`Config::health_address`).
fn healthcheck() -> i32 {
    let Ok(config) = cratarr_core::config::Config::from_lookup(|k| std::env::var(k).ok()) else { return 1 };
    let Ok(mut s) = std::net::TcpStream::connect(config.health_address()) else { return 1 };
    s.set_read_timeout(Some(Duration::from_secs(5))).ok();
    if s.write_all(b"GET /api/health HTTP/1.0\r\nHost: localhost\r\n\r\n").is_err() {
        return 1;
    }
    let mut reply = String::new();
    s.read_to_string(&mut reply).ok();
    i32::from(!reply.starts_with("HTTP/1.1 200") && !reply.starts_with("HTTP/1.0 200"))
}

/// Every route behind the sign-in requirement (decision 0043), and with each connection's address: the sign-in page's
/// throttle reads it where no proxy names the client. Each request's id around all of it, the sign-in layer's refusals
/// too (decision 0045). The whole router, as `main` serves it and the tests sweep it (`whole_router`).
fn routes(app: std::sync::Arc<app::App>, served: std::sync::Arc<cratarr_served::serve::Serve>) -> axum::Router {
    let on = app.play_on.clone();
    let kept = Some(served.userdata.clone());
    let routes = api::router(app.clone())
        .merge(serve::routes::router(serve::parts::Parts::of(&app, served.clone())))
        // Cratarr as an MCP server (0.13): for API keys only, read only.
        .merge(mcp::router(app))
        // Listening along and the guest portal (decision 0079).
        .merge(serve::along::router(on.clone(), served.userdata.clone(), served.accounts.clone(), served.outside.clone()))
        .merge(serve::guest::router(on, served.library.clone(), served.accounts.clone(), served.outside.clone()))
        // A change sent again with its key (a page's offline changes) made once, inside the access check (whose it is);
        // the answers kept 30 days in the user data (decision 0087).
        .layer(axum::middleware::from_fn_with_state(kept, idempotent::once))
        .layer(axum::middleware::from_fn_with_state(served.accounts.clone(), serve::access::require))
        .layer(axum::middleware::from_fn(api::request_ids))
        // A big answer gzipped on the blocking pool (S4.20); said compressed, the layer around it leaves it as it is.
        .layer(axum::middleware::from_fn(big_compressed))
        // Outermost (S4.8), so what keeps an answer (`idempotent::once`) and what logs an error's words see it plain.
        .layer(compression());
    // Signed links (decision 0043): their signature at their path's head comes off before any route is matched.
    serve::access::signed_links(routes)
}

/// What `big_compressed` takes off the compression layer: an answer at least this big (speed-8's gate: `/api/albums`' 2.3 MB took
/// ~150 ms of an async worker each time, on one CPU, while every other request waited for one).
const BIG: u64 = 64 << 10;

/// SCENARIOS-S4 S4.20: a big answer the asker takes gzipped, gzipped on the blocking pool at the layer's level, not on an async
/// worker; a small one, one not asked gzipped of, or one the layer would never compress, as before.
async fn big_compressed(request: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode, header};
    use axum::response::IntoResponse;
    let gzip = request.headers().get_all(header::ACCEPT_ENCODING).iter().filter_map(|v| v.to_str().ok()).any(takes_gzip);
    let answer = next.run(request).await;
    if !gzip || !big_and_compressible(&answer) {
        return answer;
    }
    let (mut parts, body) = answer.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, usize::MAX).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let zipped = cratarr_core::run::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(Vec::with_capacity(bytes.len() / 4), flate2::Compression::new(4));
        gz.write_all(&bytes)?;
        gz.finish()
    })
    .await;
    let Ok(Ok(zipped)) = zipped else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    parts.headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.append(header::VARY, HeaderValue::from_static("accept-encoding"));
    axum::response::Response::from_parts(parts, axum::body::Body::from(zipped))
}

/// Whether an `Accept-Encoding` takes gzip: named, at a weight above 0 (none said: 1).
fn takes_gzip(accept: &str) -> bool {
    accept.split(',').any(|part| {
        let mut it = part.split(';').map(str::trim);
        let named = it.next().is_some_and(|name| name.eq_ignore_ascii_case("gzip"));
        let q = it.find_map(|p| p.strip_prefix("q=").map(|v| v.trim().parse::<f32>().unwrap_or(0.0))).unwrap_or(1.0);
        named && q > 0.0
    })
}

/// An answer the layer would compress (S4.8's rule: text, JSON, JavaScript, SVG; not `no-store`, not encoded or a range) that is
/// whole and at least `BIG`.
fn big_and_compressible(answer: &axum::response::Response) -> bool {
    use axum::body::HttpBody;
    use axum::http::{StatusCode, header};
    let headers = answer.headers();
    let kind = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let text = kind.starts_with("application/json") || kind.starts_with("text/") || kind.starts_with("application/javascript") || kind.starts_with("image/svg+xml");
    answer.status() == StatusCode::OK
        && text
        && !headers.contains_key(header::CONTENT_ENCODING)
        && !headers.contains_key(header::CONTENT_RANGE)
        && stored(answer.status(), answer.version(), headers, answer.extensions())
        && answer.body().size_hint().exact().is_some_and(|n| n >= BIG)
}

/// Answers compressed (SCENARIOS-S4 S4.8): gzip or Brotli at a level one CPU keeps up with, over 512 B. Never what is already
/// compressed or must stay as it is: pictures (an SVG is text), sound and video (their ranges, so seeking), zips, raw bytes, a
/// stream of events; never an answer marked `no-store` (BREACH: a new key, the sign-in page, a guest's join). A range's answer, and
/// one that says its own encoding (the device index), the layer leaves as they are.
fn compression() -> tower_http::compression::CompressionLayer<impl tower_http::compression::Predicate> {
    use tower_http::compression::predicate::{NotForContentType, Predicate, SizeAbove};
    let when = SizeAbove::new(512)
        .and(NotForContentType::GRPC)
        .and(NotForContentType::IMAGES)
        .and(NotForContentType::SSE)
        .and(NotForContentType::const_new("audio/"))
        .and(NotForContentType::const_new("video/"))
        .and(NotForContentType::const_new("application/zip"))
        .and(NotForContentType::const_new("application/octet-stream"))
        .and(stored as fn(axum::http::StatusCode, axum::http::Version, &axum::http::HeaderMap, &axum::http::Extensions) -> bool);
    tower_http::compression::CompressionLayer::new().gzip(true).br(true).quality(tower_http::CompressionLevel::Precise(4)).compress_when(when)
}

/// Whether an answer may be kept, as its Cache-Control says: one marked `no-store` is never compressed.
fn stored(_: axum::http::StatusCode, _: axum::http::Version, headers: &axum::http::HeaderMap, _: &axum::http::Extensions) -> bool {
    !headers.get_all(axum::http::header::CACHE_CONTROL).iter().any(|v| v.to_str().map_or(true, |v| v.to_ascii_lowercase().contains("no-store")))
}

mod open_steps;
mod sizes;
#[cfg(test)]
mod whole_router;
// What Home Assistant reads of Cratarr, pinned (HA-CONTRACT-0.18).
#[cfg(test)]
mod home_assistant;
// Every table a store makes has an owner (SCENARIOS-S3 SE2's closing guard).
#[cfg(test)]
mod claims_whole;
// The one command path through the router (SCENARIOS-GF, GF's core).
#[cfg(test)]
mod one_path;
// Sign-ins and API keys through the router (decisions 0043 and 0051).
#[cfg(test)]
mod signins_whole;
// Accounts through the router: the Users panel and one's own settings (decision 0051).
#[cfg(test)]
mod accounts_whole;
// Settings › Connections and Discovery through the router: switches and the server's keys.
#[cfg(test)]
mod settings_whole;
// A Bandcamp album's credit through the router: its view's open, a pick, the artist's albums found by it (BCA).
#[cfg(test)]
mod bandcamp_whole;
// A Subsonic app through the router: what it asks first, the library, its stars, bookmarks, queues and plays.
#[cfg(test)]
mod subsonic_whole;
// Listening along through the router: whom one may follow, following a player, queue requests.
#[cfg(test)]
mod along_whole;
// Players through the router: their settings, a speaker delay, sharing, the clock they sync to.
#[cfg(test)]
mod players_whole;
// One's own through the router: one's devices forgotten, one's plays told and deleted.
#[cfg(test)]
mod own_whole;
// One's listening services through the router: connected, switched, handed plays, now playing.
#[cfg(test)]
mod scrobble_whole;
// One's Spotify through the router: the sign-in begun, the export's lists listed and forgotten, pictures relayed, disconnected.
#[cfg(test)]
mod spotify_whole;
// One's Discover through the router: suggestions and artists said no to or hidden, the exclusions listed and taken back.
#[cfg(test)]
mod discover_whole;
// Discover's looks by night, for each account by itself, and what an account's open reads after one.
#[cfg(test)]
mod discover_night;
// The Bandcamp page of a record not had: one known by its title alone is a guess.
#[cfg(test)]
mod record_page_whole;
// One's Last.fm history import through the router: whose and the key kept, never shown; begun; undone.
#[cfg(test)]
mod lastfm_whole;
// Soulseek's list through the router: searched now, a refused track's word, the placed cleared.
#[cfg(test)]
mod soulseek_whole;
// One track searched, fetched, checked and added through the router: slskd, MusicBrainz and AcoustID stand-ins.
#[cfg(test)]
mod trackfetch_whole;
// Last.fm's sign-in through the router: begun at its page, back with its token, a session.
#[cfg(test)]
mod lastfm_signin_whole;
// Subsonic's accounts and import through the router: the first account, a password, another server's plays.
#[cfg(test)]
mod subsonic_import_whole;
// Discover's artist photo through the router: what the artist store keeps for a name.
#[cfg(test)]
mod discover_photo_whole;
// A directory account's app password through the router: a directory stand-in answering as RFC 4511 has it.
#[cfg(test)]
mod directory_whole;
// A playlist's own routes through the router: its facts, heart, operations, spoken names, link and play.
#[cfg(test)]
mod playlists_whole;
// A record's own routes through the router: tracks, duplicates, classical, references, cover, Renumber.
#[cfg(test)]
mod albums_whole;
// A record's covers through the router: listed, looked for and chosen, the Cover Art Archive a stand-in.
#[cfg(test)]
mod record_covers_whole;
// A waiting record's card through the router: a guess confirmed from its "Which release" row.
#[cfg(test)]
mod record_card_whole;
// The visuals through the whole router: a player's visuals shared, the snapshots, the ratings, what was learned.
#[cfg(test)]
mod visuals_whole;
// The guest page through the whole router: a guest's name, what the host plays, a search, a record, a request.
#[cfg(test)]
mod guest_whole;
// The library's own routes through the whole router: its health, a track found, the household's tags, a resume point, a file in ranges.
#[cfg(test)]
mod library_whole;
// A track's own routes through the whole router: what it is, its band wave, spectrum, beats and signals, worked out and kept.
#[cfg(test)]
mod track_whole;
// A crate's own toggles and reads through the whole router: its favourites, favourite albums, an artist left out, its tempo.
#[cfg(test)]
mod crates_whole;
// Several playlists at once through the whole router: hearted, read for their views, deleted with one Undo.
#[cfg(test)]
mod batch_whole;
// Export as files through the whole router: an export made ready under a token, the Export tab's download as a zip.
#[cfg(test)]
mod export_whole;
// The queue through the whole router: tracks added to the account's player, a jump, a playlist of the queue's tracks.
#[cfg(test)]
mod queue_whole;
// Classical's composers through the whole router: the classical records' composers, one composer's records, their works.
#[cfg(test)]
mod classical_whole;
// Reads over the library through the whole router: genres with their aliases, an account's taste profile.
#[cfg(test)]
mod reads_whole;
// Health's reads through the whole router: a file found wrong among the catalogue's problems, a finding read by its key.
#[cfg(test)]
mod health_whole;
// An account's own through the whole router: its running task stopped, the records it heard told to Home.
#[cfg(test)]
mod owned_whole;
// An administrator's reads through the whole router: records waiting in Incoming, Lidarr's watch, what is logged by area.
#[cfg(test)]
mod admin_whole;
// The followed player through the whole router: its track hearted, a transport command, a queue handed over, a sync sample.
#[cfg(test)]
mod player_whole;
#[cfg(test)]
mod requests_whole;
#[cfg(test)]
mod missing_whole;
#[cfg(test)]
mod incoming_jobs_whole;
#[cfg(test)]
mod offline_whole;
#[cfg(test)]
mod artists_apart_whole;
#[cfg(test)]
mod import_file_whole;
#[cfg(test)]
mod bandcamp_preview_whole;
#[cfg(test)]
mod works_whole;
#[cfg(test)]
mod changes_whole;
// A player's heart through the router reaching a favourites crate at once (#3).
#[cfg(test)]
mod favourite_whole;
// Several playlists hearted at once, an id no playlist has refused (#4).
#[cfg(test)]
mod batch_favourite_whole;

#[cfg(test)]
mod lookups_dc2;
// SCENARIOS-CRED (DC3c): the one credits store, through the router.
#[cfg(test)]
mod credits_dc3c;
// DC3a 3a-1: the record's one credit rule, through the router.
#[cfg(test)]
mod credits_dc3a;
// DC3a 3a-2: names and the artist entity, through the router.
#[cfg(test)]
mod artists_dc3a2;
// SCENARIOS-DC1b part 1: the rights for playlists, crates and tracks at every door (RI2, RI3, RI5).
#[cfg(test)]
mod rights_dc1b;
// SCENARIOS-DC1b LC11: a playlist follows the libraries' switch, and its lines never change.
#[cfg(test)]
mod lists_dc1b;
// SCENARIOS-DC1b step 4: the track's, the playlist's and the crate's entities, and what they meet.
#[cfg(test)]
mod entities_dc1b;
#[cfg(test)]
mod several_sr;
// DC3a 3a-3: joins, the hand split, Out by artist, aliases and the step, through the router.
#[cfg(test)]
mod artists_dc3a3;
// DC3b's label half: a label's open and its job, a record's labels from its sources, through the router.
#[cfg(test)]
mod labels_dc3b;
// TP12, DC3b labels' Group B: a label out everywhere, its Undo, the label join, label words at the step, through the router.
#[cfg(test)]
mod labels_tp12;
// Lane E's run 2: every artist or label list read's end told live (LVA.4's server half, F8).
#[cfg(test)]
mod list_reads_e2;
// TP13, DC3b.2: the label's sheet (Out, Take back, Start radio), a radio within a label, the label's sections as the one record list.
#[cfg(test)]
mod labels_tp13;
// TP16, SCENARIOS-DC1b LK4's server doors: Discover's answer and the Crates list leave out by the one engine, through the router.
#[cfg(test)]
mod lists_tp16;
// Lane E's run 4: HS01's leftovers (GEN.23's hand genre at once on the record's page), through the router.
#[cfg(test)]
mod hs01_e4;
// RD1: Radio's empty answer says why, through the router.
#[cfg(test)]
mod radio_rd1;
// The PIC run (SCENARIOS-DC3 PIC.2-PIC.5, UPG.9): an artist's picture on its id, through the whole router.
#[cfg(test)]
mod artists_pic;

#[cfg(test)]
mod artists_lookups;
// A Discogs link pasted in search opens its record (0.20.2).
#[cfg(test)]
mod discogs_link_whole;
// An album outside the library found by its artist and title (0.20.2).
#[cfg(test)]
mod search_beyond_whole;
// A damaged track mended before its record is added (0.20.2).
#[cfg(test)]
mod damaged_track_whole;
// A tracklist found by a record's names, where no reference gives one (0.20.2).
#[cfg(test)]
mod list_by_name_whole;
// The relations run (0.18's REL): SCENARIOS-DC3 REL.2-REL.3, REL.6-REL.9, NAMES.13's groups, MATCH.8 (f)'s related half.
#[cfg(test)]
mod artists_rel;
// An artist's entity counts by the viewer's switched-on libraries (0.18.12, the chips' (a)).
#[cfg(test)]
mod artist_viewer_01812;
// SCENARIOS-LOOKUPS LK.0 and LK.0b: every route's outside asks counted (run by name, alone in its process).
#[cfg(test)]
mod lookups_scan;
// SCENARIOS-LOG LOG.1 and LOG.2's server half: every error a person sees is in the log, through the router.
#[cfg(test)]
mod log_errors;
// SCENARIOS-DC1b CU20, CT2 and UG4 (DC1b.3): a crate's own rows through every reader, Download… and Sync, 0.17's crate pictures.
#[cfg(test)]
mod crates_dc1b;
// SCENARIOS-DC1b LC7 and IS2 (DC1b.3): global search follows the switch; Insights answers fresh. LC6 (DC1b.4): every list reads one
// switch.
#[cfg(test)]
mod switch_dc1b;
// The router harness's label fixture, built once for every label test (DC1b.4, LC6).
#[cfg(test)]
mod labels_fixture;
// SCENARIOS-DC1b step 6, Live (DC1b.4): CT6, TK11's and PK6's server halves, TK12's kept entities.
#[cfg(test)]
mod live_dc1b;
#[cfg(test)]
mod pool_s3b;
#[cfg(test)]
mod pool_s3c;
#[cfg(test)]
mod pool_s3d;
#[cfg(test)]
mod pool_s3e;
#[cfg(test)]
mod state_who;
#[cfg(test)]
mod pool_s3f;
#[cfg(test)]
mod compress_s48;
#[cfg(test)]
mod moving_whole;
#[cfg(test)]
mod whats_new_uc02;
#[cfg(test)]
mod settings_advanced_cu22;
#[cfg(test)]
mod analysis_again_rn;

#[cfg(test)]
mod similar_kept;

/// What the arguments ask (W4): with none, the server; a known flag, its own work; anything else, nothing at all. So a flag
/// mistyped, or one this version lacks (`--version` before 0.17), never starts a second server on a live data folder.
#[derive(Debug, PartialEq, Eq)]
enum Mode {
    /// No argument: the server, on the data folder.
    Server,
    /// `--version` alone: the version printed, nothing opened.
    Version,
    Healthcheck,
    NewApiKey,
    MakeFixtures,
    MakeLayout,
    MakeGateCases,
    Analyse,
    Signals,
    Beats,
    /// `--sizes <key file>`: every whole-library build alone, its memory step by step (`sizes`), on a copy of a data folder.
    Sizes,
    /// Anything else, as given.
    Unknown(String),
}

/// The known flags, as the answer to an unknown argument lists them.
const KNOWN: &str = "--version | --healthcheck | --new-api-key <name> --out <file> | --make-fixtures <folder> | --make-layout <folder> | --make-gate-cases <folder> | --analyse <music folder> --out <file> [--threads N] | --signals <file>... | --beats <file>... | --sizes <key file> | none: the server";

/// The arguments after the program's name, read once (W4).
fn mode(args: &[String]) -> Mode {
    let Some(first) = args.first() else { return Mode::Server };
    match first.as_str() {
        "--version" if args.len() == 1 => Mode::Version,
        "--healthcheck" => Mode::Healthcheck,
        "--new-api-key" => Mode::NewApiKey,
        "--make-fixtures" => Mode::MakeFixtures,
        "--make-layout" => Mode::MakeLayout,
        "--make-gate-cases" => Mode::MakeGateCases,
        "--analyse" => Mode::Analyse,
        "--signals" => Mode::Signals,
        "--beats" => Mode::Beats,
        "--sizes" => Mode::Sizes,
        _ => Mode::Unknown(args.join(" ")),
    }
}

/// The fixture library (decision 0093): `--make-fixtures <folder>`, made anew there; `--make-layout <folder>`, every kind of
/// library. The end-to-end suite is a program of its own: this is its way to them.
fn make_and_leave(flag: &str, make: fn(&std::path::Path) -> Result<Vec<std::path::PathBuf>>, dir: Option<&String>) -> ! {
    let Some(dir) = dir else {
        eprintln!("{flag} <folder>");
        std::process::exit(2);
    };
    std::process::exit(match make(std::path::Path::new(dir)) {
        Ok(albums) => {
            println!("{} albums in {dir}", albums.len());
            0
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    });
}

/// mimalloc, not musl's own, on trial (S4.0 measured by phase, 2026-11-29): with musl's, a facts build's let-go memory stayed resident.
/// What it gives and takes back is counted to the request or the job it is for (`run::held`).
#[global_allocator]
static ALLOCATOR: cratarr_core::run::held::Counted<mimalloc::MiMalloc> = cratarr_core::run::held::Counted(mimalloc::MiMalloc);

// mimalloc's own: every thread's freed memory handed back to the system (`force`), not kept for the next allocation.
unsafe extern "C" {
    fn mi_collect(force: bool);
    fn mi_option_set(option: std::ffi::c_int, value: std::ffi::c_long);
}

// mimalloc 2.3's `mi_option_t` (libmimalloc-sys 0.1.49, c_src/mimalloc/v2/include/mimalloc.h): their places in its enum.
const MI_OPTION_ABANDONED_PAGE_PURGE: std::ffi::c_int = 12;
const MI_OPTION_PURGE_DELAY: std::ffi::c_int = 15;
const MI_OPTION_ALLOW_THP: std::ffi::c_int = 37;

/// Freed memory handed back to the system at once on every thread (the owner 2026-11-29, "give back always": speed-7g held what
/// the work beside the facts build let go), and an ended pool thread's pages with it. Before anything else allocates.
/// And no transparent huge pages (speed-12, the owner 2026-12-01): mimalloc asks for them by default (`allow_thp`), and a 2 MB page
/// it hands back only in part stays charged whole until the kernel splits it (speed-11's gate: 310-354 MB in huge pages, ~190 MB
/// charged and mapped by nothing). Off for this process: mimalloc asks for none, and the kernel gives it none
/// (`PR_SET_THP_DISABLE`, which its children inherit).
fn mimalloc_give_back_always() {
    // SAFETY: mi_option_set takes plain values and is meant to be called at the start (mimalloc's API); prctl with
    // PR_SET_THP_DISABLE takes plain integers and changes only this process's own flag.
    unsafe {
        mi_option_set(MI_OPTION_PURGE_DELAY, 0);
        mi_option_set(MI_OPTION_ABANDONED_PAGE_PURGE, 1);
        mi_option_set(MI_OPTION_ALLOW_THP, 0);
        #[cfg(target_os = "linux")]
        libc::prctl(libc::PR_SET_THP_DISABLE, 1, 0, 0, 0);
    }
}

/// What memwatch calls after a large build (`memwatch::give_back`).
fn mimalloc_give_back() {
    // SAFETY: mi_collect takes no pointers and may be called from any thread at any time (mimalloc's API).
    unsafe { mi_collect(true) }
}

/// The runtime first (Q-ST1-1: its workers, at least two whatever the cap), then everything on it.
fn main() -> Result<()> {
    mimalloc_give_back_always();
    // Before anything can build: the facts build hands back what it let go (S4.0).
    memwatch::give_back_with(mimalloc_give_back);
    let (runtime, workers) = run::runtime().context("cannot start the runtime")?;
    runtime.block_on(start(workers))
}

/// The server a start opens first, with its catalogue and its journal, all in the data folder `data` (in memory without one): the OpenSubsonic API's
/// (decision 0030), its outside services `outside` (a test's: a fake). Before the app, so the built-in Cratarr source can answer while the
/// app starts (decision 0032).
fn open_server(data: Option<&std::path::Path>, env: &dyn Fn(&str) -> Option<String>, outside: std::sync::Arc<cratarr_outside::app::outside::Outside>) -> Result<std::sync::Arc<cratarr_served::serve::Serve>> {
    let file = data.map(|d| d.join("catalogue.sqlite"));
    let catalogue = cratarr_store::catalogue::Catalogue::open_as_is_with(file.as_deref(), &crate::open_steps::catalogue()).context("cannot open the catalogue")?;
    let journal = std::sync::Arc::new(cratarr_store::journal::Journal::open(data.map(|d| d.join("journal.sqlite")).as_deref()).context("cannot open the journal")?);
    let gains = std::sync::Arc::new(cratarr_analyses::analyses_catalogue::analyses::Gains);
    // An account new here: everyone else's own music off for it (0101 point 6), the top's own work.
    let new_account = std::sync::Arc::new(app::app_serve::others_own_off);
    let made = cratarr_served::serve::Made { catalogue: std::sync::Arc::new(catalogue), gains, outside, journal, new_account };
    cratarr_served::serve::Serve::open_with(data, env, &crate::open_steps::userdata(), made)
        .context("cannot open the OpenSubsonic library")
}

#[expect(clippy::too_many_lines, reason = "over the limit when it was set (decision 0117)")]
async fn start(workers: usize) -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = mode(&args);
    let sizing = mode == Mode::Sizes;
    match mode {
        Mode::Server | Mode::Sizes => {}
        // Before anything is opened or logged: nothing of the data folder is read, so it is safe in a live container.
        Mode::Version => {
            println!("cratarr-server {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        Mode::Unknown(given) => {
            eprintln!("cratarr-server: unknown argument: {given}\nknown: {KNOWN}");
            std::process::exit(2);
        }
        Mode::Healthcheck => std::process::exit(healthcheck()),
        Mode::NewApiKey => std::process::exit(match cratarr_accounts::serve::access::mint(&args[1..]) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e:#}");
                1
            }
        }),
        Mode::MakeFixtures => make_and_leave("--make-fixtures", fixtures::make, args.get(1)),
        Mode::MakeLayout => make_and_leave("--make-layout", fixtures::make_layout, args.get(1)),
        Mode::MakeGateCases => make_and_leave("--make-gate-cases", cratarr_requests::fixtures::gate::gate_cases, args.get(1)),
        Mode::Analyse => std::process::exit(match analysis::batch::run(&args[1..]) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("{e:#}");
                2
            }
        }),
        // The visuals' signals of files, for measuring what they cost (decision 0046, amended): each file's length, the time
        // its one decode took, and the bytes kept, by section.
        Mode::Signals => {
            for path in &args[1..] {
                let started = std::time::Instant::now();
                match cratarr_analyses::analysis::analyse_with_signals(std::path::Path::new(path), &[], None) {
                    Ok((a, s)) => {
                        let sections = s.read().map(|m| m.keys().map(u8::to_string).collect::<Vec<_>>().join(",")).unwrap_or_default();
                        println!("{path}: {:.0} s of sound, {:.2} s, {} bytes ({:.1} KB a minute), sections {sections}", a.duration_secs, started.elapsed().as_secs_f64(), s.0.len(), s.0.len() as f64 / 1024.0 / (a.duration_secs / 60.0).max(1e-9));
                    }
                    Err(e) => println!("{path}: {e:#}"),
                }
            }
            return Ok(());
        }
        // Beat this! as the NAS hears new music (decision 0049, amended), for checking it against the PC's: a JSON line a
        // file, its beats and downbeats in milliseconds and the seconds it took.
        Mode::Beats => {
            for path in &args[1..] {
                let started = std::time::Instant::now();
                let line = match cratarr_analyses::app::beat_this::hear_timed(std::path::Path::new(path)) {
                    Ok((h, spect, model)) => {
                        let ms = |v: &[f64]| v.iter().map(|t| (t * 1000.0).round() as u32).collect::<Vec<u32>>();
                        serde_json::json!({ "file": path, "beats": ms(&h.beats), "downbeats": ms(&h.downbeats), "secs": started.elapsed().as_secs_f64(), "spectrogram_secs": spect, "model_secs": model })
                    }
                    Err(e) => serde_json::json!({ "file": path, "error": format!("{e:#}") }),
                };
                println!("{line}");
            }
            return Ok(());
        }
    }
    // What is logged (RUST_LOG, else info) governs both what is printed and the diagnostics log, and can change while
    // Cratarr runs (decision 0045); the log itself opens once the data folder is known, keeping what came before.
    let base = diagnostics::base_directives();
    let (filter, reload) = tracing_subscriber::reload::Layer::new(diagnostics::filter(&base).expect("a valid filter"));
    let (kept, pending) = diagnostics::layer();
    tracing_subscriber::registry().with(filter).with(tracing_subscriber::fmt::layer()).with(kept).init();
    diagnostics::keep_levels(base, move |f| reload.reload(f).map_err(|e| e.to_string()));

    let env = |k: &str| std::env::var(k).ok();
    let cfg = config::Config::from_lookup(env)?;
    // 0.20 opens data a 0.18.x or 0.19.x Cratarr wrote (SRV-9): the old steps' marks read, each file only read, before anything
    // opens a store or the diagnostics log; a folder older stops here, untouched.
    let opening = match &cfg.data_dir {
        Some(d) => {
            let found = cratarr_store::opening::found(std::path::Path::new(d)).context("cannot read the data folder's upgrade marks")?;
            cratarr_domain::upgrade::opening::opening(&found)
        }
        None => cratarr_domain::upgrade::opening::Opening::Fresh,
    };
    if let cratarr_domain::upgrade::opening::Opening::Stop { missing } = &opening {
        let way = cratarr_domain::upgrade::opening::WAY;
        tracing::error!(target: "migration", missing = %missing.join(", "), "this data folder is from before 0.18.x: {way}");
        anyhow::bail!("this data folder is from before 0.18.x ({} marks missing): {way}", missing.len());
    }
    // Until Settings' saved values are read (`app::runtime`, once the library is open): the environment's.
    cratarr_core::serve::proxy::set(cfg.proxies.clone());
    let kept_log = diagnostics::start_global(cfg.data_dir.as_deref().map(|d| std::path::Path::new(d).join("diagnostics.sqlite")).as_deref(), pending)
        .context("cannot start the diagnostics log")?;
    diagnostics::keep_panics();
    tracing::info!(target: "server", version = env!("CARGO_PKG_VERSION"), workers, "started");
    for retired in config::RETIRED {
        if env(retired).is_some() {
            tracing::warn!("{retired} is no longer used and can be removed (decision 0005)");
        }
    }

    // Sources saved from the page, or on first run one made from the JELLYFIN_* variables; see decision 0005.
    let saved = match &cfg.data_dir {
        Some(d) => settings::load(&std::path::Path::new(d).join("settings.json"))?,
        None => None,
    };
    let (saved, origin) = match saved {
        Some(s) => (s, settings::Origin::File),
        None => (settings::Saved { sources: settings::from_env(&env), ..Default::default() }, settings::Origin::Env),
    };
    // Lidarr from LIDARR_URL / LIDARR_API_KEY until one is saved in Settings.
    let mut saved = saved;
    // Cratarr's own folders were found by themselves before decision 0044; they are chosen now: today's, once.
    let mut carried = false;
    for s in saved.sources.iter_mut().filter(|s| s.kind == cratarr_core::source::cratarr::KIND.id && !s.values.contains_key("folders")) {
        let found: Vec<serde_json::Value> = cratarr_app::source::cratarr::found_folders(cfg.data_dir.as_deref()).into_iter().map(|p| serde_json::Value::String(p.display().to_string())).collect();
        tracing::info!("folders: the {} music folders found are Cratarr's chosen folders now (decision 0044)", found.len());
        s.values.insert("folders".into(), serde_json::Value::Array(found));
        carried = true;
    }
    if carried && matches!(origin, settings::Origin::File)
        && let Some(d) = &cfg.data_dir
    {
        settings::save(&std::path::Path::new(d).join("settings.json"), &saved)?;
    }
    saved.lidarr = settings::lidarr_at_start(&saved, &env);
    if saved.sources.is_empty() {
        tracing::warn!("no music source is set up yet: add one on the Settings page (or set JELLYFIN_URL)");
    }

    // A source that is down only costs its own features; an unreadable Music folder is fatal.
    let bind = cfg.bind.clone();
    let data_dir = cfg.data_dir.clone();
    let served_at = data_dir.as_deref().map(std::path::Path::new);
    let served = open_server(served_at, &env, cratarr_outside::app::outside::Outside::new())?;
    // The switches are this server's (until G1's per-App Switches: the one process-wide read left of G3).
    cratarr_store::app::switches::read_from(served.userdata.clone());
    // The environment's server settings, with what Settings saved over them (0.9.8).
    let runtime = cratarr_base::app::runtime::start(cratarr_base::app::runtime_base::Seed::from_env(&env), Some(&served.userdata), &cfg.bind);
    let (snapcast_bind, snapcast_host) = (cfg.snapcast_bind.clone(), runtime.snapcast_host.clone());
    // Cratarr on the local network, as a Kodi streams from it: the host players reach Snapcast on, and Cratarr's port.
    let lan_base = cratarr_base::app::runtime::lan_base(&runtime);
    let app = app::App::new(cfg, saved, origin, Some(served.clone()), served.catalogue().clone(), crate::open_steps::userdata()).await.context("cannot start the app")?;
    // The folder is 0.20's own from now on (SRV-9): its first step's mark, which later starts open by (B1a's list holds it).
    if matches!(opening, cratarr_domain::upgrade::opening::Opening::Fresh | cratarr_domain::upgrade::opening::Opening::Upgrade) {
        // On the blocking pool, as every store call of the start (SCENARIOS-ST1.6).
        use cratarr_core::run::Blocking;
        let marked = app.library.catalogue().blocking(|cat| {
            cat.set_meta(cratarr_domain::upgrade::opening::FIRST_020, env!("CARGO_PKG_VERSION"));
            Ok(cat.meta(cratarr_domain::upgrade::opening::FIRST_020).is_some())
        });
        anyhow::ensure!(marked.await?, "cannot mark the data folder as 0.20's");
    }
    // Every outside service's hold kept across a restart taken up before anything is asked (OQ-T3), Bandcamp's day after its bot
    // check among them (Y8); their holds kept from now on, in the journal's file (RN's R4): the App's turns, its server's.
    served.outside.keep(&app.journal);
    // The runner's jobs (RN): those a stop cut off read back and said so, before any job begins; the finished pruned each hour.
    runner::runner().attach(app.journal.clone()).context("cannot read the runner's jobs")?;
    runner::runner().prune_hourly();
    // Before the first build and the first request: which copy plays turns on them.
    served.library.set_kinds(app.library.folder_kinds());
    app.library.catalogue().set_folder_rules(app.library.folder_rules());
    app.play_on.set_lan_base(lan_base);
    // Sync play (decision 0037): groups' sound on Snapcast's protocol; Cratarr runs on without it if the port is taken.
    if let Some(bind) = snapcast_bind {
        match tokio::net::TcpListener::bind(&bind).await {
            Ok(listener) => {
                let port = listener.local_addr().map(|a| a.port()).unwrap_or(snapcast::PORT);
                let snap = snapcast::Snapcast::new(app.play_on.clone(), snapcast::BUFFER_MS);
                snapcast::Snapcast::set_instance(snap.clone());
                let _ = app.snapcast.set(snap.clone());
                app.play_on.serve_sync_play(port, snapcast::BUFFER_MS, snapcast_host);
                crate::run::spawn(snap.serve(listener));
                tracing::info!("sync play on {bind}");
            }
            Err(e) => tracing::warn!("sync play is off: cannot listen on {bind}: {e}"),
        }
    }
    // A start: Cratarr's own work (no request's), as before.
    let n = app.playlists.count(&cratarr_domain::serve::who::Acting::Cratarr).await.context("cannot read the playlist folder")?;
    tracing::info!("found {n} playlists");
    let status = app.status().await;
    tracing::info!("sources: {}", if status.connected { status.server_name.unwrap_or_default() } else { "none connected".into() });

    // The catalogue fills and follows itself in the background (decision 0008). Sizing, nothing runs beside the works it sizes.
    if !sizing {
        let linker = app.clone();
        // After each pass the analyses sweep the signals of files gone (AN2.5): theirs, above the catalogue (cut 10).
        crate::run::spawn(crate::run::held::counted(
            crate::run::held::Held::named("folder pass"),
            cratarr_catalogue::catalogue_ext::folders::run(app.library.catalogue(), move || linker.library.connected_sources(), |c| {
                c.sweep_signals();
            }),
        ));
        // 0.19.1's step (`join_id_twins`): once, after this start's first build.
        let (joiner, serve, mut built) = (app.clone(), served.clone(), served.library.subscribe_built());
        crate::run::spawn(async move {
            if built.changed().await.is_ok() {
                match cratarr_app::app::core::artists::join_id_twins(&joiner, serve).await {
                    Ok(n) if n > 0 => tracing::info!("0.19.1: {n} artists joined into the artist their files' id names"),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("0.19.1's joins did not finish: {e:#}"),
                }
            }
        });
    }

    // The process's own memory, read below every job (the analysis pass, its look ahead: begun by the start, `start::loops`).
    memwatch::start();
    // What a jump and the minute's line name as running (S0.2, SCENARIOS-S4 S4.0): the runner's jobs, each with how long it has run.
    memwatch::jobs_from(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        // A schedule's own row has no start (`schedule_row`: 0): its round is a job row of its own, said with its time. With its
        // progress where it counts one ("record:reads 1008s 412/2264"): a job at work then reads apart from a loop that only waits for
        // its next round under the same Running (2026-12-01: "crate:facts 3939s" was a loop whose builds took 8 s each).
        runner::runner()
            .rows()
            .into_iter()
            .filter(|r| r.state == runner::State::Running && r.started > 0)
            .map(|r| match (r.done, r.of) {
                (Some(done), Some(of)) => format!("{} {}s {done}/{of}", r.kind, now - r.started),
                _ => format!("{} {}s", r.kind, now - r.started),
            })
            .collect()
    });

    // The crates' favourites are asked for once at start, as the media server may take a minute (decision 0024).
    if !sizing {
        let warm = app.clone();
        crate::run::spawn(async move { warm.crates.warm_favourites(&cratarr_domain::serve::who::Acting::Cratarr).await });
        // Search's missing albums, made once after the start's first pass has read the files, so no search makes them inside
        // itself (0.18.1, the stall of 2026-12-02: the first search after a start found none, and each search while they were made
        // made them again).
        let missing = app.clone();
        crate::run::spawn(async move {
            while !missing.library.catalogue().passed() {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            }
            cratarr_search::app::search::warm_missing(&*missing).await;
        });
        // A run of file changes a stop cut off: read now, before anything can write what it was to write.
        crate::run::spawn(cratarr_incoming::app::file_runs::settle_cut_off(app.incoming.clone()));
        // The editions downloads placed for a record with no files were made into, joined to that record (P23, K8), once the start's
        // first pass has read the files; what joined holds no link, so each start after joins nothing.
        let splits = app.clone();
        crate::run::spawn(async move {
            while !splits.library.catalogue().passed() {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            }
            let cat = splits.library.catalogue();
            match cratarr_core::run::spawn_blocking(move || cat.join_placed_splits()).await {
                Ok(Ok(joined)) if !joined.is_empty() => tracing::info!(target: "migration", joined = joined.len(), "downloads' editions joined to the records they were placed for: {joined:?}"),
                Ok(Ok(_)) => {}
                Ok(Err(e)) => tracing::warn!(target: "migration", "downloads' editions not joined: {e:#}"),
                Err(e) => tracing::warn!(target: "migration", "downloads' editions not joined: {e}"),
            }
        });
    }

    // Who is still in the directory's group, every hour (decision 0051).
    serve::accounts::watch_directory(served.accounts.clone(), app.play_on.clone());
    // The library's builder, made with the server.
    let notices = app.builder.clone().context("the library's builder is made with its server")?;
    // Sizing: opened as a start opens, nothing begun behind (no follow, no loops, no listener); each whole-library work alone.
    if sizing {
        let key = args.get(1).context("--sizes <key file> [--resolved <file>]")?;
        // `--resolved <file>`: the crate facts' worked-out values written there too (the early SQL measurement).
        let resolved = (args.get(2).map(String::as_str) == Some("--resolved")).then(|| args.get(3)).flatten();
        return sizes::run(served.clone(), notices, routes(app.clone(), served), key, resolved.map(String::as_str)).await;
    }
    app::app_serve::follow(served.library.clone(), served.catalogue().clone(), notices);
    // Scrobbling: the plays queued for the connected listening services, sent (decision 0068).
    cratarr_listening::app::scrobble::run(served.library.clone(), served.userdata.clone(), app.outside());
    // Every repeating lookup and background pass, begun in one place as schedules on the runner (LK.S1, SCENARIOS-RN2 RN2.1): the
    // records' due read (RV12 (d)), Soulseek's round and follow (0.15, LK.B4), Spotify's look, the arrivals' jobs (F53.7), retention
    // (RT01: after Soulseek's list is read, whose items keep theirs, and the catalogue attached), the artist builder, MusicBrainz' pass,
    // Discogs' round, harvest, the servers' albums, the analysis pass and its look ahead, the players' leases, the background pass,
    // the requests' round, the bulk queue's worker and carry-on.
    app::start::loops(&app);
    // The single fetches a stop cut off followed again by their batches (RN's DQ3, DQ5); the bulk queue's worker woken with them.
    let fetching = app.soulseek.clone();
    crate::run::job::background(move |job| async move { cratarr_requests::app::track_fetch::resume(&fetching, job).await });
    cratarr_requests::app::track_intake::resume(&app.bulk_queue, &app);
    // Imports of plays and favourites read the sources in use (decision 0030, amended 2026-10-15).
    let library = app.library.clone();
    app.importer.connect(std::sync::Arc::new(move || library.connected_sources()));

    let listener = tokio::net::TcpListener::bind(&bind).await.with_context(|| format!("cannot bind {bind}"))?;
    tracing::info!("listening on {bind}");
    let routes = routes(app.clone(), served);
    // Stopped (docker stop's SIGTERM, or Ctrl-C): no new requests, the players told why their connections end, and
    // what is still open (the players' and pages' live connections never end by themselves) cut after a few seconds.
    let (stopping, mut stopped) = tokio::sync::watch::channel(false);
    let server = axum::serve(listener, routes.into_make_service_with_connect_info::<std::net::SocketAddr>()).with_graceful_shutdown(async move {
        stop_signal().await;
        tracing::info!(target: "server", "stopping");
        app.play_on.stopping();
        let _ = stopping.send(true);
    });
    tokio::select! {
        r = server => r?,
        () = async {
            let _ = stopped.wait_for(|s| *s).await;
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        } => {}
    }
    kept_log.flush();
    // Gone now, not when the runtime's blocking work (a catalogue pass, an import) has finished: that held a restart
    // asked from Settings for a minute and a half (0.9.6). What is written is written; the databases commit as they go.
    std::process::exit(0)
}

/// A restart asked from Settings: in `api`, which asks it (SPLIT-PLAN P9).
use api::RESTART;
use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
use cratarr_base::app::base_catalogue::BaseCatalogue;
use cratarr_app::app::app_catalogue::AppCatalogue;

/// SIGTERM (what docker stop sends), Ctrl-C, or a restart asked from Settings.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = term.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                    () = RESTART.notified() => {}
                }
                return;
            }
            Err(e) => tracing::warn!("cannot listen for SIGTERM: {e}"),
        }
    }
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = RESTART.notified() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// P4.3 (W4): each known flag is its mode, no argument the server, anything else unknown, as given; the image starts the
    /// binary with no argument and checks its health with `--healthcheck`.
    #[test]
    fn the_known_flags_are_the_known_flags() {
        let of = |args: &[&str]| mode(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&[]), Mode::Server);
        assert_eq!(of(&["--version"]), Mode::Version);
        assert_eq!(of(&["--healthcheck"]), Mode::Healthcheck);
        assert_eq!(of(&["--new-api-key", "phone", "--out", "/tmp/key"]), Mode::NewApiKey);
        assert_eq!(of(&["--make-fixtures", "/tmp/fixtures"]), Mode::MakeFixtures);
        assert_eq!(of(&["--make-fixtures"]), Mode::MakeFixtures, "its own usage line, as before");
        assert_eq!(of(&["--make-layout", "/tmp/layout"]), Mode::MakeLayout);
        assert_eq!(of(&["--analyse", "/music", "--out", "/tmp/analysis"]), Mode::Analyse);
        assert_eq!(of(&["--signals", "a.flac", "b.flac"]), Mode::Signals);
        assert_eq!(of(&["--beats", "a.flac"]), Mode::Beats);
        assert_eq!(of(&["--sizes", "key.txt"]), Mode::Sizes);
        for unknown in [&["--versoin"][..], &["-v"], &["version"], &["--version", "extra"], &["--version extra"], &["--help"], &[""], &["/data"]] {
            assert_eq!(of(unknown), Mode::Unknown(unknown.join(" ")), "{unknown:?}");
        }
        for flag in ["--version", "--healthcheck", "--new-api-key", "--make-fixtures", "--make-layout", "--analyse", "--signals", "--beats"] {
            assert!(KNOWN.contains(flag), "{flag} among the known: {KNOWN}");
        }
        let image = include_str!("../../Dockerfile");
        assert!(image.contains(r#"ENTRYPOINT ["/cratarr-server"]"#), "the image starts the server with no argument");
        assert!(image.contains(r#"CMD ["/cratarr-server", "--healthcheck"]"#), "and checks it with --healthcheck");
    }

    /// `--make-gate-cases <folder>` is a known flag (W4), its own work, never a server (`fixtures::gate`).
    #[test]
    fn the_gate_cases_flag_is_known() {
        let of = |args: &[&str]| mode(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["--make-gate-cases", "/tmp/cases"]), Mode::MakeGateCases);
        assert_eq!(of(&["--make-gate-cases"]), Mode::MakeGateCases, "its own usage line");
        assert!(KNOWN.contains("--make-gate-cases <folder>"), "{}", KNOWN);
    }
}
