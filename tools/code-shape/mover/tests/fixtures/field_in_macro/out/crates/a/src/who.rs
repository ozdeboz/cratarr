//! Who asks.
use fix_b::who::Who;

/// Whether who asks is an administrator.
pub fn is_admin(who: &Who) -> bool {
    who.admin
}

#[cfg(test)]
mod tests {
    use super::*;
    use fix_b::who::Who;

    #[test]
    fn an_administrator_is_one() {
        let who = Who { name: "bo".into(), admin: true };
        assert!(is_admin(&who));
        assert!(matches!(who, Who { admin: true, .. }));
    }
}
