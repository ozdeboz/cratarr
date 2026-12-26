use cratarr_domain::ids::AccountId;

/// One account's row of an item (`annotation`), whole: what a join of two artists merges and its Undo puts back (MATCH.8).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnnotationRow {
    pub user: AccountId,
    pub pid: Option<String>,
    pub play_count: i64,
    pub play_date: Option<i64>,
    pub rating: i64,
    pub starred: i64,
    pub starred_at: Option<i64>,
    pub own_count: i64,
    pub own_date: Option<i64>,
}

/// What a join of two artists changed in the user data (MATCH.8), for its Undo: each account's row of `from`, its row of `into`
/// before (none: none), and the row the join wrote; each Out entry of `from` (account, name, time, whether `into` had one).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UserJoined {
    pub from: String,
    pub into: String,
    pub annotations: Vec<(AnnotationRow, Option<AnnotationRow>, AnnotationRow)>,
    pub outs: Vec<(String, String, i64, bool)>,
}

/// An artist excluded everywhere (decision 0083): their key (the artist's id, `ar-<n>`, or a name's key: NAMES.17), their name as it
/// was said (shown by the artist's one name where it is one: `out::named_list`), since when (epoch s), and an entry kept as its own
/// list's records (OQ-DC3-6 (b)).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(test, ts(export))]
pub struct ExcludedArtist {
    pub key: String,
    pub name: String,
    pub at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub records: Option<Vec<String>>,
}
