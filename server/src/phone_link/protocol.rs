use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{deck::PhoneLayout, notice::NoticeLevel};

#[derive(Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMessage<'a> {
    Layout { layout: &'a PhoneLayout },
    ButtonState { states: &'a HashMap<String, bool> },
    MirrorStatus { mirror: &'a str, state: MirrorState },
    Toast { level: NoticeLevel, msg: String },
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum MirrorState {
    Waiting,
}

#[derive(Serialize)]
pub struct FrameHeader<'a> {
    pub id: &'a str,
    pub w: u32,
    pub h: u32,
    pub fmt: &'static str,
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMessage {
    Press { button: String },
    Subscribe { mirror: String },
    Unsubscribe,
    Tap { mirror: String, x: f64, y: f64 },
}

pub fn encode_frame(header: &FrameHeader<'_>, image: &[u8]) -> Vec<u8> {
    let header = serde_json::to_vec(header).expect("frame header serializes");
    let header_len = u8::try_from(header.len()).expect("frame header fits in one length byte");
    let mut bytes = Vec::with_capacity(1 + header.len() + image.len());
    bytes.push(header_len);
    bytes.extend_from_slice(&header);
    bytes.extend_from_slice(image);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_press() {
        let ClientMessage::Press { button } =
            serde_json::from_str(r#"{"t":"press","button":"mute"}"#).unwrap()
        else {
            panic!("expected press");
        };
        assert_eq!(button, "mute");
    }

    #[test]
    fn rejects_raw_command_messages() {
        assert!(serde_json::from_str::<ClientMessage>(r#"{"t":"run","cmd":"calc"}"#).is_err());
    }

    #[test]
    fn decodes_mirror_messages() {
        assert!(matches!(
            serde_json::from_str(r#"{"t":"tap","mirror":"player","x":0.5,"y":0.25}"#).unwrap(),
            ClientMessage::Tap { x, y, .. } if x == 0.5 && y == 0.25
        ));
        assert!(matches!(serde_json::from_str(r#"{"t":"unsubscribe"}"#).unwrap(), ClientMessage::Unsubscribe));
    }

    #[test]
    fn encodes_button_state() {
        let states = HashMap::from([("mute".to_owned(), true)]);
        let json = serde_json::to_string(&ServerMessage::ButtonState { states: &states }).unwrap();
        assert_eq!(json, r#"{"t":"button_state","states":{"mute":true}}"#);
    }

    #[test]
    fn frame_layout_is_length_header_then_image() {
        let bytes = encode_frame(&FrameHeader { id: "p", w: 2, h: 1, fmt: "jpeg" }, &[9, 9]);
        let header_len = bytes[0] as usize;
        assert_eq!(&bytes[1..1 + header_len], br#"{"id":"p","w":2,"h":1,"fmt":"jpeg"}"#);
        assert_eq!(&bytes[1 + header_len..], &[9, 9]);
    }
}
