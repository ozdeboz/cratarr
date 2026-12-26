//! What the trait's methods from `store`'s `userdata::parts::visuals` read of their own file, as it held it.

/// A look of the visuals kept to come back to (decision 0046, amended): whatever shaped the picture when it was saved,
/// as the page sent it (its JSON, opaque here), and a small picture of it (a data URL), where the page took one.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "VisualsSnapshot"))]
#[cfg_attr(test, ts(export))]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "Record<string, unknown>"))]
    pub settings: serde_json::Value,
    /// Epoch seconds.
    pub created: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub picture: Option<String>,
    /// Another account's (the owner's library, the owner: "available to all users"): recalled, never changed here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(as = "Option<bool>", optional))]
    pub shared: bool,
}

/// What the visuals' governor learned from the thumbs (decision 0048): its limits as the page keeps them (opaque here),
/// as of `at` (the page's epoch milliseconds), and the version they were kept at (the clock's milliseconds or after, so
/// it never goes back across a restart).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Learned {
    pub version: i64,
    pub limits: serde_json::Value,
    pub at: i64,
}

/// One of the owner's pairwise ratings of two behaviours of the visuals (the governor's calibration, decision 0046,
/// amended): what was shown as A and as B (their recipes, opaque here), which was preferred ("a", "b", "same" or
/// "neither"), the track it played on, and anything else the rating page noted.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Rating {
    /// Epoch milliseconds.
    pub at: i64,
    pub a: serde_json::Value,
    pub b: serde_json::Value,
    pub choice: String,
    pub track: Option<String>,
    pub context: serde_json::Value,
}

/// A `visual_snapshot` row's (id, name, settings, created, picture); settings that no longer read as JSON read as null.
pub(super) fn snapshot_of(r: &rusqlite::Row) -> rusqlite::Result<Snapshot> {
    let settings: String = r.get(2)?;
    Ok(Snapshot {
        id: r.get(0)?,
        name: r.get(1)?,
        settings: serde_json::from_str(&settings).unwrap_or(serde_json::Value::Null),
        created: r.get(3)?,
        picture: r.get(4)?,
        // Only where the query asks for it (`snapshots`): whether the row is another account's.
        shared: r.get::<_, bool>(5).unwrap_or(false),
    })
}

pub(super) const SNAPSHOT_COLUMNS: &str = "id, name, settings, created, picture";
