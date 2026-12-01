export const HISTORY_LIMIT = 100;
export const COALESCE_WINDOW_MS = 1000;

export function canonicalJson(value) {
  return JSON.stringify(value, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : v,
  );
}

export function createHistory({ limit = HISTORY_LIMIT, coalesceMs = COALESCE_WINDOW_MS, now = () => Date.now() } = {}) {
  let undoStack = [];
  let redoStack = [];
  let last = { key: null, time: 0 };

  return {
    /** Records the snapshot taken before a change; edits sharing a key within the window collapse into one step. */
    record(label, before, coalesceKey = null) {
      const time = now();
      const merge = coalesceKey !== null && last.key === coalesceKey && time - last.time < coalesceMs && undoStack.length > 0;
      last = { key: coalesceKey, time };
      redoStack = [];
      if (merge) return;
      undoStack.push({ label, snapshot: before });
      if (undoStack.length > limit) undoStack.shift();
    },
    undo(current) {
      const entry = undoStack.pop();
      if (!entry) return null;
      redoStack.push({ label: entry.label, snapshot: current });
      last = { key: null, time: 0 };
      return entry.snapshot;
    },
    redo(current) {
      const entry = redoStack.pop();
      if (!entry) return null;
      undoStack.push({ label: entry.label, snapshot: current });
      last = { key: null, time: 0 };
      return entry.snapshot;
    },
    clear() {
      undoStack = [];
      redoStack = [];
      last = { key: null, time: 0 };
    },
    get canUndo() {
      return undoStack.length > 0;
    },
    get canRedo() {
      return redoStack.length > 0;
    },
    get undoLabel() {
      return undoStack.at(-1)?.label ?? null;
    },
    get redoLabel() {
      return redoStack.at(-1)?.label ?? null;
    },
  };
}
