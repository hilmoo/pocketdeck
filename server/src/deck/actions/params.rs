use anyhow::anyhow;

pub fn required_str<'a>(params: &'a serde_json::Value, name: &str) -> anyhow::Result<&'a str> {
    optional_str(params, name)?
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| anyhow!("missing string parameter {name:?}"))
}

pub fn optional_str<'a>(params: &'a serde_json::Value, name: &str) -> anyhow::Result<Option<&'a str>> {
    match params.get(name) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| anyhow!("parameter {name:?} must be a string")),
    }
}

pub fn optional_bool(params: &serde_json::Value, name: &str) -> anyhow::Result<bool> {
    match params.get(name) {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| anyhow!("parameter {name:?} must be true or false")),
    }
}
