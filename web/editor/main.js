import { icon } from "/design-system/icon.js";
import { newAction } from "./action-list.js";
import { api, ApiError } from "./api.js";
import { buttonInspector, showButtonProblems } from "./button-inspector.js";
import { iconButton } from "./controls.js";
import { askDialog } from "./dialogs.js";
import { h } from "./dom.js";
import { pageInspector, showPageProblems } from "./page-inspector.js";
import { renderCanvas, reorderButtons } from "./page-canvas.js";
import { renderPagesPanel } from "./pages-panel.js";
import { serverInspector, showServerProblems } from "./server-inspector.js";
import { session, store } from "./session.js";
import { newButtonRect } from "./free-layout.js";
import { allButtonIds, findButton, findPage, uniqueId } from "./store.js";

const VALIDATE_DELAY_MS = 300;
const el = (id) => document.getElementById(id);
const elements = {
  history: el("history"),
  status: el("status"),
  discard: el("discard"),
  save: el("save"),
  pages: el("pages"),
  canvas: el("canvas"),
  inspector: el("inspector"),
};

let saving = false;
let validateTimer = null;
let validateRun = 0;

function isTextEntry(target) {
  return target instanceof HTMLElement && target.matches("input:not([type=checkbox]):not([type=range]), textarea, select");
}

function addButton() {
  const { selection } = store.state;
  store.apply("Add button", (draft) => {
    const page = findPage(draft.config, selection.page);
    const id = uniqueId("new_button", allButtonIds(draft.config));
    const button = { id, label: "New button", actions: [newAction()] };
    if (page.free) button.rect = newButtonRect(page);
    page.button.push(button);
    draft.selection = { page: page.id, button: id, server: false };
  });
}

function deleteSelectedButton() {
  const { selection, config } = store.state;
  const button = selection.button && findButton(config, selection.page, selection.button);
  if (!button) return;
  const name = button.label || button.id;
  store.apply(`Delete button “${name}”`, (draft) => {
    const page = findPage(draft.config, selection.page);
    page.button = page.button.filter((b) => b.id !== selection.button);
    draft.selection.button = null;
  });
  session.toast({ level: "info", msg: `Deleted “${name}”. Press Ctrl+Z to undo.` });
}

function renderHeader() {
  const { history } = store;
  const { problems } = store.state;
  const dirty = store.isDirty();
  elements.history.replaceChildren(
    iconButton("undo-2", {
      title: history.canUndo ? `Undo: ${history.undoLabel}` : "Nothing to undo",
      disabled: !history.canUndo,
      onClick: () => store.undo(),
    }),
    iconButton("redo-2", {
      title: history.canRedo ? `Redo: ${history.redoLabel}` : "Nothing to redo",
      disabled: !history.canRedo,
      onClick: () => store.redo(),
    }),
  );
  const status = elements.status;
  status.replaceChildren();
  if (problems.length) {
    status.className = "badge destructive status-badge";
    status.append(icon("triangle-alert", { size: 12 }), `${problems.length} problem${problems.length === 1 ? "" : "s"}`);
    status.title = "Jump to the first problem";
  } else {
    status.className = `badge ${dirty ? "secondary" : "outline"} status-badge`;
    status.append(h("span", { class: `dot${dirty ? " dirty" : ""}` }), dirty ? "Unsaved" : "Saved");
    status.title = "";
  }
  elements.discard.disabled = !dirty || saving;
  elements.save.disabled = !dirty || problems.length > 0 || saving;
  elements.save.replaceChildren(icon("save", { size: 16 }), "Save ", h("span", { class: "kbd" }, "Ctrl S"));
}

function renderInspector() {
  const { selection } = store.state;
  let root;
  if (selection.server) root = serverInspector();
  else if (selection.button) root = buttonInspector(selection.page, selection.button);
  else if (selection.page) root = pageInspector(selection.page);
  else root = h("p", { class: "hint" }, "Nothing selected.");
  elements.inspector.replaceChildren(root);
  decorateInspector();
}

function decorateInspector() {
  const { selection } = store.state;
  const root = elements.inspector.firstElementChild;
  if (!root) return;
  if (selection.server) showServerProblems(root);
  else if (selection.button) showButtonProblems(root, selection.page, selection.button);
  else if (selection.page) showPageProblems(root, selection.page);
}

function renderPanels() {
  renderPagesPanel(elements.pages);
  renderCanvas(elements.canvas, {
    onAddButton: addButton,
    onReorder: (from, to) => reorderButtons(store.state.selection.page, from, to),
  });
  renderHeader();
}

function scheduleValidation() {
  clearTimeout(validateTimer);
  validateTimer = setTimeout(async () => {
    const run = ++validateRun;
    try {
      const { problems } = await api.validate(store.state.config);
      if (run === validateRun) store.setProblems(problems);
    } catch {
      // The server being unreachable is reported when saving.
    }
  }, VALIDATE_DELAY_MS);
}

store.subscribe(({ kind }) => {
  if (kind === "problems") {
    renderPanels();
    decorateInspector();
    return;
  }
  renderPanels();
  if (kind !== "edit" && kind !== "saved") renderInspector();
  if (kind === "edit" || kind === "structure" || kind === "history") scheduleValidation();
});

async function save({ overwrite = false } = {}) {
  if (saving || !store.isDirty() || store.state.problems.length) return;
  saving = true;
  renderHeader();
  try {
    let revision = store.state.revision;
    if (overwrite) revision = (await api.getConfig()).revision;
    const saved = await api.saveConfig(store.state.config, revision);
    store.markSaved(saved.revision);
    session.toast({ level: "info", msg: "Saved. Phones update automatically." });
  } catch (err) {
    await handleSaveError(err);
  } finally {
    saving = false;
    renderHeader();
  }
}

async function handleSaveError(err) {
  if (err instanceof ApiError && err.status === 409) {
    const choice = await askDialog({
      title: "The config file changed on disk",
      body: "It was edited outside this editor since you opened it. Reload to see the file as it is now (your unsaved changes are lost), or overwrite it with what you have here.",
      choices: [
        { label: "Cancel", value: null },
        { label: "Reload from disk", value: "reload" },
        { label: "Overwrite", value: "overwrite", variant: "destructive" },
      ],
    });
    if (choice === "reload") await reloadFromDisk();
    if (choice === "overwrite") {
      saving = false;
      await save({ overwrite: true });
    }
  } else if (err instanceof ApiError && err.status === 422 && err.body?.problems) {
    store.setProblems(err.body.problems);
    session.toast({ level: "error", msg: "Fix the highlighted problems before saving." });
  } else {
    session.toast({ level: "error", msg: err.message });
  }
}

async function reloadFromDisk() {
  const { config, revision } = await api.getConfig();
  store.load(config, revision);
  scheduleValidation();
}

function discard() {
  store.apply("Discard changes", (draft) => {
    draft.config = store.savedConfig();
  });
}

function jumpToFirstProblem() {
  const [problem] = store.state.problems;
  if (!problem) return;
  store.select(problem.page ? { page: problem.page, button: problem.button } : { server: true });
  session.toast({ level: "error", msg: problem.message });
}

async function checkDiskRevision() {
  try {
    const { config, revision } = await api.getConfig();
    if (revision === store.state.revision) return;
    if (store.isDirty()) {
      session.toast({ level: "info", msg: "The config file changed on disk. Saving will ask how to resolve it." });
    } else {
      store.load(config, revision);
      scheduleValidation();
      session.toast({ level: "info", msg: "Reloaded the config file from disk." });
    }
  } catch {
    // Offline checks are not worth interrupting the user for.
  }
}

function bindShortcuts() {
  elements.save.addEventListener("click", () => save());
  elements.discard.addEventListener("click", discard);
  elements.status.addEventListener("click", jumpToFirstProblem);
  window.addEventListener("keydown", (event) => {
    const mod = event.ctrlKey || event.metaKey;
    if (!mod) {
      if (event.key === "Delete" && !isTextEntry(event.target) && !document.querySelector("dialog[open]")) deleteSelectedButton();
      return;
    }
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      save();
    } else if (!isTextEntry(event.target) && (key === "z" || key === "y")) {
      event.preventDefault();
      if (key === "y" || event.shiftKey) store.redo();
      else store.undo();
    }
  });
  window.addEventListener("beforeunload", (event) => {
    if (store.isDirty()) event.preventDefault();
  });
  window.addEventListener("focus", checkDiskRevision);
}

async function boot() {
  if (!api.hasToken) {
    elements.inspector.replaceChildren(h("p", { class: "notice" }, "Open settings from the PocketDeck tray icon; this page needs its one-time link."));
    return;
  }
  try {
    const [schema, loaded] = await Promise.all([api.getSchema(), api.getConfig()]);
    session.schema = schema;
    bindShortcuts();
    store.load(loaded.config, loaded.revision);
    scheduleValidation();
  } catch (err) {
    elements.inspector.replaceChildren(h("p", { class: "notice" }, `Could not load the settings: ${err.message}`));
  }
}

boot();
