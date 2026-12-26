//! Change cover (0.9.5, the owner: not happy with an album's cover, look up others and choose one): an album's cover
//! candidates (its Discogs master's and some of its releases', the Cover Art Archive's), and the one chosen kept as the record's
//! chosen cover in Cratarr's own store (0.18, the owner, 2026-11-20 21:42: "Cover in the database"; COU.11): a command on the one
//! path (`PickCover`), its Undo the cover shown before; no file written (writing into and beside files is 0.19's). "Before
//! adding"'s cover is kept the same way, as an entry of the sheet's own run (`fetched`, `keep_picked`, `undo_picked`; the owner,
//! 2026-12-16: "Keep it in the store", "One run, one Undo"). What remains of the 0.17 writer (`write_kept`, `undo_kept`) serves
//! the Undo of the cover runs written before 0.19.6. Cratarr's own library only: the albums whose files it holds.

use cratarr_domain::ids::FolderKey;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use cratarr_records::app::covers::CopyAt;
use cratarr_records::app::covers::Kept;
use cratarr_records::app::covers::copies;
use cratarr_records::app::covers::kept_dir;
use cratarr_records::app::covers::kind_of;
use cratarr_records::app::covers::print_at;
use cratarr_records::app::covers::said;
use cratarr_catalogue::catalogue_ext::CatalogueFolders;
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

/// A picture as a run, as 0.17's Change cover made one: one file of the run a copy, each said as it stands now. What a 0.17 run's
/// Undo reads back (COU.20) has this shape; no route makes one in 0.18 (COU.11: the chosen cover is kept in Cratarr's store). Blocking.
pub fn proposal(library: &cratarr_index::serve::library::Library, data_dir: &Option<std::path::PathBuf>, album: &str, data: &[u8], from: &str) -> Result<cratarr_base::app::file_runs_base::Proposal> {
    let (_, artist, title) = library.album_names(album)?.context("No such album in Cratarr's own library")?;
    let (kept, said) = prepare(data_dir, &copies(library, album, None)?, data)?;
    let files = kept
        .into_iter()
        .map(|(dir, keep)| cratarr_store::journal::FileWrite {
            album: album.to_string(),
            before: vec![("cover".into(), vec![cratarr_media::serve::art::cover_file(&dir).map_or("none".to_string(), |_| "its cover".to_string())])],
            after: vec![("cover".into(), vec![said.clone()])],
            from: vec![("cover".into(), from.into())],
            path: dir,
            track: None,
            undone: false,
            whole: Some(cratarr_store::journal::Whole { op: "cover".into(), ms: None, kept: Some(keep), planned: String::new(), wrote: None }),
        })
        .collect();
    Ok(cratarr_base::app::file_runs_base::Proposal { kind: "cover".into(), title: format!("Cover · {title}"), records: vec![cratarr_store::journal::RunRecord { album: album.to_string(), title, artist }], files, failed: Vec::new() })
}

/// The new picture kept for each copy, ready to be written (nothing changed yet): each one's folder with where it is kept,
/// and the picture as the sheet says it ("1200×1200 JPEG"). Each copy its own: a `Kept` holds that copy's old pictures, and
/// goes when its Undo is done. Blocking.
fn prepare(data_dir: &Option<std::path::PathBuf>, copies: &[CopyAt], data: &[u8]) -> Result<(Vec<(PathBuf, PathBuf)>, String)> {
    let (mime, ext) = kind_of(data)?;
    if copies.is_empty() {
        bail!("No such album in Cratarr's own library");
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
    let mut out = Vec::new();
    for (n, copy) in copies.iter().enumerate() {
        let keep = kept_dir(data_dir, &format!("{at}-{n}"))?;
        std::fs::create_dir_all(&keep)?;
        std::fs::write(keep.join("new"), data)?;
        let kept = Kept { dir: copy.dir.clone(), tracks: copy.tracks.clone(), old_file: None, old_inside: None, new_file: format!("cover.{ext}"), new_mime: Some(mime.to_string()) };
        std::fs::write(keep.join("kept.json"), serde_json::to_vec(&kept)?)?;
        out.push((copy.dir.clone(), keep));
    }
    Ok((out, said(data, ext)))
}

/// The picture kept in `keep` (`prepare`) written into its copy: the old pictures kept first (written ahead), then the old cover file
/// out, the new one beside the tracks and inside each; the tracks read again. `ready` comes between the two: from there on
/// `undo_kept` puts it all back, however far this gets, and before there it would take the tracks' pictures out. Blocking.
pub fn write_kept(turn: &cratarr_base::turn::Turn, notices: Option<&dyn cratarr_core::serve::notices::Notices>, keep: &Path, ready: impl FnOnce()) -> Result<()> {
    let mut kept: Kept = serde_json::from_slice(&std::fs::read(keep.join("kept.json")).context("The picture is no longer kept")?)?;
    let data = std::fs::read(keep.join("new"))?;
    let mime = kept.new_mime.clone().unwrap_or_else(|| cratarr_media::serve::art::sniff(&data).to_string());
    let old_file = cratarr_media::serve::art::cover_file(&kept.dir);
    if let Some(f) = &old_file {
        std::fs::copy(f, keep.join("old-file"))?;
    }
    let tracks = kept.tracks.clone();
    let old_inside = tracks.iter().find_map(|t| cratarr_media::serve::art::embedded(t));
    if let Some((_, bytes)) = &old_inside {
        std::fs::write(keep.join("old-inside"), bytes)?;
    }
    kept.old_file = old_file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
    kept.old_inside = old_inside.map(|(m, _)| m);
    std::fs::write(keep.join("kept.json"), serde_json::to_vec(&kept)?)?;
    ready();
    if let Some(f) = &old_file {
        std::fs::remove_file(f)?;
    }
    cratarr_file_changes::covers_inside::write_file(turn, &kept.dir.join(&kept.new_file), &data)?;
    give_pictures(turn, notices, &tracks, Some((&data, mime.as_str())), "kept its old picture");
    Ok(())
}

/// A cover change put back from what `write_kept` kept, in its copy's folder where it is now (`dir`, as the Undo loop finds it:
/// CU17, a Change folder since). Only what still holds what the run wrote (decision 0092): its cover file out, the old one back,
/// its tracks given their old picture. A file changed since is left as it is and said ("changed since it was written"), what the
/// change kept kept for its Undo again. Blocking.
pub fn undo_kept(turn: &cratarr_base::turn::Turn, catalogue: Option<&std::sync::Arc<cratarr_store::catalogue::Catalogue>>, notices: Option<&dyn cratarr_core::serve::notices::Notices>, keep: &Path, dir: &Path) -> Result<()> {
    let kept: Kept = serde_json::from_slice(&std::fs::read(keep.join("kept.json")).context("That cover change can no longer be undone")?)?;
    let new = std::fs::read(keep.join("new")).context("That cover change can no longer be undone")?;
    let old = match &kept.old_inside {
        Some(mime) => Some((std::fs::read(keep.join("old-inside"))?, mime.clone())),
        None => None,
    };
    let file_back = cover_file_back(turn, catalogue, &kept, keep, dir)?;
    let (tracks, since) = tracks_written(&kept, dir, &new, old.as_ref().map(|(b, _)| b.as_slice()));
    give_pictures(turn, notices, &tracks, old.as_ref().map(|(b, m)| (b.as_slice(), m.as_str())), "not given its old picture back");
    if !file_back || since {
        bail!("changed since it was written");
    }
    std::fs::remove_dir_all(keep).ok();
    Ok(())
}

/// `tracks` given `picture` inside (`covers_inside::replace`), in the turn, each that keeps the one it had warned of in `kept`'s
/// words, and the files written told to the library (`notices`): a cover change's last step and its Undo's alike.
fn give_pictures(turn: &cratarr_base::turn::Turn, notices: Option<&dyn cratarr_core::serve::notices::Notices>, tracks: &[PathBuf], picture: Option<(&[u8], &str)>, kept: &str) {
    for (t, why) in cratarr_file_changes::covers_inside::replace(turn, tracks, picture) {
        tracing::warn!("covers: {} {kept}: {why}", t.display());
    }
    if let Some(notices) = notices {
        notices.files_written(cratarr_core::run::job::ByHand::hand_edit().into(), tracks);
    }
}

/// The copy's cover file put back in `dir`, told by its print (`journal::print`): the run's out (`cover_out`) where it still holds
/// what the run wrote, and the old one back under its name where that is free. False where either changed since: left as it is.
/// The old one back already (an Undo cut short) is as before.
fn cover_file_back(turn: &cratarr_base::turn::Turn, catalogue: Option<&std::sync::Arc<cratarr_store::catalogue::Catalogue>>, kept: &Kept, keep: &Path, dir: &Path) -> Result<bool> {
    let written = dir.join(&kept.new_file);
    let old = match &kept.old_file {
        Some(name) => Some((dir.join(name), cratarr_store::journal::print(&keep.join("old-file"))?)),
        None => None,
    };
    let new = cratarr_store::journal::print(&keep.join("new"))?;
    match print_at(&written)? {
        Some(p) if p == new => cover_out(turn, catalogue, &written)?,
        Some(p) => return Ok(old.is_some_and(|(at, before)| at == written && p == before)),
        None => {}
    }
    let Some((at, before)) = old else { return Ok(true) };
    match print_at(&at)? {
        Some(p) => Ok(p == before),
        None => {
            std::fs::copy(keep.join("old-file"), &at)?;
            Ok(true)
        }
    }
}

/// The run's own cover file out of its folder: into its library's trash (decision 0092: deletes into the trash), removed where no
/// library holds it.
fn cover_out(turn: &cratarr_base::turn::Turn, catalogue: Option<&std::sync::Arc<cratarr_store::catalogue::Catalogue>>, file: &Path) -> Result<()> {
    let held = catalogue.and_then(|catalogue| {
        let cat = catalogue;
        let (folder, rel) = cat.place_of_path(file)?;
        Some((cat.folders().get(FolderKey::of_row(folder))?.clone(), rel, cratarr_core::app::moment::now_secs()))
    });
    match held {
        Some((root, rel, now)) => cratarr_file_changes::trash::trash_file(turn, &root, &rel, now).map(|_| ()),
        None => Ok(std::fs::remove_file(file)?),
    }
}

/// The copy's tracks that still hold the picture the run wrote, where they are now (under `dir`), and whether one changed since:
/// another picture in it, none where it had one, or gone. One holding its old picture is as before; one no picture goes inside
/// (`covers_inside::carries`) the run never wrote.
fn tracks_written(kept: &Kept, dir: &Path, new: &[u8], old: Option<&[u8]>) -> (Vec<PathBuf>, bool) {
    let mut written = Vec::new();
    let mut since = false;
    for t in kept.tracks.iter().map(|t| t.strip_prefix(&kept.dir).map_or_else(|_| t.clone(), |rel| dir.join(rel))) {
        if !cratarr_file_changes::covers_inside::carries(&t) {
            continue;
        }
        match t.is_file().then(|| cratarr_media::serve::art::embedded(&t).map(|(_, b)| b)) {
            Some(Some(b)) if b == new => written.push(t),
            Some(b) if b.as_deref() == old => {}
            _ => since = true,
        }
    }
    (written, since)
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::path::{Path, PathBuf};
    use cratarr_records::app::covers::Kept;

    /// A folder with its cover file and two tracks with the old picture inside, and what `prepare` keeps of a new one.
    pub fn album_with_a_new_cover_kept(d: &Path) -> (PathBuf, Vec<PathBuf>) {
        std::fs::write(d.join("cover.jpg"), b"old file").unwrap();
        let tracks = vec![cratarr_catalogue::tags::fixtures::flac(d, "one"), cratarr_catalogue::tags::fixtures::flac(d, "two")];
        assert!(cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), &tracks, Some((b"old inside", "image/jpeg"))).is_empty());
        let keep = d.join("keep");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(keep.join("new"), b"new picture").unwrap();
        let kept = Kept { dir: d.to_path_buf(), tracks: tracks.clone(), old_file: None, old_inside: None, new_file: "cover.jpg".into(), new_mime: Some("image/jpeg".into()) };
        std::fs::write(keep.join("kept.json"), serde_json::to_vec(&kept).unwrap()).unwrap();
        (keep, tracks)
    }

    /// The picture inside `track`.
    pub fn inside(track: &Path) -> Vec<u8> {
        cratarr_media::serve::art::embedded(track).unwrap().1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::testing::{album_with_a_new_cover_kept, inside};
    use cratarr_records::app::covers::Kept;

    #[test]
    fn a_cover_is_ready_for_its_undo_once_its_old_pictures_are_kept_and_before_anything_changes() {
        let d = cratarr_catalogue::tags::fixtures::dir("cover-ready");
        let (keep, tracks) = album_with_a_new_cover_kept(&d);
        let mut heard = false;
        write_kept(&cratarr_base::turn::Turn::for_tests(), None, &keep, || {
            heard = true;
            let kept: Kept = serde_json::from_slice(&std::fs::read(keep.join("kept.json")).unwrap()).unwrap();
            assert_eq!((kept.old_file.as_deref(), kept.old_inside.as_deref()), (Some("cover.jpg"), Some("image/jpeg")));
            assert_eq!(std::fs::read(keep.join("old-inside")).unwrap(), b"old inside");
            assert_eq!(std::fs::read(d.join("cover.jpg")).unwrap(), b"old file", "nothing changed yet");
            assert_eq!(inside(&tracks[0]), b"old inside");
        })
        .unwrap();
        assert!(heard);
        assert_eq!(std::fs::read(d.join("cover.jpg")).unwrap(), b"new picture");
        std::fs::remove_dir_all(&d).ok();
    }

    /// What a stop leaves part way through the tracks: the new cover file, the first track done, the second not.
    #[test]
    fn a_cover_stopped_part_way_through_its_tracks_is_put_back_whole_by_its_undo() {
        let d = cratarr_catalogue::tags::fixtures::dir("cover-cut");
        let (keep, tracks) = album_with_a_new_cover_kept(&d);
        write_kept(&cratarr_base::turn::Turn::for_tests(), None, &keep, || ()).unwrap();
        assert!(cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), &tracks[1..], Some((b"old inside", "image/jpeg"))).is_empty());
        assert_eq!((inside(&tracks[0]), inside(&tracks[1])), (b"new picture".to_vec(), b"old inside".to_vec()));

        undo_kept(&cratarr_base::turn::Turn::for_tests(), None, None, &keep, &d).unwrap();
        assert_eq!(std::fs::read(d.join("cover.jpg")).unwrap(), b"old file");
        assert_eq!((inside(&tracks[0]), inside(&tracks[1])), (b"old inside".to_vec(), b"old inside".to_vec()));
        std::fs::remove_dir_all(&d).ok();
    }

    /// 0092's Undo for a cover run: a file is put back only where it still holds what the run wrote; one changed since is left
    /// as it is, and said. Here a person's own cover file since, and a track holding its own picture: neither taken nor written
    /// over, the other track put back. Red first: the person's cover file went for good, and both tracks were given the old
    /// picture.
    #[test]
    fn a_cover_runs_undo_leaves_what_changed_since_as_it_is() {
        let d = cratarr_catalogue::tags::fixtures::dir("cover-since");
        let (keep, tracks) = album_with_a_new_cover_kept(&d);
        write_kept(&cratarr_base::turn::Turn::for_tests(), None, &keep, || ()).unwrap();
        std::fs::write(d.join("cover.jpg"), b"their own").unwrap();
        let left = cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), &tracks[1..], Some((b"its own picture", "image/jpeg")));
        assert!(left.is_empty(), "{left:?}");

        let undone = undo_kept(&cratarr_base::turn::Turn::for_tests(), None, None, &keep, &d);
        assert_eq!(std::fs::read(d.join("cover.jpg")).ok().as_deref(), Some(&b"their own"[..]), "never taken");
        assert_eq!((inside(&tracks[0]), inside(&tracks[1])), (b"old inside".to_vec(), b"its own picture".to_vec()), "the run's put back, the other left");
        assert!(undone.is_err_and(|e| e.to_string().contains("changed since it was written")), "and said");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A cover run's Undo where its copy's folder is now (CU17: a Change folder since, the path the Undo loop finds): put back
    /// there, nothing written where it was. Red first: it acted at the folder's old path.
    #[test]
    fn a_cover_runs_undo_puts_it_back_where_its_folder_is_now() {
        let d = cratarr_catalogue::tags::fixtures::dir("cover-moved");
        let (keep, tracks) = album_with_a_new_cover_kept(&d);
        write_kept(&cratarr_base::turn::Turn::for_tests(), None, &keep, || ()).unwrap();
        let now = cratarr_catalogue::tags::fixtures::dir("cover-moved-now");
        let cover = d.join("cover.jpg");
        for f in tracks.iter().chain([&cover]) {
            std::fs::rename(f, now.join(f.file_name().unwrap())).unwrap();
        }

        let undone = undo_kept(&cratarr_base::turn::Turn::for_tests(), None, None, &keep, &now);
        assert_eq!(std::fs::read(now.join("cover.jpg")).ok().as_deref(), Some(&b"old file"[..]), "{undone:?}");
        assert_eq!(tracks.iter().map(|t| inside(&now.join(t.file_name().unwrap()))).collect::<Vec<_>>(), [b"old inside".to_vec(), b"old inside".to_vec()]);
        assert!(!cover.exists(), "nothing written where it was");
        std::fs::remove_dir_all(&d).ok();
        std::fs::remove_dir_all(&now).ok();
    }
}
