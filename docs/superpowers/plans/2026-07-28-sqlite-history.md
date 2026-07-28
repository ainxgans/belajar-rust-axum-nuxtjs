# SQLite History Persistence Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tambah SQLite via `sqlx` untuk persist history pesan per room, sehingga pesan tidak hilang saat server restart.

**Architecture:** Tambah `db.rs` yang handle koneksi SQLite + operasi insert/query. `AppState` diperluas dengan `SqlitePool`. Migration dijalankan otomatis saat server start. `ws.rs` tetap menulis ke in-memory VecDeque untuk broadcast real-time, tapi juga menulis ke DB secara async. Saat user join, history diambil dari DB (bukan VecDeque).

**Tech Stack:** `sqlx` dengan SQLite driver + `sqlx-cli` untuk migration

## Global Constraints

- SQLite file path: `chat.db` di direktori kerja saat server dijalankan
- Migration folder: `apps/api/migrations/`
- History per room yang diambil saat join: 50 pesan terakhir (ORDER BY id DESC LIMIT 50, lalu di-reverse)
- `sqlx` version: `"0.8"` dengan features `["runtime-tokio", "sqlite", "chrono", "macros"]`
- Tidak ada perubahan pada format WsEvent atau protocol WebSocket
- `AppState` sekarang adalah `Arc<AppStateInner>` bukan `Arc<DashMap<...>>` langsung

---

## Task 1: Tambah sqlx ke Cargo.toml + buat migration

**Files:**
- Modify: `apps/api/Cargo.toml`
- Create: `apps/api/migrations/0001_create_messages.sql`

**Interfaces:**
- Produces: dependency `sqlx` tersedia, tabel `messages` terdefinisi

- [ ] **Step 1: Update Cargo.toml**

```toml
[package]
name = "api"
version = "0.1.0"
edition = "2021"

[dependencies]
axum = { version = "0.7", features = ["ws"] }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tower-http = { version = "0.5", features = ["cors"] }
chrono = { version = "0.4", features = ["serde"] }
dashmap = "5"
sqlx = { version = "0.8", features = ["runtime-tokio", "sqlite", "macros"] }
```

- [ ] **Step 2: Buat folder migrations**

```bash
mkdir -p apps/api/migrations
```

- [ ] **Step 3: Buat migration file**

Buat `apps/api/migrations/0001_create_messages.sql`:

```sql
CREATE TABLE IF NOT EXISTS messages (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    room_id   TEXT    NOT NULL,
    username  TEXT    NOT NULL,
    text      TEXT    NOT NULL,
    timestamp TEXT    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_messages_room_id ON messages (room_id, id);
```

- [ ] **Step 4: Verify cargo check**

```bash
cd apps/api && cargo check
```

Expected: `Finished` tanpa error.

- [ ] **Step 5: Commit**

```bash
git add apps/api/Cargo.toml apps/api/migrations/ && git commit -m "feat: add sqlx sqlite dependency + migration"
```

---

## Task 2: Buat db.rs — koneksi pool + operasi insert/query

**Files:**
- Create: `apps/api/src/db.rs`
- Modify: `apps/api/src/main.rs`

**Interfaces:**
- Consumes: `sqlx::SqlitePool`, `room::Message`
- Produces:
  - `pub async fn init_db(path: &str) -> SqlitePool` — buka/buat DB, jalankan migration
  - `pub async fn save_message(pool: &SqlitePool, room_id: &str, msg: &Message)` — insert satu pesan
  - `pub async fn load_history(pool: &SqlitePool, room_id: &str) -> Vec<Message>` — ambil 50 pesan terakhir, urut oldest-first

- [ ] **Step 1: Tulis db.rs**

Buat `apps/api/src/db.rs`:

```rust
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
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
    sqlx::query_as!(
        Message,
        "SELECT username, text, timestamp
         FROM (
             SELECT username, text, timestamp, id
             FROM messages
             WHERE room_id = ?
             ORDER BY id DESC
             LIMIT 50
         )
         ORDER BY id ASC",
        room_id
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}
```

- [ ] **Step 2: Update main.rs — tambah AppStateInner + init db**

Tulis ulang `apps/api/src/main.rs`:

```rust
use std::sync::Arc;
use axum::{Router, routing::get};
use dashmap::DashMap;
use sqlx::SqlitePool;
use tower_http::cors::CorsLayer;

mod db;
mod room;
mod ws;

pub struct AppStateInner {
    pub rooms: DashMap<String, room::RoomState>,
    pub pool: SqlitePool,
}

pub type AppState = Arc<AppStateInner>;

#[tokio::main]
async fn main() {
    let pool = db::init_db("chat.db").await;
    println!("Database ready: chat.db");

    let state: AppState = Arc::new(AppStateInner {
        rooms: DashMap::new(),
        pool,
    });

    let app = Router::new()
        .route("/ws/:room_id", get(ws::ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await.unwrap();
    println!("Chat API listening on :3001");
    axum::serve(listener, app).await.unwrap();
}
```

- [ ] **Step 3: Verify cargo check**

```bash
cd apps/api && cargo check
```

Expected: error karena `ws.rs` masih pakai `AppState` lama (Arc<DashMap>). Ini normal — akan diperbaiki di Task 3.

- [ ] **Step 4: Commit**

```bash
git add apps/api/src/db.rs apps/api/src/main.rs && git commit -m "feat: db.rs dengan init_db, save_message, load_history"
```

---

## Task 3: Update ws.rs — gunakan AppStateInner + persist ke DB

**Files:**
- Modify: `apps/api/src/ws.rs`

**Interfaces:**
- Consumes:
  - `AppState = Arc<AppStateInner>` dengan field `rooms: DashMap<String, RoomState>` dan `pool: SqlitePool`
  - `db::save_message(pool: &SqlitePool, room_id: &str, msg: &Message)`
  - `db::load_history(pool: &SqlitePool, room_id: &str) -> Vec<Message>`
- Produces: `ws_handler` yang compile dan berfungsi

- [ ] **Step 1: Tulis ulang ws.rs**

```rust
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    response::IntoResponse,
};
use chrono::Utc;
use std::collections::HashMap;

use crate::{
    db,
    room::{Message as ChatMessage, RoomState, WsEvent},
    AppState,
};

fn valid_username(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32
}

fn valid_room_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars().all(|c| c.is_alphanumeric() || c == '-')
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(room_id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let username = params.get("username").cloned().unwrap_or_default();

    if !valid_username(&username) || !valid_room_id(&room_id) {
        return ws.on_upgrade(|mut socket| async move {
            let _ = socket.send(Message::Close(None)).await;
        });
    }

    ws.on_upgrade(move |socket| handle_socket(socket, state, room_id, username))
}

async fn handle_socket(mut socket: WebSocket, state: AppState, room_id: String, username: String) {
    state.rooms.entry(room_id.clone()).or_insert_with(RoomState::new);

    let tx = {
        let room = state.rooms.get(&room_id).unwrap();
        room.tx.clone()
    };

    let mut rx = tx.subscribe();

    // Load history dari DB
    let history = db::load_history(&state.pool, &room_id).await;

    let hist_event = WsEvent::History { messages: history }.to_json();
    if socket.send(Message::Text(hist_event.into())).await.is_err() {
        return;
    }

    let _ = tx.send(WsEvent::Join { username: username.clone() }.to_json());

    loop {
        tokio::select! {
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let text = text.trim().to_string();
                        if text.is_empty() { continue; }
                        let timestamp = Utc::now().to_rfc3339();
                        let msg = ChatMessage {
                            username: username.clone(),
                            text: text.clone(),
                            timestamp: timestamp.clone(),
                        };
                        // Simpan ke DB
                        db::save_message(&state.pool, &room_id, &msg).await;
                        let _ = tx.send(WsEvent::Message {
                            username: username.clone(),
                            text,
                            timestamp,
                        }.to_json());
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            broadcast = rx.recv() => {
                match broadcast {
                    Ok(msg) => {
                        if socket.send(Message::Text(msg.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        }
    }

    let _ = tx.send(WsEvent::Leave { username }.to_json());
}
```

- [ ] **Step 2: Verify cargo build**

```bash
cd apps/api && cargo build 2>&1 | tail -5
```

Expected: `Finished` tanpa error.

- [ ] **Step 3: Smoke test manual**

```bash
# Terminal 1
cd apps/api && cargo run

# Terminal 2
wscat -c "ws://localhost:3001/ws/test?username=alice"
# Kirim beberapa pesan

# Ctrl+C server di Terminal 1, lalu restart
cd apps/api && cargo run

# Terminal 2 — connect lagi
wscat -c "ws://localhost:3001/ws/test?username=bob"
# Harus dapat history pesan alice dari sebelum restart
```

- [ ] **Step 4: Commit**

```bash
git add apps/api/src/ws.rs && git commit -m "feat: persist pesan ke SQLite, load history dari DB saat join"
```

---

## Task 4: Update room.rs — hapus VecDeque history (tidak lagi dipakai)

**Files:**
- Modify: `apps/api/src/room.rs`

**Interfaces:**
- Produces: `RoomState` hanya berisi `tx: broadcast::Sender<String>`, tanpa `history: Mutex<VecDeque<Message>>`

- [ ] **Step 1: Sederhanakan room.rs**

```rust
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

pub const CHANNEL_CAP: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub username: String,
    pub text: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsEvent {
    History { messages: Vec<Message> },
    Join { username: String },
    Leave { username: String },
    Message { username: String, text: String, timestamp: String },
}

impl WsEvent {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

pub struct RoomState {
    pub tx: broadcast::Sender<String>,
}

impl RoomState {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(CHANNEL_CAP);
        Self { tx }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_event_serializes_type_tag() {
        let ev = WsEvent::Join { username: "alice".into() };
        let json = ev.to_json();
        assert!(json.contains("\"type\":\"join\""));
        assert!(json.contains("\"username\":\"alice\""));
    }
}
```

- [ ] **Step 2: Jalankan tests**

```bash
cd apps/api && cargo test
```

Expected: `test room::tests::ws_event_serializes_type_tag ... ok`

- [ ] **Step 3: Build release**

```bash
cd apps/api && cargo build --release 2>&1 | tail -3
```

Expected: `Finished \`release\` profile`

- [ ] **Step 4: Commit**

```bash
git add apps/api/src/room.rs && git commit -m "refactor: hapus VecDeque history dari RoomState, history kini dari SQLite"
```
