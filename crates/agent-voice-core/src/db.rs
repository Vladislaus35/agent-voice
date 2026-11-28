use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

use crate::error::VoiceResult;
use crate::models::{SpeechHistoryItem, SpeechPriority, VoiceSettings};

pub fn default_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("AGENT_VOICE_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("agent-voice")
}

pub struct VoiceDb {
    conn: Connection,
}

impl VoiceDb {
    pub fn open(db_path: &Path) -> VoiceResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;
            ",
        )?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> VoiceResult<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS speech_history (
                id TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                priority TEXT NOT NULL,
                raw_text TEXT NOT NULL,
                spoken_text TEXT NOT NULL,
                voice_name TEXT NOT NULL,
                backend TEXT NOT NULL,
                status TEXT NOT NULL,
                sentence_count INTEGER NOT NULL DEFAULT 1,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_speech_history_created
                ON speech_history(created_at DESC);
            ",
        )?;
        Ok(())
    }

    pub fn get_settings(&self) -> VoiceResult<VoiceSettings> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'voice_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(VoiceSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &VoiceSettings) -> VoiceResult<()> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES('voice_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn insert_history(&self, item: &SpeechHistoryItem) -> VoiceResult<()> {
        self.conn.execute(
            "INSERT INTO speech_history(
                id, source, priority, raw_text, spoken_text, voice_name, backend,
                status, sentence_count, duration_ms, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                item.id,
                item.source,
                item.priority.as_str(),
                item.raw_text,
                item.spoken_text,
                item.voice_name,
                item.backend,
                item.status,
                item.sentence_count as i64,
                item.duration_ms as i64,
                item.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_history_status(
        &self,
        id: &str,
        status: &str,
        duration_ms: u64,
    ) -> VoiceResult<()> {
        self.conn.execute(
            "UPDATE speech_history SET status = ?2, duration_ms = ?3 WHERE id = ?1",
            params![id, status, duration_ms as i64],
        )?;
        Ok(())
    }

    pub fn list_history(
        &self,
        query: Option<&str>,
        source_filter: Option<&str>,
        limit: u32,
    ) -> VoiceResult<Vec<SpeechHistoryItem>> {
        let mut sql = String::from(
            "SELECT id, source, priority, raw_text, spoken_text, voice_name, backend,
                    status, sentence_count, duration_ms, created_at
             FROM speech_history WHERE 1=1",
        );
        let mut bind: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(src) = source_filter.map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "all") {
            bind.push(src.to_string().into());
            sql.push_str(&format!(" AND source = ?{}", bind.len()));
        }

        if let Some(q) = query.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            let pat = format!("%{}%", q.to_lowercase());
            bind.push(pat.into());
            let idx = bind.len();
            sql.push_str(&format!(
                " AND (LOWER(raw_text) LIKE ?{idx} OR LOWER(spoken_text) LIKE ?{idx} OR LOWER(voice_name) LIKE ?{idx})"
            ));
        }

        bind.push((limit.clamp(1, 500) as i64).into());
        sql.push_str(&format!(
            " ORDER BY created_at DESC, rowid DESC LIMIT ?{}",
            bind.len()
        ));

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind), |row| {
            let prio_str: String = row.get(2)?;
            Ok(SpeechHistoryItem {
                id: row.get(0)?,
                source: row.get(1)?,
                priority: SpeechPriority::parse(&prio_str),
                raw_text: row.get(3)?,
                spoken_text: row.get(4)?,
                voice_name: row.get(5)?,
                backend: row.get(6)?,
                status: row.get(7)?,
                sentence_count: row.get::<_, i64>(8)?.max(0) as usize,
                duration_ms: row.get::<_, i64>(9)?.max(0) as u64,
                created_at: row.get(10)?,
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_history(&self) -> VoiceResult<u64> {
        let count = self.conn.execute("DELETE FROM speech_history", [])? as u64;
        Ok(count)
    }
}
