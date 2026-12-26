//! `requests`' marks, in base: an open request's mark on an album not in the library, and the marks by record and by what
//! names a record, as records' lists show them. `requests` re-exports them and makes them. And a request as the pages show it
//! (`View`, its state and its album's), which playing's album view carries.

use serde::Serialize;

/// An open request's mark on an album not in the library (0.9.5, the owner: a clock while it is wanted, an arrow in
/// the progress ring while it comes; none once it is in): `wanted`, or `downloading` and how far (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RequestMark"))]
pub struct Mark {
    #[cfg_attr(any(test, feature = "test-utils"), ts(type = "\"wanted\" | \"downloading\""))]
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub done: Option<f32>,
}
