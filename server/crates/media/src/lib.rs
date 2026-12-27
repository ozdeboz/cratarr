//! Cratarr's sound and pictures: analysis, conversion, covers, the tape's rewind and wind (split from the server crate: SPLIT-PLAN.md).

// Decision 0035's core.
pub mod analysis;
pub mod convert;
pub mod covers;
pub mod opus_copy_base;
pub mod rewind;
pub mod serve;
pub mod span;
pub mod stream;
pub mod stream_forms_base;
pub mod tags;
pub mod wind;

