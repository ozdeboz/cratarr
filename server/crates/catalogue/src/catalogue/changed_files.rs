//! What the trait's methods from `store`'s `catalogue::changed_files` read of their own file, as it held it.

#[cfg(any(test, feature = "test-utils"))]
use cratarr_store::catalogue::Catalogue;


/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    pub fn cat() -> Catalogue {
        crate::catalogue::testing::open_with_folders(None, vec![std::path::PathBuf::from("/music")]).unwrap()
    }
}
