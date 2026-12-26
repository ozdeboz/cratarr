//! What judges a copy whole, in the one place that does (`held_in`, SCENARIOS-VR01 VR8, VR13 (c), VR14, VR21, VR46, VR47, VR48;
//! VR12 rule 6): the pick alone, a guess never (but one today's pairing confirms), no tie broken by a source's name, the timed
//! lists alone while one is kept; and the facts' and lists' rows a merge and retention move (VR40, VR41).

/// VR10 (M7, RV-17): `records.counting` is written by a hand alone. Over every crate's sources (their code outside tests): no
/// `UPDATE records SET counting` but the hand's pick (`lists::pick_list`), `set_counting`'s by-hand write, and 0.17's step's carry
/// of 0.17's choices by hand; and no `set_counting(.., false)`. Red first: `keep` (records/app/references.rs) and `work_out_in`
/// worked a count out, as `recount_in` and `let_go_list` did here.
#[test]
fn counting_is_written_by_a_hand_alone() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // (`<file>::<function>`, why): the writes allowed, each by the function writing it (its file from `crates/`; the 0.20 move
    // carries it where the function goes) and its reason.
    let allowed = [
        ("discography/src/discography_catalogue/mod.rs::pick_list", "the administrator's pick, by its reference (VR5)"),
        ("discography/src/discography_catalogue/mod.rs::set_counting", "set_counting by hand; 0.17's step carries 0.17's choices by hand (C44)"),
    ];
    let mut found: Vec<String> = Vec::new();
    // Every crate's production code, the module tree's (`code::walk`).
    for (path, code) in cratarr_test_utils::code::walk(&crates).unwrap() {
        let name = path.strip_prefix(&crates).unwrap().to_string_lossy().replace(char::from(92), "/");
        for (n, line) in code.lines().enumerate() {
            let worked = line.contains("set_counting(") && line.contains(", false)");
            let at = || cratarr_test_utils::code::enclosing(&code, n).map_or_else(|| name.clone(), |function| format!("{name}::{function}"));
            let write = line.contains("UPDATE records SET counting") && !allowed.iter().any(|(f, _)| *f == at());
            if worked || write {
                found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "a count written by no hand: {found:#?}");
}
