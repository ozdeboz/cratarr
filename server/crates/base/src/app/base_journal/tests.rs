//! The tests of base's methods on the journal, moved with them.

#[cfg(test)]
mod change_tests {
    use cratarr_store::journal::Change;
    use cratarr_store::journal::Journal;
    use crate::app::base_journal::BaseJournal;

    /// Q25: `changes` read as the stores will, by the same mapper, from what 0.15 kept: a left-out list's `lines`, the excluded
    /// lines, conditions, a crate's id. `events` and `file_runs` stay, and the report says so.
    #[test]
    fn a_change_from_before_the_move_reads_as_the_move_left_it() {
        use cratarr_rules::{crates::Condition, crates::LeftOut, crates::Value};
        let j = Journal::open(None).unwrap();
        let like = |of: &str| serde_json::json!({ "axis": "like", "not": false, "value": { "kind": "like", "of": [of], "count": 5 } });
        let kept = [
            serde_json::json!({ "kind": "left_out", "crate_id": "like:al-old", "before": { "lines": [], "albums": [] }, "after": { "lines": ["A/1.flac", "Gone.flac"], "albums": ["al-old"] } }),
            serde_json::json!({ "kind": "excluded", "before": [], "after": ["A/1.flac"] }),
            serde_json::json!({ "kind": "crate", "before": null, "after": { "id": "c1", "name": "One", "conditions": [like("al-old")] } }),
            serde_json::json!({ "kind": "added", "crate_id": "like:al-old@50", "before": [], "after": [like("ar-old")] }),
            serde_json::json!({ "kind": "renamed", "from": "al-old", "to": "b" }),
        ];
        let ids: Vec<i64> = kept
            .iter()
            .map(|c| {
                let db = j.db();
                db.execute("INSERT INTO changes (at, change) VALUES (1, ?1)", [c.to_string()]).unwrap();
                db.last_insert_rowid()
            })
            .collect();
        j.db().execute("INSERT INTO events (at, event) VALUES (1, '{}')", []).unwrap();
        let moved = cratarr_store::moved::Moved {
            ids: [("al-old", "al-7"), ("ar-old", "ar-3")].map(|(a, b)| (a.to_string(), b.to_string())).into(),
            lines: [("A/1.flac".to_string(), "tr-1".to_string())].into(),
        };
        let report = j.write_blocking(|tx| j.move_changes(tx, &moved)).unwrap();
        let change = |n: usize| j.change(ids[n]).unwrap().unwrap().0;
        assert_eq!(
            change(0),
            Change::LeftOut { crate_id: cratarr_domain::ids::CrateId::from_raw("like:al-7"), before: LeftOut::default(), after: LeftOut { tracks: vec!["tr-1".into(), "Gone.flac".into()], albums: vec!["al-7".into()] } }
        );
        assert_eq!(change(1), Change::Excluded { before: Vec::new(), after: vec!["tr-1".to_string()] });
        let seeds = |c: &[Condition]| cratarr_rules::crates::named_ids(c);
        assert!(matches!(change(2), Change::Crate { after: Some(def), .. } if seeds(&def.conditions) == ["al-7"]));
        assert!(matches!(change(3), Change::Added { crate_id, after, .. } if crate_id.as_str() == "like:al-7@50" && seeds(&after) == ["ar-3"]));
        assert_eq!(change(4), Change::Renamed { from: "al-old".into(), to: "b".into(), playlist: None }, "a playlist's name is no id");
        assert!(matches!(&change(2), Change::Crate { after: Some(def), .. } if matches!(def.conditions[0].value, Value::Like { .. })));
        let row = |name: &str| report.table_named(name).map(|t| (t.before, t.after, t.moved));
        assert_eq!(row("journal: changes"), Some((5, 5, 7)));
        assert_eq!((row("journal: events (left)"), row("journal: file_runs (left)")), (Some((1, 1, 0)), Some((0, 0, 0))));
        assert_eq!(report.unmatched_count(), 1, "the line no track holds");
        let again = j.write_blocking(|tx| j.move_changes(tx, &moved)).unwrap();
        assert_eq!(again.table_named("journal: changes").unwrap().moved, 0, "safe to repeat");
    }
}
