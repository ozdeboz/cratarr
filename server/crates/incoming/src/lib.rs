//! Incoming: new music and its runs, the album actions, fixes, covers, the analysis pass and the bulk queue.
//! Depends on requests and playing and the crates below them; nothing above it (split from the app crate:
//! SP2-MOVE-NIGHT.md).


pub mod app;
pub mod incoming;
#[cfg(test)]
mod moved_tests;
pub mod serve;
