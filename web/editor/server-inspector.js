import { decorateProblems, field, numberInput, selectInput, textInput } from "./controls.js";
import { h } from "./dom.js";
import { session, store } from "./session.js";

const MAX_PORT = 65535;
const AUTOMATIC = "";

function virtualDisplayOptions(configuredId) {
  const found = session.schema.virtual_displays.map((display) => ({
    value: String(display.id),
    label: `Monitor ${display.id} (${display.name}, ${display.attached ? "attached" : "detached"})`,
  }));
  const missing = configuredId !== undefined && !found.some((option) => option.value === String(configuredId));
  return [
    { value: AUTOMATIC, label: "Automatic" },
    ...found,
    ...(missing ? [{ value: String(configuredId), label: `Monitor ${configuredId} (not found)` }] : []),
  ];
}

function formatList(names) {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

export function serverInspector() {
  const { server } = store.state.config;
  const edit = (label, key) => (value) =>
    store.apply(label, (draft) => (draft.config.server[key] = value), { coalesce: `server:${key}`, kind: "edit" });
  return h(
    "div",
    { class: "inspector-form" },
    h("h2", { class: "inspector-title" }, "Server"),
    field("Bind address", textInput({ value: server.bind, mono: true, onInput: edit("Change bind address", "bind") }), {
      name: "bind",
      hint: "0.0.0.0 listens on every network interface; 127.0.0.1 only this PC.",
    }),
    field("Port", numberInput({ value: server.port, min: 1, max: MAX_PORT, onInput: (v) => edit("Change port", "port")(v ?? 0) }), { name: "port" }),
    field(
      "Virtual display",
      selectInput({
        value: server.virtual_display === undefined ? AUTOMATIC : String(server.virtual_display),
        options: virtualDisplayOptions(server.virtual_display),
        onChange: (value) =>
          store.apply("Change virtual display", (draft) => {
            if (value === AUTOMATIC) delete draft.config.server.virtual_display;
            else draft.config.server.virtual_display = Number(value);
          }),
      }),
      { name: "virtual_display", hint: "Automatic prefers a virtual monitor that is not attached to the desktop right now." },
    ),
    h("p", { class: "notice" }, `Changes to ${formatList(session.schema.restart_required_fields)} apply after PocketDeck is restarted.`),
  );
}

export function showServerProblems(root) {
  decorateProblems(root, store.state.problems.filter((problem) => !problem.page));
}
