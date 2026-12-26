//! Privacy checked as code (0.20, docs/plans.md): one pure checker for every place a change can carry a name out, read from
//! the name list kept outside the repository (git filter-repo's `--replace-text` format, so the history rewrite reads the same
//! file) and the mailmap of the identities allowed to author and commit. Its findings name the commit, the place and the rule,
//! never the name found. The commits' shape is checked in the same pass. This crate is the pure part: text in, findings out;
//! what reads git, the files and the packages calls it.

pub mod check;
pub mod commit;
pub mod finding;
pub mod list;
pub mod mailmap;
pub mod push;
pub mod shape;
