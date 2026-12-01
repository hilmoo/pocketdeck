use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    Info,
    Error,
}

#[derive(Clone)]
pub struct Notice {
    pub level: NoticeLevel,
    pub msg: String,
}

impl Notice {
    pub fn info(msg: impl Into<String>) -> Self {
        Self { level: NoticeLevel::Info, msg: msg.into() }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self { level: NoticeLevel::Error, msg: msg.into() }
    }
}
