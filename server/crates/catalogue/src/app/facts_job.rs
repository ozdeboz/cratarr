//! The crate facts built by a job, never by a request (SCENARIOS-S3.1, S3.2; DD1's rule). The catalogue keeps the last complete version
//! and says when it is due again (`Catalogue::facts_due`, the domain's `facts_due` rule); this watcher builds it as the runner's job
//! (`crate:facts`, shown in Activity), one at a time: woken by each read of the facts kept, and every few seconds besides, so a
//! stream of writes is built once it goes quiet. A request takes the last version at once (`facts_for_request`), or, before any is
//! built (the first start), answers that it is being prepared.

use std::sync::Arc;

use cratarr_store::catalogue::Catalogue;
use cratarr_core::app::error::ToggleError;
use crate::catalogue_ext::CatalogueCrateFacts;

/// The facts as a request reads them (SCENARIOS-S3.1): the last complete version at once (its rebuild begun behind where due), or
/// "being prepared" before any is built. Blocking.
pub fn facts_for_request(cat: &Catalogue) -> Result<Arc<Vec<cratarr_rules::crates::Facts>>, ToggleError> {
    cat.crate_facts_kept().ok_or(ToggleError::Preparing)
}
