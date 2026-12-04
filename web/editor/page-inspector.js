import { decorateProblems, field, numberInput, switchInput, switchRow, tabs, textInput } from "./controls.js";
import { h } from "./dom.js";
import { DEFAULT_BACK, enterFreeLayout, leaveFreeLayout } from "./free-layout.js";
import { rectFields } from "./rect-fields.js";
import { store } from "./session.js";
import { findPage, isAutoId, allPageIds, renamePageId, slugify, uniqueId } from "./store.js";

export function pageInspector(pageId) {
  const ctx = { pageId };
  const page = findPage(store.state.config, pageId);
  const edit = (label, mutate, options) => store.apply(label, (draft) => mutate(findPage(draft.config, ctx.pageId), draft), options);
  const editField = (key, label) => (value) =>
    edit(label, (target) => (value === undefined || value === "" ? delete target[key] : (target[key] = value)), {
      coalesce: `page:${pageId}:${key}`,
      kind: "edit",
    });

  const idInput = textInput({ value: page.id, mono: true, onInput: (value) => rename(value) });
  function rename(value) {
    store.apply(
      "Rename page id",
      (draft) => {
        renamePageId(draft.config, ctx.pageId, value);
        draft.selection.page = value;
      },
      { coalesce: `page-id:${pageId}`, kind: "edit" },
    );
    ctx.pageId = value;
  }

  const titleInput = textInput({
    value: page.title,
    placeholder: "Title",
    onInput: (value) => {
      const current = findPage(store.state.config, ctx.pageId);
      const taken = allPageIds(store.state.config);
      taken.delete(current.id);
      const nextId = isAutoId(current.id, current.title, "page") ? uniqueId(slugify(value, "page"), taken) : current.id;
      store.apply(
        "Edit page title",
        (draft) => {
          findPage(draft.config, ctx.pageId).title = value;
          if (nextId !== current.id) {
            renamePageId(draft.config, ctx.pageId, nextId);
            draft.selection.page = nextId;
          }
        },
        { coalesce: `page-title:${pageId}`, kind: "edit" },
      );
      ctx.pageId = nextId;
      idInput.value = nextId;
    },
  });

  const layoutTabs = tabs({
    value: page.free ? "free" : "grid",
    options: [
      { value: "grid", label: "Grid" },
      { value: "free", label: "Free-form" },
    ],
    onChange: (next) => edit("Change layout", (target) => (next === "free" ? enterFreeLayout(target) : leaveFreeLayout(target))),
  });

  const grid = h(
    "div",
    { class: "grid-fields" },
    field("Columns", numberInput({ value: page.columns, min: 1, onInput: (v) => editField("columns", "Change columns")(v ?? 1) }), { name: "columns" }),
    field("Rows", numberInput({ value: page.rows, min: 1, placeholder: "Auto", onInput: editField("rows", "Change rows") }), { name: "rows" }),
    field("Portrait columns", numberInput({ value: page.portrait_columns, min: 1, placeholder: "Auto", onInput: editField("portrait_columns", "Change portrait columns") }), { name: "portrait_columns" }),
    field("Portrait rows", numberInput({ value: page.portrait_rows, min: 1, placeholder: "Auto", onInput: editField("portrait_rows", "Change portrait rows") }), { name: "portrait_rows" }),
  );

  return h(
    "div",
    { class: "inspector-form" },
    h("h2", { class: "inspector-title" }, "Page"),
    field("Title", titleInput, { name: "title" }),
    h("div", { class: "field" }, h("span", { class: "label" }, "Layout"), layoutTabs),
    ...(page.free
      ? freeFields(page, edit)
      : [grid, showBackSwitch(page, edit)]),
    switchRow(
      "Hidden from tabs",
      switchInput({ checked: page.hidden, onChange: (on) => edit("Toggle hidden", (target) => (on ? (target.hidden = true) : delete target.hidden)) }),
      "Hidden pages are reached through a button that opens them.",
    ),
    h("details", { class: "advanced" }, h("summary", {}, "Advanced"), field("Page id", idInput, { name: "id", hint: "Buttons that open this page follow a rename." })),
  );
}

function showBackSwitch(page, edit) {
  return switchRow(
    "Show back button",
    switchInput({ checked: page.show_back !== false, onChange: (on) => edit("Toggle back button", (target) => (on ? delete target.show_back : (target.show_back = false))) }),
    "Only appears when the page is opened from a folder button, never on the home page.",
  );
}

function freeFields(page, edit) {
  const bounds = { columns: page.columns, rows: page.rows };
  const setSize = (key, label) => (value) =>
    edit(label, (target) => (target[key] = Math.max(1, value ?? 1)), { coalesce: `page:${page.id}:${key}`, kind: "edit" });
  return [
    h(
      "div",
      { class: "grid-fields" },
      field("Columns", numberInput({ value: page.columns, min: 1, onInput: setSize("columns", "Change columns") }), { name: "columns" }),
      field("Rows", numberInput({ value: page.rows, min: 1, onInput: setSize("rows", "Change rows") }), { name: "rows" }),
    ),
    showBackSwitch(page, edit),
    ...(page.show_back === false
      ? []
      : [
          rectFields("Back button (cells)", page.back ?? { ...DEFAULT_BACK, w: Math.min(DEFAULT_BACK.w, page.columns) }, {
            ...bounds,
            name: "back",
            onChange: (rect) => edit("Move back button", (target) => (target.back = rect), { coalesce: `page:${page.id}:back`, kind: "edit" }),
          }),
          switchRow(
            "Show “Back” text",
            switchInput({ checked: page.back_label !== false, onChange: (on) => edit("Toggle back text", (target) => (on ? delete target.back_label : (target.back_label = false))) }),
            "Off shows only the arrow.",
          ),
        ]),
  ];
}

export function showPageProblems(root, pageId) {
  const problems = store.state.problems.filter((problem) => problem.page === pageId && !problem.button);
  decorateProblems(root, problems);
}
