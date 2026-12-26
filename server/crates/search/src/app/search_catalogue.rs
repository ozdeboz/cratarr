//! Search's methods on the catalogue, as an extension trait the move made.

use anyhow::Result;

use cratarr_store::catalogue::Catalogue;
use cratarr_discography::discography_catalogue::artists::Opening;
use cratarr_discography::discography_catalogue::artists::opening_in;

/// What search asks of the catalogue.
pub trait SearchCatalogue {
    /// Who an open of a source's id and a name is, as the catalogue stands (`Opening`, RF13): what an open asks the source of, and
    /// when not at all. Blocking.
    fn opening_of(&self, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str) -> Result<Opening>;
}

impl SearchCatalogue for Catalogue {
    fn opening_of(&self, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str) -> Result<Opening> {
        opening_in(&*self.reader()?, r, name)
    }

}
