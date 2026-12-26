//! What the trait's methods from `store`'s `catalogue::adding` read of their own file, as it held it.

use cratarr_catalogue::catalogue_ext::served::fact_value;

/// One file of a copy as the database names it, in the tags a library's template reads (`naming::TAGS`).
pub(super) fn tags_of(fields: &[(&str, Option<String>)]) -> cratarr_domain::naming::Tags {
    cratarr_domain::naming::Tags(fields.iter().filter_map(|(name, value)| value.clone().filter(|v| !v.trim().is_empty()).map(|v| (name.to_string(), v))).collect())
}

/// A file's own value of `name`, through the one tag rule.
pub(super) fn own(tags: &[(String, String)], name: &str) -> Option<String> {
    tags.iter().find(|(n, v)| n.eq_ignore_ascii_case(name) && !v.trim().is_empty()).and_then(|(n, v)| fact_value(n, v))
}
