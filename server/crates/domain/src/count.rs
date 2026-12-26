//! A count as Cratarr writes it. Pure.

/// A count with its thousands apart, as the page shows numbers ("22,729").
pub fn thousands(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_has_its_thousands_apart() {
        for (count, said) in [(0, "0"), (7, "7"), (264, "264"), (999, "999"), (1_204, "1,204"), (31_639, "31,639"), (312_264, "312,264"), (1_000_000, "1,000,000")] {
            assert_eq!(thousands(count), said);
        }
    }
}
