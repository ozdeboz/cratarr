//! Crate c.
use fix_b::ids::served as ids;
use fix_a::three;
use fix_b::ids::served as wire;

pub fn served() -> String {
    ids::record(1) + &fix_b::ids::served::record(2) + &wire::record(three())
}

#[cfg(test)]
mod tests {
    use fix_b::ids::served::{self as ids, record};

    #[test]
    fn one_record_one_id() {
        assert_eq!(ids::record(0), record(0));
    }
}

#[cfg(test)]
mod split {
    use fix_a::three;
    use fix_b::ids::served as ids;

    #[test]
    fn three_and_three() {
        assert_eq!(ids::record(three()), "al-6");
    }
}
