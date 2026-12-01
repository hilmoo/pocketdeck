use std::{collections::HashSet, sync::OnceLock};

use axum::{
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};

pub const SPRITE_ROUTE: &str = "/lucide/sprite.svg";
pub const TAGS_ROUTE: &str = "/lucide/tags.json";

const SPRITE: &str = include_str!("lucide/sprite.svg");
const TAGS: &str = include_str!("lucide/tags.json");
const VERSION: &str = include_str!("lucide/VERSION");
const MAX_SUGGESTIONS: usize = 3;
const MAX_TYPO_DISTANCE: usize = 2;
const MIN_SUGGEST_LEN: usize = 3;

pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route(SPRITE_ROUTE, get(|| async { asset("image/svg+xml", SPRITE) }))
        .route(TAGS_ROUTE, get(|| async { asset("application/json", TAGS) }))
}

pub fn is_known(name: &str) -> bool {
    names().contains(name)
}

pub fn suggest(name: &str) -> Vec<&'static str> {
    if !name.is_ascii() || name.len() < MIN_SUGGEST_LEN {
        return Vec::new();
    }
    let wanted = name.to_ascii_lowercase();
    let mut close: Vec<(usize, &'static str)> = names()
        .iter()
        .filter_map(|known| {
            let distance = edit_distance(&wanted, known);
            let related = known.contains(wanted.as_str()) || wanted.contains(known);
            (distance <= MAX_TYPO_DISTANCE || related).then_some((distance, *known))
        })
        .collect();
    close.sort();
    close.into_iter().take(MAX_SUGGESTIONS).map(|(_, known)| known).collect()
}

pub fn check(name: &str) -> anyhow::Result<()> {
    if is_known(name) {
        return Ok(());
    }
    let hints = suggest(name);
    let hint = if hints.is_empty() {
        String::new()
    } else {
        format!("; did you mean {}?", hints.iter().map(|h| format!("{h:?}")).collect::<Vec<_>>().join(", "))
    };
    anyhow::bail!(
        "icon {name:?} is not a Lucide icon name (emoji and image files are no longer supported){hint}"
    )
}

fn asset(content_type: &'static str, body: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable")),
            (header::ETAG, HeaderValue::from_str(&format!("\"lucide-{}\"", VERSION.trim())).expect("version is a header value")),
        ],
        body,
    )
        .into_response()
}

fn names() -> &'static HashSet<&'static str> {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        SPRITE
            .split("<symbol id=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect()
    })
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != *cb)).min(row[j] + 1).min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_lucide_names() {
        assert!(is_known("volume-x"));
        assert!(is_known("chevron-left"));
        assert!(!is_known("🔇"));
        assert!(!is_known("player.svg"));
    }

    #[test]
    fn suggests_close_names() {
        assert!(suggest("volume-xx").contains(&"volume-x"));
        assert!(suggest("🔇").is_empty());
    }

    #[test]
    fn check_explains_the_breaking_change() {
        let message = check("🔇").unwrap_err().to_string();
        assert!(message.contains("not a Lucide icon name"));
        assert!(check("volume-x").is_ok());
    }

    #[test]
    fn tags_cover_known_icons() {
        let tags: serde_json::Value = serde_json::from_str(TAGS).unwrap();
        assert!(tags.get("volume-x").is_some());
    }
}
