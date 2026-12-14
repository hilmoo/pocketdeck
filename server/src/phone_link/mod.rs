mod protocol;
mod socket;

use std::sync::Arc;

use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::{header, HeaderMap, StatusCode, Uri},
    middleware,
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use axum_server::{accept::NoDelayAcceptor, tls_rustls::RustlsAcceptor};
use rust_embed::RustEmbed;
use tokio::sync::{broadcast, watch, Notify};

use crate::{
    deck::{Deck, ServerSettings},
    icon_library,
    mirror::Mirrors,
    notice::Notice,
    pairing::{self, Pairing},
    tls::Identity,
};

const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(RustEmbed)]
#[folder = "../web"]
#[exclude = "editor/*"]
struct WebAssets;

pub struct Hub {
    pub deck: watch::Receiver<Arc<Deck>>,
    pub notices: broadcast::Sender<Notice>,
    pub mirrors: Mirrors,
    pub pairing: Arc<Pairing>,
}

pub async fn serve(hub: Hub, settings: ServerSettings, quit: Arc<Notify>, identity: &Identity) -> anyhow::Result<()> {
    let hub = Arc::new(hub);
    let app = router(hub.clone());
    let tls = identity.rustls_config().await?;
    let handle = axum_server::Handle::new();
    tokio::spawn({
        let handle = handle.clone();
        async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = quit.notified() => {}
            }
            handle.graceful_shutdown(Some(SHUTDOWN_GRACE));
        }
    });
    let address = std::net::SocketAddr::new(settings.bind, settings.port);
    tracing::info!("listening on https://{address}");
    let acceptor = RustlsAcceptor::new(tls).acceptor(NoDelayAcceptor::new());
    axum_server::bind(address).acceptor(acceptor).handle(handle).serve(app.into_make_service()).await?;
    hub.mirrors.shutdown();
    Ok(())
}

fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route(
            "/ws",
            get(upgrade).route_layer(middleware::from_fn_with_state(hub.pairing.clone(), pairing::require_paired)),
        )
        .merge(pairing::routes(hub.pairing.clone()))
        .merge(icon_library::routes())
        .fallback(static_asset)
        .with_state(hub)
}

async fn upgrade(State(hub): State<Arc<Hub>>, headers: HeaderMap, upgrade: WebSocketUpgrade) -> Response {
    let Some(session) = pairing::session_token(&headers) else { return StatusCode::UNAUTHORIZED.into_response() };
    upgrade.on_upgrade(move |ws| socket::handle(ws, hub, session))
}

async fn static_asset(uri: Uri) -> Response {
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        other => other,
    };
    deck_asset(path)
}

/// A file of the phone deck's web assets; the config editor reuses them for its live preview.
pub fn deck_asset(path: &str) -> Response {
    match WebAssets::get(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.to_string())], file.data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn test_pairing() -> Arc<Pairing> {
        Arc::new(Pairing::load(std::env::temp_dir().join("pocketdeck-phone-link-test-devices.json")))
    }

    #[tokio::test]
    async fn the_deck_socket_refuses_phones_that_have_not_paired() {
        use tower::ServiceExt;
        let config = std::env::temp_dir().join("pocketdeck-ws-auth-test.toml");
        std::fs::write(&config, "[[page]]\nid = \"p\"\n").unwrap();
        let (deck, _) = Deck::load(&config, None).unwrap();
        let (_deck_tx, deck_rx) = watch::channel(Arc::new(deck));
        let (notices, _) = broadcast::channel(1);
        let app = router(Arc::new(Hub { deck: deck_rx, notices, mirrors: Mirrors::new([], None), pairing: test_pairing() }));
        let request = |cookie: Option<&str>| {
            let mut builder = axum::http::Request::get("/ws")
                .header(header::HOST, "pc:8787")
                .header(header::CONNECTION, "upgrade")
                .header(header::UPGRADE, "websocket")
                .header(header::SEC_WEBSOCKET_VERSION, "13")
                .header(header::SEC_WEBSOCKET_KEY, "dGhlIHNhbXBsZSBub25jZQ==");
            if let Some(cookie) = cookie {
                builder = builder.header(header::COOKIE, cookie);
            }
            builder.body(axum::body::Body::empty()).unwrap()
        };
        let anonymous = app.clone().oneshot(request(None)).await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let forged = app.clone().oneshot(request(Some("pocketdeck_session=guess"))).await.unwrap();
        assert_eq!(forged.status(), StatusCode::UNAUTHORIZED);
        let _ = std::fs::remove_file(config);
    }

    #[tokio::test]
    async fn lan_listener_does_not_expose_the_editor() {
        use tower::ServiceExt;
        let config = std::env::temp_dir().join("pocketdeck-lan-test.toml");
        std::fs::write(&config, "[[page]]
id = \"p\"
").unwrap();
        let (deck, _) = Deck::load(&config, None).unwrap();
        let (_deck_tx, deck_rx) = watch::channel(Arc::new(deck));
        let (notices, _) = broadcast::channel(1);
        let app = router(Arc::new(Hub { deck: deck_rx, notices, mirrors: Mirrors::new([], None), pairing: test_pairing() }));
        for path in ["/api/config", "/editor/", "/editor/index.html", "/editor/main.js"] {
            let response = app
                .clone()
                .oneshot(axum::http::Request::get(path).body(axum::body::Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        }
        let _ = std::fs::remove_file(config);
    }

    #[tokio::test]
    async fn serve_returns_after_quit_is_signalled() {
        let config = std::env::temp_dir().join("pocketdeck-serve-test.toml");
        std::fs::write(&config, "[[page]]\nid = \"p\"\n").unwrap();
        let (deck, mut settings) = Deck::load(&config, None).unwrap();
        settings.port = 0;
        let (_deck_tx, deck_rx) = watch::channel(Arc::new(deck));
        let (notices, _) = broadcast::channel(1);
        let hub = Hub { deck: deck_rx, notices, mirrors: Mirrors::new([], None), pairing: test_pairing() };
        let quit = Arc::new(Notify::new());
        let identity = Arc::new(Identity::load_or_create().unwrap());
        let server = tokio::spawn({
            let identity = identity.clone();
            let quit = quit.clone();
            async move { serve(hub, settings, quit, &identity).await }
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        quit.notify_one();
        let outcome = tokio::time::timeout(Duration::from_secs(3), server).await;
        assert!(outcome.expect("server stopped in time").unwrap().is_ok());
        let _ = std::fs::remove_file(config);
    }
}
