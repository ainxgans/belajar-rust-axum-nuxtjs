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
