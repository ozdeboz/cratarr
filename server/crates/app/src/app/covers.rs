//! Change cover (0.9.5, the owner: not happy with an album's cover, look up others and choose one): an album's cover
//! candidates (its Discogs master's and some of its releases', the Cover Art Archive's), and the one chosen kept as the record's
//! chosen cover in Cratarr's own store (0.18, the owner, 2026-11-20 21:42: "Cover in the database"; COU.11): a command on the one
//! path (`PickCover`), its Undo the cover shown before; no file written (writing into and beside files is 0.19's). "Before
//! adding"'s cover is kept the same way, as an entry of the sheet's own run (`fetched`, `keep_picked`, `undo_picked`; the owner,
//! 2026-12-16: "Keep it in the store", "One run, one Undo"). What remains of the 0.17 writer (`write_kept`, `undo_kept`) serves
//! the Undo of the cover runs written before 0.19.6. Cratarr's own library only: the albums whose files it holds.

#[cfg(test)]
#[path = "covers_tests.rs"]
mod store_tests;

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use cratarr_base::app::commands::Commands;
    use cratarr_records::app::covers::CoverKind;
    use cratarr_store::catalogue::{Catalogue, normalise::FolderRules};
    use cratarr_served::serve::Serve;
    use cratarr_domain::settings::LibraryKind as Kind;
    use cratarr_domain::ids::AccountId;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};
    use cratarr_discography::serve::served_library::ServedLibrary;

    /// A served library over two real folders, MUSIC (main) and IN (Lidarr's Incoming).
    pub struct Lib {
        pub roots: Vec<PathBuf>,
        pub cat: Arc<Catalogue>,
        pub serve: Arc<Serve>,
        pub records: Arc<cratarr_discography::app::discography_db::DiscographyDb>,
    }

    impl Lib {
        pub fn new(name: &str) -> Self {
            let roots: Vec<PathBuf> = (0..2).map(|n| std::env::temp_dir().join(format!("cratarr-covers-{name}-{n}-{}", std::process::id()))).collect();
            for r in &roots {
                std::fs::remove_dir_all(r).ok();
                std::fs::create_dir_all(r).unwrap();
            }
            let cat = Arc::new(cratarr_discography::discography_catalogue::testing::open_with_owed(None, roots.clone()).unwrap());
            let serve = Serve::open_on(None, &|_| None, cat.clone()).unwrap();
            serve.library.set_kinds(vec![(0, Kind::Main), (1, Kind::Incoming)]);
            let records = crate::app::discography_db::testing::of(&serve);
            Lib { roots, cat, serve, records }
        }

        /// Night Ferry's copy in `folder`: two real FLACs, `inside` the picture inside each, `beside` a cover file; read and built.
        pub fn night_ferry(&self, folder: usize, inside: Option<&[u8]>, beside: Option<&[u8]>) -> PathBuf {
            let dir = self.roots[folder].join("Glass Harbour/Night Ferry");
            std::fs::create_dir_all(&dir).unwrap();
            let tracks = [cratarr_catalogue::tags::fixtures::flac(&dir, "01 N1"), cratarr_catalogue::tags::fixtures::flac(&dir, "02 N2")];
            if let Some(p) = inside {
                assert!(cratarr_file_changes::covers_inside::replace(&cratarr_base::turn::Turn::for_tests(), &tracks, Some((p, "image/png"))).is_empty());
            }
            if let Some(b) = beside {
                std::fs::write(dir.join("cover.png"), b).unwrap();
            }
            self.cat.walk_all();
            self.cat.pretend_read_for_tests();
            for (n, title) in [(1, "N1"), (2, "N2")] {
                let rel = format!("Glass Harbour/Night Ferry/0{n} {title}.flac");
                let number = n.to_string();
                let tags = [("album", "Night Ferry"), ("albumartist", "Glass Harbour"), ("artist", "Glass Harbour"), ("title", title), ("tracknumber", number.as_str())];
                self.cat.tag_for_tests(cratarr_domain::ids::FolderKey::of_row(folder as i64), &rel, &tags);
            }
            self.cat.file().write_blocking(|cat_tx| self.cat.identify(cat_tx)).unwrap();
            self.built();
            dir
        }

        pub fn built(&self) {
            let (_, print) = self.serve.library.change(&self.cat, &FolderRules::default()).unwrap();
            crate::app::app_catalogue::record_glue::settle_and_build(&self.serve.library, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &self.cat, &FolderRules::default(), &print).unwrap();
            self.serve.library.build_passed_for_tests();
        }

        pub fn album(&self) -> String {
            self.serve.library.album_ids().unwrap().into_iter().next().expect("one album")
        }

        pub fn record(&self) -> i64 {
            cratarr_domain::ids::served::record_number(&self.album()).unwrap()
        }

        /// Every file under both folders, by path, with its bytes: what "no file changes" compares.
        pub fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
            fn walk(d: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
                for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else {
                        out.push((p.clone(), std::fs::read(&p).unwrap()));
                    }
                }
            }
            let mut out = Vec::new();
            self.roots.iter().for_each(|r| walk(r, &mut out));
            out.sort();
            out
        }

        /// The one path, Change cover's Undo registered.
        pub fn path(&self) -> Commands {
            let journal = Arc::new(cratarr_store::journal::Journal::open(None).unwrap());
            let path = Commands::new(journal, Some(crate::app::app_serve::testing::log_of(&self.serve)), Arc::new(|| 14));
            path.register(Arc::new(CoverKind { catalogue: self.serve.catalogue.clone(), records: self.records.clone() }));
            path
        }
    }

    impl Drop for Lib {
        fn drop(&mut self) {
            self.roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
        }
    }

    pub fn png(red: u8) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb([red, 40, 90]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// An 8 × 8 picture of one colour, as PNG.
    /// A cover uploaded by hand: `bytes`, at `at`.
    pub fn uploaded(bytes: Vec<u8>, at: i64) -> cratarr_discography::discography_catalogue::covers::Cover {
        cratarr_discography::discography_catalogue::covers::Cover {
            mime: "image/png".into(),
            bytes,
            source: "upload".into(),
            who: Some(AccountId::from_raw("root")),
            at,
            how: "hand".into(),
            run: None,
            change: None,
        }
    }
}
