//! What the stores' triggers say alike, as SQL.

/// Whether an update changes any of these columns: what a trigger after it asks before it says anything.
pub fn differ(columns: &[&str]) -> String {
    columns.iter().map(|c| format!("OLD.{c} IS NOT NEW.{c}")).collect::<Vec<_>>().join(" OR ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One column changed is enough, to or from nothing too; the same value written again says nothing.
    #[test]
    fn a_trigger_fires_where_a_column_changed() {
        assert_eq!(differ(&["title", "year"]), "OLD.title IS NOT NEW.title OR OLD.year IS NOT NEW.year");
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(&format!(
            "CREATE TABLE r (title TEXT, year INTEGER, seen INTEGER); CREATE TABLE said (n INTEGER); INSERT INTO r VALUES ('Tide Tables', NULL, 0);
             CREATE TRIGGER t AFTER UPDATE ON r WHEN {} BEGIN INSERT INTO said VALUES (1); END;",
            differ(&["title", "year"])
        ))
        .unwrap();
        let said = |sql: &str| {
            db.execute(sql, []).unwrap();
            db.query_row("SELECT count(*) FROM said", [], |r| r.get::<_, i64>(0)).unwrap()
        };
        assert_eq!(said("UPDATE r SET title = 'Tide Tables', year = NULL"), 0, "the same again");
        assert_eq!(said("UPDATE r SET seen = 1"), 0, "a column not asked of");
        assert_eq!(said("UPDATE r SET year = 2012"), 1, "from nothing");
        assert_eq!(said("UPDATE r SET year = NULL"), 2, "to nothing");
    }
}
