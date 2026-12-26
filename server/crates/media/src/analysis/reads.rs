//! Reads of the music volume, counted where they are made (SCENARIOS-AN1 AN1.1, AN1.3, AN1.8). A background read (the library's tag
//! reads, the analysis pass, Soulseek's and the intake's checks) runs inside [`counted`] on its blocking thread: every byte a [`File`]
//! hands it is counted there, the byte budget's measure (`domain::pace`), never the catalogue's size column. And as each of its files
//! closes, the pages it read are let go (`posix_fadvise` `POSIX_FADV_DONTNEED`), so the music the background reads is not charged to the
//! container's memory, and does not push the NAS's other services out of the cache. A read outside [`counted`] (a play's decode, a
//! page's) is not counted and keeps its pages: that file is playing.

use std::cell::Cell;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

thread_local! {
    /// While a background read runs on this thread: the bytes it read so far.
    static COUNT: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Runs `f` as a background read on this thread: what it reads through [`File`] counted, each file's pages let go as it closes. Its
/// result and the bytes it read. Inside another, its bytes count for that one too.
pub fn counted<R>(f: impl FnOnce() -> R) -> (R, u64) {
    /// What this thread counted before, put back as it ends, a panic's unwinding too (a pooled thread's next task is no background read).
    struct Outer(Option<u64>);
    impl Drop for Outer {
        fn drop(&mut self) {
            let n = COUNT.get().unwrap_or(0);
            COUNT.set(self.0.map(|o| o + n));
        }
    }
    let outer = Outer(COUNT.replace(Some(0)));
    let r = f();
    let n = COUNT.get().unwrap_or(0);
    drop(outer);
    (r, n)
}

/// Whether a background read runs on this thread now.
pub fn background() -> bool {
    COUNT.get().is_some()
}

/// `n` bytes read on this thread, counted where a background read runs.
fn add(n: usize) {
    if let Some(v) = COUNT.get() {
        COUNT.set(Some(v + n as u64));
    }
}

/// A music file opened for reading: its bytes counted where a background read runs (`counted`), its pages let go as it closes.
pub struct File {
    file: std::fs::File,
    background: bool,
}

impl File {
    pub fn open(path: &Path) -> std::io::Result<File> {
        Ok(File { file: std::fs::File::open(path)?, background: background() })
    }

    /// As `open`, for reading a few parts of it (its tags): where a background read runs, the kernel reads what is asked, not the
    /// next stretch after it (no read-ahead).
    pub fn open_for_parts(path: &Path) -> std::io::Result<File> {
        let f = File::open(path)?;
        if f.background {
            #[cfg(target_os = "linux")]
            advise(&f.file, libc::POSIX_FADV_RANDOM);
        }
        Ok(f)
    }

    pub fn metadata(&self) -> std::io::Result<std::fs::Metadata> {
        self.file.metadata()
    }
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.file.read(buf)?;
        if self.background {
            add(n);
        }
        Ok(n)
    }
}

impl Seek for File {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(pos)
    }
}

impl Drop for File {
    /// A background read's pages let go as its file closes (AN1.1); a play's kept.
    fn drop(&mut self) {
        if self.background {
            #[cfg(target_os = "linux")]
            advise(&self.file, libc::POSIX_FADV_DONTNEED);
        }
    }
}

/// Advice to the kernel on the whole of `file`; nothing comes of a refusal (the read went as asked either way).
#[cfg(target_os = "linux")]
fn advise(file: &std::fs::File, advice: libc::c_int) {
    use std::os::fd::AsRawFd;
    // SAFETY: advice on a file descriptor this `File` holds open; it reads and writes no memory of ours.
    unsafe {
        libc::posix_fadvise(file.as_raw_fd(), 0, 0, advice);
    }
}
