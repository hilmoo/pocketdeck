use std::{sync::Mutex, time::Duration};

use anyhow::{anyhow, bail};
use async_trait::async_trait;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use super::{params, Action, ParamKind, ParamSpec};

pub struct Hotkey;

#[async_trait]
impl Action for Hotkey {
    fn kind(&self) -> &'static str {
        "hotkey"
    }

    fn label(&self) -> &'static str {
        "Hotkey"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &[
            ParamSpec { name: "keys", label: "Keys", help: "Modifiers and a key joined with +, for example ctrl+shift+m", kind: ParamKind::Hotkey, required: true },
        ]
    }

    fn validate(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        Combo::parse(params::required_str(params, "keys")?).map(|_| ())
    }

    async fn run(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        let combo = Combo::parse(params::required_str(params, "keys")?)?;
        tokio::task::spawn_blocking(move || combo.send()).await?
    }
}

const NAMED_KEYS: [&str; 24] = [
    "enter", "esc", "space", "tab", "backspace", "delete", "insert", "home", "end", "pageup", "pagedown", "up", "down",
    "left", "right", "printscreen", "scrolllock", "volume_mute", "volume_up", "volume_down", "media_play_pause",
    "media_next", "media_prev", "media_stop",
];
const MODIFIER_NAMES: [&str; 4] = ["ctrl", "shift", "alt", "win"];

pub fn modifier_names() -> Vec<&'static str> {
    MODIFIER_NAMES.to_vec()
}

pub fn key_names() -> Vec<String> {
    let letters_and_digits = ('a'..='z').chain('0'..='9').map(String::from);
    let function_keys = (1..=24).map(|n| format!("f{n}"));
    letters_and_digits
        .chain(function_keys)
        .chain(NAMED_KEYS.iter().map(|k| (*k).to_owned()))
        .collect()
}

struct Combo {
    modifiers: Vec<VIRTUAL_KEY>,
    key: VIRTUAL_KEY,
}

impl Combo {
    fn parse(text: &str) -> anyhow::Result<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key_name = parts
            .pop()
            .filter(|k| !k.is_empty())
            .ok_or_else(|| anyhow!("empty hotkey"))?;
        let modifiers = parts
            .into_iter()
            .map(|m| modifier_code(m).ok_or_else(|| anyhow!("unknown modifier {m:?}")))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let key = key_code(key_name).ok_or_else(|| anyhow!("unknown key {key_name:?}"))?;
        Ok(Self { modifiers, key })
    }

    fn send(&self) -> anyhow::Result<()> {
        let _serialized = SEND_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let pressed: Vec<VIRTUAL_KEY> = self
            .modifiers
            .iter()
            .copied()
            .chain(std::iter::once(self.key))
            .collect();
        let downs: Vec<INPUT> = pressed.iter().map(|k| key_event(*k, false)).collect();
        let ups: Vec<INPUT> = pressed.iter().rev().map(|k| key_event(*k, true)).collect();
        let down_result = send_inputs(&downs);
        std::thread::sleep(HOLD_DURATION);
        let up_result = send_inputs(&ups);
        down_result.and(up_result)
    }
}

static SEND_LOCK: Mutex<()> = Mutex::new(());
const HOLD_DURATION: Duration = Duration::from_millis(30);

fn send_inputs(inputs: &[INPUT]) -> anyhow::Result<()> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        bail!("SendInput injected {sent} of {} events", inputs.len());
    }
    Ok(())
}

fn key_event(key: VIRTUAL_KEY, release: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if release {
        flags |= KEYEVENTF_KEYUP;
    }
    if is_extended(key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(key.0 as u32, MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn is_extended(key: VIRTUAL_KEY) -> bool {
    [
        VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_INSERT,
        VK_DELETE, VK_LWIN, VK_RWIN,
    ]
    .contains(&key)
}

fn modifier_code(name: &str) -> Option<VIRTUAL_KEY> {
    match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Some(VK_CONTROL),
        "shift" => Some(VK_SHIFT),
        "alt" => Some(VK_MENU),
        "win" | "super" | "meta" => Some(VK_LWIN),
        _ => None,
    }
}

fn key_code(name: &str) -> Option<VIRTUAL_KEY> {
    let lower = name.to_ascii_lowercase();
    let mut chars = lower.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_lowercase() {
            return Some(VIRTUAL_KEY(c.to_ascii_uppercase() as u16));
        }
        if c.is_ascii_digit() {
            return Some(VIRTUAL_KEY(c as u16));
        }
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        if (1..=24).contains(&n) {
            return Some(VIRTUAL_KEY(VK_F1.0 + n - 1));
        }
    }
    Some(match lower.as_str() {
        "enter" | "return" => VK_RETURN,
        "esc" | "escape" => VK_ESCAPE,
        "space" => VK_SPACE,
        "tab" => VK_TAB,
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "printscreen" => VK_SNAPSHOT,
        "scrolllock" => VK_SCROLL,
        "volume_mute" => VK_VOLUME_MUTE,
        "volume_up" => VK_VOLUME_UP,
        "volume_down" => VK_VOLUME_DOWN,
        "media_play_pause" => VK_MEDIA_PLAY_PAUSE,
        "media_next" => VK_MEDIA_NEXT_TRACK,
        "media_prev" => VK_MEDIA_PREV_TRACK,
        "media_stop" => VK_MEDIA_STOP,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifier_combo() {
        let combo = Combo::parse("Ctrl+Shift+m").unwrap();
        assert_eq!(combo.modifiers, vec![VK_CONTROL, VK_SHIFT]);
        assert_eq!(combo.key, VIRTUAL_KEY(b'M' as u16));
    }

    #[test]
    fn parses_function_and_media_keys() {
        assert_eq!(Combo::parse("f12").unwrap().key, VK_F12);
        assert_eq!(Combo::parse("media_next").unwrap().key, VK_MEDIA_NEXT_TRACK);
    }

    #[test]
    fn every_advertised_name_parses() {
        for name in key_names() {
            assert!(Combo::parse(&name).is_ok(), "{name}");
        }
        for modifier in modifier_names() {
            assert!(Combo::parse(&format!("{modifier}+a")).is_ok(), "{modifier}");
        }
    }

    #[test]
    fn rejects_unknown_input() {
        assert!(Combo::parse("ctrl+").is_err());
        assert!(Combo::parse("hyper+a").is_err());
        assert!(Combo::parse("f25").is_err());
    }
}
