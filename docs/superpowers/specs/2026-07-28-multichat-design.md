# Design: Multichat App dengan Custom Room ID

**Tanggal:** 2026-07-28  
**Stack:** Axum (Rust) + Nuxt 3 + Nuxt UI

---

## Overview

Aplikasi chat real-time berbasis WebSocket. User set username + room ID custom, lalu masuk room. Beberapa room bisa berjalan bersamaan. Pesan in-memory (tidak persist ke DB). History 50 pesan terakhir dikirim saat join.

---

## Backend (Axum)

### State

```rust
type AppState = Arc<DashMap<String, RoomState>>;

struct RoomState {
    tx: broadcast::Sender<WsEvent>,
    history: Mutex<VecDeque<Message>>,  // max 50
}
```

`DashMap` — concurrent HashMap, lock per-shard bukan global. Room dibuat otomatis saat pertama ada yang join, tidak dihapus saat kosong (simplicity).

### Structs

```rust
struct Message {
    username: String,
    text: String,
    timestamp: DateTime<Utc>,
}

enum WsEvent {
    Join { username: String },
    Leave { username: String },
    Message { username: String, text: String, timestamp: DateTime<Utc> },
    History { messages: Vec<Message> },
}
```

### Endpoint

Satu endpoint saja:

```
GET /ws/:room_id?username=<name>
```

Flow:
1. Validasi `username` tidak kosong (max 32 char), `room_id` tidak kosong (max 32 char, alphanumeric+dash)
2. Room belum ada → insert ke DashMap
3. Subscribe ke `broadcast::Sender`
4. Kirim `WsEvent::History` (50 pesan terakhir) ke koneksi baru
5. Broadcast `WsEvent::Join` ke semua member
6. Loop:
   - Terima teks dari client → simpan ke history → broadcast `WsEvent::Message`
   - Client disconnect → broadcast `WsEvent::Leave`

### Error handling

- Username kosong / room_id invalid → WebSocket close dengan code 1008 (policy violation)
- Broadcast channel full (laggard) → skip, tidak block sender

---

## Frontend (Nuxt 3 + Nuxt UI)

### Halaman

**`/` (index)** — Landing/join form:
- Input username
- Input room ID
- Tombol Join → navigate ke `/room/:id?username=foo`

**`/room/[id]` (chat room):**
- Header: nama room + badge jumlah online
- Panel pesan: bubble chat, join/leave events, timestamp
- Sidebar (atau drawer mobile): daftar member online
- Input pesan: text field + tombol Send (juga support Enter)

### Composable `useChat(roomId, username)`

- Buka WS ke `ws://localhost:3001/ws/:roomId?username=<username>`
- State: `messages[]`, `members[]`, `connected`
- Auto-reconnect dengan exponential backoff
- Expose: `sendMessage(text)`, `disconnect()`

### Event handling

| Event dari server | Aksi di UI |
|---|---|
| `history` | Prepend ke messages list |
| `join` | Tambah ke members, system message |
| `leave` | Hapus dari members, system message |
| `message` | Append ke messages list, scroll to bottom |

---

## Struktur File

```
apps/
├── api/
│   └── src/
│       ├── main.rs      # router + state init
│       ├── room.rs      # RoomState, Message, WsEvent
│       └── ws.rs        # ws_handler
└── web/
    └── app/
        ├── pages/
        │   ├── index.vue
        │   └── room/[id].vue
        └── composables/
            └── useChat.ts
```

---

## Constraints

- Username: 1–32 char, tidak boleh kosong
- Room ID: 1–32 char, alphanumeric + dash, auto-create
- History: max 50 pesan per room, in-memory
- Tidak ada auth, tidak ada DB
- Broadcast channel: 256 buffer per room
