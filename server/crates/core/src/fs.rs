//! Files made durable the same way on every system, and those that hold secrets kept from others.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use anyhow::Context;

/// `path`'s written bytes made durable before it is put in place. Opened for writing, as Windows flushes only a handle that
/// may write (`FlushFileBuffers`: "Access is denied" through a reading one); a file kept read-only is flushed through a
/// reading handle, which Unix allows.
pub fn sync_file(path: &Path) -> io::Result<()> {
    match OpenOptions::new().write(true).open(path) {
        Ok(f) => f.sync_all(),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => File::open(path)?.sync_all(),
        Err(e) => Err(e),
    }
}

/// A file opened to be written anew, its owner's alone where this makes it.
pub fn private_file(path: &Path) -> anyhow::Result<File> {
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path).with_context(|| format!("cannot write {}", path.display()))
}

/// A file that holds secrets written whole: a temporary file beside it (`.json.tmp`), its owner's alone, made durable and renamed over
/// it. So a stop leaves the old one or the new one, never a part of either.
pub fn write_private(path: &Path, text: &str) -> anyhow::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let mut f = private_file(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path).with_context(|| format!("cannot replace {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The new text in the old one's place, its owner's alone though the old one was everyone's, and nothing left beside it. A folder
    /// that is not there is said by the file's name.
    #[test]
    fn a_private_file_is_replaced_whole_and_its_owners_alone() {
        let dir = std::env::temp_dir().join(format!("cratarr-private-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("users.json");
        std::fs::write(&p, "a longer text, everyone's to read").unwrap();
        write_private(&p, "[]").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "[]");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temporary file left");
        let refused = write_private(&dir.join("gone/users.json"), "[]").unwrap_err();
        assert!(refused.to_string().starts_with("cannot write ") && refused.to_string().contains("users.json.tmp"), "{refused}");
        std::fs::remove_dir_all(&dir).ok();
    }

    fn written(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("cratarr-sync-{name}-{}", std::process::id()));
        std::fs::write(&p, b"tide tables").unwrap();
        p
    }

    /// A file just written is made durable, on Windows too, where a reading handle may not flush.
    #[test]
    fn a_written_file_is_synced_on_every_system() {
        let p = written("plain");
        assert!(sync_file(&p).is_ok(), "{:?}", sync_file(&p));
        assert_eq!(std::fs::read(&p).unwrap(), b"tide tables", "its bytes as written");
        std::fs::remove_file(&p).ok();
    }

    /// A file kept read-only (its original's permissions) is synced without being opened for writing where that is refused,
    /// and stays read-only. Windows refuses to flush a reading handle, so there it says so instead.
    #[test]
    fn a_read_only_file_is_synced_where_the_system_allows() {
        let p = written("read-only");
        let mut perms = std::fs::metadata(&p).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&p, perms.clone()).unwrap();
        let synced = sync_file(&p);
        assert!(std::fs::metadata(&p).unwrap().permissions().readonly(), "still read-only");
        #[allow(clippy::permissions_set_readonly_false, reason = "the test's own file, made removable again")]
        perms.set_readonly(false);
        std::fs::set_permissions(&p, perms).unwrap();
        std::fs::remove_file(&p).ok();
        if cfg!(unix) {
            assert!(synced.is_ok(), "{synced:?}");
        }
    }
}
