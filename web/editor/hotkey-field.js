import { icon } from "/design-system/icon.js";
import { h } from "./dom.js";
import { session } from "./session.js";

const MAX_SUGGESTIONS = 8;
const CODE_NAMES = {
  Enter: "enter", Escape: "esc", Space: "space", Tab: "tab", Backspace: "backspace", Delete: "delete",
  Insert: "insert", Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown",
  ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
  PrintScreen: "printscreen", ScrollLock: "scrolllock",
  AudioVolumeMute: "volume_mute", AudioVolumeUp: "volume_up", AudioVolumeDown: "volume_down",
  MediaPlayPause: "media_play_pause", MediaTrackNext: "media_next", MediaTrackPrevious: "media_prev", MediaStop: "media_stop",
};
const MODIFIER_CODES = /^(Control|Shift|Alt|Meta)(Left|Right)$/;

export function keyNameOf(event) {
  if (CODE_NAMES[event.code]) return CODE_NAMES[event.code];
  const letter = /^Key([A-Z])$/.exec(event.code);
  if (letter) return letter[1].toLowerCase();
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(event.code);
  if (digit) return digit[1];
  const functionKey = /^F(\d{1,2})$/.exec(event.code);
  if (functionKey && Number(functionKey[1]) <= 24) return `f${functionKey[1]}`;
  return null;
}

export function comboOf(event) {
  const key = keyNameOf(event);
  if (!key) return null;
  const modifiers = [event.ctrlKey && "ctrl", event.shiftKey && "shift", event.altKey && "alt", event.metaKey && "win"];
  return [...modifiers.filter(Boolean), key].join("+");
}

export function hotkeyField({ value, onInput }) {
  const input = h("input", {
    class: "input mono",
    type: "text",
    value,
    placeholder: "ctrl+shift+m",
    spellcheck: "false",
    autocomplete: "off",
  });
  const suggestions = h("div", { class: "suggestions" });
  const record = h("button", { type: "button", class: "btn outline icon-only", title: "Record a key combination" }, icon("keyboard", { size: 16 }));
  let recording = false;

  const publish = () => {
    onInput(input.value);
    showSuggestions();
  };

  function showSuggestions() {
    const parts = input.value.split("+").map((part) => part.trim());
    const token = (parts.pop() ?? "").toLowerCase();
    const pool = [...(session.schema?.hotkey.modifiers ?? []), ...(session.schema?.hotkey.keys ?? [])];
    const matches = token
      ? pool.filter((name) => name.startsWith(token) && name !== token && !parts.includes(name)).slice(0, MAX_SUGGESTIONS)
      : [];
    suggestions.replaceChildren(
      ...matches.map((name) =>
        h(
          "button",
          {
            type: "button",
            class: "badge outline mono",
            onPointerdown: (event) => event.preventDefault(),
            onClick: () => {
              input.value = [...parts, name].join("+");
              input.focus();
              publish();
            },
          },
          name,
        ),
      ),
    );
  }

  function stopRecording() {
    recording = false;
    record.classList.remove("recording");
    window.removeEventListener("keydown", capture, true);
  }

  function capture(event) {
    event.preventDefault();
    event.stopPropagation();
    if (MODIFIER_CODES.test(event.code)) return;
    const combo = comboOf(event);
    if (!combo) {
      session.toast({ level: "error", msg: "That key can't be recorded; type its name instead." });
      return;
    }
    input.value = combo;
    stopRecording();
    publish();
  }

  record.addEventListener("click", () => {
    if (recording) return stopRecording();
    recording = true;
    record.classList.add("recording");
    window.addEventListener("keydown", capture, true);
  });
  input.addEventListener("input", publish);
  input.addEventListener("blur", () => setTimeout(() => suggestions.replaceChildren(), 150));

  return h("div", { class: "hotkey-field" }, h("div", { class: "hotkey-row" }, input, record), suggestions);
}
