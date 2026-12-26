//! Crate c.
use fix_a::ids;
use fix_a::{ids as wire, three};

pub fn served() -> String {
    ids::record(1) + &fix_a::ids::record(2) + &wire::record(three())
}

#[cfg(test)]
mod tests {
    use fix_a::ids::{self, record};

    #[test]
    fn one_record_one_id() {
        assert_eq!(ids::record(0), record(0));
    }
}

#[cfg(test)]
mod split {
    use fix_a::{ids, three};

    #[test]
    fn three_and_three() {
        assert_eq!(ids::record(three()), "al-6");
    }
}
