//! The plan names a crate by its name after the move: a crate the code-shape tool's `renames.tsv` renames is the one
//! the plan's rows come from and go to under its new name.

use std::path::PathBuf;

use cratarr_mover::layout::{Krate, Layout};

fn krate(dir: &str, short: &str, package: &str) -> Krate {
    Krate {
        short: short.into(),
        package: package.into(),
        lib: package.replace('-', "_"),
        dir: dir.into(),
        lib_file: format!("{dir}/src/lib.rs"),
        src: format!("{dir}/src"),
        build: None,
        new: false,
    }
}

#[test]
fn a_crate_renamed_in_the_move_is_named_by_its_name_after() {
    let crates = vec![krate("crates/gate", "gate", "cratarr-gate"), krate("crates/records", "records", "cratarr-records")];
    let mut layout = Layout { root: PathBuf::new(), crates };
    layout.rename("# today's crate\tits name after 0.20\twhy\ngate\tfile-changes\tthe one way\n").unwrap();
    assert_eq!(layout.by_short("file-changes"), Some(0));
    assert_eq!(layout.by_short("gate"), None);
    assert_eq!(layout.by_short("records"), Some(1));
    assert!(layout.rename("nowhere\tsomewhere\twhy\n").is_err(), "a crate the table names must be there");
}
