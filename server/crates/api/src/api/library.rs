use cratarr_domain::ids::FolderKey;
use cratarr_served::serve::error_body::refused;
use cratarr_domain::ids::AccountId;
use std::sync::Arc;
use axum::{Json, Router};
use axum::extract::{Path, Query, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use cratarr_app::app::App;
use cratarr_core::app::error::ToggleError;
use crate::ctx::Ctx;
use cratarr_playlists::{playlists::Repair, playlists::Repairs};
use super::common::{ApiError, ChannelWriter, Follow, artist_pictures, bandcamp_relay, copy_gains, kept_search_answer, search_page, served_song, searched_answer, track_file, without_of};
use cratarr_app::app::app_catalogue::AppCatalogue;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueProblems, CatalogueLines};

pub(crate) fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/file/{source}/{id}", get(file))
        .route("/api/filter", post(filter_list))
        .route("/api/collection", get(collection))
        // The library on a device (0101's point 16): bytes, as the rules crate reads them.
        .route("/api/index", get(device_index))
        .route("/api/index/changes", get(device_index_changes))
        .route("/api/index/covers", get(device_covers))
        .route("/api/index/covers/changes", get(device_cover_changes))
        .route("/api/index/own", get(device_own))
        .route("/api/index/sounds", get(device_sounds))
        .route("/api/index/sounds/changes", get(device_sound_changes))
        // A playlist's repairs, as its edits: everyone's while playlists are (decision 0051's third stage gives them
        // owners). The undo: a playlist's or crate's for everyone, the library's for the administrators (`undo`).
        .route("/api/repairs", get(repairs))
        .route("/api/repairs/apply", post(apply_repairs))
        .route("/api/repairs/relink", post(relink_line))
        .route("/api/libraries", get(libraries))
        .route("/api/search", get(search_all))
        .route("/api/search/beyond", get(search_beyond).post(search_beyond_asked))
        .route("/api/genres/aliases", get(genre_aliases))
}

pub(crate) fn admin_routes() -> Router<Arc<App>> {
    Router::new()
            .route("/api/library/find", get(library_find))
        .route("/api/analysis/import", post(analysis_import).layer(axum::extract::DefaultBodyLimit::disable()))
            // The 0.19 foundation's "analyse again": chosen tracks' files worked out again by the analysis pass, as a job.
            .route("/api/analysis/again", post(analysis_again))
            .route("/api/catalogue", get(catalogue_status))
            // Lost track ids started afresh (0101, the owner: a lost catalogue.sqlite stops Cratarr until this or a restore).
            .route("/api/catalogue/fresh-ids", post(catalogue_fresh_ids))
            // Health's Missing list: a track there is this one (A5), for good.
            .route("/api/missing/reconnect", post(reconnect_track))
            // Its Gone and All gone (retire now), and a held library's They are gone (its next scan let through once): SCENARIOS-LS.
            .route("/api/missing/gone", post(missing_gone))
            .route("/api/missing/accept", post(missing_accept))
            .route("/api/folders", get(browse_folders))
            .route("/api/folders/status", get(folder_status))
            .route("/api/folders/suggested", get(suggested_folders))
            .route("/api/catalogue/problems", get(catalogue_problems))
}

/// What `POST /api/missing/reconnect` answers (SCENARIOS-S3 T1: a named answer, from which its TypeScript is generated):
/// nothing more than that it was done.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
struct ReconnectAnswer {}

#[derive(Deserialize)]
struct Reconnect {
    /// The track on the Missing list, and the track it is.
    track: String,
    to: String,
}

/// A track on Health's Missing list is this one (A5): the take's way, for good, so its plays, hearts and lines follow it now.
async fn reconnect_track(ctx: Ctx, Json(b): Json<Reconnect>) -> Result<Json<ReconnectAnswer>, ApiError> {
    let notices = ctx.notices()?;
    let cat = ctx.app.library.catalogue();
    let (Some(goes), Some(stays)) = (cratarr_rules::ids::track_of(&b.track), cratarr_rules::ids::track_of(&b.to)) else {
        return Err(ToggleError::BadSettings("Name two tracks.".into()).into());
    };
    cratarr_core::run::spawn_blocking(move || -> anyhow::Result<()> {
        cat.file().write_blocking(|cat_tx| cat.reconnect(cat_tx, goes, stays))?;
        notices.library_changed(cratarr_core::run::job::ByHand::hand_edit().into())?;
        Ok(())
    })
    .await
    .map_err(|e| ToggleError::Refused(format!("{e}")))?
    .map_err(|e| ToggleError::Refused(format!("{e:#}")))?;
    Ok(Json(ReconnectAnswer {}))
}

#[derive(Deserialize)]
struct Gone {
    /// The tracks (`tr-`) of Missing music's gone list said to be gone.
    tracks: Vec<String>,
}

/// What `POST /api/missing/gone` answers (SCENARIOS-S3 T1: a named answer, from which its TypeScript is generated).
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
struct MissingGoneAnswer {
    retired: usize,
}

/// Gone, or All gone (SCENARIOS-LS LS02): each track named whose files are all gone retires now, its plays, hearts and ratings kept
/// on its id; the library built again so it leaves every list. `{ "retired": n }`: those that had a file again, or went already,
/// are skipped.
async fn missing_gone(ctx: Ctx, Json(b): Json<Gone>) -> Result<Json<MissingGoneAnswer>, ApiError> {
    let tracks: Vec<i64> = b.tracks.iter().filter_map(|t| cratarr_rules::ids::track_of(t)).collect();
    if tracks.is_empty() {
        return Err(ToggleError::BadSettings("Name a track.".into()).into());
    }
    let (notices, cat) = (ctx.notices()?, ctx.app.library.catalogue());
    let retired = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<usize> {
        let retired = cat.file().write_blocking(|cat_tx| cat.retire_gone(cat_tx, &tracks))?;
        if retired > 0 {
            notices.library_changed(cratarr_core::run::job::ByHand::hand_edit().into())?;
        }
        Ok(retired)
    })
    .await
    .map_err(|e| ToggleError::Refused(format!("{e}")))?
    .map_err(|e| ToggleError::Refused(format!("{e:#}")))?;
    Ok(Json(MissingGoneAnswer { retired }))
}

#[derive(Deserialize)]
struct Accept {
    /// The held library's folder, by its id for life as text (the `library:held` item's `folder`).
    folder: String,
}

/// What `POST /api/missing/accept` answers (SCENARIOS-S3 T1: a named answer, from which its TypeScript is generated).
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
struct MissingAcceptAnswer {
    folder: String,
}

/// They are gone (SCENARIOS-LS LS03): a held library's next scan goes through once, what it misses marked gone and its moves
/// paired; the scan started now. A folder not held is refused.
async fn missing_accept(ctx: Ctx, Json(b): Json<Accept>) -> Result<Json<MissingAcceptAnswer>, ApiError> {
    let folder = FolderKey::of_row(b.folder.trim().parse().map_err(|_| ToggleError::BadSettings("Name a held library.".into()))?);
    let cat = ctx.app.library.catalogue();
    let c = cat.clone();
    let through = cratarr_core::run::spawn_blocking(move || c.file().write_blocking(|cat_tx| c.let_walk_through(cat_tx, folder))).await.map_err(|e| ToggleError::Refused(format!("{e}")))?.map_err(|e| ToggleError::Refused(format!("{e:#}")))?;
    if !through {
        return Err(ToggleError::Refused("That library isn't held.".into()).into());
    }
    cat.poke();
    Ok(Json(MissingAcceptAnswer { folder: b.folder }))
}

#[derive(Deserialize)]
struct Again {
    /// The tracks (`tr-`) whose files the pass works out again.
    tracks: Vec<String>,
}

/// The "analyse again" job for chosen tracks (`app::analysis_again`): every file of each marked for the analysis pass, which works
/// them out anew at its pace. Answers the job's task (`common::started`); the same tracks asked while it runs follow it.
async fn analysis_again(ctx: Ctx, Json(b): Json<Again>) -> super::common::StartedAnswer {
    let tracks: Vec<i64> = b.tracks.iter().filter_map(|t| cratarr_rules::ids::track_of(t)).collect();
    if tracks.is_empty() {
        return Err(ToggleError::BadSettings("Name a track.".into()).into());
    }
    let account = ctx.account();
    super::common::started(cratarr_analyses::app::analysis_again::chosen(ctx.app.library.catalogue(), tracks, account.as_ref().map(AccountId::as_str)))
}

#[derive(Deserialize)]
struct ImportTo {
    /// The library folder as the server sees it (`/media/Music`).
    folder: String,
}

/// Analyses made elsewhere (decision 0035: a PC's pass), as JSON lines for one library folder, read as they
/// come (tens of MB): each taken while its file is as it was analysed. Answers with the counts.
async fn analysis_import(
    State(app): State<Arc<App>>,
    Query(q): Query<ImportTo>,
    body: axum::body::Body,
) -> Result<Json<cratarr_analyses::app::analysis_import::ImportCounts>, ApiError> {
    use cratarr_analyses::{
        app::analysis_import::folder_of, app::analysis_import::import_batch, app::analysis_import::ImportCounts,
    };
    use tokio_stream::StreamExt;
    const BATCH: usize = 500;
    let cat = app.library.catalogue();
    let folder = folder_of(&cat, &q.folder).ok_or_else(|| ToggleError::Refused(format!("{} is not one of the library's folders.", q.folder)))?;
    let flush = |lines: Vec<Vec<u8>>, counts: ImportCounts| {
        let cat = cat.clone();
        async move {
            cratarr_core::run::spawn_blocking(move || {
                let mut counts = counts;
                import_batch(&cat, FolderKey::of_row(folder), &lines, &mut counts).map(|_| counts)
            })
            .await
            .map_err(|e| ToggleError::Upstream(anyhow::anyhow!("{e}")))?
            .map_err(ToggleError::from)
        }
    };
    let mut counts = ImportCounts::default();
    let (mut rest, mut lines): (Vec<u8>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ToggleError::Refused(format!("The upload broke off: {e}")))?;
        rest.extend_from_slice(&chunk);
        while let Some(i) = rest.iter().position(|b| *b == b'\n') {
            lines.push(rest.drain(..=i).collect());
        }
        if lines.len() >= BATCH {
            counts = flush(std::mem::take(&mut lines), counts).await?;
        }
    }
    if !rest.is_empty() {
        lines.push(rest);
    }
    counts = flush(lines, counts).await?;
    tracing::info!("analysis import into {}: {counts:?}", q.folder);
    Ok(Json(counts))
}

/// The Filter sheet (decision 0061): which of the list in view's items pass these conditions, how many of how many,
/// and the list's axes with their values and counts.
async fn filter_list(
    State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>,
    Query(f): Query<Follow>,
    Json(r): Json<cratarr_app::app::filter::Request>,
) -> Result<Json<cratarr_app::app::filter::Filtered>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    Ok(Json(cratarr_app::app::filter::filter(&app, f.source.as_deref(), r, acting).await?))
}

#[derive(Deserialize)]
struct FileAs {
    /// `opus`: a lossless track as a smaller copy (decision 0033, step 4); a lossy one comes as it is.
    #[serde(default, rename = "as")]
    as_: Option<String>,
    /// The copy to hear, a library's id, as `/api/stream` takes it: a player on this address asks it of every track of a queue
    /// started from that copy.
    #[serde(default)]
    from: Option<String>,
}

/// A track's file as it is, with byte ranges: for a native player (the Android app's, decision 0031 amended), which
/// seeks in the file itself and plays gapless from its own headers. With `?as=opus`, a lossless track's smaller copy:
/// the app's stream on mobile data and its smaller downloads, kept on the NAS (`opus_copies`) so it has a length and
/// ranges too.
async fn file(ctx: Ctx, Path((source, id)): Path<(String, String)>, Query(q): Query<FileAs>, headers: HeaderMap) -> Response {
    let app = ctx.app.clone();
    // A preview as it is, whatever form was asked: it is lossy already, and never copied (decision 0071).
    if source == cratarr_outside::bandcamp_ids::SOURCE {
        return bandcamp_relay(ctx.served.as_deref(), &id, headers.get(header::RANGE).and_then(|v| v.to_str().ok()), 0, &ctx.acting).await;
    }
    let who = ctx.listener_from(q.from.as_deref()).await;
    let source_id = (source.clone(), id.clone());
    let path = match track_file(&app, who.clone(), source, id).await {
        Ok((path, _, _)) => path,
        Err(why) => return why,
    };
    if q.as_.as_deref() == Some("opus") {
        // Its gains and its shown title (one rule per shown fact), as the library serves the track to who asks.
        let (gain, title) = served_song(&app, &who, &source_id.0, &source_id.1).await.map_or((None, None), |s| (s.replay_gain, Some(s.title)));
        let copy = match &app.opus_copies {
            Some(copies) => copies.serve(path.clone(), copy_gains(gain.as_ref()), title, &headers).await,
            None => opus_copy(path.clone(), gain, title).await,
        };
        if let Some(copy) = copy {
            return copy;
        }
    }
    cratarr_playing::files::serve_file(&path, &headers, false).await
}

/// A lossless file as Ogg Opus, made as it is sent (no length, no ranges: downloads take it whole), named by `title`.
/// `None` for a file that is not lossless.
async fn opus_copy(path: std::path::PathBuf, gain: Option<cratarr_index::serve::api::ReplayGain>, title: Option<String>) -> Option<Response> {
    let gains = gain.map_or((None, None), |g| (g.track_gain, g.album_gain));
    if !cratarr_media::convert::is_lossless(&path).await {
        return None;
    }
    let permit = cratarr_media::opus_copy_base::COPIES.acquire().await.ok()?;
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(4);
    cratarr_core::run::spawn_blocking(move || {
        let failed = tx.clone();
        let out = ChannelWriter { tx, buf: Vec::with_capacity(ChannelWriter::PIECE) };
        if let Err(e) = cratarr_media::opus_copy_base::copy(&path, out, gains, title.as_deref()) {
            let stopped = e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe);
            if !stopped {
                tracing::warn!("Opus copy of {}: {e:#}", path.display());
                // The body has started: an error breaks it off, so the download fails instead of keeping half a file.
                let _ = failed.blocking_send(Err(std::io::Error::other(format!("{e:#}"))));
            }
        }
        drop(permit);
    });
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/ogg"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Some((headers, axum::body::Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx))).into_response())
}

async fn collection(State(app): State<Arc<App>>, Query(f): Query<Follow>) -> Json<cratarr_base::app::collection::CollectionView> {
    let mut v = app.collection.list(f.source.as_deref()).await;
    // Classical (0.10), as the Library's albums say it.
    for s in &mut v.sources {
        cratarr_records::app::classical::tell(app.served.as_ref().map(|s| s.library.clone()), app.served.as_ref().map(|s| s.userdata.clone()), &s.id, &mut s.albums).await;
        if let Some(served) = &app.served {
            cratarr_record_writes::app::file_facts::tell(&served.library, served.catalogue(), &served.userdata, &app.differ, &s.id, &mut s.albums);
        }
    }
    Json(v)
}

async fn repairs(State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>) -> Result<Json<Repairs>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    Ok(Json(app.playlists.repairs(acting).await.map_err(ToggleError::from)?))
}

/// `{"kind":"safe"}` applies every safe repair (`"playlists": [...]`: only theirs, the panel's Repair tab, decision
/// 0025); `{"kind":"one", playlist, from, to}` applies a single offered one.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum ApplyRequest {
    Safe {
        #[serde(default)]
        playlists: Option<Vec<String>>,
    },
    One { playlist: String, from: String, to: String },
}

async fn apply_repairs(State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>, Json(req): Json<ApplyRequest>) -> Result<Json<Repaired>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    let (only, within) = match req {
        ApplyRequest::Safe { playlists } => (None, playlists),
        ApplyRequest::One { playlist, from, to } => (Some(Repair { playlist, from, to }), None),
    };
    let (changed, undo) = app.playlists.apply_repairs(only, within.as_deref(), acting).await?;
    Ok(Json(Repaired { playlists: changed, undo }))
}

/// What `POST /api/repairs/apply` and `POST /api/repairs/relink` answer (SCENARIOS-S3 T2: generated for the page): the
/// playlists changed, and the undo of the change (decision 0026), none where nothing changed.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct Repaired {
    playlists: Vec<String>,
    undo: Option<String>,
}

#[derive(Deserialize)]
struct RelinkRequest {
    playlist: String,
    from: String,
    to: String,
}

/// A playlist's missing line pointed at a track Health found for it (its missing tracks; no repair offered it).
async fn relink_line(State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>, Json(req): Json<RelinkRequest>) -> Result<Json<Repaired>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    let (changed, undo) = app.playlists.relink(Repair { playlist: req.playlist, from: req.from, to: req.to }, acting).await?;
    Ok(Json(Repaired { playlists: changed, undo }))
}

/// The whole index for the account asking (`app::device_index`).
async fn device_index(ctx: Ctx, headers: HeaderMap) -> Result<Response, ApiError> {
    use cratarr_app::{app::device_index::read, app::device_index::takes_gzip};
    Ok(read(&ctx.app, ctx.serve()?, ctx.app.pictures(), ctx.account().map(|a| a.to_string()), takes_gzip(&headers)).await?.into_response())
}

#[derive(Deserialize)]
struct IndexSince {
    since: i64,
}

/// What a device at `since` lacks of the account's index: bytes to apply, nothing, or start again (`app::device_index`).
async fn device_index_changes(ctx: Ctx, headers: HeaderMap, Query(q): Query<IndexSince>) -> Result<Response, ApiError> {
    use cratarr_app::{app::device_index::changes, app::device_index::takes_gzip};
    Ok(changes(&ctx.app, ctx.serve()?, ctx.app.pictures(), ctx.account().map(|a| a.to_string()), q.since, takes_gzip(&headers)).await?.into_response())
}

/// Every small cover made so far, as one bundle (`app::device_covers`).
async fn device_covers(ctx: Ctx) -> Result<Response, ApiError> {
    Ok(cratarr_app::app::device_covers::read(ctx.serve()?).await?.into_response())
}

/// What changed of the covers after `since`: as `device_index_changes`.
async fn device_cover_changes(ctx: Ctx, Query(q): Query<IndexSince>) -> Result<Response, ApiError> {
    Ok(cratarr_app::app::device_covers::changes(ctx.serve()?, q.since).await?.into_response())
}

/// The fits and counts of the account asking (`app::device_index`).
async fn device_own(ctx: Ctx, headers: HeaderMap) -> Result<Response, ApiError> {
    use cratarr_app::{app::device_index::own, app::device_index::takes_gzip};
    Ok(own(&ctx.app, ctx.account().map(|a| a.to_string()), takes_gzip(&headers), &ctx.acting).await?.into_response())
}

/// Every sound the account can see, eight bits each (`app::device_index`).
async fn device_sounds(ctx: Ctx, headers: HeaderMap) -> Result<Response, ApiError> {
    use cratarr_app::{app::device_index::sounds, app::device_index::takes_gzip};
    Ok(sounds(&ctx.app, ctx.serve()?, ctx.app.pictures(), ctx.account().map(|a| a.to_string()), takes_gzip(&headers)).await?.into_response())
}

/// What of the sounds a device at `since` lacks: as `device_index_changes`.
async fn device_sound_changes(ctx: Ctx, headers: HeaderMap, Query(q): Query<IndexSince>) -> Result<Response, ApiError> {
    use cratarr_app::{app::device_index::sound_changes, app::device_index::takes_gzip};
    Ok(sound_changes(&ctx.app, ctx.serve()?, ctx.app.pictures(), ctx.account().map(|a| a.to_string()), q.since, takes_gzip(&headers)).await?.into_response())
}

/// The servers and their music libraries, each with its use, for everyone (the filter): no secrets, values or folders.
/// Each source's libraries for whoever asks (SCENARIOS-S3 T2): its settings' list, then each account's own music (0101 point 9).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LibrariesView {
    pub sources: Vec<LibrariesOf>,
}

/// One source's libraries: what its server calls them, and how each is used here.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct LibrariesOf {
    pub id: String,
    pub label: String,
    #[cfg_attr(test, ts(inline))]
    pub status: ServerNamed,
    pub server_libraries: Vec<ServerLibraryListed>,
    pub libraries: Vec<LibraryListed>,
}

/// The name its server goes by, where it said one.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ServerNamed {
    pub server_name: Option<String>,
}

/// A library on the server: one the settings placed, or an account's own music, by its id and name.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum ServerLibraryListed {
    Placed(cratarr_store::placement::PlacedLibrary),
    Own { id: String, name: String },
}

/// A library's use here: as the settings keep it, or an account's own music (`mine`: the asker's).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum LibraryListed {
    Set(cratarr_store::settings::LibrarySetting),
    Own {
        id: String,
        #[cfg_attr(test, ts(type = "\"own\""))]
        kind: &'static str,
        mine: bool,
    },
}

async fn libraries(State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>) -> Result<Json<LibrariesView>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    let v = app.settings.view(acting).await.map_err(ToggleError::from)?;
    let sources = v
        .sources
        .iter()
        .map(|s| {
            // Beside the settings' list, each account's own music (0101 point 9), named for whoever asks.
            let own = app.own_music_seen(&s.id, acting);
            let libraries = s.libraries.0.iter().cloned().map(LibraryListed::Set).chain(own.iter().map(|(id, _, mine)| LibraryListed::Own { id: id.clone(), kind: "own", mine: *mine })).collect();
            let server_libraries = s.server_libraries.iter().cloned().map(ServerLibraryListed::Placed).chain(own.iter().map(|(id, name, _)| ServerLibraryListed::Own { id: id.clone(), name: name.clone() })).collect();
            LibrariesOf { id: s.id.clone(), label: s.label.clone(), status: ServerNamed { server_name: s.status.server_name.clone() }, server_libraries, libraries }
        })
        .collect();
    Ok(Json(LibrariesView { sources }))
}

/// `?path=`: a folder of Cratarr's (none: the top, its mounts).
#[derive(Deserialize)]
struct FolderAt {
    path: Option<String>,
}

/// The folder browser (decision 0044): what Cratarr can see at a place, to add a folder.
async fn browse_folders(State(app): State<Arc<App>>, Query(q): Query<FolderAt>) -> Response {
    let data = app.library.data_dir().map(str::to_string);
    match cratarr_core::run::spawn_blocking(move || cratarr_base::folders::browse(q.path.as_deref(), &cratarr_base::folders::roots(data.as_deref()))).await {
        Ok(Ok(listing)) => Json(listing).into_response(),
        Ok(Err(why)) => refused(StatusCode::BAD_REQUEST, why),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// What `GET /api/folders/suggested` answers (SCENARIOS-S3 T1: a named answer, from which its TypeScript is generated).
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
struct SuggestedFoldersAnswer {
    folders: Vec<String>,
}

/// The music folders Cratarr found under its mounts that are not chosen yet, nor inside or around a chosen one
/// (decision 0044): the browser's suggestions.
async fn suggested_folders(State(app): State<Arc<App>>) -> Response {
    let (chosen, data) = (app.library.chosen_folders(), app.library.data_dir().map(str::to_string));
    match cratarr_core::run::spawn_blocking(move || cratarr_app::source::cratarr::suggested_folders(&chosen, data.as_deref())).await {
        Ok(found) => Json(SuggestedFoldersAnswer { folders: found.iter().map(|p| p.display().to_string()).collect::<Vec<_>>() }).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A folder's row (decision 0044): whether it is there and writable, its free space, and the tracks Cratarr knows in it.
/// A chosen folder's row (SCENARIOS-S3 T2): whether it is there and writable, the bytes free on its disk, and the tracks the
/// catalogue holds in it (none: none known there).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct FolderStatus {
    pub exists: bool,
    pub writable: bool,
    pub free: Option<u64>,
    pub tracks: Option<u64>,
}

async fn folder_status(State(app): State<Arc<App>>, Query(q): Query<FolderAt>) -> Response {
    let Some(path) = q.path.filter(|p| !p.trim().is_empty()) else {
        return refused(StatusCode::BAD_REQUEST, "Which folder?");
    };
    let (cat, data) = (app.library.catalogue(), app.library.data_dir().map(str::to_string));
    let looked = cratarr_core::run::spawn_blocking(move || {
        let roots = cratarr_base::folders::roots(data.as_deref());
        // A folder that is gone is still told about (its row says so); one outside the mounts is not looked at.
        let there = cratarr_base::folders::inside(&path, &roots);
        if there.is_none() && std::path::Path::new(&path).exists() {
            return Err("Cratarr cannot see that folder.".to_string());
        }
        let dir = there.unwrap_or_else(|| std::path::PathBuf::from(&path));
        let tracks = cat.tracks_per_folder().ok().and_then(|all| all.into_iter().find(|(p, _)| *p == dir || p.as_path() == std::path::Path::new(&path)).map(|(_, n)| n));
        Ok((cratarr_base::folders::status(&dir), tracks))
    })
    .await;
    match looked {
        Ok(Ok((s, tracks))) => Json(FolderStatus { exists: s.exists, writable: s.writable, free: s.free, tracks }).into_response(),
        Ok(Err(why)) => refused(StatusCode::BAD_REQUEST, why),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn catalogue_status(State(app): State<Arc<App>>) -> Result<Json<cratarr_catalogue::catalogue_ext::folders::Status>, ApiError> {
    let c = app.library.catalogue();
    let status = cratarr_core::run::spawn_blocking(move || c.status()).await.map_err(|e| ToggleError::Upstream(anyhow::anyhow!("{e}")))?;
    Ok(Json(status.map_err(ToggleError::from)?))
}

/// Lost track ids started afresh (`Library::fresh_track_ids`): where the new ids begin and what still names old tracks.
async fn catalogue_fresh_ids(State(app): State<Arc<App>>) -> Result<Json<cratarr_base::app::library::FreshIds>, ApiError> {
    let lib = app.library.clone();
    let fresh = cratarr_core::run::spawn_blocking(move || cratarr_playing::app::library::fresh_track_ids(&lib)).await.map_err(|e| ToggleError::Upstream(anyhow::anyhow!("{e}")))?;
    Ok(Json(fresh.map_err(ToggleError::from)?))
}

/// The files with a problem: 500 of each kind at most (`Catalogue::problems`), so each kind's Health panel lists its own.
async fn catalogue_problems(State(app): State<Arc<App>>) -> Result<Json<Vec<cratarr_catalogue::catalogue_ext::folders::Problem>>, ApiError> {
    let c = app.library.catalogue();
    let list = cratarr_core::run::spawn_blocking(move || c.problems(500)).await.map_err(|e| ToggleError::Upstream(anyhow::anyhow!("{e}")))?;
    Ok(Json(list.map_err(ToggleError::from)?))
}

#[derive(Deserialize)]
struct FindQuery {
    #[serde(default)]
    q: String,
    /// A missing playlist line: found again by what it says (`app::refind`), not by words.
    line: Option<String>,
}

/// How many tracks a search of the library for a missing line weighs, and shows.
const REFIND_WEIGH: usize = 60;
const REFIND_SHOWN: usize = 10;

/// Tracks of Cratarr's own library for a playlist's missing line (Health's missing tracks, to point the line at one:
/// the owner, 2026-10-23), each with its playlist line. By the line (`line`; the owner, 2026-10-24: the words were too
/// strict): the same title at heart by the same artist, wherever it lies now, the best first, `sure` on the one
/// answer when there is one; else by words (`q`), at most 20, the library's search's order.
/// A track of the library found for words or a missing line, with its playlist line; `sure` on the one answer for a line.
#[derive(Debug, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct FoundTrack {
    id: String,
    title: String,
    artist: String,
    album: String,
    album_id: String,
    line: String,
    sure: bool,
}

async fn library_find(ctx: Ctx, Query(q): Query<FindQuery>) -> Result<Json<Vec<FoundTrack>>, ApiError> {
    let app = ctx.app.clone();
    let served = ctx.serve()?;
    let (lib, cat, query, line) = (served.library.clone(), app.library.catalogue(), q.q.clone(), q.line.clone());
    let found = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<Vec<FoundTrack>> {
        let songs = match &line {
            Some(line) => {
                use cratarr_playlists::app::refind;
                let said = refind::said(line);
                let title = refind::core(&said.title);
                // By artist and title, then by the title alone (a track now on a compilation, its artist credited
                // otherwise there), each once.
                let mut seen = std::collections::HashSet::new();
                let mut scored = Vec::new();
                for words in [format!("{} {title}", refind::normal(&said.artist)), title.clone()] {
                    let (_, _, songs) = lib.search(words.trim(), (0, 0), (0, 0), (REFIND_WEIGH, 0), None)?;
                    for s in songs {
                        if seen.insert(s.id.clone())
                            && let Some(points) = refind::score(&said, &s.title, &s.artist, &s.album)
                        {
                            scored.push((points, s));
                        }
                    }
                }
                scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
                scored.truncate(REFIND_SHOWN);
                scored
            }
            None => lib.search(query.trim(), (0, 0), (0, 0), (20, 0), None)?.2.into_iter().map(|s| (0, s)).collect(),
        };
        // The one answer: the best, alone at its points, with the same title and artist.
        let sure = line.is_some() && songs.first().is_some_and(|(p, _)| *p >= 7 && songs.get(1).is_none_or(|(q, _)| q < p));
        let songs: Vec<_> = songs.into_iter().map(|(_, s)| s).collect();
        let ids: Vec<String> = songs.iter().map(|s| s.id.clone()).collect();
        let places = lib.song_places(&ids)?;
        Ok(songs
            .into_iter()
            .filter_map(|s| {
                let (folder, rel) = places.get(&s.id)?;
                let line = cat.line_of(FolderKey::of_row(*folder), rel)?;
                Some(FoundTrack { id: s.id, title: s.title, artist: s.artist, album: s.album, album_id: s.album_id, line, sure: false })
            })
            .enumerate()
            .map(|(i, t)| FoundTrack { sure: sure && i == 0, ..t })
            .collect())
    })
    .await
    .map_err(anyhow::Error::from)
    .and_then(|r| r)
    .map_err(ToggleError::from)?;
    Ok(Json(found))
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
    /// Which kinds, comma-separated (album, artist, track, genre, playlist, crate; work, 0.12; missing, requested,
    /// spotify, suggested, excluded); all when none.
    #[serde(default)]
    kinds: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    /// Show all (0076): a page of one kind from here.
    #[serde(default)]
    offset: Option<usize>,
}

/// One search, answered by kind and merged (decision 0072): `{ q, groups: { kind: { total, items } }, top }`.
/// The libraries switched off come as `without` (`without_of`): counts and crates of those switched on.
async fn search_all(State(app): State<Arc<App>>, who: Option<axum::Extension<cratarr_domain::serve::who::Who>>, Query(s): Query<SearchQuery>, RawQuery(raw): RawQuery) -> Result<Json<cratarr_domain::app::search_base::Answer>, ApiError> {
    // Who acts: who the access check let through (A2), else Cratarr's own work (an open route).
    let acting = &who.map_or(cratarr_domain::serve::who::Acting::Cratarr, |axum::Extension(w)| cratarr_domain::serve::who::Acting::of(&w));
    let kinds: Vec<String> = s.kinds.unwrap_or_default().split(',').map(str::trim).filter(|k| !k.is_empty()).map(str::to_string).collect();
    let mut answer = cratarr_search::app::search::search(&app, &s.q, &kinds, s.limit.unwrap_or(cratarr_search::app::search::LIMIT), s.offset.unwrap_or(0), &without_of(raw.as_deref()), acting)
        .await
        .map_err(|e| ToggleError::Refused(format!("{e:#}")))?;
    // PIC.2: an artist's row carries its one picture, its cover that field's address alone (none for the stand-in).
    let ids: Vec<String> = answer.groups.values().flat_map(|g| g.items.iter()).chain(answer.top.iter()).filter(|i| i.kind == cratarr_domain::app::search_base::SearchKind::Artist).filter_map(|i| i.id.clone()).collect();
    if !ids.is_empty() {
        let pictures = artist_pictures(&app, ids).await;
        for item in answer.groups.values_mut().flat_map(|g| g.items.iter_mut()).chain(answer.top.iter_mut()).filter(|i| i.kind == cratarr_domain::app::search_base::SearchKind::Artist) {
            if let Some(p) = item.id.as_ref().and_then(|id| pictures.get(id)) {
                item.cover = p.url.clone();
                item.picture = Some(p.clone());
            }
        }
    }
    Ok(Json(answer))
}

/// The library's genres with the other names they go by (0.12: one matcher, genre aliases, the hand-kept list), those
/// with none left out: `{"<genre as in the library>": ["alias", …]}`, each genre's `aliases` for the page's matcher.
async fn genre_aliases(State(app): State<Arc<App>>) -> Result<Json<std::collections::BTreeMap<String, Vec<String>>>, ApiError> {
    Ok(Json(cratarr_search::app::search::genre_aliases(&app).await.map_err(ToggleError::from)?))
}

/// Beyond the library (0076, the unindexed universe; C57): MusicBrainz's albums and Discogs' masters for the words, each album
/// once by reference alone (`beyond::albums`: never by a name), each with where it was found, the record that holds it where one
/// does, `have` by the one had rule on that record, and its request. MusicBrainz's artists beside, each with the artist who holds
/// their MusicBrainz id. A page of `limit` from `offset`; kept per query in memory, a cache: nothing is made when it answers. A
/// source that failed is named (`no_list`, A1.3); where what is here could not be read, `known: false` and no row says had or not.
async fn search_beyond(ctx: Ctx, Query(s): Query<SearchQuery>) -> Result<Response, ApiError> {
    let (limit, offset) = search_page(s.limit, s.offset);
    kept_search_answer(&ctx, &s.q, &[], &[], limit, offset).await
}

/// A typed search (LK.D8): its words, its page, the sources asked and the kinds listed (each a set; none: the defaults).
#[derive(Default, Deserialize)]
pub(crate) struct SearchAsked {
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) limit: Option<usize>,
    #[serde(default)]
    pub(crate) offset: Option<usize>,
    #[serde(default)]
    sources: Vec<String>,
    #[serde(default)]
    kinds: Vec<String>,
}

impl SearchAsked {
    /// These words' page, of every source and kind.
    pub(crate) fn of(q: String, limit: Option<usize>, offset: Option<usize>) -> Self {
        Self { q, limit, offset, ..Self::default() }
    }
}

/// What a typed search comes to at once: the answer kept for it (none for no words), or its job's task, begun or joined.
pub(crate) enum Typed {
    Kept(Box<cratarr_search::app::beyond::BeyondFound>),
    Asked(Option<cratarr_runner::Task>),
}

/// What `POST /api/search/beyond` answers (SCENARIOS-S3 T1: a named answer, from which its TypeScript is generated), while it is read: the task the page follows, none where it has gone already.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
struct SearchBeyondAskedAnswer {
    task: Option<cratarr_runner::Task>,
}

/// `POST /api/search/beyond { q, limit, offset, sources?, kinds? }` (SCENARIOS-LOOKUPS LK.D8): the answer kept for that query within
/// its 600 s, 200; else 202 `{ task }` at once, one Cratarr-owned job a folded query (`lookups::search_key`), whoever asks: a second
/// asker follows the first's job, another query runs beside it. A reading key's is refused at the door. Nothing asked here.
async fn search_beyond_asked(ctx: Ctx, Json(b): Json<SearchAsked>) -> Result<Response, ApiError> {
    Ok(match typed_search(&ctx.app, &ctx.serve()?, b, ctx.account().as_ref().map(AccountId::as_str).unwrap_or_default()).await {
        Typed::Kept(found) => Json(*found).into_response(),
        Typed::Asked(task) => (StatusCode::ACCEPTED, Json(SearchBeyondAskedAnswer { task })).into_response(),
    })
}

/// A typed search for the page and the MCP server alike (LK.D8): the answer kept for it within its time, else its one job, begun or
/// joined and followed by `account`. Nothing asked here.
pub(crate) async fn typed_search(app: &Arc<App>, serve: &Arc<cratarr_served::serve::Serve>, b: SearchAsked, account: &str) -> Typed {
    let (limit, offset) = search_page(b.limit, b.offset);
    let Some(key) = cratarr_domain::lookups::search_key(&b.q, &b.sources, &b.kinds, limit, offset) else {
        return Typed::Kept(Box::new(cratarr_search::app::beyond::BeyondFound { q: b.q.trim().to_string(), albums: Vec::new(), artists: Vec::new(), known: None, no_list: Vec::new(), asking: Vec::new() }));
    };
    if let Some(found) = cratarr_search::app::beyond::kept_search(&key, cratarr_core::app::moment::now_secs()) {
        return Typed::Kept(Box::new(searched_answer(app, serve, &found, &b.kinds).await));
    }
    if let Ok(handle) = cratarr_runner::runner().begin_keyed(cratarr_search::app::beyond::SEARCH_KIND, &key, None) {
        let (app, s, k) = (app.clone(), serve.clone(), key.clone());
        let _ = cratarr_runner::jobs::run(Arc::new(handle), move |running| search_job(app, s, b.q.trim().to_string(), limit, offset, b.sources, b.kinds, k, running));
    }
    Typed::Asked(cratarr_runner::runner().follow(cratarr_search::app::beyond::SEARCH_KIND, &key, account))
}

/// A typed search's job (LK.D8): MusicBrainz's albums and artists and Discogs' masters for the words (each source asked where the
/// search names it, each in its own turn; their in-memory answers a query's ten minutes); Beyond's day listing of its artists (C57);
/// its result the answer as `searched_answer` reads it. While one source is still asked, its result is
/// the other's rows (`asking` says whom it waits for). Kept by the search's key only where no source failed.
#[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
async fn search_job(app: Arc<App>, serve: Arc<cratarr_served::serve::Serve>, q: String, limit: usize, offset: usize, sources: Vec<String>, kinds: Vec<String>, key: String, running: Arc<cratarr_runner::jobs::Running>) -> anyhow::Result<serde_json::Value> {
    use cratarr_core::app::moment::now_secs;
    let by = cratarr_outside::app::outside::By::job(&serve.outside, running.job());
    let asks = |s: &str| sources.is_empty() || sources.iter().any(|x| x.eq_ignore_ascii_case(s));
    let mut found = cratarr_search::app::beyond::Searched::begun(&q, &asks);
    let dc = cratarr_records::app::discogs::Discogs::with(serve.userdata.clone());
    let mb = cratarr_discover::app::discover::musicbrainz_found(&q, (offset + limit).min(100), by.clone());
    let discogs = cratarr_records::app::discogs::found_masters(&dc, &q, limit, offset, by.clone());
    tokio::pin!(mb, discogs);
    let of = found.asking.len() as u64;
    while !found.asking.is_empty() {
        tokio::select! {
            mb = &mut mb, if found.asking.contains(&"musicbrainz") => found.heard_musicbrainz(mb, &serve.outside, now_secs(), limit, offset),
            discogs = &mut discogs, if found.asking.contains(&"discogs") => found.heard_discogs(discogs, &serve.outside, now_secs()),
        }
        if !found.asking.is_empty() {
            running.found(&searched_answer(&app, &serve, &found, &kinds).await);
            // A new step is told at once, what was found with it.
            running.step("Waiting for the other source", of - found.asking.len() as u64, Some(of));
        }
    }
    // Words no row holds may be a track's (DSC-3): the rows so far told, Discogs asked last.
    if offset == 0 && asks("discogs") && found.may_be_a_track() {
        found.asking = vec!["discogs"];
        running.found(&searched_answer(&app, &serve, &found, &kinds).await);
        running.step("Looking for a track of that name", of, Some(of + 1));
        found.heard_tracks(cratarr_records::app::discogs::found_by_track(&dc, &q, by.clone()).await);
    }
    found.at = now_secs();
    cratarr_search::app::beyond::keep_listed(&found.artists, found.at);
    if found.whole() {
        cratarr_search::app::beyond::keep_search(&key, found.clone());
    }
    Ok(serde_json::to_value(searched_answer(&app, &serve, &found, &kinds).await)?)
}

/// SCENARIOS-S3 T2 (family 4b): a folder's status and the libraries, as their types, are the `json!` they were.
#[cfg(test)]
mod answers_tests {
    use serde_json::{json, to_value};

    #[test]
    fn a_folders_status_is_its_json_as_a_type() {
        let st = super::FolderStatus { exists: true, writable: false, free: Some(1_000), tracks: None };
        assert_eq!(to_value(&st).unwrap(), json!({ "exists": true, "writable": false, "free": 1_000, "tracks": null }));
    }

    #[test]
    fn the_libraries_are_their_json_as_types() {
        use cratarr_store::{placement::PlacedLibrary, settings::LibrarySetting};
        let set: LibrarySetting = serde_json::from_value(json!({ "id": "1", "kind": "main", "name": "Music" })).unwrap();
        let placed = PlacedLibrary { id: "1".into(), name: "Music".into(), folders: vec!["/music".into()], paths: vec!["/data/music".into()], read_only: false };
        let of = super::LibrariesOf {
            id: "jf".into(),
            label: "Jellyfin".into(),
            status: super::ServerNamed { server_name: Some("Home".into()) },
            server_libraries: vec![super::ServerLibraryListed::Placed(placed.clone()), super::ServerLibraryListed::Own { id: "own:ann".into(), name: "Ann's music".into() }],
            libraries: vec![super::LibraryListed::Set(set.clone()), super::LibraryListed::Own { id: "own:ann".into(), kind: "own", mine: true }],
        };
        assert_eq!(
            to_value(super::LibrariesView { sources: vec![of] }).unwrap(),
            json!({ "sources": [{
                "id": "jf",
                "label": "Jellyfin",
                "status": { "server_name": "Home" },
                "server_libraries": [to_value(&placed).unwrap(), { "id": "own:ann", "name": "Ann's music" }],
                "libraries": [to_value(&set).unwrap(), { "id": "own:ann", "kind": "own", "mine": true }],
            }] })
        );
    }
}
