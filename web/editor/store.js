import { canonicalJson, createHistory } from "./history.js";

export function findPage(config, pageId) {
  return config.page.find((page) => page.id === pageId) ?? null;
}

export function findButton(config, pageId, buttonId) {
  return findPage(config, pageId)?.button.find((button) => button.id === buttonId) ?? null;
}

export function slugify(text, fallback) {
  const slug = text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return slug || fallback;
}

export function uniqueId(base, taken) {
  if (!taken.has(base)) return base;
  let n = 2;
  while (taken.has(`${base}_${n}`)) n++;
  return `${base}_${n}`;
}

export function isAutoId(id, text, fallback) {
  const base = slugify(text, fallback);
  return id === base || new RegExp(`^${base}_\\d+$`).test(id);
}

export const allPageIds = (config) => new Set(config.page.map((page) => page.id));

export const allButtonIds = (config) => new Set(config.page.flatMap((page) => page.button.map((button) => button.id)));

export function renamePageId(config, oldId, newId) {
  for (const page of config.page) {
    if (page.id === oldId) page.id = newId;
    for (const button of page.button) {
      if (button.open_page === oldId) button.open_page = newId;
    }
  }
}

export function normalizeConfig(config) {
  config.server ??= { bind: "0.0.0.0", port: 8787 };
  config.page ??= [];
  for (const page of config.page) {
    page.title ??= "";
    page.button ??= [];
    for (const button of page.button) {
      button.label ??= "";
      button.actions ??= [];
    }
  }
  return config;
}

const NO_SELECTION = { page: null, button: null, server: false };

function validSelection(config, selection) {
  const page = findPage(config, selection.page);
  if (selection.server) return { ...NO_SELECTION, server: true };
  if (!page) return { ...NO_SELECTION, page: config.page[0]?.id ?? null };
  return { page: page.id, button: findButton(config, page.id, selection.button)?.id ?? null, server: false };
}

export function createStore() {
  const history = createHistory();
  const listeners = new Set();
  let state = { config: { server: {}, page: [] }, selection: NO_SELECTION, revision: "", problems: [] };
  let saved = { config: state.config, json: canonicalJson(state.config) };

  const emit = (kind) => listeners.forEach((listener) => listener({ kind }));
  const snapshot = () => structuredClone({ config: state.config, selection: state.selection });
  const restore = (shot) => {
    state = { ...state, config: shot.config, selection: validSelection(shot.config, shot.selection) };
  };

  return {
    get state() {
      return state;
    },
    history,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    isDirty: () => canonicalJson(state.config) !== saved.json,
    savedConfig: () => structuredClone(saved.config),

    load(config, revision) {
      normalizeConfig(config);
      state = { config, selection: validSelection(config, NO_SELECTION), revision, problems: [] };
      saved = { config: structuredClone(config), json: canonicalJson(config) };
      history.clear();
      emit("structure");
    },

    /** `kind: "edit"` keeps the inspector as it is, so typing never loses focus. */
    apply(label, mutate, { coalesce = null, kind = "structure" } = {}) {
      const before = snapshot();
      const draft = structuredClone(before);
      mutate(draft);
      if (canonicalJson(draft) === canonicalJson(before)) return;
      history.record(label, before, coalesce);
      restore(draft);
      emit(kind);
    },

    select(selection) {
      state = { ...state, selection: validSelection(state.config, { ...NO_SELECTION, ...selection }) };
      emit("selection");
    },

    undo() {
      const shot = history.undo(snapshot());
      if (!shot) return;
      restore(shot);
      emit("history");
    },

    redo() {
      const shot = history.redo(snapshot());
      if (!shot) return;
      restore(shot);
      emit("history");
    },

    markSaved(revision) {
      saved = { config: structuredClone(state.config), json: canonicalJson(state.config) };
      state = { ...state, revision };
      emit("saved");
    },

    setProblems(problems) {
      state = { ...state, problems };
      emit("problems");
    },
  };
}
