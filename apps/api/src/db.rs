use sqlx::{SqlitePool, sqlite::SqliteConnectOptions, Row};
use std::str::FromStr;
use crate::room::Message;

pub async fn init_db(path: &str) -> SqlitePool {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite:{path}"))
        .unwrap()
        .create_if_missing(true);

    let pool = SqlitePool::connect_with(opts).await.unwrap();

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS messages (
            id        INTEGER PRIMARY KEY AUTOINCREMENT,
            room_id   TEXT NOT NULL,
            username  TEXT NOT NULL,
            text      TEXT NOT NULL,
            timestamp TEXT NOT NULL
        )"
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_messages_room_id ON messages (room_id, id)"
    )
    .execute(&pool)
    .await
    .unwrap();

    pool
}

pub async fn save_message(pool: &SqlitePool, room_id: &str, msg: &Message) {
    let _ = sqlx::query(
        "INSERT INTO messages (room_id, username, text, timestamp) VALUES (?, ?, ?, ?)"
    )
    .bind(room_id)
    .bind(&msg.username)
    .bind(&msg.text)
    .bind(&msg.timestamp)
    .execute(pool)
    .await;
}

pub async fn load_history(pool: &SqlitePool, room_id: &str) -> Vec<Message> {
    sqlx::query(
        "SELECT username, text, timestamp
         FROM (
             SELECT id, username, text, timestamp
             FROM messages
             WHERE room_id = ?
             ORDER BY id DESC
             LIMIT 50
         )
         ORDER BY id ASC"
    )
    .bind(room_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| Message {
        username: r.get("username"),
        text: r.get("text"),
        timestamp: r.get("timestamp"),
    })
    .collect()
}
