//! A re-export only tests compile (under `#[cfg(test)]`) is no library's: the code-shape tool judges production code
//! alone, and tests may read crates above through dev-dependencies. It stays a use, its path rewritten as any path is,
//! whether its item moves above it or is in a crate the spec gives no tier.

mod common;

#[test]
fn a_reexport_only_tests_compile_stays_a_use() {
    common::moves_as_expected("tests_reexport");
}
