mod api;
mod save;
mod toml_writer;

use std::{path::PathBuf, sync::Arc};

use anyhow::Context;
use axum::{
    extract::{Request, State},
    http::{header, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use rust_embed::RustEmbed;

use crate::{icon_library, phone_link};

const EDITOR_PREFIX: &str = "editor/";
const TOKEN_BYTES: usize = 24;

#[derive(RustEmbed)]
#[folder = "../web"]
#[include = "editor/*"]
#[exclude = "*.test.js"]
struct EditorAssets;

pub struct EditorState {
    config_path: PathBuf,
    token: String,
    allowed_hosts: [String; 2],
}

/// Serves the settings page on a loopback-only port and returns the URL (with its one-time token) to open.
pub async fn start(config_path: PathBuf) -> anyhow::Result<String> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.context("binding the settings listener")?;
    let port = listener.local_addr()?.port();
    let token = random_token()?;
    let state = Arc::new(EditorState {
        config_path,
        token: token.clone(),
        allowed_hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
    });
    let app = router(state);
    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            tracing::warn!("settings server stopped: {err}");
        }
    });
    let url = format!("http://127.0.0.1:{port}/editor/#token={token}");
    tracing::info!("settings available on 127.0.0.1:{port}");
    #[cfg(debug_assertions)]
    tracing::info!("settings url {url}");
    Ok(url)
}

fn router(state: Arc<EditorState>) -> Router {
    let api = Router::new()
        .route("/api/config", get(api::get_config).put(api::put_config))
        .route("/api/validate", post(api::validate))
        .route("/api/schema", get(api::schema))
        .route("/api/test-actions", post(api::test_actions))
        .layer(middleware::from_fn_with_state(state.clone(), require_token));
    Router::new()
        .merge(api)
        .merge(icon_library::routes())
        .fallback(asset)
        .layer(middleware::from_fn_with_state(state.clone(), require_known_host))
        .with_state(state)
}

async fn require_known_host(State(state): State<Arc<EditorState>>, request: Request, next: Next) -> Response {
    let host = request.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default();
    if state.allowed_hosts.iter().any(|allowed| allowed == host) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

async fn require_token(State(state): State<Arc<EditorState>>, request: Request, next: Next) -> Response {
    let supplied = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "));
    if supplied.is_some_and(|supplied| constant_time_eq(supplied.as_bytes(), state.token.as_bytes())) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

async fn asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path == "editor" || path == EDITOR_PREFIX.trim_end_matches('/') {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(rest) = path.strip_prefix(EDITOR_PREFIX) {
        let file = if rest.is_empty() { "index.html" } else { rest };
        let embedded = format!("{EDITOR_PREFIX}{file}");
        return match EditorAssets::get(&embedded) {
            Some(file) => {
                let mime = mime_guess::from_path(&embedded).first_or_octet_stream();
                ([(header::CONTENT_TYPE, mime.to_string())], file.data).into_response()
            }
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    phone_link::deck_asset(path)
}

fn random_token() -> anyhow::Result<String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("no random numbers available: {err}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Method, Request},
    };
    use tower::ServiceExt;

    use super::*;

    const MINIMAL: &str = "[[page]]\nid = \"p\"\n[[page.button]]\nid = \"a\"\naction = { type = \"delay\", ms = 1 }\n";

    fn test_app(name: &str) -> (Router, PathBuf) {
        let dir = std::env::temp_dir().join(format!("pocketdeck-editor-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pocketdeck.toml");
        std::fs::write(&path, MINIMAL).unwrap();
        let state = Arc::new(EditorState {
            config_path: path.clone(),
            token: "secret".into(),
            allowed_hosts: ["127.0.0.1:1234".into(), "localhost:1234".into()],
        });
        (router(state), path)
    }

    fn request(method: Method, path: &str, host: &str, token: Option<&str>, body: Option<&str>) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(path).header(header::HOST, host);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        builder.body(body.map_or_else(Body::empty, |b| Body::from(b.to_owned()))).unwrap()
    }

    async fn status_and_json(app: &Router, request: Request<Body>) -> (StatusCode, serde_json::Value) {
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
    }

    #[tokio::test]
    async fn api_requires_the_token() {
        let (app, _) = test_app("token");
        for token in [None, Some("wrong")] {
            let (status, _) = status_and_json(&app, request(Method::GET, "/api/config", "127.0.0.1:1234", token, None)).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }
        let (status, body) = status_and_json(&app, request(Method::GET, "/api/config", "127.0.0.1:1234", Some("secret"), None)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["config"]["page"][0]["button"][0]["actions"][0]["type"], "delay");
        assert!(body["revision"].is_string());
    }

    #[tokio::test]
    async fn unknown_hosts_are_refused_even_with_the_token() {
        let (app, _) = test_app("host");
        for host in ["evil.example:1234", "127.0.0.1:9999", ""] {
            let (status, _) = status_and_json(&app, request(Method::GET, "/api/config", host, Some("secret"), None)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{host}");
        }
        let (status, _) = status_and_json(&app, request(Method::GET, "/editor/", "localhost:1234", None, None)).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn save_flow_reports_conflicts_and_problems() {
        let (app, path) = test_app("save");
        let host = "127.0.0.1:1234";
        let (_, body) = status_and_json(&app, request(Method::GET, "/api/config", host, Some("secret"), None)).await;
        let mut config = body["config"].clone();
        let revision = body["revision"].as_str().unwrap().to_owned();

        config["page"][0]["columns"] = 0.into();
        let payload = serde_json::json!({ "config": config, "revision": revision }).to_string();
        let (status, body) = status_and_json(&app, request(Method::PUT, "/api/config", host, Some("secret"), Some(&payload))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["problems"][0]["field"], "columns");

        config["page"][0]["columns"] = 2.into();
        let payload = serde_json::json!({ "config": config, "revision": revision }).to_string();
        let (status, body) = status_and_json(&app, request(Method::PUT, "/api/config", host, Some("secret"), Some(&payload))).await;
        assert_eq!(status, StatusCode::OK);
        assert_ne!(body["revision"].as_str().unwrap(), revision);
        assert!(std::fs::read_to_string(&path).unwrap().contains("columns = 2"));

        let (status, _) = status_and_json(&app, request(Method::PUT, "/api/config", host, Some("secret"), Some(&payload))).await;
        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn schema_lists_actions_and_ranges() {
        let (app, _) = test_app("schema");
        let (status, body) = status_and_json(&app, request(Method::GET, "/api/schema", "127.0.0.1:1234", Some("secret"), None)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["actions"][0]["kind"], "hotkey");
        assert_eq!(body["mirror"]["ranges"]["fps"][1], 30);
        assert_eq!(body["restart_required_fields"][0], "bind");
        assert!(body["hotkey"]["keys"].as_array().unwrap().len() > 50);
    }

    #[tokio::test]
    async fn test_actions_runs_valid_lists_and_rejects_bad_ones() {
        let (app, _) = test_app("test-actions");
        let host = "127.0.0.1:1234";
        let good = r#"{"actions":[{"type":"delay","ms":1}]}"#;
        let (status, _) = status_and_json(&app, request(Method::POST, "/api/test-actions", host, Some("secret"), Some(good))).await;
        assert_eq!(status, StatusCode::OK);
        let bad = r#"{"actions":[{"type":"teleport"}]}"#;
        let (status, body) = status_and_json(&app, request(Method::POST, "/api/test-actions", host, Some("secret"), Some(bad))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body["error"].as_str().unwrap().contains("teleport"));
    }
}
