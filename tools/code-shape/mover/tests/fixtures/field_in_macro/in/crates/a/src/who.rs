//! Who asks.

/// Who asks: a name, and whether they are an administrator.
#[derive(Debug)]
pub struct Who {
    pub name: String,
    pub admin: bool,
}

/// Whether who asks is an administrator.
pub fn is_admin(who: &Who) -> bool {
    who.admin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_administrator_is_one() {
        let who = Who { name: "bo".into(), admin: true };
        assert!(is_admin(&who));
        assert!(matches!(who, Who { admin: true, .. }));
    }
}
