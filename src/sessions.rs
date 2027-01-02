//! Local session storage and one-time import of the old Markdown history.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::storage;

#[derive(Clone, Debug)]
pub struct Session {
    pub id: i64,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub planned: Option<u64>,
    pub elapsed: u64,
    pub phase: String,
    pub status: String,
    pub note: String,
    pub task_id: Option<String>,
    pub task_name: Option<String>,
}

impl Session {
    /// The local date (`YYYY-MM-DD`) this session belongs to, or a fallback label.
    pub fn date(&self) -> &str {
        self.ended_at
            .as_deref()
            .or(self.started_at.as_deref())
            .and_then(|stamp| stamp.get(..10))
            .unwrap_or("Unknown date")
    }
}

pub struct Sessions {
    conn: Connection,
}

impl Sessions {
    pub fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        Self::open_with_import(path, storage::read_legacy_history)
    }

    fn open_with_import(
        path: &Path,
        read_legacy: fn() -> std::io::Result<Vec<storage::HistoryEntry>>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        let tx = conn.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY,
                started_at TEXT, ended_at TEXT, planned INTEGER,
                elapsed INTEGER NOT NULL, phase TEXT NOT NULL,
                status TEXT NOT NULL, note TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        let columns: Vec<String> = {
            let mut stmt = tx.prepare("PRAGMA table_info(sessions)")?;
            stmt.query_map([], |row| row.get(1))?.collect::<rusqlite::Result<_>>()?
        };
        if !columns.iter().any(|c| c == "task_id") {
            tx.execute_batch("ALTER TABLE sessions ADD COLUMN task_id TEXT;
                              ALTER TABLE sessions ADD COLUMN task_name TEXT;")?;
        }
        let imported: Option<String> = tx
            .query_row(
                "SELECT value FROM metadata WHERE key = 'markdown_import'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if imported.is_none() {
            for old in read_legacy()?.into_iter().rev() {
                tx.execute(
                    "INSERT INTO sessions (ended_at, elapsed, phase, status, note)
                     VALUES (?1, ?2, ?3, 'Completed', ?4)",
                    params![
                        format!("{} {}", old.date, old.time),
                        old.minutes.saturating_mul(60).min(i64::MAX as u64) as i64,
                        old.phase,
                        old.label.unwrap_or_default()
                    ],
                )?;
            }
            tx.execute(
                "INSERT INTO metadata VALUES ('markdown_import', 'done')",
                [],
            )?;
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    pub fn start(&self, planned: u64, note: &str, task: Option<(&str, &str)>) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO sessions (started_at, planned, elapsed, phase, status, note, task_id, task_name)
             VALUES (?1, ?2, 0, 'Work', 'Active', ?3, ?4, ?5)",
            params![
                storage::local_timestamp(),
                planned.min(i64::MAX as u64) as i64,
                note, task.map(|t| t.0), task.map(|t| t.1)
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn checkpoint(
        &self,
        id: i64,
        elapsed: u64,
        planned: u64,
        note: &str,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE sessions SET elapsed=?2, planned=?3, note=?4 WHERE id=?1 AND status='Active'",
            params![
                id,
                elapsed.min(i64::MAX as u64) as i64,
                planned.min(i64::MAX as u64) as i64,
                note
            ],
        )?;
        Ok(())
    }

    pub fn finish(&self, id: i64, elapsed: u64, note: &str, status: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE sessions SET elapsed=?2, note=?3, status=?4, ended_at=?5
             WHERE id=?1 AND status='Active'",
            params![
                id,
                elapsed.min(i64::MAX as u64) as i64,
                note,
                status,
                storage::local_timestamp()
            ],
        )?;
        Ok(())
    }

    pub fn record_break(&self, phase: &str, seconds: u64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO sessions (ended_at, planned, elapsed, phase, status)
             VALUES (?1, ?2, ?2, ?3, 'Completed')",
            params![
                storage::local_timestamp(),
                seconds.min(i64::MAX as u64) as i64,
                phase
            ],
        )?;
        Ok(())
    }

    pub fn record_completed_work(&self, seconds: u64, note: &str, task: Option<(&str, &str)>) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO sessions (ended_at, planned, elapsed, phase, status, note, task_id, task_name)
             VALUES (?1, ?2, ?2, 'Work', 'Completed', ?3, ?4, ?5)",
            params![storage::local_timestamp(), seconds.min(i64::MAX as u64) as i64, note, task.map(|t| t.0), task.map(|t| t.1)],
        )?;
        Ok(())
    }

    pub fn recover(&self) -> rusqlite::Result<Option<Session>> {
        self.conn
            .query_row(
                "SELECT id, started_at, ended_at, planned, elapsed, phase, status, note, task_id, task_name
             FROM sessions WHERE status='Active' ORDER BY id DESC LIMIT 1",
                [],
                read_session,
            )
            .optional()
    }

    pub fn history(&self) -> rusqlite::Result<Vec<Session>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, started_at, ended_at, planned, elapsed, phase, status, note, task_id, task_name
             FROM sessions WHERE status != 'Active' ORDER BY COALESCE(ended_at, started_at) DESC, id DESC"
        )?;
        stmt.query_map([], read_session)?.collect()
    }

    pub fn edit_note(&self, id: i64, note: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE sessions SET note=?2 WHERE id=?1 AND status != 'Active'",
            params![id, note],
        )?;
        Ok(())
    }
}

fn read_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        started_at: row.get(1)?,
        ended_at: row.get(2)?,
        planned: row.get::<_, Option<i64>>(3)?.map(|n| n.max(0) as u64),
        elapsed: row.get::<_, i64>(4)?.max(0) as u64,
        phase: row.get(5)?,
        status: row.get(6)?,
        note: row.get(7)?,
        task_id: row.get(8)?,
        task_name: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lifecycle_and_note_edit() {
        let path = std::env::temp_dir().join(format!("pomotrax-test-{}.db", std::process::id()));
        let db = Sessions::open_with_import(&path, || Ok(Vec::new())).unwrap();
        let id = db.start(1800, "Draft", Some(("task-1", "Write docs"))).unwrap();
        db.checkpoint(id, 42, 1800, "Working").unwrap();
        assert_eq!(db.recover().unwrap().unwrap().elapsed, 42);
        db.finish(id, 60, "Final", "Stopped").unwrap();
        db.edit_note(id, "Edited").unwrap();
        let entry = db
            .history()
            .unwrap()
            .into_iter()
            .find(|s| s.id == id)
            .unwrap();
        assert_eq!(entry.note, "Edited");
        assert_eq!(entry.task_id.as_deref(), Some("task-1"));
        assert_eq!(entry.task_name.as_deref(), Some("Write docs"));
        assert_eq!(entry.elapsed, 60);
        assert!(db.recover().unwrap().is_none());
        drop(db);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn imports_legacy_only_once() {
        fn legacy() -> std::io::Result<Vec<storage::HistoryEntry>> {
            Ok(vec![storage::HistoryEntry {
                date: "2026-12-27".into(),
                time: "14:05".into(),
                phase: "Work".into(),
                minutes: 30,
                label: Some("Writing".into()),
            }])
        }
        let path =
            std::env::temp_dir().join(format!("pomotrax-import-test-{}.db", std::process::id()));
        {
            let db = Sessions::open_with_import(&path, legacy).unwrap();
            assert_eq!(db.history().unwrap().len(), 1);
        }
        {
            let db = Sessions::open_with_import(&path, legacy).unwrap();
            let entries = db.history().unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].note, "Writing");
            assert!(entries[0].started_at.is_none());
        }
        let _ = std::fs::remove_file(path);
    }
}
