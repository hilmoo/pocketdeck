use std::{collections::HashMap, sync::Arc, time::Duration};

use axum::extract::ws::{Message, WebSocket};
use tokio::sync::broadcast::error::RecvError;

use super::{
    protocol::{encode_frame, ClientMessage, FrameHeader, MirrorState, ServerMessage},
    Hub,
};
use crate::{
    deck::Deck,
    mirror::{MirrorUpdate, Subscription},
    notice::Notice,
};

const STATE_POLL_INTERVAL: Duration = Duration::from_millis(500);

struct ActiveMirror {
    mirror_id: String,
    subscription: Subscription,
}

struct Connection {
    socket: WebSocket,
    hub: Arc<Hub>,
    deck: Arc<Deck>,
    last_states: Option<HashMap<String, bool>>,
    mirror: Option<ActiveMirror>,
    session: String,
}

pub async fn handle(socket: WebSocket, hub: Arc<Hub>, session: String) {
    let deck = hub.deck.borrow().clone();
    let mut connection = Connection { socket, hub, deck, last_states: None, mirror: None, session };
    let _ = connection.run().await;
}

impl Connection {
    async fn run(&mut self) -> Result<(), axum::Error> {
        let mut deck_changes = self.hub.deck.clone();
        deck_changes.borrow_and_update();
        let mut notices = self.hub.notices.subscribe();
        let mut poll = tokio::time::interval(STATE_POLL_INTERVAL);
        self.send_layout().await?;
        loop {
            tokio::select! {
                frame = self.socket.recv() => match frame {
                    Some(Ok(Message::Text(text))) => self.handle_client_message(&text).await?,
                    Some(Ok(_)) => {}
                    _ => return Ok(()),
                },
                Ok(()) = deck_changes.changed() => {
                    self.deck = deck_changes.borrow_and_update().clone();
                    self.last_states = None;
                    self.send_layout().await?;
                }
                notice = notices.recv() => match notice {
                    Ok(notice) => self.send_notice(notice).await?,
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return Ok(()),
                },
                Some(update) = next_update(&mut self.mirror) => self.send_mirror_update(&update).await?,
                _ = poll.tick() => {
                    if !self.hub.pairing.is_authorized(&self.session) {
                        return Ok(());
                    }
                }
            }
            self.send_changed_states().await?;
        }
    }

    async fn handle_client_message(&mut self, text: &str) -> Result<(), axum::Error> {
        match serde_json::from_str(text) {
            Ok(ClientMessage::Press { button }) => self.press(&button).await,
            Ok(ClientMessage::Subscribe { mirror }) => self.subscribe(mirror).await,
            Ok(ClientMessage::Unsubscribe) => {
                self.mirror = None;
                Ok(())
            }
            Ok(ClientMessage::Tap { mirror, x, y }) => self.tap(&mirror, x, y).await,
            Err(_) => Ok(()),
        }
    }

    async fn press(&mut self, button: &str) -> Result<(), axum::Error> {
        if let Err(err) = self.deck.press(button).await {
            tracing::warn!("button {button:?} failed: {err:#}");
            self.send_notice(Notice::error(format!("{err:#}"))).await?;
        }
        self.last_states = None;
        Ok(())
    }

    async fn subscribe(&mut self, mirror_id: String) -> Result<(), axum::Error> {
        let Some(config) = self.deck.mirror_config(&mirror_id) else {
            return self.send_notice(Notice::error(format!("unknown mirror {mirror_id:?}"))).await;
        };
        self.mirror = None;
        let mut subscription = self.hub.mirrors.subscribe(&mirror_id, config);
        let current = subscription.updates.borrow_and_update().clone();
        self.mirror = Some(ActiveMirror { mirror_id, subscription });
        self.send_mirror_update(&current).await
    }

    async fn tap(&mut self, mirror_id: &str, x: f64, y: f64) -> Result<(), axum::Error> {
        let Some(active) = self.mirror.as_ref().filter(|m| m.mirror_id == mirror_id) else {
            return Ok(());
        };
        if let Err(err) = active.subscription.tap(x, y).await {
            tracing::warn!("mirror tap failed: {err:#}");
            self.send_notice(Notice::error(format!("{err:#}"))).await?;
        }
        Ok(())
    }

    async fn send_mirror_update(&mut self, update: &MirrorUpdate) -> Result<(), axum::Error> {
        let Some(active) = &self.mirror else { return Ok(()) };
        match update {
            MirrorUpdate::Waiting => {
                let status = ServerMessage::MirrorStatus { mirror: &active.mirror_id, state: MirrorState::Waiting };
                let text = serde_json::to_string(&status).expect("server messages serialize");
                self.socket.send(Message::Text(text.into())).await
            }
            MirrorUpdate::Frame(frame) => {
                let header = FrameHeader { id: &active.mirror_id, w: frame.width, h: frame.height, fmt: "jpeg" };
                let bytes = encode_frame(&header, &frame.jpeg);
                self.socket.send(Message::Binary(bytes.into())).await
            }
        }
    }

    async fn send_changed_states(&mut self) -> Result<(), axum::Error> {
        let states = self.deck.button_states().await;
        if self.last_states.as_ref() == Some(&states) {
            return Ok(());
        }
        self.send(&ServerMessage::ButtonState { states: &states }).await?;
        self.last_states = Some(states);
        Ok(())
    }

    async fn send_layout(&mut self) -> Result<(), axum::Error> {
        let deck = self.deck.clone();
        self.send(&ServerMessage::Layout { layout: deck.layout() }).await
    }

    async fn send_notice(&mut self, notice: Notice) -> Result<(), axum::Error> {
        self.send(&ServerMessage::Toast { level: notice.level, msg: notice.msg }).await
    }

    async fn send(&mut self, msg: &ServerMessage<'_>) -> Result<(), axum::Error> {
        let text = serde_json::to_string(msg).expect("server messages serialize");
        self.socket.send(Message::Text(text.into())).await
    }
}

async fn next_update(mirror: &mut Option<ActiveMirror>) -> Option<MirrorUpdate> {
    let Some(active) = mirror else { return std::future::pending().await };
    if active.subscription.updates.changed().await.is_err() {
        return std::future::pending().await;
    }
    Some(active.subscription.updates.borrow_and_update().clone())
}
