//! Reads of the music volume, counted where they are made (SCENARIOS-AN1 AN1.1, AN1.3, AN1.8). A background read (the library's tag
//! reads, the analysis pass, Soulseek's and the intake's checks) runs inside [`counted`] on its blocking thread: every byte a [`File`]
//! hands it is counted there, the byte budget's measure (`domain::pace`), never the catalogue's size column. And as each of its files
//! closes, the pages it read are let go (`posix_fadvise` `POSIX_FADV_DONTNEED`), so the music the background reads is not charged to the
//! container's memory, and does not push the NAS's other services out of the cache. A read outside [`counted`] (a play's decode, a
//! page's) is not counted and keeps its pages: that file is playing.
#[cfg(test)]
#[cfg(target_os = "linux")]
use std::path::Path;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_media::analysis::reads::background;
    use cratarr_media::analysis::reads::counted;

    /// A 30-second tone of the test's own, as a WAV (5 MB).
    fn tone(name: &str) -> std::path::PathBuf {
        cratarr_media::analysis::testing::wav(name, 30.0, |t| 0.2 * (t * 440.0 * std::f64::consts::TAU).sin() as f32)
    }

    /// AN1.3: a background read's bytes are counted at its reader: a decode of the whole file counts about the file, whatever the
    /// catalogue says of its size; outside one, nothing counts.
    #[test]
    fn a_background_read_counts_its_bytes() {
        let wav = tone("reads-count");
        let len = std::fs::metadata(&wav).unwrap().len();
        let (walked, bytes) = counted(|| cratarr_media::analysis::walk(&wav, |_, _, _| {}));
        walked.unwrap();
        assert!(bytes >= len * 9 / 10 && bytes <= len + 256 * 1024, "the decode read {bytes} of the file's {len}");
        assert!(!background(), "outside a background read again");
        let ((), none) = counted(|| ());
        assert_eq!(none, 0, "nothing read, nothing counted");
        std::fs::remove_file(&wav).ok();
    }

    /// The pages of `path` in the page cache now (`mincore` over a map of it).
    #[cfg(target_os = "linux")]
    fn resident_pages(path: &Path) -> usize {
        use std::os::fd::AsRawFd;
        let f = std::fs::File::open(path).unwrap();
        let len = f.metadata().unwrap().len() as usize;
        // SAFETY: a read-only shared map of a file the test owns, unmapped before it returns; `mincore` writes one byte a page into a
        // vector of that many.
        unsafe {
            let page = libc::sysconf(libc::_SC_PAGESIZE) as usize;
            let at = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_SHARED, f.as_raw_fd(), 0);
            assert_ne!(at, libc::MAP_FAILED, "mapped");
            let mut pages = vec![0u8; len.div_ceil(page)];
            assert_eq!(libc::mincore(at, len, pages.as_mut_ptr()), 0, "mincore");
            libc::munmap(at, len);
            pages.iter().filter(|p| **p & 1 == 1).count()
        }
    }

    /// AN1.1 (Linux): the pass's reads leave no file pages behind: after a background decode of a file `mincore` finds none of its pages
    /// resident; a play's decode keeps them, as that file is playing.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_background_read_lets_its_pages_go() {
        use std::os::fd::AsRawFd;
        let wav = tone("reads-pages");
        let f = std::fs::File::open(&wav).unwrap();
        f.sync_all().unwrap();
        // SAFETY: advice on a file descriptor the test holds open.
        unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        drop(f);
        assert_eq!(resident_pages(&wav), 0, "the test starts with none of its pages in the cache");
        let (walked, _) = counted(|| cratarr_media::analysis::walk(&wav, |_, _, _| {}));
        walked.unwrap();
        assert_eq!(resident_pages(&wav), 0, "a background read lets its pages go");
        cratarr_media::analysis::walk(&wav, |_, _, _| {}).unwrap();
        assert!(resident_pages(&wav) > 0, "a play's read keeps its pages");
        std::fs::remove_file(&wav).ok();
    }
}
