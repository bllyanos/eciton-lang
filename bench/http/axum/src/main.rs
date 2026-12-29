//! The same server as ../server.terium, to compare the two, and with WEBSOCKETS=usual or WEBSOCKETS=small
//! as ../../websocket/server.terium.

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Json, Path};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
struct User {
    name: String,
    age: usize,
}

async fn user(Path(name): Path<String>) -> Json<User> {
    let age = name.chars().count();
    Json(User { name, age })
}

// Not with `Json(value)`, as that also wants a content-type, and the others do not.
async fn echo(body: Bytes) -> Result<Json<Value>, (StatusCode, String)> {
    serde_json::from_slice(&body).map(Json).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
}

async fn echoes(mut socket: WebSocket) {
    while let Some(Ok(message)) = socket.recv().await {
        if matches!(message, Message::Text(_)) && socket.send(message).await.is_err() { return }
    }
}

// Usually every connection has 128 KB to read into.
async fn small(up: WebSocketUpgrade) -> Response {
    up.read_buffer_size(512).write_buffer_size(0).on_upgrade(echoes)
}

async fn usual(up: WebSocketUpgrade) -> Response {
    up.on_upgrade(echoes)
}

fn main() {
    let threads = std::env::var("THREADS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let (address, app) = match std::env::var("WEBSOCKETS").as_deref() {
        Ok("small") => ("0.0.0.0:18210", Router::new().route("/", get(small))),
        Ok(_) => ("0.0.0.0:18210", Router::new().route("/", get(usual))),
        Err(_) => ("127.0.0.1:18203", Router::new().route("/", get(|| async { "hello" })).route("/users/{name}", get(user)).route("/echo", post(echo))),
    };
    tokio::runtime::Builder::new_multi_thread().worker_threads(threads).enable_all().build().unwrap().block_on(async {
        let listener = tokio::net::TcpListener::bind(address).await.unwrap();
        axum::serve(listener, app).await.unwrap();
    });
}
