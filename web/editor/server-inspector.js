import { decorateProblems, field, numberInput, textInput } from "./controls.js";
import { h } from "./dom.js";
import { session, store } from "./session.js";

const MAX_PORT = 65535;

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
    h(
      "p",
      { class: "notice" },
      `Changes to ${session.schema.restart_required_fields.join(" and ")} apply after PocketDeck is restarted.`,
    ),
  );
}

export function showServerProblems(root) {
  decorateProblems(root, store.state.problems.filter((problem) => !problem.page));
}
