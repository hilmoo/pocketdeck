use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use super::Pairing;

const SESSION_COOKIE: &str = "pocketdeck_session";
const SESSION_COOKIE_MAX_AGE_SECS: u64 = 60 * 60 * 24 * 365;

pub fn routes<S: Clone + Send + Sync + 'static>(pairing: Arc<Pairing>) -> Router<S> {
    Router::new()
        .route("/auth/status", get(status))
        .route("/auth/pair", post(pair))
        .with_state(pairing)
}

/// Rejects requests from phones that have not paired, and cross-site requests from web pages.
pub async fn require_paired(State(pairing): State<Arc<Pairing>>, request: Request, next: Next) -> Response {
    if !is_same_origin(request.headers(), request.uri()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match session_token(request.headers()) {
        Some(token) if pairing.is_authorized(&token) => next.run(request).await,
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

pub fn session_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .map(|(_, value)| value.to_owned())
}

fn is_same_origin(headers: &HeaderMap, uri: &Uri) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else { return true };
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .or_else(|| uri.authority().map(|authority| authority.as_str()));
    let origin_host = origin.to_str().ok().and_then(|origin| origin.split_once("://")).map(|(_, rest)| rest);
    host.is_some() && origin_host == host
}

#[derive(Serialize)]
struct Status {
    paired: bool,
}

async fn status(State(pairing): State<Arc<Pairing>>, headers: HeaderMap) -> Json<Status> {
    let paired = session_token(&headers).is_some_and(|token| pairing.is_authorized(&token));
    Json(Status { paired })
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
}

async fn pair(
    State(pairing): State<Arc<Pairing>>,
    uri: Uri,
    headers: HeaderMap,
    Json(request): Json<PairRequest>,
) -> Response {
    if !is_same_origin(&headers, &uri) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match pairing.redeem(&request.code) {
        Some(token) => {
            tracing::info!("a phone paired");
            let cookie = format!("{SESSION_COOKIE}={token}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age={SESSION_COOKIE_MAX_AGE_SECS}");
            let cookie = HeaderValue::from_str(&cookie).expect("tokens are hex");
            (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
        }
        None => {
            tracing::warn!("a pairing attempt was rejected");
            StatusCode::FORBIDDEN.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;

    fn app() -> (Router, Arc<Pairing>) {
        let file = std::env::temp_dir().join(format!("pocketdeck-routes-{}.json", super::super::random_hex(6).unwrap()));
        let pairing = Arc::new(Pairing::load(file));
        (routes(pairing.clone()), pairing)
    }

    fn pair_request(code: &str) -> Request<Body> {
        Request::post("/auth/pair")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(format!(r#"{{"code":"{code}"}}"#)))
            .unwrap()
    }

    #[tokio::test]
    async fn pairing_sets_an_http_only_cookie_that_status_accepts() {
        let (app, pairing) = app();
        let code = pairing.start_pairing().unwrap();
        let response = app.clone().oneshot(pair_request(&code.digits)).await.unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap().to_owned();
        assert!(cookie.contains("HttpOnly") && cookie.contains("Secure") && cookie.contains("SameSite=Strict"));
        let session = cookie.split(';').next().unwrap().to_owned();
        let status = app
            .oneshot(Request::get("/auth/status").header(header::COOKIE, session).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let body = axum::body::to_bytes(status.into_body(), 1024).await.unwrap();
        assert_eq!(&body[..], br#"{"paired":true}"#);
    }

    #[tokio::test]
    async fn wrong_code_is_forbidden_and_unpaired_status_is_false() {
        let (app, pairing) = app();
        pairing.start_pairing().unwrap();
        let wrong = app.clone().oneshot(pair_request("abcdef")).await.unwrap();
        assert_eq!(wrong.status(), StatusCode::FORBIDDEN);
        let status = app.oneshot(Request::get("/auth/status").body(Body::empty()).unwrap()).await.unwrap();
        let body = axum::body::to_bytes(status.into_body(), 1024).await.unwrap();
        assert_eq!(&body[..], br#"{"paired":false}"#);
    }

    #[test]
    fn cookie_is_found_among_others() {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_static("a=1; pocketdeck_session=abc; b=2"));
        assert_eq!(session_token(&headers).as_deref(), Some("abc"));
        assert_eq!(session_token(&HeaderMap::new()), None);
    }

    #[test]
    fn foreign_origins_are_rejected() {
        let headers = |origin: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::HOST, HeaderValue::from_static("192.168.1.5:8787"));
            headers.insert(header::ORIGIN, HeaderValue::from_static(origin));
            headers
        };
        let path = Uri::from_static("/auth/pair");
        assert!(is_same_origin(&headers("https://192.168.1.5:8787"), &path));
        assert!(!is_same_origin(&headers("https://evil.example"), &path));
        assert!(!is_same_origin(&headers("null"), &path));
        assert!(is_same_origin(&HeaderMap::new(), &path));
    }

    #[test]
    fn http2_requests_carry_the_host_in_the_uri() {
        let mut headers = HeaderMap::new();
        headers.insert(header::ORIGIN, HeaderValue::from_static("https://192.168.1.5:8787"));
        assert!(is_same_origin(&headers, &Uri::from_static("https://192.168.1.5:8787/auth/pair")));
        assert!(!is_same_origin(&headers, &Uri::from_static("https://10.0.0.1:8787/auth/pair")));
        assert!(!is_same_origin(&headers, &Uri::from_static("/auth/pair")));
    }
}
