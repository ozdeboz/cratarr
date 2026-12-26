//! An inherent impl whose members the plan parts splits by its members: each piece holds the impl's braces around its
//! own members, and the uses its braces and members need. A name of a member reads where that member goes. A trait's
//! impl is held whole, and a member holding no unit goes with its twin or follows what it names (home naming nothing).
//! Rust allows an inherent impl only in its type's crate: the piece away from its type is refused until its receiver
//! becomes its owner's handle.

use cratarr_mover::cut::{Goes, chunks, follow, goes_at, pieces};

mod common;

const TEXT: &str = "//! Kind's methods.\nuse crate::kind::Kind;\n\nimpl Kind {\n    /// Twice the kind.\n    pub fn double(&self) -> u32 {\n        \
                    self.0 * 2\n    }\n\n    /// Thrice the kind.\n    pub fn triple(&self) -> u32 {\n        self.0 * 3\n    }\n}\n";

/// The units of TEXT: double to crate 1, triple staying in crate 0.
fn units(text: &str) -> Vec<(usize, usize)> {
    vec![(text.find("double").unwrap(), 1), (text.find("triple").unwrap(), 0)]
}

#[test]
fn an_impl_splits_by_its_members_each_piece_holding_its_braces() {
    let cut = chunks("x.rs", TEXT, &units(TEXT)).unwrap();
    let read: Vec<(&str, Goes)> = cut.iter().map(|c| (&TEXT[c.start..c.end], c.goes)).collect();
    let imp = "\nimpl Kind {\n    /// Twice the kind.\n    pub fn double(&self) -> u32 {\n        self.0 * 2\n    }\n\n    /// Thrice the kind.\n    \
               pub fn triple(&self) -> u32 {\n        self.0 * 3\n    }\n}\n";
    let want = vec![("//! Kind's methods.\n", Goes::Every), ("use crate::kind::Kind;\n", Goes::Every), (imp, Goes::Wrap)];
    assert_eq!(read, want);
    let members: Vec<(&str, Goes)> = cut[2].inner.iter().map(|c| (&TEXT[c.start..c.end], c.goes)).collect();
    let double = "    /// Twice the kind.\n    pub fn double(&self) -> u32 {\n        self.0 * 2\n    }\n";
    let triple = "\n    /// Thrice the kind.\n    pub fn triple(&self) -> u32 {\n        self.0 * 3\n    }\n";
    assert_eq!(members, vec![(double, Goes::To(1)), (triple, Goes::To(0))]);
    let read: Vec<String> = pieces(TEXT, &cut, &[], &[0, 1])
        .into_iter()
        .map(|p| {
            assert!(p.dropped.is_empty(), "{p:?}");
            p.held.iter().map(|&(s, e)| &TEXT[s..e]).collect()
        })
        .collect();
    // The use is needed by the braces in each piece; no blank line opens a piece's braces.
    let piece = |member: &str| format!("//! Kind's methods.\nuse crate::kind::Kind;\n\nimpl Kind {{\n{}}}\n", member.trim_start_matches('\n'));
    assert_eq!(read, vec![piece(triple), piece(double)]);
}

#[test]
fn a_name_of_a_member_reads_where_that_member_goes() {
    let text = format!(
        "{TEXT}\n#[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    fn double_is_two() {{\n        \
         assert_eq!(Kind(1).double(), 2);\n    }}\n}}\n"
    );
    let mut cut = chunks("x.rs", &text, &units(&text)).unwrap();
    let names = [(text.rfind("double()").unwrap(), text.find("double").unwrap())];
    follow("x.rs", &text, &mut cut, 0, &names, &[("a", Some(0)), ("b", Some(0))]).unwrap();
    assert_eq!(goes_at(&cut, text.find("triple").unwrap()), Some(Goes::To(0)));
    assert_eq!(goes_at(&cut, text.find("fn double_is_two").unwrap()), Some(Goes::To(1)), "the test goes with double");
}

#[test]
fn a_traits_impl_is_whole_and_a_member_of_no_unit_goes_with_its_twin_or_follows() {
    let refused = |text: &str, members: [&str; 2]| {
        let units = [(text.find(members[0]).unwrap(), 0), (text.find(members[1]).unwrap(), 1)];
        chunks("x.rs", text, &units).unwrap_err()
    };
    let said = refused("impl Tr for Kind {\n    fn a() {}\n    fn b() {}\n}\n", ["a()", "b()"]);
    assert!(said.contains("x.rs: line 1: a trait's impl holds units going to several crates; Rust holds it whole"), "{said}");
    let said = refused("impl Kind {\n    fn a() {} fn b() {}\n}\n", ["a()", "b()"]);
    assert!(said.contains("x.rs: line 2: one item holds units going to several crates; not built yet"), "{said}");
    let said = refused("impl Kind { fn a() {}\n    fn b() {}\n}\n", ["a()", "b()"]);
    assert!(said.contains("x.rs: line 1: an impl's braces share a line with a member; splitting it is not built yet"), "{said}");
    let note = "impl Kind {\n    fn a() {}\n    m!();\n    fn b() {}\n}\n";
    let mut cut = chunks("x.rs", note, &[(note.find("a()").unwrap(), 0), (note.find("b()").unwrap(), 1)]).unwrap();
    let goes: Vec<Goes> = cut[1].inner.iter().map(|c| c.goes).collect();
    assert_eq!(goes, vec![Goes::To(0), Goes::Follows, Goes::To(1)], "a member holding no unit and no twin follows");
    follow("x.rs", note, &mut cut, 0, &[], &[("a", Some(0)), ("b", Some(0))]).unwrap();
    assert_eq!(goes_at(&cut, note.find("m!").unwrap()), Some(Goes::To(0)), "naming nothing in the file, it goes home");
    let twins = "impl Kind {\n    #[cfg(test)]\n    fn a() {}\n    #[cfg(not(test))]\n    fn a() {}\n    fn b() {}\n}\n";
    let units = [(twins.find("a()").unwrap(), 0), (twins.find("b()").unwrap(), 1)];
    let cut = chunks("x.rs", twins, &units).unwrap();
    let goes: Vec<Goes> = cut[1].inner.iter().map(|c| c.goes).collect();
    assert_eq!(goes, vec![Goes::To(0), Goes::To(0), Goes::To(1)], "the member the index left out goes with its twin");
}

#[test]
fn the_piece_of_a_split_impl_away_from_its_type_is_refused() {
    common::refuses("impl_split", "crates/a/src/extra.rs: an impl of Kind would be in b, its type in a");
}
