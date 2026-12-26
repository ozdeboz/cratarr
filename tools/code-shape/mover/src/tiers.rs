//! The tiers the server's crates stand on, as its spec says them (OWN-1's sentence, the one home the code-shape tool's
//! judge and the server's crate-edges test read too): "... stands on one of <n> tiers: a and b; c; .... A crate uses
//! only lower tiers." Tier 0 is the lowest. No spec, no tiers; a spec whose sentence the mover cannot read is an error,
//! so an unread one never passes as no tiers.

use std::collections::BTreeMap;

/// Each crate's tier, by its name, from the spec's text.
pub fn read(spec: &str) -> Result<BTreeMap<String, usize>, String> {
    if spec.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    let flat = spec.split_whitespace().collect::<Vec<_>>().join(" ");
    let unread = || "the spec's tiers: no sentence 'stands on one of ... tiers: ... A crate uses only lower tiers'".to_string();
    let from = flat.find("stands on one of ").ok_or_else(unread)?;
    let rest = &flat[from..];
    let start = rest.find(" tiers: ").ok_or_else(unread)? + " tiers: ".len();
    let end = rest.find(". A crate uses only lower tiers").filter(|&e| e >= start).ok_or_else(unread)?;
    let mut tiers = BTreeMap::new();
    for (tier, part) in rest[start..end].split(';').enumerate() {
        let mut names = Vec::new();
        for piece in part.split(',') {
            let mut name: Vec<&str> = Vec::new();
            for word in piece.split_whitespace() {
                if word == "and" {
                    names.push(name.join(" "));
                    name.clear();
                } else {
                    name.push(word);
                }
            }
            names.push(name.join(" "));
        }
        if names.iter().any(String::is_empty) {
            return Err(format!("the spec's tiers: tier {tier} unreadable: {:?}", part.trim()));
        }
        for n in names {
            tiers.insert(n, tier);
        }
    }
    Ok(tiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_crate_stands_on_its_tier_from_the_lowest() {
        let spec = "Its crate stands on one of four tiers: rules, assign and\nprivacy; domain; store and media; file-changes. A crate\nuses only lower tiers.";
        let tiers = read(spec).unwrap();
        let at = |n: &str| tiers.get(n).copied();
        assert_eq!([at("rules"), at("assign"), at("privacy"), at("domain")], [Some(0), Some(0), Some(0), Some(1)]);
        assert_eq!([at("store"), at("media"), at("file-changes"), at("app")], [Some(2), Some(2), Some(3), None]);
    }

    #[test]
    fn no_spec_has_no_tiers_and_an_unread_one_is_an_error() {
        assert_eq!(read(""), Ok(BTreeMap::new()));
        assert!(read("A spec without the sentence.").unwrap_err().contains("no sentence"));
        assert!(read("It stands on one of two tiers: a; ; b. A crate uses only lower tiers.").unwrap_err().contains("tier 1"));
        assert!(read("It stands on one of two tiers: a and; b. A crate uses only lower tiers.").unwrap_err().contains("tier 0"));
    }
}
