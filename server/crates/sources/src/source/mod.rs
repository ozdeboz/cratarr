//! Music sources: two plugins here, Jellyfin and Subsonic; the types and the `Source` trait below (SPLIT-PLAN 5.2).

use anyhow::{Context, Result, bail};
use cratarr_core::{source::Field, source::FieldKind, source::Values, source::text};

pub mod jellyfin;
pub mod subsonic;

/// Where the server is, as Settings asks it of either.
fn address_field() -> Field {
    Field { key: "url", label: "Server address", kind: FieldKind::Url, required: true, help: None, bound_to: &[] }
}

/// The address saved for [`address_field`], no slash at its end; not a web address: refused, saying so.
fn address_of(values: &Values) -> Result<&str> {
    let url = text(values, "url").context("the server address is required")?.trim_end_matches('/');
    if !url.starts_with("http://") && !url.starts_with("https://") {
        bail!("the server address must start with http:// or https://");
    }
    Ok(url)
}
