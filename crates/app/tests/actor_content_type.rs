//! The ActivityPub actor document must be labelled ActivityStreams.
//!
//! Peers dereference `/federation/actor` to find the inbox and the signing key. The body was always
//! correct; the header said `application/json`, which is what an axum `Json` response produces by
//! default. A strict peer (Mastodon among them) checks the type before parsing and answers
//! `application/json` with "not an actor", so federation failed for a reason that looks like a
//! missing route rather than a wrong header.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use darkhold_app::config::Config;
use darkhold_app::server;
use darkhold_app::state::AppState;
use darkhold_db::{Database, DatabaseConfig};
use std::path::PathBuf;
use tower::ServiceExt;

fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-apct-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[tokio::test]
async fn the_actor_is_served_as_activitystreams() {
    let dir = scratch_dir("actor");
    let mut config = Config::development_defaults();
    config.storage.root = dir.clone();
    config.database = DatabaseConfig::new(format!(
        "sqlite://{}/darkhold.sqlite?mode=rwc",
        dir.display()
    ));
    let db = Database::connect(&config.database).await.expect("db connect");
    db.migrate().await.expect("migrations");

    let router = server::build_router(AppState::new(config, db));
    let request = Request::builder()
        .uri("/federation/actor")
        .method("GET")
        .header("accept", "application/activity+json")
        .body(Body::empty())
        .expect("build request");
    let response = router.oneshot(request).await.expect("call router");

    assert_eq!(response.status(), StatusCode::OK, "the actor route answers");
    let content_type = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert!(
        content_type.starts_with("application/activity+json"),
        "ActivityPub peers require activity+json, got {content_type:?}"
    );

    let bytes = axum::body::to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    let document: serde_json::Value = serde_json::from_slice(&bytes).expect("actor is JSON");
    assert_eq!(
        document.get("type").and_then(|v| v.as_str()),
        Some("Application"),
        "the body is still an ActivityStreams Application"
    );
    assert!(
        document.get("inbox").and_then(|v| v.as_str()).is_some(),
        "the actor still advertises an inbox"
    );
}
