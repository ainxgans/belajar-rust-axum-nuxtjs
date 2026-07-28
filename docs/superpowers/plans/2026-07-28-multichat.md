# Multichat App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite project menjadi multichat real-time dengan custom room ID dan username, berbasis WebSocket Axum + Nuxt 3 + Nuxt UI.

**Architecture:** Backend Axum menyimpan state room dalam `DashMap<String, RoomState>` (concurrent, per-shard lock). Setiap room punya `broadcast::Sender<String>` untuk fan-out dan `Mutex<VecDeque<Message>>` untuk history 50 pesan. Frontend Nuxt UI dua halaman: join form dan chat room.

**Tech Stack:** Rust/Axum 0.7, tokio, dashmap, serde_json, Nuxt 3 + Nuxt UI

## Global Constraints

- Username: 1–32 char, tidak boleh kosong
- Room ID: 1–32 char, alphanumeric + dash, auto-create saat pertama join
- History: max 50 pesan per room, in-memory (VecDeque)
- Broadcast channel buffer: 256 per room
- Tidak ada auth, tidak ada DB
- WS endpoint: `GET /ws/:room_id?username=<name>`
- WS events dikirim sebagai JSON string

---

## Task 1: Bersihkan kode lama + setup Cargo.toml baru

**Files:**
- Modify: `apps/api/Cargo.toml`
- Delete: `apps/api/src/orderbook/` (seluruh folder)
- Delete: `apps/api/src/routes/`
- Rewrite: `apps/api/src/main.rs`
- Delete: `apps/web/app/composables/useOrderBook.ts`
- Delete: `apps/web/app/pages/index.vue`
- Rewrite: `apps/web/app/app.vue`

**Interfaces:**
- Produces: clean slate, `dashmap` tersedia sebagai dependency

- [ ] **Step 1: Update Cargo.toml — tambah dashmap, hapus ts-rs**

Edit `apps/api/Cargo.toml`:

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
```

- [ ] **Step 2: Hapus folder lama**

```bash
rm -rf apps/api/src/orderbook apps/api/src/routes
rm -f apps/web/app/composables/useOrderBook.ts apps/web/app/pages/index.vue
```

- [ ] **Step 3: Tulis main.rs minimal (compile check)**

Tulis `apps/api/src/main.rs`:

```rust
use std::sync::Arc;
use axum::{Router, routing::get};
use dashmap::DashMap;
use tower_http::cors::CorsLayer;

mod room;
mod ws;

pub type AppState = Arc<DashMap<String, room::RoomState>>;

#[tokio::main]
async fn main() {
    let state: AppState = Arc::new(DashMap::new());

    let app = Router::new()
        .route("/ws/:room_id", get(ws::ws_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await.unwrap();
    println!("Chat API listening on :3001");
    axum::serve(listener, app).await.unwrap();
}
```

Buat stub kosong sementara `apps/api/src/room.rs`:

```rust
use std::collections::VecDeque;
use tokio::sync::{broadcast, Mutex};

pub struct RoomState {
    pub tx: broadcast::Sender<String>,
    pub history: Mutex<VecDeque<String>>,
}
```

Buat stub kosong sementara `apps/api/src/ws.rs`:

```rust
use axum::{extract::{Path, Query, State, ws::WebSocketUpgrade}, response::IntoResponse};
use std::collections::HashMap;
use crate::AppState;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(room_id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    State(_state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(|_socket| async {})
}
```

- [ ] **Step 4: Verify compile**

```bash
cd apps/api && cargo check
```

Expected: `Finished` tanpa error.

- [ ] **Step 5: Reset app.vue ke NuxtPage**

Isi `apps/web/app/app.vue`:

```vue
<template>
  <div>
    <NuxtRouteAnnouncer />
    <NuxtPage />
  </div>
</template>
```

- [ ] **Step 6: Commit**

```bash
git add -A && git commit -m "chore: reset to multichat skeleton"
```

---

## Task 2: Implementasi room.rs — RoomState, Message, WsEvent

**Files:**
- Rewrite: `apps/api/src/room.rs`

**Interfaces:**
- Produces:
  - `struct Message { username: String, text: String, timestamp: String }`
  - `enum WsEvent` — serialize ke JSON string via `serde_json`
  - `struct RoomState { tx: broadcast::Sender<String>, history: Mutex<VecDeque<Message>> }`
  - `RoomState::new() -> RoomState`
  - `RoomState::push_history(&self, msg: Message)` — tambah ke VecDeque, truncate ke 50
  - `RoomState::get_history(&self) -> Vec<Message>` — clone semua

- [ ] **Step 1: Tulis room.rs lengkap**

```rust
use std::collections::VecDeque;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, Mutex};

pub const HISTORY_MAX: usize = 50;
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
    pub history: Mutex<VecDeque<Message>>,
}

impl RoomState {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(CHANNEL_CAP);
        Self {
            tx,
            history: Mutex::new(VecDeque::new()),
        }
    }

    pub async fn push_history(&self, msg: Message) {
        let mut h = self.history.lock().await;
        if h.len() >= HISTORY_MAX {
            h.pop_front();
        }
        h.push_back(msg);
    }

    pub async fn get_history(&self) -> Vec<Message> {
        self.history.lock().await.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn history_capped_at_50() {
        let room = RoomState::new();
        for i in 0..60 {
            room.push_history(Message {
                username: "u".into(),
                text: i.to_string(),
                timestamp: "t".into(),
            }).await;
        }
        assert_eq!(room.get_history().await.len(), 50);
        assert_eq!(room.get_history().await[0].text, "10");
    }

    #[test]
    fn ws_event_serializes_type_tag() {
        let ev = WsEvent::Join { username: "alice".into() };
        let json = ev.to_json();
        assert!(json.contains("\"type\":\"join\""));
        assert!(json.contains("\"username\":\"alice\""));
    }
}
```

- [ ] **Step 2: Jalankan unit tests**

```bash
cd apps/api && cargo test room
```

Expected:
```
test room::tests::history_capped_at_50 ... ok
test room::tests::ws_event_serializes_type_tag ... ok
```

- [ ] **Step 3: Commit**

```bash
git add apps/api/src/room.rs && git commit -m "feat: room state, Message, WsEvent"
```

---

## Task 3: Implementasi ws.rs — WebSocket handler

**Files:**
- Rewrite: `apps/api/src/ws.rs`

**Interfaces:**
- Consumes: `RoomState::new()`, `RoomState::push_history()`, `RoomState::get_history()`, `WsEvent::to_json()`, `AppState`
- Produces: `pub async fn ws_handler(...)` — handler Axum untuk `GET /ws/:room_id?username=<name>`

- [ ] **Step 1: Tulis ws.rs lengkap**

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
    // get or create room
    if !state.contains_key(&room_id) {
        state.entry(room_id.clone()).or_insert_with(RoomState::new);
    }

    let (tx, history) = {
        let room = state.get(&room_id).unwrap();
        let history = room.get_history().await;
        (room.tx.clone(), history)
    };

    let mut rx = tx.subscribe();

    // send history
    let hist_event = WsEvent::History { messages: history }.to_json();
    if socket.send(Message::Text(hist_event.into())).await.is_err() {
        return;
    }

    // broadcast join
    let _ = tx.send(WsEvent::Join { username: username.clone() }.to_json());

    // main loop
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
                        {
                            let room = state.get(&room_id).unwrap();
                            room.push_history(msg).await;
                        }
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

    // broadcast leave
    let _ = tx.send(WsEvent::Leave { username }.to_json());
}
```

- [ ] **Step 2: Verify compile**

```bash
cd apps/api && cargo check
```

Expected: `Finished` tanpa error.

- [ ] **Step 3: Smoke test manual**

```bash
# Terminal 1
cd apps/api && cargo run

# Terminal 2 — butuh websocat atau wscat
# Install: npm i -g wscat
wscat -c "ws://localhost:3001/ws/test-room?username=alice"
# Ketik pesan, harus muncul kembali sebagai JSON

# Terminal 3
wscat -c "ws://localhost:3001/ws/test-room?username=bob"
# Bob harus terima history + join event alice
```

- [ ] **Step 4: Commit**

```bash
git add apps/api/src/ws.rs apps/api/src/main.rs && git commit -m "feat: websocket handler multichat"
```

---

## Task 4: Install Nuxt UI + halaman join

**Files:**
- Modify: `apps/web/package.json` (via npm install)
- Modify: `apps/web/nuxt.config.ts`
- Create: `apps/web/app/pages/index.vue`

**Interfaces:**
- Produces: halaman `/` dengan form username + room ID, navigate ke `/room/:id?username=foo`

- [ ] **Step 1: Install Nuxt UI**

```bash
cd apps/web && npm install @nuxt/ui
```

- [ ] **Step 2: Update nuxt.config.ts**

```ts
export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  devtools: { enabled: true },
  modules: ['@nuxt/ui'],
})
```

- [ ] **Step 3: Tulis halaman index.vue**

Buat `apps/web/app/pages/index.vue`:

```vue
<template>
  <div class="min-h-screen flex items-center justify-center bg-gray-950">
    <UCard class="w-full max-w-md">
      <template #header>
        <h1 class="text-xl font-bold text-center">Multichat</h1>
      </template>

      <div class="flex flex-col gap-4">
        <UFormField label="Username">
          <UInput
            v-model="form.username"
            placeholder="Masukkan username"
            :maxlength="32"
            autofocus
          />
        </UFormField>

        <UFormField label="Room ID">
          <UInput
            v-model="form.roomId"
            placeholder="Contoh: general, rust-chat"
            :maxlength="32"
            @keydown.enter="join"
          />
        </UFormField>

        <UButton
          block
          :disabled="!canJoin"
          @click="join"
        >
          Join Room
        </UButton>

        <p v-if="error" class="text-red-500 text-sm text-center">{{ error }}</p>
      </div>
    </UCard>
  </div>
</template>

<script setup lang="ts">
const form = reactive({ username: '', roomId: '' })
const error = ref('')

const canJoin = computed(() =>
  form.username.trim().length > 0 && /^[a-zA-Z0-9-]+$/.test(form.roomId)
)

function join() {
  if (!canJoin.value) {
    error.value = 'Username wajib diisi. Room ID hanya boleh huruf, angka, dan dash.'
    return
  }
  navigateTo(`/room/${form.roomId}?username=${encodeURIComponent(form.username.trim())}`)
}
</script>
```

- [ ] **Step 4: Verify dev server**

```bash
cd apps/web && npm run dev
```

Buka `http://localhost:3000`, form join harus muncul dengan styling Nuxt UI.

- [ ] **Step 5: Commit**

```bash
git add apps/web/ && git commit -m "feat: join form dengan Nuxt UI"
```

---

## Task 5: Composable useChat + halaman room

**Files:**
- Create: `apps/web/app/composables/useChat.ts`
- Create: `apps/web/app/pages/room/[id].vue`

**Interfaces:**
- Consumes: WS endpoint `ws://localhost:3001/ws/:roomId?username=<name>`, events: `history`, `join`, `leave`, `message`
- Produces:
  - `useChat(roomId: string, username: string)` returns `{ messages, members, connected, sendMessage, disconnect }`
  - Halaman `/room/:id` yang menampilkan chat UI lengkap

- [ ] **Step 1: Tulis useChat.ts**

Buat `apps/web/app/composables/useChat.ts`:

```ts
export interface ChatMessage {
  type: 'message' | 'join' | 'leave'
  username: string
  text?: string
  timestamp?: string
  system?: boolean
}

export function useChat(roomId: string, username: string) {
  const WS_URL = `ws://localhost:3001/ws/${roomId}?username=${encodeURIComponent(username)}`

  const messages = ref<ChatMessage[]>([])
  const members = ref<string[]>([username])
  const connected = ref(false)

  let ws: WebSocket | null = null
  let retryDelay = 1000

  function connect() {
    ws = new WebSocket(WS_URL)

    ws.onopen = () => {
      connected.value = true
      retryDelay = 1000
    }

    ws.onclose = () => {
      connected.value = false
      setTimeout(() => {
        retryDelay = Math.min(retryDelay * 2, 16000)
        connect()
      }, retryDelay)
    }

    ws.onmessage = (e) => {
      const event = JSON.parse(e.data)

      if (event.type === 'history') {
        const hist: ChatMessage[] = (event.messages ?? []).map((m: any) => ({
          type: 'message',
          username: m.username,
          text: m.text,
          timestamp: m.timestamp,
        }))
        messages.value = [...hist, ...messages.value]
        return
      }

      if (event.type === 'join') {
        if (!members.value.includes(event.username)) {
          members.value.push(event.username)
        }
        messages.value.push({ type: 'join', username: event.username, system: true })
      }

      if (event.type === 'leave') {
        members.value = members.value.filter(m => m !== event.username)
        messages.value.push({ type: 'leave', username: event.username, system: true })
      }

      if (event.type === 'message') {
        messages.value.push({
          type: 'message',
          username: event.username,
          text: event.text,
          timestamp: event.timestamp,
        })
      }
    }
  }

  function sendMessage(text: string) {
    if (ws?.readyState === WebSocket.OPEN) {
      ws.send(text)
    }
  }

  function disconnect() {
    ws?.close()
  }

  onMounted(connect)
  onUnmounted(disconnect)

  return { messages, members, connected, sendMessage, disconnect }
}
```

- [ ] **Step 2: Buat direktori dan tulis halaman room**

```bash
mkdir -p apps/web/app/pages/room
```

Buat `apps/web/app/pages/room/[id].vue`:

```vue
<template>
  <div class="h-screen flex flex-col bg-gray-950 text-white">
    <!-- Header -->
    <div class="flex items-center gap-3 px-4 py-3 border-b border-gray-800 bg-gray-900">
      <UButton icon="i-heroicons-arrow-left" variant="ghost" size="sm" @click="navigateTo('/')" />
      <div class="flex-1">
        <h1 class="font-bold"># {{ roomId }}</h1>
        <p class="text-xs text-gray-400">{{ members.length }} online</p>
      </div>
      <UBadge :color="connected ? 'green' : 'red'" variant="subtle">
        {{ connected ? 'Connected' : 'Reconnecting...' }}
      </UBadge>
    </div>

    <div class="flex flex-1 overflow-hidden">
      <!-- Messages -->
      <div ref="messagesEl" class="flex-1 overflow-y-auto p-4 flex flex-col gap-2">
        <div v-if="messages.length === 0" class="text-gray-500 text-sm text-center mt-8">
          Belum ada pesan. Mulai percakapan!
        </div>

        <template v-for="(msg, i) in messages" :key="i">
          <!-- System event -->
          <div v-if="msg.system" class="text-xs text-gray-500 text-center py-1">
            <span v-if="msg.type === 'join'">{{ msg.username }} bergabung</span>
            <span v-else>{{ msg.username }} keluar</span>
          </div>

          <!-- Chat message -->
          <div v-else :class="['flex gap-2', msg.username === username ? 'flex-row-reverse' : '']">
            <div class="shrink-0 w-8 h-8 rounded-full bg-primary-600 flex items-center justify-center text-xs font-bold uppercase">
              {{ msg.username[0] }}
            </div>
            <div :class="['max-w-xs lg:max-w-md', msg.username === username ? 'items-end' : 'items-start']" class="flex flex-col gap-1">
              <span class="text-xs text-gray-400">{{ msg.username }}</span>
              <div :class="[
                'px-3 py-2 rounded-2xl text-sm',
                msg.username === username
                  ? 'bg-primary-600 text-white rounded-tr-sm'
                  : 'bg-gray-800 text-gray-100 rounded-tl-sm'
              ]">
                {{ msg.text }}
              </div>
              <span class="text-xs text-gray-600">
                {{ msg.timestamp ? new Date(msg.timestamp).toLocaleTimeString() : '' }}
              </span>
            </div>
          </div>
        </template>
      </div>

      <!-- Sidebar members -->
      <div class="w-48 border-l border-gray-800 bg-gray-900 p-3 hidden md:block">
        <p class="text-xs font-semibold text-gray-400 uppercase mb-2">Online — {{ members.length }}</p>
        <div v-for="m in members" :key="m" class="flex items-center gap-2 py-1">
          <span class="w-2 h-2 rounded-full bg-green-400 shrink-0"></span>
          <span class="text-sm truncate" :class="m === username ? 'text-primary-400 font-medium' : 'text-gray-300'">
            {{ m }}{{ m === username ? ' (you)' : '' }}
          </span>
        </div>
      </div>
    </div>

    <!-- Input -->
    <div class="px-4 py-3 border-t border-gray-800 bg-gray-900">
      <div class="flex gap-2">
        <UInput
          v-model="input"
          class="flex-1"
          :placeholder="`Pesan di #${roomId}...`"
          @keydown.enter="send"
        />
        <UButton :disabled="!input.trim()" @click="send">Kirim</UButton>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
const route = useRoute()
const roomId = route.params.id as string
const username = (route.query.username as string) || 'Anonymous'

if (!roomId || !username) {
  navigateTo('/')
}

const { messages, members, connected, sendMessage } = useChat(roomId, username)

const input = ref('')
const messagesEl = ref<HTMLElement | null>(null)

function send() {
  const text = input.value.trim()
  if (!text) return
  sendMessage(text)
  input.value = ''
}

watch(messages, async () => {
  await nextTick()
  if (messagesEl.value) {
    messagesEl.value.scrollTop = messagesEl.value.scrollHeight
  }
}, { deep: true })
</script>
```

- [ ] **Step 3: Test end-to-end**

```bash
# Terminal 1: API
cd apps/api && ./target/release/api
# atau: cargo run

# Terminal 2: Web
cd apps/web && npm run dev
```

1. Buka `http://localhost:3000`
2. Masukkan username "alice", room "general" → Join
3. Buka tab baru, username "bob", room "general" → Join
4. Kirim pesan dari alice → muncul di bob
5. Close tab alice → bob lihat "alice keluar"

- [ ] **Step 4: Commit**

```bash
git add apps/web/app/ && git commit -m "feat: chat room UI dengan Nuxt UI, useChat composable"
```

---

## Task 6: Build release + final check

**Files:**
- Verify: `apps/api/target/release/api`
- Verify: `apps/web` build

**Interfaces:**
- Produces: binary release siap dijalankan

- [ ] **Step 1: Build API release**

```bash
cd apps/api && cargo build --release 2>&1 | tail -3
```

Expected: `Finished \`release\` profile`

- [ ] **Step 2: Run semua unit tests**

```bash
cd apps/api && cargo test
```

Expected: semua pass, 0 failed.

- [ ] **Step 3: Build web**

```bash
cd apps/web && npm run build 2>&1 | tail -5
```

Expected: build sukses tanpa error.

- [ ] **Step 4: Final commit**

```bash
git add -A && git commit -m "feat: multichat app complete — Axum WS + Nuxt UI"
```
