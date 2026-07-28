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
