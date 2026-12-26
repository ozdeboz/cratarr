//! The walk's guard (CU17, LS6; R19, R19a; AMENDMENTS 2026-11-21 19:10): a walk of a folder that misses more than a tenth of its
//! files at once, and at least 10, is held whole: nothing of it is recorded, and `held:<id>` says so until a walk goes through.
//! A mount half up or a wrong folder chosen never reads as "these were deleted".

#[cfg(test)]
mod tests {

    // SE2: the guard's rule is the catalogue's.
    use crate::folders::held_back;

    /// LS6's table.
    #[test]
    fn held_back_counts_a_tenth_and_ten() {
        for (missing, present, held) in [(10, 100, false), (11, 100, true), (9, 20, false), (2_475, 24_747, true), (2_474, 24_747, false), (0, 0, false)] {
            assert_eq!(held_back(missing, present), held, "{missing} of {present}");
        }
    }
    /// The pass says a problem as it begins, not again while it stands, and again once it comes back.
    #[test]
    fn a_problem_is_said_as_it_begins() {
        let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(crate::catalogue_ext::folders::problems_anew(&lines(&[]), &lines(&["/music: 3 places could not be read"])), ["/music: 3 places could not be read"]);
        assert!(crate::catalogue_ext::folders::problems_anew(&lines(&["a"]), &lines(&["a"])).is_empty(), "standing: not again");
        assert_eq!(crate::catalogue_ext::folders::problems_anew(&lines(&["a"]), &lines(&["a", "b"])), ["b"]);
    }
}
