//! The catalogue's own tables (SCENARIOS-S3 SE2's first part): the library's files, where they lie, what their tags say, and the
//! tracks they are; their schema and every statement naming them. Below the store (SE2's ruling on placement): the store opens
//! the catalogue's file and runs what is here in its place, and its code not yet moved calls in.

pub mod app;
pub mod catalogue;
pub mod catalogue_data;
pub mod catalogue_ext;
pub mod catalogue_folder_rules;
pub mod catalogue_in_use;
pub mod changed_files;
pub mod files;
pub mod folders;
mod id3;
pub mod index_log;
pub mod placements;
pub mod serve;
pub mod tags;
pub mod walk;

