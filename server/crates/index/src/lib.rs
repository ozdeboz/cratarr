//! The served owner's tables (SCENARIOS-S3 SE2's third part): the library Cratarr serves (songs, albums, copies, their search), the
//! change log devices sync from, the accounts' preferences and settings, and the sessions and keys. Below the store (the owner's
//! ruling on its place): its mark now, the store's code on these tables moving in after it.

pub mod build;
pub mod catalogue;
pub mod change_log;
pub mod index_catalogue;
pub mod index_data;
pub mod schema;
pub mod preferences;
pub mod serve;
pub mod source;
pub mod userdata;

