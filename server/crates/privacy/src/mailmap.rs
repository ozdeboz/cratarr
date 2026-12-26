//! The identities allowed to author and commit: a git mailmap's left-hand sides (`Proper Name <proper@email> <commit@email>`,
//! `Proper Name <proper@email>`, `<proper@email> <commit@email>`). The history was rewritten to them, so a commit's recorded
//! identity is one of them or a finding; a right-hand (old) identity is not allowed.

/// The left-hand identities, each a name (none where the line gives only an email) and an email.
#[derive(Debug, Default)]
pub struct Mailmap {
    identities: Vec<(Option<String>, String)>,
}

impl Mailmap {
    pub fn parse(text: &str) -> Mailmap {
        let mut identities = Vec::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // The left-hand side: the text before the first `<`, then the first `<email>`.
            let Some((name, rest)) = line.split_once('<') else { continue };
            let Some((email, _)) = rest.split_once('>') else { continue };
            let name = name.trim();
            identities.push(((!name.is_empty()).then(|| name.to_string()), email.trim().to_string()));
        }
        Mailmap { identities }
    }

    /// Whether `name <email>` is one of the identities: the email alike but for case, the name exactly where the line gives one.
    pub fn allows(&self, name: &str, email: &str) -> bool {
        self.identities.iter().any(|(proper, address)| address.eq_ignore_ascii_case(email) && proper.as_deref().is_none_or(|p| p == name))
    }
}
