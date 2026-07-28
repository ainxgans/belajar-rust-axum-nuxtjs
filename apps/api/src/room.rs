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
