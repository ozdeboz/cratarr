//! The app's requests (SP2-MOVE-NIGHT.md): requests, Soulseek, the turn, track fetches, intake cards, rooms, retention
//! and Spotify. The app's other parts are below it and above it.

#[cfg(test)]
mod peaks;
pub mod health_requests;
// Incoming's arrivals as Requests hears them (OWN-1 base tier row 18).
pub mod arrivals;
pub mod track_fetch;
pub mod soulseek;
// Its list, one lock over the file and what was read from it.
pub mod soulseek_list;
pub mod handover;
pub mod requests;
pub mod requests_host;
#[cfg(test)]
mod had_vectors;
pub mod requests_catalogue;
pub mod requests_data;
// What counts against each user's room (AL01).
pub mod room;
// Records not had that nobody sees, forgotten (RT01).
pub mod retention;
pub mod spotify;
pub mod retention_protected;
pub mod track_intake;
