use std::sync::Arc;

use axum::{extract::State, http::StatusCode, response::IntoResponse, response::Response, Json};
use serde::Deserialize;
use serde_json::json;

use super::{
    save::{self, SaveError},
    EditorState,
};
use crate::{
    deck::{self, ActionSpec, DeckConfig, FONT_SCALE_PERCENT_RANGE},
    widgets::WidgetKind,
    mirror::{self, SETTING_RANGES},
};

const RESTART_REQUIRED_FIELDS: [&str; 3] = ["bind", "port", "virtual_display"];
const STATE_SOURCES: [(&str, &str); 2] = [("latch", "Latch"), ("system_mute", "System mute")];

#[derive(Deserialize)]
pub struct SaveRequest {
    config: DeckConfig,
    revision: String,
}

#[derive(Deserialize)]
pub struct ValidateRequest {
    config: DeckConfig,
}

#[derive(Deserialize)]
pub struct TestRequest {
    actions: Vec<ActionSpec>,
}

pub async fn get_config(State(state): State<Arc<EditorState>>) -> Response {
    match save::load(&state.config_path) {
        Ok((config, revision)) => Json(json!({ "config": config, "revision": revision })).into_response(),
        Err(err) => failure(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")),
    }
}

pub async fn put_config(State(state): State<Arc<EditorState>>, Json(request): Json<SaveRequest>) -> Response {
    let path = state.config_path.clone();
    let outcome = tokio::task::spawn_blocking(move || save::save(&path, &request.config, &request.revision)).await;
    match outcome {
        Ok(Ok(revision)) => Json(json!({ "revision": revision })).into_response(),
        Ok(Err(SaveError::Conflict)) => failure(StatusCode::CONFLICT, "The config file changed on disk since it was loaded".into()),
        Ok(Err(SaveError::Invalid(problems))) => {
            (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "problems": problems }))).into_response()
        }
        Ok(Err(SaveError::Failed(err))) => failure(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")),
        Err(err) => failure(StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    }
}

pub async fn validate(Json(request): Json<ValidateRequest>) -> Response {
    let problems = deck::validate(&request.config).err().unwrap_or_default();
    Json(json!({ "problems": problems })).into_response()
}

fn widget_schema(kind: WidgetKind) -> serde_json::Value {
    let spec = kind.spec();
    json!({ "interactive": spec.interactive, "formats": spec.formats, "text_scale": spec.text_scale, "mirrors": spec.mirrors.is_some(), "aspect_ratio": spec.mirrors.map(|preset| preset.aspect_ratio()) })
}

pub async fn schema() -> Response {
    let states: Vec<_> = STATE_SOURCES.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect();
    Json(json!({
        "actions": deck::action_schema(),
        "hotkey": { "keys": deck::hotkey_key_names(), "modifiers": deck::hotkey_modifier_names() },
        "state_sources": states,
        "font_scale_percent": { "min": FONT_SCALE_PERCENT_RANGE.start(), "max": FONT_SCALE_PERCENT_RANGE.end() },
        "widgets": WidgetKind::all().map(|kind| (kind.name(), widget_schema(kind))).collect::<std::collections::BTreeMap<_, _>>(),
        "mirror": { "ranges": SETTING_RANGES },
        "virtual_displays": mirror::virtual_displays(),
        "restart_required_fields": RESTART_REQUIRED_FIELDS,
    }))
    .into_response()
}

pub async fn test_actions(Json(request): Json<TestRequest>) -> Response {
    match deck::run_actions(&request.actions).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(err) => failure(StatusCode::UNPROCESSABLE_ENTITY, format!("{err:#}")),
    }
}

fn failure(status: StatusCode, message: String) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
