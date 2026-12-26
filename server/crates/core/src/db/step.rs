//! A shared file's open steps (decision 0115 point 3): what each owner starts on it as it opens, its tables, columns, triggers or a
//! once-only data move, the top listing them in order and handing them to the file's open.

use rusqlite::Connection;

/// One owner's start on a shared file, by name.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// What it starts, as an open's failure says it.
    pub name: &'static str,
    pub run: fn(&Connection) -> anyhow::Result<()>,
}

/// A step that only creates its owner's tables: its schema run as a batch (the catalogue's tables each start so).
///
/// `pub const OPEN: Step = cratarr_core::schema_step!("creating …", SCHEMA);`
#[macro_export]
macro_rules! schema_step {
    ($name:literal, $schema:path) => {
        $crate::db::step::Step {
            name: $name,
            run: {
                fn run(conn: &::rusqlite::Connection) -> ::anyhow::Result<()> {
                    Ok(conn.execute_batch($schema)?)
                }
                run
            },
        }
    };
}
