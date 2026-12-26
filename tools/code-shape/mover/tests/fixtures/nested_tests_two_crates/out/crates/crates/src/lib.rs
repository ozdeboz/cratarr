//! Crate crates.
use crate::crates_data::CratesData;

pub mod crates_data;
/// Whether the user data is left out and weighs anything.
pub fn both(ud: &fix_store::userdata::UserData) -> bool {
    ud.excluded() && fix_listening::run(ud) > 0
}
