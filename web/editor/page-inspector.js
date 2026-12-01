import { decorateProblems, field, numberInput, selectInput, switchInput, switchRow, tabs, textInput } from "./controls.js";
import { h } from "./dom.js";
import { DEFAULT_BACK, enterFreeLayout, leaveFreeLayout, mirrorRect } from "./free-layout.js";
import { rectFields } from "./rect-fields.js";
import { session, store } from "./session.js";
import { findPage, isAutoId, allPageIds, renamePageId, slugify, uniqueId } from "./store.js";

const DEFAULT_MIRROR = { hide_on_pc: true, fps: 15, quality: 92 };
const DEFAULT_RENDER_SCALE = 2;
const SCALE_STEP = 0.1;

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

  const isMirror = Boolean(page.mirror);
  const typeTabs = tabs({
    value: isMirror ? "mirror" : "buttons",
    options: [
      { value: "buttons", label: "Buttons" },
      { value: "mirror", label: "Mirror" },
    ],
    onChange: (next) =>
      edit("Change page type", (target) => {
        if (next === "mirror") {
          target.mirror = { preset: session.schema.mirror.presets[0].id, ...DEFAULT_MIRROR };
          target.button = [];
        } else {
          delete target.mirror;
        }
      }),
  });

  const presetAspect = (target) => session.schema.mirror.presets.find((preset) => preset.id === target.mirror?.preset)?.aspect ?? session.schema.mirror.presets[0].aspect;
  const layoutTabs = tabs({
    value: page.free ? "free" : "grid",
    options: [
      { value: "grid", label: "Grid" },
      { value: "free", label: "Free-form" },
    ],
    onChange: (next) => edit("Change layout", (target) => (next === "free" ? enterFreeLayout(target, presetAspect(target)) : leaveFreeLayout(target))),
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
      ? freeFields(page, edit, presetAspect)
      : [h("div", { class: "field" }, h("span", { class: "label" }, "Type"), typeTabs), isMirror ? mirrorFields(page, edit) : grid, showBackSwitch(page, edit)]),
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

function freeFields(page, edit, presetAspect) {
  const bounds = { columns: page.columns, rows: page.rows };
  const setSize = (key, label) => (value) =>
    edit(label, (target) => (target[key] = Math.max(1, value ?? 1)), { coalesce: `page:${page.id}:${key}`, kind: "edit" });
  const mirrorOn = Boolean(page.mirror);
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
    switchRow(
      "Show mirror",
      switchInput({
        checked: mirrorOn,
        onChange: (on) =>
          edit("Toggle mirror", (target) => {
            if (!on) delete target.mirror;
            else {
              target.mirror = { preset: session.schema.mirror.presets[0].id, ...DEFAULT_MIRROR };
              target.mirror.rect = mirrorRect(presetAspect(target), target.columns, target.rows);
            }
          }),
      }),
      "Shows the live window, with your buttons placed around it.",
    ),
    ...(mirrorOn
      ? [
          rectFields("Mirror position and size (cells)", page.mirror.rect ?? mirrorRect(presetAspect(page), page.columns, page.rows), {
            ...bounds,
            name: "mirror",
            onChange: (rect) => edit("Move mirror", (target) => (target.mirror.rect = rect), { coalesce: `page:${page.id}:mirror-rect`, kind: "edit" }),
          }),
          mirrorFields(page, edit),
        ]
      : []),
  ];
}

function mirrorFields(page, edit) {
  const { ranges, presets } = session.schema.mirror;
  const mirror = page.mirror;
  const setMirror = (label, key, coalesce = true) => (value) =>
    edit(label, (target) => (target.mirror[key] = value), coalesce ? { coalesce: `mirror:${page.id}:${key}`, kind: "edit" } : undefined);

  const slider = (label, key, [min, max], name) => {
    const readout = h("span", { class: "mono slider-value" }, String(mirror[key]));
    const input = h("input", {
      class: "slider",
      type: "range",
      min,
      max,
      step: 1,
      value: mirror[key],
      onInput: (event) => (readout.textContent = event.target.value),
      onChange: (event) => setMirror(`Change ${label.toLowerCase()}`, key, false)(Number(event.target.value)),
    });
    return field(label, h("div", { class: "slider-row" }, input, readout), { name });
  };

  const scaleOn = mirror.render_scale !== undefined;
  return h(
    "div",
    { class: "mirror-fields" },
    field(
      "Preset",
      selectInput({
        value: mirror.preset,
        options: presets.map((preset) => ({ value: preset.id, label: preset.label })),
        onChange: setMirror("Change preset", "preset", false),
      }),
      { name: "preset" },
    ),
    switchRow("Hide window on PC", switchInput({ checked: mirror.hide_on_pc, onChange: setMirror("Toggle hide on PC", "hide_on_pc", false) })),
    slider("Frames per second", "fps", ranges.fps, "fps"),
    slider("JPEG quality", "quality", ranges.quality, "quality"),
    switchRow(
      "Custom render scale",
      switchInput({
        checked: scaleOn,
        onChange: (on) => edit("Toggle render scale", (target) => (on ? (target.mirror.render_scale = DEFAULT_RENDER_SCALE) : delete target.mirror.render_scale)),
      }),
      "Off uses the window's own size.",
    ),
    scaleOn
      ? field(
          "Render scale",
          numberInput({
            value: mirror.render_scale,
            min: ranges.render_scale[0],
            max: ranges.render_scale[1],
            step: SCALE_STEP,
            onInput: (value) => value !== undefined && setMirror("Change render scale", "render_scale")(value),
          }),
          { name: "render_scale" },
        )
      : null,
  );
}

export function showPageProblems(root, pageId) {
  const problems = store.state.problems.filter((problem) => problem.page === pageId && !problem.button);
  decorateProblems(root, problems);
}
