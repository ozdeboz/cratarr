//! The tables and the answers kept in `shared/`, which the page's and the devices' tests read as the server writes them.

use std::path::Path;

/// `shared/<file>` is `json`, a line end after it. Where it differs it is written, and the test still fails, until the written file
/// is committed: what changed in code and was not written again fails.
pub fn written(file: &str, json: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shared").join(file);
    let fresh = format!("{json}\n");
    let kept = std::fs::read_to_string(&path).unwrap_or_default().replace('\r', "");
    if kept != fresh {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &fresh).unwrap();
        panic!("shared/{file} was not in its written form: written now, commit it");
    }
}
