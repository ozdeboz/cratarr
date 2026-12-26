//! Catalogue's methods on the folder rules, as an extension trait the move made.

use cratarr_domain::ids::FolderKey;

// The rule itself, pure, in the core (the 0.19 foundation's "List values split"): its types and functions by their old paths.
use cratarr_domain::{list_values::Encoding, list_values::Rules};
use cratarr_store::catalogue::normalise::FolderRules;

/// What catalogue asks of the folder rules.
pub trait CatalogueFolderRules {
    /// A file's ARTISTS as every reader takes them (SCENARIOS-JA, `cratarr_domain::joined_artists`): each but a value that is others
    /// of them joined and that nothing backs: no MusicBrainz artist id beside it in the files (`ids`, one for one with `names`,
    /// '' none), no tied artist of its name here, no artist of its name credited whole on a record.
    /// `line` the file's ARTIST, which tells an ID3v2.3 list joined by a bare "/" from a name (CRED.24 (p19)-(p22)).
    fn artists_listed(&self, names: Vec<String>, ids: &[String], line: &str) -> Vec<String>;

    /// The install's: the default encoding and the aliases. What a value of no file (a request's artist) is read by.
    fn install(&self) -> &Rules;

    /// The encoding of the files in catalogue folder `folder`: its library's, else the default.
    fn encoding(&self, folder: FolderKey) -> &Encoding;

    /// The values of one field of a file in `folder`, split and cleaned by its library's encoding and the install's
    /// aliases (`Rules::values`).
    fn values(&self, folder: FolderKey, field: &str, raw: &[String]) -> Vec<String>;
}

impl CatalogueFolderRules for FolderRules {
    fn artists_listed(&self, names: Vec<String>, ids: &[String], line: &str) -> Vec<String> {
        use cratarr_domain::joined_artists::{Backed, artists_kept};
        // CRED.24 (p19)-(p22): an ID3v2.3 list joined by a bare "/", apart where its ids or its line say a list.
        let names = cratarr_domain::list_values::listed_apart(&names, ids, line);
        let pairs = ids.len() == names.len();
        let values: Vec<(&str, Backed)> = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let key = cratarr_domain::identity::artist_key(name);
                let backed = Backed { id_in_files: pairs && !ids[i].trim().is_empty(), source_tied: self.tied().contains(&key), own_records: self.own().contains(&key) };
                (name.as_str(), backed)
            })
            .collect();
        artists_kept(&values).into_iter().map(str::to_string).collect()
    }

    fn install(&self) -> &Rules {
        &self.install_field()
    }

    fn encoding(&self, folder: FolderKey) -> &Encoding {
        self.folders().get(&folder.number()).unwrap_or(&self.install_field().encoding)
    }

    fn values(&self, folder: FolderKey, field: &str, raw: &[String]) -> Vec<String> {
        self.install_field().values_in(self.encoding(folder), field, raw)
    }
}
