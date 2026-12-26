//! Connections switched off (0.9.6, the owner: every connection can be, as servers and Lidarr already can): every outside source
//! the server asks on its own (EQ1, SRC-3), and slskd. Off, Cratarr asks it nothing of its own; a person's own account's questions
//! (their scrobbles, their history's import) go on; its key is kept, and what it already brought stays. Kept as server choices
//! (`off:<name>`), and in memory once read: they are asked at every call.

/// What a background read refused while background reading is paused says (Y7).
pub const PAUSED: &str = "Background reading is paused";
