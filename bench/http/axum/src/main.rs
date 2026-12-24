//! The same server as ../server.swr, to compare the two.

use axum::body::Bytes;
use axum::extract::{Json, Path};
use axum::http::StatusCode;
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

fn main() {
    let threads = std::env::var("THREADS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let app = Router::new().route("/", get(|| async { "hello" })).route("/users/{name}", get(user)).route("/echo", post(echo));
    tokio::runtime::Builder::new_multi_thread().worker_threads(threads).enable_all().build().unwrap().block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:18203").await.unwrap();
        axum::serve(listener, app).await.unwrap();
    });
}
