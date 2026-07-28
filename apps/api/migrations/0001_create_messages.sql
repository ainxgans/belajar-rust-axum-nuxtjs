CREATE TABLE IF NOT EXISTS messages (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    room_id   TEXT    NOT NULL,
    username  TEXT    NOT NULL,
    text      TEXT    NOT NULL,
    timestamp TEXT    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_messages_room_id ON messages (room_id, id);
