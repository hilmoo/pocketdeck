import assert from "node:assert/strict";
import test from "node:test";

import { canonicalJson, createHistory } from "./history.js";

test("undo and redo walk the recorded snapshots", () => {
  const history = createHistory();
  history.record("one", "s0");
  history.record("two", "s1");
  assert.equal(history.undoLabel, "two");
  assert.equal(history.undo("s2"), "s1");
  assert.equal(history.redoLabel, "two");
  assert.equal(history.undo("s1"), "s0");
  assert.equal(history.undo("s0"), null);
  assert.equal(history.redo("s0"), "s1");
  assert.equal(history.redo("s1"), "s2");
  assert.equal(history.redo("s2"), null);
});

test("a new change clears the redo stack", () => {
  const history = createHistory();
  history.record("one", "s0");
  history.undo("s1");
  assert.equal(history.canRedo, true);
  history.record("two", "s0");
  assert.equal(history.canRedo, false);
});

test("edits with the same key inside the window are one step", () => {
  let time = 0;
  const history = createHistory({ coalesceMs: 1000, now: () => time });
  history.record("type", "a", "label");
  time = 400;
  history.record("type", "ab", "label");
  time = 900;
  history.record("type", "abc", "label");
  assert.equal(history.undo("abcd"), "a");
  assert.equal(history.canUndo, false);
});

test("edits stay separate after the window, or with another key, or without a key", () => {
  let time = 0;
  const history = createHistory({ coalesceMs: 1000, now: () => time });
  history.record("type", "a", "label");
  time = 2000;
  history.record("type", "b", "label");
  history.record("type", "c", "other");
  history.record("click", "d");
  history.record("click", "e");
  let steps = 0;
  while (history.undo("x")) steps++;
  assert.equal(steps, 5);
});

test("history is capped", () => {
  const history = createHistory({ limit: 3 });
  for (let i = 0; i < 10; i++) history.record(`step ${i}`, i);
  let oldest = null;
  for (let snapshot = history.undo("x"); snapshot !== null; snapshot = history.undo("x")) oldest = snapshot;
  assert.equal(oldest, 7);
});

test("clear forgets everything", () => {
  const history = createHistory();
  history.record("one", "s0");
  history.undo("s1");
  history.clear();
  assert.equal(history.canUndo, false);
  assert.equal(history.canRedo, false);
});

test("canonical json ignores key order, so undoing back to the saved state is clean", () => {
  assert.equal(canonicalJson({ a: 1, b: { d: 1, c: 2 } }), canonicalJson({ b: { c: 2, d: 1 }, a: 1 }));
  assert.notEqual(canonicalJson({ a: [1, 2] }), canonicalJson({ a: [2, 1] }));
});
