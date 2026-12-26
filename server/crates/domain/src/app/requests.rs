//! Requests (decision 0070): an album asked for from Discover is kept by Cratarr with its own status (pending,
//! approved, declined, cancelled); an approved one is handed to a fetcher (`ports::Fetcher`, Lidarr first), and the
//! album's own state (being fetched, in Incoming, in the library) read beside it. Seerr's model (MIT,
//! github.com/seerr-team/seerr), not its code. Who may ask and answer everyone's: the account's permissions
//! (`serve::users::Permissions`), an administrator's all. Since 0.17 (AL02, the owner's "No approval per request") "Request records"
//! is the gate: a Want goes ahead with no one's yes, and its asker's room is a brake, not an approval: over it, a new Want waits,
//! saying so, and goes by itself at the requests' round once they are under, oldest first. A request done in a library is
//! delivered ((c)): kept in the history, it pulls no copy, room, right or search any more. Below the disk floor (AL03, `room::space`)
//! a user's new Want waits for space the same way, and one Lidarr only looks for is told to stop till there is space; an
//! administrator's goes on.

pub const PENDING: &str = "pending";
pub const APPROVED: &str = "approved";
