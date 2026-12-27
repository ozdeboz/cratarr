//! A record's files at their new place before the old ones go (CPY-8, docs/versions/0.20-new-files-first.md), so what plays from it is
//! never stopped: each new file made under a hidden name (`make`), all of them named (`name`), and, once nobody plays from it, each
//! old one let go (`let_go`). For a while both are there. Nothing is overwritten, and an old file goes only while its new one stands.
//! Each step is safe to repeat after a stop. Blocking file operations.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::moves::{clear_parts, create_dirs_like_parent, full, part_of, prune_empty, rename_new, same_bytes, sync_folder_of};
use cratarr_base::moves::{LetGo, Step, Was};
use cratarr_base::turn::Turn;

/// The room left free on a disk beside a record's new files, 100 MB.
pub const MARGIN: u64 = 100_000_000;

fn stamp(path: &Path) -> Result<(u64, i64)> {
    let meta = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    let since = meta.modified()?.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    Ok((meta.len(), i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)))
}

/// Whether two names are one file, where the system says so; else no, and an old file's size and time decide.
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        matches!((std::fs::metadata(a), std::fs::metadata(b)), (Ok(a), Ok(b)) if (a.dev(), a.ino()) == (b.dev(), b.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = (a, b);
        false
    }
}

/// How many bytes are missing for the plan's new files on the disks they go to, before anything is made: none where they fit. A file
/// that takes no room between two folders (`free_of_room`: a move's rename, a copy sharing its original's blocks) counts for nothing;
/// every other its size, and [`MARGIN`] is left beside them.
/// A disk whose free room cannot be read (`free`) is not judged. Two folders of one disk that nothing joins so count as two.
pub fn missing(plan: &[Step], free_of_room: impl Fn(&Path, &Path) -> bool, free: impl Fn(&Path) -> Option<u64>) -> Result<Option<u64>> {
    // One question a pair of folders: the answer costs a probe on the disk.
    let mut joined: HashMap<(&Path, &Path), bool> = HashMap::new();
    let mut needed: BTreeMap<&Path, u64> = BTreeMap::new();
    for s in plan {
        let (from, to) = (s.from.0.as_path(), s.to.0.as_path());
        if !*joined.entry((from, to)).or_insert_with(|| free_of_room(from, to)) {
            *needed.entry(to).or_default() += stamp(&full(&s.from)?)?.0;
        }
    }
    let short = |(to, bytes): (&Path, u64)| (bytes + MARGIN).checked_sub(free(to)?).filter(|short| *short > 0);
    Ok(needed.into_iter().filter_map(short).max())
}

/// Every new file of the plan, made under its hidden name (`part_of`), where no walk sees it: a second name of the old file where the
/// disk takes one, else a copy with its time, made sure of on disk. All or none: a target there already refuses the plan before
/// anything is made, and a file that cannot be made takes the others away again. What a stop left half made is made anew. Each old
/// file as it was, in the plan's order.
pub fn make(turn: &Turn, plan: &[Step]) -> Result<Vec<Was>> {
    make_by(turn, plan, |from, to| std::fs::hard_link(from, to))
}

fn make_by(turn: &Turn, plan: &[Step], link: impl Fn(&Path, &Path) -> std::io::Result<()>) -> Result<Vec<Was>> {
    let all: Vec<(PathBuf, PathBuf)> = plan.iter().map(|s| Ok((full(&s.from)?, full(&s.to)?))).collect::<Result<_>>()?;
    for (from, to) in &all {
        if !from.is_file() {
            bail!("{} is not there", from.display());
        }
        if to.exists() {
            bail!("{} exists already; not overwriting it", to.display());
        }
    }
    let made = all.iter().map(|(from, to)| make_one(from, to, &link)).collect::<Result<Vec<Was>>>();
    if made.is_err() {
        clear_parts(turn, plan);
    }
    made
}

fn make_one(from: &Path, to: &Path, link: impl Fn(&Path, &Path) -> std::io::Result<()>) -> Result<Was> {
    let part = part_of(to);
    create_dirs_like_parent(to.parent().context("target has no folder")?)?;
    if part.exists() {
        std::fs::remove_file(&part).with_context(|| format!("removing {}", part.display()))?;
    }
    let (size, modified) = stamp(from)?;
    // A disk that takes no second name says so in many ways (another disk, none at all, not for this account): each is a copy.
    let copied = link(from, &part).is_err();
    if copied {
        crate::moves::copy_to_part(from, &part)?;
    }
    sync_folder_of(&part);
    Ok(Was { size, modified, copied })
}

/// The plan's new files take their names, by renames that replace nothing. All or none: where one cannot, those named go back to
/// their hidden names. One named before a stop is passed over.
pub fn name(_: &Turn, plan: &[Step]) -> Result<()> {
    let mut named: Vec<PathBuf> = Vec::new();
    for s in plan {
        let to = full(&s.to)?;
        match name_one(&to) {
            Ok(true) => named.push(to),
            Ok(false) => {}
            Err(e) => {
                for to in named.iter().rev() {
                    if let Err(back) = rename_new(to, &part_of(to)) {
                        tracing::error!("could not take the name {} back: {back}", to.display());
                    }
                }
                return Err(e);
            }
        }
    }
    for to in &named {
        sync_folder_of(to);
    }
    Ok(())
}

/// Whether the file took its name now; false where it had it.
fn name_one(to: &Path) -> Result<bool> {
    let part = part_of(to);
    if !part.is_file() {
        if to.is_file() {
            return Ok(false);
        }
        bail!("{} was not made", to.display());
    }
    // A name given by a link (`rename_new` where the disk knows no other way), stopped before the hidden one went.
    if to.is_file() && same_bytes(&part, to)? {
        std::fs::remove_file(&part).with_context(|| format!("removing {}", part.display()))?;
        return Ok(false);
    }
    rename_new(&part, to).with_context(|| format!("naming {}", to.display()))?;
    Ok(true)
}

/// The plan's new files all standing under their names, whatever a stop left (table 7), each old file as it was, in the plan's order;
/// none where the old one is gone already (an older version's move, or one done by renames). What is not made yet is made and named
/// (`make`, `name`); a file at both places counts as made where both hold the same. Another file at a target ends it, nothing made.
pub fn stand(turn: &Turn, plan: &[Step]) -> Result<Vec<Option<Was>>> {
    let mut out: Vec<Option<Was>> = vec![None; plan.len()];
    let mut left: Vec<usize> = Vec::new();
    for (i, s) in plan.iter().enumerate() {
        let (from, to) = (full(&s.from)?, full(&s.to)?);
        match (from.is_file(), to.is_file()) {
            (true, false) => left.push(i),
            (false, true) => {}
            (false, false) => bail!("{} is not there", from.display()),
            (true, true) => {
                let one = same_file(&from, &to);
                if !one && !same_bytes(&from, &to)? {
                    bail!("{} exists already; not overwriting it", to.display());
                }
                let (size, modified) = stamp(&from)?;
                out[i] = Some(Was { size, modified, copied: !one });
            }
        }
    }
    let rest: Vec<Step> = left.iter().map(|&i| plan[i].clone()).collect();
    let made = make(turn, &rest)?;
    name(turn, &rest)?;
    for (i, was) in left.into_iter().zip(made) {
        out[i] = Some(was);
    }
    Ok(out)
}

/// A plan another file has come in the way of (at a target, not with its old one's bytes) taken back while every old file stands:
/// the new files made go again, hidden or named. That target, from its folder. None where nothing is in the way, an old file is
/// gone, or one takes the place another leaves; then nothing is touched.
pub fn back_off(turn: &Turn, plan: &[Step]) -> Result<Option<String>> {
    let (mut way, mut made) = (None, Vec::new());
    for s in plan {
        let (from, to) = (full(&s.from)?, full(&s.to)?);
        if !from.is_file() || plan.iter().any(|other| other.from == s.to) {
            return Ok(None);
        }
        if !to.is_file() {
            continue;
        }
        if same_file(&from, &to) || same_bytes(&from, &to)? {
            made.push(Step { from: s.to.clone(), to: s.from.clone() });
        } else if way.is_none() {
            way = Some(s.to.1.clone());
        }
    }
    if way.is_none() {
        return Ok(None);
    }
    for back in &made {
        let (size, modified) = stamp(&full(&back.from)?)?;
        let_go(turn, back, &Was { size, modified, copied: false }, false)?;
    }
    clear_parts(turn, plan);
    Ok(way)
}

/// Whether an old file still waits: it is the one that was moved. A new download under its name is not it. Its new one is not asked
/// for: a second move or a Replace may be carrying it elsewhere, and one that is gone is for `let_go` to find.
pub fn still_waits(step: &Step, was: &Was) -> bool {
    let (Ok(from), Ok(to)) = (full(&step.from), full(&step.to)) else { return false };
    from.is_file() && (same_file(&from, &to) || stamp(&from).is_ok_and(|now| now == (was.size, was.modified)))
}

/// An old file goes, where it is still the one that was moved and its new one stands, and the folders it leaves empty with it. One file
/// under both names is only a name to remove, whatever was written through either; a file of its own goes only as it `was`, by size
/// and time. `look`: a new copy with the time it was given must hold the old one's bytes, asked at a start, as a power cut may
/// have emptied it; one with another time was changed since, and is whole. That rests on Cratarr's own writes into a track: made beside
/// it and renamed into its place (`retag`, `replace_through_part`), so a power cut leaves the old one or the new, never a half.
pub fn let_go(_: &Turn, step: &Step, was: &Was, look: bool) -> Result<LetGo> {
    let (from, to) = (full(&step.from)?, full(&step.to)?);
    if !from.is_file() {
        return Ok(LetGo::Removed);
    }
    if !to.is_file() {
        return Ok(LetGo::Kept);
    }
    if !same_file(&from, &to) {
        if stamp(&from)? != (was.size, was.modified) {
            return Ok(LetGo::Kept);
        }
        if look && was.copied && stamp(&to)?.1 == was.modified && !same_bytes(&from, &to)? {
            // Made again beside it first, so the old one stands whatever stops this.
            let part = part_of(&to);
            if part.exists() {
                std::fs::remove_file(&part).with_context(|| format!("removing {}", part.display()))?;
            }
            crate::moves::copy_to_part(&from, &part)?;
            std::fs::remove_file(&to).with_context(|| format!("removing {}", to.display()))?;
            rename_new(&part, &to).with_context(|| format!("naming {}", to.display()))?;
            sync_folder_of(&to);
            return Ok(LetGo::Torn);
        }
    }
    std::fs::remove_file(&from).with_context(|| format!("removing {}", from.display()))?;
    prune_empty(&step.from.0, &step.from.1);
    Ok(LetGo::Removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::part_of;
    use std::path::{Path, PathBuf};

    /// Incoming with A/1.flac and A/2.flac, an empty Music, and the plan that moves them to B. The folders go with it.
    struct World {
        inc: PathBuf,
        music: PathBuf,
        plan: Vec<Step>,
    }

    impl Drop for World {
        fn drop(&mut self) {
            for d in [&self.inc, &self.music] {
                std::fs::remove_dir_all(d).ok();
            }
        }
    }

    fn world_in(inc: PathBuf) -> World {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (inc, music) = (inc.join(format!("cratarr-beside-inc-{}-{n}", std::process::id())), std::env::temp_dir().join(format!("cratarr-beside-music-{}-{n}", std::process::id())));
        std::fs::create_dir_all(inc.join("A")).unwrap();
        std::fs::create_dir_all(&music).unwrap();
        let plan = ["1", "2"].map(|t| Step { from: (inc.clone(), format!("A/{t}.flac")), to: (music.clone(), format!("B/{t}.flac")) }).to_vec();
        for t in ["1", "2"] {
            std::fs::write(inc.join(format!("A/{t}.flac")), format!("sound {t}")).unwrap();
        }
        World { inc, music, plan }
    }

    fn world() -> World {
        world_in(std::env::temp_dir())
    }

    fn turn() -> Turn {
        Turn::for_tests()
    }

    /// Every name in a folder, the hidden ones too.
    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        out.sort();
        out
    }

    /// Made on a disk that takes no second names: each a copy.
    fn copied(w: &World) -> Vec<Was> {
        let was = make_by(&turn(), &w.plan, |_, _| Err(std::io::ErrorKind::CrossesDevices.into())).unwrap();
        assert_eq!(was.iter().map(|w| w.copied).collect::<Vec<_>>(), [true, true]);
        name(&turn(), &w.plan).unwrap();
        was
    }

    const BOTH: [&str; 2] = ["1.flac", "2.flac"];

    #[test]
    fn new_files_are_made_unseen_then_named_while_the_old_ones_stay() {
        let w = world();
        let was = make(&turn(), &w.plan).unwrap();
        assert_eq!(was.iter().map(|w| w.size).collect::<Vec<_>>(), [7, 7]);
        assert!(cratarr_catalogue::walk::walk(&w.music).unwrap().0.is_empty(), "no walk takes them for tracks");
        assert_eq!(names(&w.music.join("B")).len(), 2);
        name(&turn(), &w.plan).unwrap();
        assert_eq!((names(&w.inc.join("A")), names(&w.music.join("B"))), (BOTH.map(String::from).to_vec(), BOTH.map(String::from).to_vec()));
        assert_eq!(std::fs::read(w.music.join("B/2.flac")).unwrap(), b"sound 2");
    }

    #[test]
    fn a_copy_has_the_old_ones_bytes_and_time() {
        let w = world();
        let was = copied(&w);
        let time = |p: PathBuf| std::fs::metadata(p).unwrap().modified().unwrap();
        assert_eq!(time(w.music.join("B/1.flac")), time(w.inc.join("A/1.flac")));
        assert_eq!(std::fs::read(w.music.join("B/1.flac")).unwrap(), b"sound 1");
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], true).unwrap(), LetGo::Removed);
        assert_eq!(names(&w.inc.join("A")), ["2.flac"]);
    }

    #[test]
    fn a_file_at_a_target_refuses_the_plan_before_anything_is_made() {
        let w = world();
        std::fs::create_dir_all(w.music.join("B")).unwrap();
        std::fs::write(w.music.join("B/2.flac"), b"another").unwrap();
        let e = make(&turn(), &w.plan).unwrap_err();
        assert!(e.to_string().contains("exists already"), "{e:#}");
        assert_eq!(names(&w.music.join("B")), ["2.flac"]);
        assert_eq!(names(&w.inc.join("A")), BOTH);
    }

    #[test]
    fn a_file_that_cannot_be_made_takes_the_others_away_again() {
        let mut w = world();
        std::fs::write(w.music.join("C"), b"a file where a folder is wanted").unwrap();
        w.plan[1].to.1 = "C/2.flac".into();
        assert!(make(&turn(), &w.plan).is_err());
        assert_eq!(names(&w.music), ["C"], "no part, no folder");
        assert_eq!(names(&w.inc.join("A")), BOTH);
    }

    #[test]
    fn a_name_taken_meanwhile_is_not_replaced_and_the_others_go_back() {
        let w = world();
        make(&turn(), &w.plan).unwrap();
        std::fs::create_dir_all(w.music.join("B")).unwrap();
        std::fs::write(w.music.join("B/2.flac"), b"came meanwhile").unwrap();
        assert!(name(&turn(), &w.plan).is_err());
        assert_eq!(std::fs::read(w.music.join("B/2.flac")).unwrap(), b"came meanwhile");
        assert!(!w.music.join("B/1.flac").exists(), "all or none");
        assert_eq!(names(&w.inc.join("A")), BOTH);
    }

    /// Table 7's first two rows: a stop while they are made, and one while they are named.
    #[test]
    fn a_stop_part_way_is_begun_again() {
        let w = world();
        std::fs::create_dir_all(w.music.join("B")).unwrap();
        std::fs::write(part_of(&w.music.join("B/1.flac")), b"sou").unwrap();
        make(&turn(), &w.plan).unwrap();
        std::fs::rename(part_of(&w.music.join("B/1.flac")), w.music.join("B/1.flac")).expect("made");
        name(&turn(), &w.plan).unwrap();
        name(&turn(), &w.plan).unwrap();
        assert_eq!(names(&w.music.join("B")), BOTH);
        assert_eq!(std::fs::read(w.music.join("B/1.flac")).unwrap(), b"sound 1", "made anew, not the half");
    }

    #[test]
    fn names_never_made_are_no_names_given() {
        let w = world();
        assert!(name(&turn(), &w.plan).is_err());
    }

    #[test]
    fn an_old_file_goes_and_its_empty_folder_with_the_last() {
        let w = world();
        let was = make(&turn(), &w.plan).unwrap();
        name(&turn(), &w.plan).unwrap();
        assert_eq!(was.len(), 2);
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], false).unwrap(), LetGo::Removed);
        assert_eq!(names(&w.inc.join("A")), ["2.flac"]);
        assert_eq!(let_go(&turn(), &w.plan[1], &was[1], false).unwrap(), LetGo::Removed);
        assert!(!w.inc.join("A").exists() && w.inc.exists());
        assert_eq!(let_go(&turn(), &w.plan[1], &was[1], false).unwrap(), LetGo::Removed, "again: gone already");
        assert_eq!(names(&w.music.join("B")), BOTH);
    }

    /// Table 5: one file under two names, written through one of them, is still only a name to remove.
    #[cfg(unix)]
    #[test]
    fn one_file_under_both_names_goes_whatever_was_written_into_it() {
        let w = world();
        let was = make(&turn(), &w.plan).unwrap();
        name(&turn(), &w.plan).unwrap();
        assert_eq!(was.iter().map(|w| w.copied).collect::<Vec<_>>(), [false, false]);
        std::fs::write(w.music.join("B/1.flac"), b"a longer sound, tagged in place").unwrap();
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], true).unwrap(), LetGo::Removed);
        assert_eq!(std::fs::read(w.music.join("B/1.flac")).unwrap(), b"a longer sound, tagged in place");
    }

    /// Table 5's last row, and table 8's: a download under the old name, and a new file moved on by an older version.
    #[test]
    fn an_old_file_changed_since_or_without_its_new_one_stays() {
        let w = world();
        let was = copied(&w);
        std::fs::write(w.inc.join("A/1.flac"), b"a new download").unwrap();
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], false).unwrap(), LetGo::Kept);
        std::fs::remove_file(w.music.join("B/2.flac")).unwrap();
        assert_eq!(let_go(&turn(), &w.plan[1], &was[1], false).unwrap(), LetGo::Kept);
        assert_eq!(names(&w.inc.join("A")), BOTH);
        assert_eq!(std::fs::read(w.inc.join("A/1.flac")).unwrap(), b"a new download");
    }

    /// Table 7: a copy a power cut emptied is found at the start, both files staying; one tagged since is whole.
    #[test]
    fn a_torn_copy_keeps_the_old_file_and_a_changed_one_does_not() {
        let w = world();
        let was = copied(&w);
        let time = std::fs::metadata(w.inc.join("A/1.flac")).unwrap().modified().unwrap();
        std::fs::write(w.music.join("B/1.flac"), b"").unwrap();
        std::fs::File::options().write(true).open(w.music.join("B/1.flac")).unwrap().set_modified(time).unwrap();
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], true).unwrap(), LetGo::Torn);
        assert_eq!(names(&w.inc.join("A")), BOTH);
        std::fs::write(w.music.join("B/2.flac"), b"tagged since").unwrap();
        let later = time + std::time::Duration::from_secs(5);
        std::fs::File::options().write(true).open(w.music.join("B/2.flac")).unwrap().set_modified(later).unwrap();
        assert_eq!(let_go(&turn(), &w.plan[1], &was[1], true).unwrap(), LetGo::Removed);
    }

    /// Table 3: only what is written anew needs room, with the margin beside it, and the last byte that fits, fits.
    #[test]
    fn a_plan_fits_with_the_margin_or_says_how_much_is_missing() {
        let w = world();
        let asked = |free: u64| missing(&w.plan, |_, _| false, |to| (to == w.music).then_some(free)).unwrap();
        assert_eq!(asked(MARGIN + 13), Some(1), "14 bytes in two files");
        assert_eq!(asked(MARGIN + 14), None);
        assert_eq!(asked(0), Some(MARGIN + 14));
    }

    #[test]
    fn a_plan_on_one_disk_needs_no_room() {
        let w = world();
        assert_eq!(missing(&w.plan, |from, to| from == w.inc && to == w.music, |_| Some(0)).unwrap(), None);
        assert_eq!(missing(&w.plan, |_, _| false, |_| Some(0)).unwrap(), Some(MARGIN + 14), "two disks do");
    }

    #[test]
    fn each_disk_is_asked_for_its_own_files_and_an_unknown_one_is_not_judged() {
        let mut w = world();
        let other = w.inc.join("other");
        w.plan[1].to.0 = other.clone();
        let free = |to: &Path| (to == other).then_some(MARGIN);
        assert_eq!(missing(&w.plan, |_, _| false, free).unwrap(), Some(7), "the known one's file alone");
        assert_eq!(missing(&w.plan, |_, _| false, |_| None).unwrap(), None);
    }

    /// Table 7: stopped between two names, or with every name given and the library not changed over.
    #[test]
    fn a_stopped_move_is_finished_with_its_old_files_standing() {
        for named in [1, 2] {
            let w = world();
            make(&turn(), &w.plan).unwrap();
            name(&turn(), &w.plan[..named]).unwrap();
            let was = stand(&turn(), &w.plan).unwrap();
            assert_eq!(was.iter().flatten().map(|w| w.size).collect::<Vec<_>>(), [7, 7], "{named} named: each waits");
            assert_eq!((names(&w.inc.join("A")), names(&w.music.join("B"))), (BOTH.map(String::from).to_vec(), BOTH.map(String::from).to_vec()));
        }
    }

    #[test]
    fn a_file_already_gone_over_waits_for_nothing() {
        let w = world();
        std::fs::create_dir_all(w.music.join("B")).unwrap();
        std::fs::rename(w.inc.join("A/1.flac"), w.music.join("B/1.flac")).unwrap();
        let was = stand(&turn(), &w.plan).unwrap();
        assert_eq!(was.iter().map(Option::is_some).collect::<Vec<_>>(), [false, true]);
        assert_eq!(names(&w.music.join("B")), BOTH);
        std::fs::remove_file(w.music.join("B/1.flac")).unwrap();
        assert!(stand(&turn(), &w.plan).is_err(), "a file at neither place is no move done");
    }

    #[test]
    fn another_file_at_a_target_ends_the_finishing_with_nothing_made() {
        let w = world();
        std::fs::create_dir_all(w.music.join("B")).unwrap();
        std::fs::write(w.music.join("B/2.flac"), b"another").unwrap();
        assert!(stand(&turn(), &w.plan).unwrap_err().to_string().contains("exists already"));
        assert_eq!(names(&w.music.join("B")), ["2.flac"]);
        assert_eq!(std::fs::read(w.music.join("B/2.flac")).unwrap(), b"another");
        assert_eq!(names(&w.inc.join("A")), BOTH);
    }

    /// Table 7: one name was given when the move stopped, and another file has the other's by now.
    #[test]
    fn a_plan_with_another_file_in_its_way_is_taken_back() {
        let w = world();
        make(&turn(), &w.plan).unwrap();
        name(&turn(), &w.plan[..1]).unwrap();
        assert_eq!(back_off(&turn(), &w.plan).unwrap(), None, "nothing is in its way");
        assert!(w.music.join("B/1.flac").is_file(), "and nothing is touched");
        std::fs::write(w.music.join("B/2.flac"), b"another").unwrap();
        assert_eq!(back_off(&turn(), &w.plan).unwrap().as_deref(), Some("B/2.flac"));
        assert_eq!((names(&w.inc.join("A")), names(&w.music.join("B"))), (BOTH.map(String::from).to_vec(), vec!["2.flac".to_string()]));
        assert_eq!(std::fs::read(w.music.join("B/2.flac")).unwrap(), b"another");
        std::fs::write(w.music.join("B/1.flac"), b"sound 1").unwrap();
        std::fs::remove_file(w.inc.join("A/1.flac")).unwrap();
        assert_eq!(back_off(&turn(), &w.plan).unwrap(), None, "a new file whose old one is gone never goes");
        assert!(w.music.join("B/1.flac").is_file());
    }

    #[test]
    fn a_torn_copy_is_made_again_from_the_old_file() {
        let w = world();
        let was = copied(&w);
        let (old, new) = (w.inc.join("A/1.flac"), w.music.join("B/1.flac"));
        let time = std::fs::metadata(&old).unwrap().modified().unwrap();
        std::fs::write(&new, b"").unwrap();
        std::fs::File::options().write(true).open(&new).unwrap().set_modified(time).unwrap();
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], true).unwrap(), LetGo::Torn);
        assert_eq!(std::fs::read(&new).unwrap(), b"sound 1");
        assert_eq!(names(&w.music.join("B")), BOTH, "nothing hidden left");
        assert_eq!(let_go(&turn(), &w.plan[0], &was[0], true).unwrap(), LetGo::Removed, "whole now");
    }

    #[test]
    fn a_file_waits_only_while_it_is_the_one_that_was_moved() {
        let w = world();
        let was = copied(&w);
        assert!(still_waits(&w.plan[0], &was[0]) && still_waits(&w.plan[1], &was[1]));
        std::fs::write(w.inc.join("A/1.flac"), b"a new download").unwrap();
        assert!(!still_waits(&w.plan[0], &was[0]));
        std::fs::remove_file(w.music.join("B/2.flac")).unwrap();
        assert!(still_waits(&w.plan[1], &was[1]), "its new one on its way elsewhere, or gone: the round's to say, not a reading's");
    }

    /// Two real file systems: the temporary folder and the shared memory beside it, where there is one.
    #[cfg(target_os = "linux")]
    #[test]
    fn across_file_systems_each_new_file_is_a_copy() {
        use std::os::unix::fs::MetadataExt;
        let shm = PathBuf::from("/dev/shm");
        let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        if dev(&shm).is_none() || dev(&shm) == dev(&std::env::temp_dir()) {
            return;
        }
        let w = world_in(shm);
        let was = make(&turn(), &w.plan).unwrap();
        name(&turn(), &w.plan).unwrap();
        assert_eq!(was.iter().map(|w| w.copied).collect::<Vec<_>>(), [true, true]);
        for (step, was) in w.plan.iter().zip(&was) {
            assert_eq!(let_go(&turn(), step, was, true).unwrap(), LetGo::Removed);
        }
        assert_eq!(names(&w.music.join("B")), BOTH);
        assert!(!w.inc.join("A").exists());
    }
}
