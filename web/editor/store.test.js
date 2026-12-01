import assert from "node:assert/strict";
import test from "node:test";

import { createStore, isAutoId, renamePageId, slugify, uniqueId } from "./store.js";

const sample = () => ({
  server: { bind: "0.0.0.0", port: 8787 },
  page: [
    { id: "main", title: "Main", columns: 4, button: [{ id: "folder", label: "F", open_page: "sub", actions: [] }] },
    { id: "sub", title: "Sub", columns: 4, button: [] },
  ],
});

test("ids come from labels and stay unique", () => {
  assert.equal(slugify("Play/Pause", "button"), "play_pause");
  assert.equal(slugify("🔇", "button"), "button");
  assert.equal(uniqueId("mute", new Set(["mute", "mute_2"])), "mute_3");
  assert.equal(isAutoId("play_pause", "Play/Pause", "button"), true);
  assert.equal(isAutoId("play_pause_2", "Play/Pause", "button"), true);
  assert.equal(isAutoId("custom", "Play/Pause", "button"), false);
});

test("renaming a page rewrites open_page references", () => {
  const config = sample();
  renamePageId(config, "sub", "tools");
  assert.equal(config.page[1].id, "tools");
  assert.equal(config.page[0].button[0].open_page, "tools");
});

test("undo restores the config and the selection together", () => {
  const store = createStore();
  store.load(sample(), "r1");
  store.select({ page: "sub" });
  store.apply("Rename", (draft) => {
    draft.config.page[1].title = "Tools";
    draft.selection = { page: "sub", button: null, server: false };
  });
  store.select({ page: "main" });
  store.undo();
  assert.equal(store.state.config.page[1].title, "Sub");
  assert.equal(store.state.selection.page, "sub");
  store.redo();
  assert.equal(store.state.config.page[1].title, "Tools");
});

test("dirty state follows the saved snapshot, not the history", () => {
  const store = createStore();
  store.load(sample(), "r1");
  assert.equal(store.isDirty(), false);
  store.apply("Edit", (draft) => (draft.config.page[0].columns = 5));
  assert.equal(store.isDirty(), true);
  store.markSaved("r2");
  assert.equal(store.isDirty(), false);
  store.undo();
  assert.equal(store.isDirty(), true);
  store.redo();
  assert.equal(store.isDirty(), false);
});

test("no-op edits are not recorded", () => {
  const store = createStore();
  store.load(sample(), "r1");
  store.apply("Nothing", () => {});
  assert.equal(store.history.canUndo, false);
});

test("loading from disk clears history", () => {
  const store = createStore();
  store.load(sample(), "r1");
  store.apply("Edit", (draft) => (draft.config.page[0].columns = 5));
  store.load(sample(), "r2");
  assert.equal(store.history.canUndo, false);
});

test("selection falls back when the selected page disappears", () => {
  const store = createStore();
  store.load(sample(), "r1");
  store.select({ page: "sub" });
  store.apply("Delete page", (draft) => draft.config.page.pop());
  assert.equal(store.state.selection.page, "main");
});
