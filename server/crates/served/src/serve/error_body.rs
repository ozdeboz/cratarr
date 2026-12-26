//! What every refusal answers (SCENARIOS-S3 T1: one named error body, from which its TypeScript is generated): its words, and
//! the three marks the page reads a refusal by, each written only where it holds, as the hand-built bodies wrote them.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use cratarr_domain::serve::error_body::ErrorBody;

/// A refusal answered: its status, and its body.
pub fn refused(status: StatusCode, error: impl Into<String>) -> Response {
    (status, axum::Json(ErrorBody::new(error))).into_response()
}
