use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use readyup_core::{CoreError, CoreResult, Game, GameRepository};
use rusqlite::{params, Connection};
use uuid::Uuid;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS games (
    id              TEXT PRIMARY KEY,
    title           TEXT NOT NULL,
    sorting_title   TEXT NOT NULL,
    executable_path TEXT NOT NULL UNIQUE,
    is_favorite     INTEGER NOT NULL DEFAULT 0,
    is_hidden       INTEGER NOT NULL DEFAULT 0,
    last_played_utc TEXT,
    playtime_minutes INTEGER NOT NULL DEFAULT 0,
    date_added_utc  TEXT NOT NULL,
    data            TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_games_sorting_title ON games(sorting_title);
CREATE INDEX IF NOT EXISTS idx_games_favorite ON games(is_favorite);
"#;

/// SQLite-backed `GameRepository`. Each `Game` is stored both as a handful
/// of indexed columns (for trivial favorites/search/sort queries) and as a
/// full JSON blob in `data` (so nested fields like art/tags never need a
/// migration to add).
pub struct SqliteGameRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteGameRepository {
    pub fn open(path: &std::path::Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory().map_err(|e| CoreError::Storage(e.to_string()))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn row_to_game(data: &str) -> CoreResult<Game> {
        serde_json::from_str(data).map_err(|e| CoreError::Storage(e.to_string()))
    }
}

#[async_trait]
impl GameRepository for SqliteGameRepository {
    async fn list(&self) -> CoreResult<Vec<Game>> {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap();
            let mut stmt = conn
                .prepare("SELECT data FROM games ORDER BY sorting_title COLLATE NOCASE")
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut games = Vec::new();
            for row in rows {
                let data = row.map_err(|e| CoreError::Storage(e.to_string()))?;
                games.push(Self::row_to_game(&data)?);
            }
            Ok(games)
        })
        .await
        .map_err(|e| CoreError::Storage(e.to_string()))?
    }

    async fn get(&self, id: Uuid) -> CoreResult<Option<Game>> {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap();
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM games WHERE id = ?1",
                    params![id.to_string()],
                    |row| row.get(0),
                )
                .ok();
            data.map(|d| Self::row_to_game(&d)).transpose()
        })
        .await
        .map_err(|e| CoreError::Storage(e.to_string()))?
    }

    async fn upsert(&self, game: &Game) -> CoreResult<()> {
        let conn = self.conn.clone();
        let game = game.clone();
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap();
            let data = serde_json::to_string(&game).map_err(|e| CoreError::Storage(e.to_string()))?;
            conn.execute(
                "INSERT INTO games (id, title, sorting_title, executable_path, is_favorite, is_hidden, last_played_utc, playtime_minutes, date_added_utc, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    sorting_title = excluded.sorting_title,
                    executable_path = excluded.executable_path,
                    is_favorite = excluded.is_favorite,
                    is_hidden = excluded.is_hidden,
                    last_played_utc = excluded.last_played_utc,
                    playtime_minutes = excluded.playtime_minutes,
                    data = excluded.data",
                params![
                    game.id.to_string(),
                    game.title,
                    game.sorting_title,
                    game.executable_path,
                    game.is_favorite as i64,
                    game.is_hidden as i64,
                    game.last_played_utc.map(|d| d.to_rfc3339()),
                    game.playtime_minutes,
                    game.date_added_utc.to_rfc3339(),
                    data,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| CoreError::Storage(e.to_string()))?
    }

    async fn delete(&self, id: Uuid) -> CoreResult<()> {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap();
            conn.execute("DELETE FROM games WHERE id = ?1", params![id.to_string()])
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(())
        })
        .await
        .map_err(|e| CoreError::Storage(e.to_string()))?
    }

    async fn find_by_executable_path(&self, path: &str) -> CoreResult<Option<Game>> {
        let conn = self.conn.clone();
        let path = path.to_string();
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap();
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM games WHERE executable_path = ?1",
                    params![path],
                    |row| row.get(0),
                )
                .ok();
            data.map(|d| Self::row_to_game(&d)).transpose()
        })
        .await
        .map_err(|e| CoreError::Storage(e.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use readyup_core::GameSource;

    #[tokio::test]
    async fn upsert_then_list_round_trips() {
        let repo = SqliteGameRepository::open_in_memory().unwrap();
        let game = Game::new(
            "Celeste",
            "C:/Games/Celeste/Celeste.exe",
            "C:/Games/Celeste",
            GameSource::Manual,
        );
        repo.upsert(&game).await.unwrap();

        let all = repo.list().await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].title, "Celeste");

        let found = repo
            .find_by_executable_path("C:/Games/Celeste/Celeste.exe")
            .await
            .unwrap();
        assert!(found.is_some());

        repo.delete(game.id).await.unwrap();
        assert_eq!(repo.list().await.unwrap().len(), 0);
    }
}
