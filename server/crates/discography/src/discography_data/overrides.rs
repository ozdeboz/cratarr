//! What the trait's methods from `store`'s `userdata::overrides` read of their own file, as it held it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;


/// What is set of one record; none: as Cratarr finds it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "RecordOverrides"))]
pub struct Overrides {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub kind: Option<String>,
    /// Its title by hand (COU.13 (d)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub secondary: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub genres: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub classical: Option<bool>,
    /// Its styles, moods and tags (decision 0097: the words' hand layer), each winning its kind until reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub styles: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub moods: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(any(test, feature = "test-utils"), ts(optional))]
    pub tags: Option<Vec<String>>,
}

impl Overrides {
    /// The facts set, by their names.
    pub fn fields(&self) -> Vec<&'static str> {
        let set = [
            ("type", self.kind.is_some()),
            ("title", self.title.is_some()),
            ("secondary", self.secondary.is_some()),
            ("year", self.year.is_some()),
            ("genres", self.genres.is_some()),
            ("classical", self.classical.is_some()),
            ("styles", self.styles.is_some()),
            ("moods", self.moods.is_some()),
            ("tags", self.tags.is_some()),
        ];
        set.into_iter().filter(|(_, on)| *on).map(|(f, _)| f).collect()
    }

    /// One kept fact read in; one of another name, or a value not of its kind, is left out.
    pub(super) fn read(&mut self, field: &str, value: Value) {
        match field {
            "type" => self.kind = value.as_str().map(str::to_string),
            "title" => self.title = value.as_str().map(str::to_string),
            "secondary" => self.secondary = serde_json::from_value(value).ok(),
            "year" => self.year = value.as_u64().and_then(|y| u32::try_from(y).ok()),
            "genres" => self.genres = serde_json::from_value(value).ok(),
            "classical" => self.classical = value.as_bool(),
            "styles" => self.styles = serde_json::from_value(value).ok(),
            "moods" => self.moods = serde_json::from_value(value).ok(),
            "tags" => self.tags = serde_json::from_value(value).ok(),
            _ => {}
        }
    }
}

/// Every record's facts set by hand as the library's build takes them (OWN-1 S7: the index's own shape, translated here as
/// Records fills it): the ones it reads, and a print of each record's others where any is set (its classical mark, styles,
/// moods and tags), which build it again when they change, as when it kept them whole.
pub fn for_the_build(all: &HashMap<String, Overrides>) -> (HashMap<String, cratarr_index::serve::library::HandFacts>, HashMap<String, String>) {
    let (mut hand, mut others) = (HashMap::new(), HashMap::new());
    for (album, o) in all {
        // Every fact named, so one added is placed with the ones the build reads or with the others.
        let Overrides { kind, title, secondary, year, genres, classical, styles, moods, tags } = o;
        let facts = cratarr_index::serve::library::HandFacts {
            kind: kind.clone(),
            title: title.clone(),
            secondary: secondary.clone(),
            year: *year,
            genres: genres.clone(),
            set: o.fields(),
        };
        hand.insert(album.clone(), facts);
        if classical.is_some() || styles.is_some() || moods.is_some() || tags.is_some() {
            others.insert(album.clone(), format!("{classical:?}|{styles:?}|{moods:?}|{tags:?}"));
        }
    }
    (hand, others)
}

/// A fact as it is set: its value as kept, or why it cannot be (the words the page shows). `null` is no value: the
/// fact is reset.
pub fn check(field: &str, value: &Value) -> std::result::Result<Option<Value>, String> {
    if value.is_null() {
        return match field {
            "type" | "title" | "secondary" | "year" | "genres" | "classical" | "styles" | "moods" | "tags" => Ok(None),
            _ => Err(format!("{field} cannot be set.")),
        };
    }
    let words = |what: &str| -> std::result::Result<Vec<String>, String> {
        let list = value.as_array().ok_or_else(|| format!("{what} is a list."))?;
        let mut out: Vec<String> = Vec::new();
        for w in list {
            let w = w.as_str().ok_or_else(|| format!("{what} is a list of words."))?.trim();
            if !w.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(w)) {
                out.push(w.to_string());
            }
        }
        Ok(out)
    };
    match field {
        "type" => {
            use cratarr_domain::record::RecordType;
            let t = value.as_str().and_then(RecordType::of);
            // The words name the set as RecordType has it, so they cannot drift from what is accepted.
            let named = || {
                let all = RecordType::ALL.map(RecordType::as_str);
                let (last, rest) = all.split_last().expect("RecordType has types");
                format!("A type is {} or {last}.", rest.join(", "))
            };
            t.map(|t| Some(Value::from(t.as_str()))).ok_or_else(named)
        }
        "secondary" => {
            let list: Vec<String> = words("secondary")?.into_iter().map(|w| w.to_lowercase()).collect();
            match list.iter().find(|w| !cratarr_index::serve::library::SECONDARY.contains(&w.as_str())) {
                Some(w) => Err(format!("{w} is not a secondary type.")),
                None => Ok(Some(Value::from(list))),
            }
        }
        "year" => value.as_u64().filter(|y| (1..=9999).contains(y)).map(|y| Some(Value::from(y))).ok_or_else(|| "A year is a number.".into()),
        "title" => value.as_str().map(str::trim).filter(|t| !t.is_empty()).map(|t| Some(Value::from(t))).ok_or_else(|| "A title is some words.".into()),
        "genres" => Ok(Some(Value::from(words("genres")?))),
        "styles" => Ok(Some(Value::from(words("styles")?))),
        "moods" => Ok(Some(Value::from(words("moods")?))),
        "tags" => Ok(Some(Value::from(words("tags")?))),
        "classical" => value.as_bool().map(|c| Some(Value::from(c))).ok_or_else(|| "classical is yes or no.".into()),
        _ => Err(format!("{field} cannot be set.")),
    }
}
