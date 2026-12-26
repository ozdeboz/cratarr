//! A cover as the routes answer it: the picture `discography::pictures` reads, with its print as its tag (decision 0030).

use std::sync::Arc;

use anyhow::Result;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use cratarr_discography::pictures::{cover_bytes, sized_cover};
use cratarr_index::serve::library::Library;
use cratarr_store::catalogue::Catalogue;

/// An album's (or a song's, or an artist's) cover, at most `size` pixels on its longer side when asked. An id with
/// the current fingerprint may be kept for good; any other is to be checked again (Navidrome's rule, see `art`).
pub async fn answered(library: &Arc<Library>, catalogue: &Arc<Catalogue>, id: &str, size: Option<u32>, headers: &HeaderMap) -> Result<Response> {
    let (held, want) = (library.clone(), id.to_string());
    let (album, asked) = cratarr_core::run::spawn_blocking(move || held.art_album(&want)).await??;
    let Some(album) = album else { return Ok(StatusCode::NOT_FOUND.into_response()) };
    // The library's word on its print: a 304 costs no read of the picture (finding 87).
    let print = library.cover_stamps_ready().await.get(&album).cloned().unwrap_or_default();
    let etag = format!("\"{print}-{}\"", size.unwrap_or(0));
    let lasting = !print.is_empty() && asked.as_deref() == Some(print.as_str());
    let cache = HeaderValue::from_static(if lasting { "public, max-age=31536000, immutable" } else { "no-cache" });
    let head = |ct: &str| {
        [
            (header::CACHE_CONTROL, cache.clone()),
            (header::ETAG, HeaderValue::from_str(&etag).unwrap_or(HeaderValue::from_static("\"\""))),
            (header::CONTENT_TYPE, HeaderValue::from_str(ct).unwrap_or(HeaderValue::from_static("image/jpeg"))),
        ]
    };
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|h| cratarr_media::covers::etag_matches(h, &etag)) {
        return Ok((StatusCode::NOT_MODIFIED, head("image/jpeg")).into_response());
    }
    let found = match size {
        Some(size) => sized_cover(library, catalogue, &album, size).await?,
        None => cover_bytes(library, catalogue, &album).await?,
    };
    Ok(match found {
        Some((ct, bytes)) => (head(&ct), bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    })
}
