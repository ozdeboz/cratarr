//! Sources saved from the Settings page, in `CRATARR_DATA_DIR/settings.json`. Once the file holds sources it is the
//! whole truth; until then one Jellyfin source is made from the `JELLYFIN_*` environment variables (first run).
//! Secrets are never sent to the page, and a saved secret is only reused while the fields it is bound to stay the
//! same. See decisions 0004, 0005 and 0009.

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ChangeError {
    /// Otherwise anyone who can open the page could point a source somewhere new and receive the stored secret.
    #[error("{name}: a new {field} needs the {secret} entered again")]
    SecretNeeded { name: String, field: String, secret: String },
    #[error("{0}")]
    Invalid(String),
}
