//! Who a stream is for, and the file that plays for them (`copies::copy_for`). Made once per request, before any blocking
//! work (a task handed work does not carry the request, `who`), and held through it: a stream, its waveform, its beats
//! and its gain are five requests a track, and a wind asks for up to 64 tracks at once.
use cratarr_domain::ids::AccountId;
use std::sync::Arc;
use super::copies::Viewer;
use super::library::Library;

/// Who asks. The default is no one, with no library to ask: what the app's tests without one have, and any file will do.
#[derive(Clone, Default)]
pub struct Listener {
    /// None: no one in particular (a signed link while signing in is required, work of its own): the row copy.
    pub account: Option<AccountId>,
    /// The catalogue folders of the libraries they have off.
    pub off: Vec<i64>,
    /// The library this one request asks to hear, whoever asks: an intake card's snippets are of the copy waiting, and a queue
    /// started from a copy asks for it on every stream. It lasts as long as the request.
    pub from: Option<i64>,
    pub library: Option<Arc<Library>>,
}

impl Listener {
    /// Who a stream for `account` is for (none: no one in particular), `off` the catalogue folders its switches leave out, as the
    /// libraries say them (base's `Library::listener`, which asks this).
    pub fn of(library: &Arc<Library>, account: Option<&str>, off: Vec<i64>) -> Self {
        let mut who = Listener { library: Some(library.clone()), ..Default::default() };
        let Some(name) = account else { return who };
        who.account = Some(AccountId::from_raw(name.to_string()) /* I2: index next */);
        who.off = off;
        who
    }

    /// As `copy_for` takes it: none for no one in particular, unless the request named a copy.
    pub fn viewer(&self) -> Option<Viewer> {
        (self.account.is_some() || self.from.is_some()).then_some(Viewer { from: self.from })
    }

    /// Which of a track's present files plays for this listener. With one, that one: whichever way `copy_for` went, it is
    /// the only file there is, so most streams never wait on the library. Blocking.
    pub fn among(&self, track: cratarr_domain::ids::TrackId, mut files: Vec<(i64, String)>) -> Option<(i64, String)> {
        let track = track.number();
        match &self.library {
            Some(library) if files.len() > 1 => {
                let song = cratarr_rules::ids::song(track);
                library.file_for(&song, &files, self).unwrap_or_else(|e| {
                    tracing::warn!(target: "library", song = %song, reason = %format!("{e:#}"), "which copy plays not read: the first file");
                    files.first().cloned()
                })
            }
            _ if files.is_empty() => None,
            _ => Some(files.swap_remove(0)),
        }
    }
}
