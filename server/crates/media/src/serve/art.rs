//! Album art for the OpenSubsonic API (decision 0030): the folder's cover image, else the art embedded in the album's
//! first track; resized to the size a client asks for, and kept resized in a disk cache with a size limit.
//!
//! Patterns from Navidrome (https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors),
//! translated: a cover's id carries a fingerprint of the picture, so a client may keep it for good and asks again only
//! when it changes (`server/imghttp/headers.go`); sources in the order folder file, then embedded
//! (`conf/configuration.go`); resized copies in an on-disk cache of limited size, oldest out first
//! (`core/artwork/image_cache.go`). The resizing follows nghe's (https://github.com/vnghia/nghe, AGPL-3.0, Copyright
//! vnghia): the `image` crate's Triangle filter. Changed: JPEG out at quality 85; one picture read whole at a time (a client
//! asks for hundreds of covers at once, and a large picture takes up to 192 MB).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use anyhow::Result;
use md5::{Digest, Md5};

/// The largest picture read (as Cratarr's folder covers, `covers::MAX_BYTES`).
pub const MAX_BYTES: u64 = crate::covers::MAX_BYTES;

/// The cache's size; the oldest copies go when it is passed (Navidrome's default image cache is 100 MB).
pub const CACHE_BYTES: u64 = 100 * 1024 * 1024;

/// The best cover file directly in an album's folder, by Cratarr's candidate names (`covers::CANDIDATES`).
pub fn cover_file(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(usize, PathBuf)> = None;
    for e in std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()) {
        let name = e.file_name();
        let Some(rank) = name.to_str().and_then(crate::covers::candidate_rank) else { continue };
        // An empty file is no cover.
        if e.file_type().is_ok_and(|t| t.is_file()) && e.metadata().is_ok_and(|m| m.len() > 0) && best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, e.path()));
        }
    }
    best.map(|(_, p)| p)
}

/// A short fingerprint of a file: it changes when the file does (its name, size and time).
pub fn print_of(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(print_from(path, meta.len(), at))
}

/// `print_of` from what is known of the file (its size, and its time in nanoseconds since the epoch), the disk not asked: the
/// library builds an album's cover print from the catalogue's walk (S4.10).
pub fn print_from(path: &Path, len: u64, modified_ns: u128) -> String {
    let h = Md5::digest(format!("{}\n{len}\n{modified_ns}", path.display()).as_bytes());
    h.iter().take(5).map(|b| format!("{b:02x}")).collect()
}

/// A track's print where it carries a picture (`album_print`'s fallback, for an album with no cover file beside it).
pub fn embedded_print(track: &Path) -> Option<String> {
    embedded(track).and_then(|_| print_of(track))
}

/// The fingerprint of an album's art: its folder file's, else its first track's (its embedded picture changes with it);
/// none when it has neither (the owner, 2026-10-24: a first track without a picture had counted as a cover, and Home
/// showed such albums blank). The first track is opened only for an album without a cover file, which the library's
/// rule makes rare (covers inside the files and next to them, `covers_inside`).
pub fn album_print(dir: &Path, first_track: Option<&Path>) -> Option<String> {
    match cover_file(dir) {
        Some(f) => print_of(&f),
        None => first_track.filter(|t| embedded(t).is_some()).and_then(print_of),
    }
}

/// The picture embedded in a track, the front cover first: (content type, bytes).
pub fn embedded(track: &Path) -> Option<(String, Vec<u8>)> {
    use lofty::config::ParseOptions;
    use lofty::picture::PictureType;
    use lofty::prelude::*;
    let file = lofty::probe::Probe::open(track).ok()?.options(ParseOptions::new().read_cover_art(true)).read().ok()?;
    let pictures: Vec<&lofty::picture::Picture> = file.tags().iter().flat_map(|t| t.pictures()).collect();
    let pick = pictures.iter().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| pictures.first())?;
    let data = pick.data();
    if data.is_empty() || data.len() as u64 > MAX_BYTES {
        return None;
    }
    Some((picture_type(pick.mime_type().map(|m| m.as_str()), data).to_string(), data.to_vec()))
}

/// The picture types Cratarr answers with.
pub const TYPES: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];

/// What a picture is answered as: what it `said` it is, among [TYPES], else what its first bytes say. A tag or another
/// server says what it likes, and an `image/svg+xml` opened at its address would run its script in Cratarr's origin, with
/// the viewer's session.
pub fn picture_type(said: Option<&str>, data: &[u8]) -> &'static str {
    said.and_then(|s| TYPES.into_iter().find(|t| *t == s)).unwrap_or_else(|| sniff(data))
}

/// A picture's type from its first bytes.
pub fn sniff(data: &[u8]) -> &'static str {
    match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => "image/jpeg",
    }
}

/// A picture no larger than `size` on its longer side, as JPEG; `None` when it is that small already.
pub fn resize(data: &[u8], size: u32) -> Result<Option<Vec<u8>>> {
    whole(data, |img| {
        if img.width().max(img.height()) <= size {
            return Ok(None);
        }
        let small = scaled(img, size).to_rgb8();
        let mut out = std::io::Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&small)?;
        Ok(Some(out.into_inner()))
    })
}

/// A picture as JPEG, no larger than `size` on its longer side (a crate's own picture): resized when larger, else only
/// written again as JPEG.
pub fn jpeg_within(data: &[u8], size: u32) -> Result<Vec<u8>> {
    jpeg_at(data, size, 85)
}

/// `jpeg_within` at this JPEG quality.
pub fn jpeg_at(data: &[u8], size: u32, quality: u8) -> Result<Vec<u8>> {
    whole(data, |img| jpeg_of(img, size, quality))
}

/// The most a picture's decode may hold (U11): a 6000 px square JPEG decodes to about 108 MB, a 16-bit PNG of that size to 288 MB,
/// where `image::Limits`' own default allows 512 MiB.
const DECODE_MOST: u64 = 192 << 20;

/// The turn of the one picture read whole: a few near `DECODE_MOST` at the same moment would be all the memory the server has.
static TURN: Mutex<()> = Mutex::new(());

/// What `make` makes of a picture read whole, its pixels gone once it is made. One at a time, whoever asks (`TURN`); the wait is
/// the thread's, so it is asked for in blocking work. Its decode is held to `DECODE_MOST`: a few bytes can say any size, and one
/// that says more is refused from its header, before its pixels are read.
fn whole<T>(data: &[u8], make: impl FnOnce(image::DynamicImage) -> Result<T>) -> Result<T> {
    #[cfg(any(test, feature = "test-utils"))]
    testing::asked();
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    #[cfg(any(test, feature = "test-utils"))]
    let _open = testing::open();
    make(decoded_within(data, DECODE_MOST)?)
}

/// A picture decoded, its decode held to `most` bytes.
fn decoded_within(data: &[u8], most: u64) -> Result<image::DynamicImage> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(most);
    r.limits(limits);
    r.decode().map_err(|e| {
        let why = if matches!(e, image::ImageError::Limits(_)) { "too large a picture for Cratarr to read" } else { "not a picture Cratarr can read" };
        anyhow::Error::new(e).context(why)
    })
}

/// A picture made to fit `size`, in two steps: blocks of its pixels averaged first, by a whole number so that all are as large, to
/// no less than three times the size; then the filter. The filter alone holds a picture in floats as wide as the whole one, half as
/// much again as its pixels. Pillow's `reducing_gap` (https://pillow.readthedocs.io/en/stable/reference/Image.html), which has the
/// two as good as alike from three times on.
fn scaled(mut img: image::DynamicImage, size: u32) -> image::DynamicImage {
    let by = img.width().max(img.height()) / size.saturating_mul(3).max(1);
    if by > 1 {
        // The whole one is let go here, before the filter begins.
        img = img.thumbnail_exact((img.width() / by).max(1), (img.height() / by).max(1));
    }
    img.resize(size, size, image::imageops::FilterType::Triangle)
}

/// A decoded picture as JPEG at this quality, scaled to fit `size` where it is larger.
fn jpeg_of(img: image::DynamicImage, size: u32, quality: u8) -> Result<Vec<u8>> {
    let small = if img.width().max(img.height()) > size { scaled(img, size) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&small.to_rgb8())?;
    Ok(out.into_inner())
}

/// Resized covers on disk, at most `limit` bytes; the oldest go first.
pub struct Cache {
    dir: Option<PathBuf>,
    limit: u64,
}

impl Cache {
    pub fn new(dir: Option<PathBuf>, limit: u64) -> Self {
        Self { dir, limit }
    }

    fn file(&self, key: &str) -> Option<PathBuf> {
        let name: String = Md5::digest(key.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        self.dir.as_ref().map(|d| d.join(format!("{name}.jpg")))
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        std::fs::read(self.file(key)?).ok()
    }

    pub fn put(&self, key: &str, data: &[u8]) {
        let (Some(dir), Some(file)) = (self.dir.as_ref(), self.file(key)) else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = file.with_extension("tmp");
        if std::fs::write(&tmp, data).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
        self.trim();
    }

    /// Takes the oldest copies out until the cache fits its limit.
    fn trim(&self) {
        let Some(dir) = &self.dir else { return };
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        if total <= self.limit {
            return;
        }
        files.sort();
        for (_, len, path) in files {
            if total <= self.limit {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

/// Test support, for the tests here and the crates' above: how many pictures are open (read whole) at the same moment, counted.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    struct Count {
        asked: usize,
        open: usize,
        most: usize,
        wait_for: usize,
    }

    static COUNT: Mutex<Count> = Mutex::new(Count { asked: 0, open: 0, most: 0, wait_for: 0 });
    static ASKED: Condvar = Condvar::new();

    fn count() -> MutexGuard<'static, Count> {
        COUNT.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Each picture stays open until `n` have been asked for, so that nothing but a turn keeps them apart.
    pub fn stay_open_until_asked(n: usize) {
        count().wait_for = n;
    }

    /// The most pictures that were open at the same moment.
    pub fn most_open() -> usize {
        count().most
    }

    /// A picture is asked for: before any wait for its turn.
    pub(super) fn asked() {
        count().asked += 1;
        ASKED.notify_all();
    }

    /// A picture is open, until this is dropped.
    pub(super) struct Open;

    /// A picture opened. Its wait has an end, so a test whose others never come fails and doesn't hang.
    pub(super) fn open() -> Open {
        let mut c = count();
        c.open += 1;
        c.most = c.most.max(c.open);
        drop(ASKED.wait_timeout_while(c, Duration::from_secs(10), |c| c.asked < c.wait_for));
        Open
    }

    impl Drop for Open {
        fn drop(&mut self) {
            count().open -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    use super::*;

    /// Counts what each thread holds in memory, and the most it held: a test's own, whatever runs beside it.
    struct Counted;

    thread_local! {
        static HELD: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    }

    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let (held, most) = HELD.get();
            HELD.set((held + layout.size(), most.max(held + layout.size())));
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            // One another thread took is let go here: never below none.
            let (held, most) = HELD.get();
            HELD.set((held.saturating_sub(layout.size()), most));
            unsafe { System.dealloc(at, layout) }
        }
    }

    #[global_allocator]
    static COUNTED: Counted = Counted;

    /// The most bytes `make` held at one moment, beside what was held before it.
    fn most_held<T>(make: impl FnOnce() -> T) -> usize {
        let (before, _) = HELD.get();
        HELD.set((before, before));
        drop(make());
        HELD.get().1 - before
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// U11 (the review of 8c/8d's nits): a picture's decode is held to its allowance: one whose pixels need more is refused; the
    /// server's allowance is below the decoder's own default.
    #[test]
    fn a_decode_past_its_allowance_is_refused() {
        let picture = png(100, 100);
        assert!(decoded_within(&picture, 200_000).is_ok(), "100 × 100 × 3 bytes, allowed");
        assert!(decoded_within(&picture, 20_000).is_err(), "more than 20 000 bytes: refused");
        assert!(DECODE_MOST < image::Limits::default().max_alloc.unwrap());
    }

    /// Every picture read here is held to that allowance, from its header, before its pixels are read: a crate's own picture and a
    /// cover made small alike. A few bytes can say any size: here a GIF of 23 bytes, 8000 px square, 256 MB decoded.
    #[test]
    fn a_picture_that_says_it_is_huge_is_refused_from_its_header() {
        let huge = [b"GIF89a".as_slice(), &8000u16.to_le_bytes(), &8000u16.to_le_bytes(), &[0, 0, 0], &[0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0]].concat();
        let refused = |e: anyhow::Error| matches!(e.downcast_ref::<image::ImageError>(), Some(image::ImageError::Limits(_)));
        assert!(jpeg_within(&huge, 800).is_err_and(refused), "a crate's own picture");
        assert!(jpeg_at(&huge, 96, 70).is_err_and(refused), "a cover for a device");
        assert!(resize(&huge, 300).is_err_and(refused), "a cover made smaller");
    }

    /// One picture is read whole at a time, whoever asks and for what: a crate's own picture, a cover for a device, a cover made
    /// smaller. Counted, not timed: the first stays open until all three have been asked for.
    #[test]
    fn one_picture_is_read_whole_at_a_time() {
        let picture = png(600, 300);
        testing::stay_open_until_asked(3);
        std::thread::scope(|s| {
            s.spawn(|| jpeg_within(&picture, 150).unwrap());
            s.spawn(|| jpeg_at(&picture, 96, 70).unwrap());
            s.spawn(|| resize(&picture, 150).unwrap().unwrap());
        });
        assert_eq!(testing::most_open(), 1, "open at the same moment");
    }

    /// A picture made small holds little beside its own pixels: one of 2000 px square, 12 MB, made 200 px, a fifth more at most.
    #[test]
    fn a_picture_made_small_holds_little_beside_its_own_pixels() {
        let (picture, pixels) = (png(2000, 2000), 2000 * 2000 * 3);
        for (what, held) in [("a crate's own picture", most_held(|| jpeg_within(&picture, 200).unwrap())), ("a cover", most_held(|| resize(&picture, 200).unwrap()))] {
            assert!(held >= pixels && held < pixels + pixels / 5, "{what}: {held} bytes held for {pixels} of pixels");
        }
    }

    /// The two steps show what the filter alone shows, a fine pattern too, where blocks of uneven sizes would leave stripes.
    #[test]
    fn a_picture_made_small_in_two_steps_looks_as_in_one() {
        let fine = image::RgbImage::from_fn(1810, 1207, |x, y| image::Rgb([if (x / 7 + y / 5) % 2 == 0 { 230 } else { 20 }, (x * 255 / 1810) as u8, ((x * x + y * y) / 4000 % 256) as u8]));
        let whole = image::DynamicImage::ImageRgb8(fine);
        for size in [100, 200, 250] {
            let one = whole.resize(size, size, image::imageops::FilterType::Triangle).to_rgb8();
            let two = scaled(whole.clone(), size).to_rgb8();
            assert_eq!(one.dimensions(), two.dimensions());
            let most = one.as_raw().iter().zip(two.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(24), "{size} px: {most:?} apart of 255");
        }
    }

    #[test]
    fn pictures_shrink_to_the_size_asked_and_never_grow() {
        let big = png(600, 300);
        let small = resize(&big, 150).unwrap().unwrap();
        let back = image::load_from_memory(&small).unwrap();
        assert_eq!((back.width(), back.height()), (150, 75), "aspect kept");
        assert!(resize(&big, 600).unwrap().is_none(), "no larger than it is");
        assert_eq!(sniff(&big), "image/png");
    }

    #[test]
    fn a_picture_is_answered_as_a_raster_type_whatever_it_says_it_is() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        for said in ["image/svg+xml", "text/html", "IMAGE/SVG+XML", "image/png; x", ""] {
            assert_eq!(picture_type(Some(said), svg), "image/jpeg", "{said}");
        }
        assert_eq!(picture_type(Some("image/svg+xml"), &png(1, 1)), "image/png", "its bytes say what it is");
        assert_eq!(picture_type(Some("image/webp"), b"anything"), "image/webp", "one of the four is believed");
        assert_eq!(picture_type(None, &png(1, 1)), "image/png");
    }

    #[test]
    fn the_cache_keeps_to_its_limit_oldest_out() {
        let dir = std::env::temp_dir().join(format!("cratarr-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = Cache::new(Some(dir.clone()), 25);
        cache.put("a", &[1; 10]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        cache.put("b", &[2; 10]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        cache.put("c", &[3; 10]);
        assert_eq!(cache.get("a"), None, "the oldest went");
        assert_eq!(cache.get("c"), Some(vec![3; 10]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_cover_is_picked_by_name_and_fingerprinted() {
        let dir = std::env::temp_dir().join(format!("cratarr-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Folder.jpg"), b"x").unwrap();
        std::fs::write(dir.join("cover.png"), b"y").unwrap();
        std::fs::write(dir.join("01.flac"), b"z").unwrap();
        assert_eq!(cover_file(&dir).unwrap().file_name().unwrap(), "cover.png");
        let p = album_print(&dir, None).unwrap();
        assert_eq!(p.len(), 10);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
