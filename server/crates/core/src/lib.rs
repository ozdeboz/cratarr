//! The catalogue's own tables (SCENARIOS-S3 SE2's first part): the library's files, where they lie, what their tags say, and the
//! tracks they are; their schema and every statement naming them. Below the store (SE2's ruling on placement): the store opens
//! the catalogue's file and runs what is here in its place, and its code not yet moved calls in.

pub mod app;
pub mod config;
pub mod db;
pub mod diagnostics;
pub mod fs;
pub mod gains;
pub mod memwatch;
pub mod mounts;
pub mod playlists;
pub mod random;
pub mod writability;
/// One spawn for every task, its future boxed (the owner's decision 1).
pub mod run;
pub mod serve;
pub mod settings;
pub mod similarity;
pub mod source;
pub mod web;
/// Its tests count what they hold (`run::held`).
#[cfg(test)]
#[global_allocator]
static COUNTED: run::held::Counted<std::alloc::System> = run::held::Counted(std::alloc::System);

/// Now, in seconds since 1970, as the catalogue's rows keep time.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

