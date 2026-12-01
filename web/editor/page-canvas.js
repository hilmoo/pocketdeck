import buttonWidget from "/widgets/button.js";
import clockWidget from "/widgets/clock.js";
import dateWidget from "/widgets/date.js";
import { icon } from "/design-system/icon.js";
import { tabs } from "./controls.js";
import { h } from "./dom.js";
import { session, store } from "./session.js";
import { moveItem, makeSortable } from "./sortable.js";
import { clampRect, DEFAULT_BACK } from "./free-layout.js";
import { findButton, findPage } from "./store.js";

const DEFAULT_PORTRAIT_COLUMNS = 3;
const HEX_COLOR = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i;
const previewApi = { send() {}, on() {}, openPage() {}, isConnected: () => false };
const FRAME_ASPECT = { landscape: 20 / 9, portrait: 9 / 20 };

const previewWidgets = new Map([buttonWidget, clockWidget, dateWidget].map((widget) => [widget.type, widget]));
const previewCleanups = [];

let orientation = "landscape";

function renderPreview(cell, button) {
  const config = previewConfig(button);
  const cleanup = (previewWidgets.get(config.widget) ?? buttonWidget).render(cell, config, previewApi);
  if (cleanup) previewCleanups.push(cleanup);
}

function previewConfig(button) {
  return {
    widget: button.widget ?? "button",
    format: button.format,
    font_scale: button.font_scale,
    id: button.id,
    label: button.label,
    icon: button.icon,
    color: HEX_COLOR.test(button.color ?? "") ? button.color : undefined,
    opens_page: button.open_page,
    stateful: Boolean(button.state),
  };
}

function layoutOf(page, cellCount) {
  const portrait = orientation === "portrait";
  const columns = Math.max(1, portrait ? (page.portrait_columns ?? Math.min(page.columns, DEFAULT_PORTRAIT_COLUMNS)) : page.columns);
  const configuredRows = portrait ? page.portrait_rows : page.rows;
  const rows = Math.max(configuredRows ?? 1, Math.ceil(cellCount / columns));
  return { columns, rows };
}

export function renderCanvas(root, { onAddButton, onReorder }) {
  previewCleanups.splice(0).forEach((cleanup) => cleanup());
  const { config, selection } = store.state;
  const page = selection.server ? null : findPage(config, selection.page);
  if (!page) {
    root.replaceChildren(h("div", { class: "canvas-empty" }, icon("server", { size: 28 }), h("p", {}, "Server settings have no preview.")));
    return;
  }
  const { columns, rows } = page.free ? { columns: page.columns, rows: page.rows } : layoutOf(page, page.mirror ? 0 : page.button.length + 1);
  const toolbar = h(
    "div",
    { class: "canvas-toolbar" },
    h("div", { class: "crumbs" }, h("strong", {}, page.title || page.id), h("span", { class: "hint mono" }, page.free ? `free ${columns}×${rows}` : page.mirror ? "mirror" : `${columns}×${rows}`)),
    page.free
      ? h("button", { type: "button", class: "btn outline sm", onClick: onAddButton }, icon("plus", { size: 16 }), "Add button")
      : null,
    tabs({
      value: orientation,
      options: [
        { value: "landscape", label: "Landscape" },
        { value: "portrait", label: "Portrait" },
      ],
      onChange: (next) => {
        orientation = next;
        renderCanvas(root, { onAddButton, onReorder });
      },
    }),
  );
  const frame = h("div", {
    class: "phone-frame",
    dataset: { theme: "dark" },
    style: `--ratio:${FRAME_ASPECT[orientation]}`,
  });
  const body = page.free ? freeSurface(page, columns, rows, root) : page.mirror ? mirrorPlaceholder(page) : buttonGrid(page, columns, rows, onAddButton, onReorder);
  frame.append(...(page.hidden && !page.free ? [navPreview(page), body] : [body]));
  root.replaceChildren(toolbar, h("div", { class: "canvas-stage" }, frame));
}

function mirrorPlaceholder(page) {
  const preset = session.schema.mirror.presets.find((p) => p.id === page.mirror.preset);
  const generic = [icon("cast", { size: 28 }), h("strong", {}, preset?.label ?? page.mirror.preset), h("span", { class: "hint" }, `${page.mirror.fps} fps · quality ${page.mirror.quality}`)];
  return h(
    "div",
    { class: "mirror-preview" },
    h("div", { class: `mirror-card${page.mirror.preset === "metrolist" ? " mocked" : ""}`, style: `--aspect:${preset?.aspect ?? 16 / 9}` }, ...(page.mirror.preset === "metrolist" ? [h("img", { class: "mirror-sample", src: "/editor/presets/metrolist.png", alt: "" })] : generic)),
  );
}

function navPreview(page) {
  return h("div", { class: "nav-preview" }, icon("chevron-left", { size: 16 }), "Back", h("strong", {}, page.title || page.id));
}

function buttonGrid(page, columns, rows, onAddButton, onReorder) {
  const { selection } = store.state;
  const grid = h("div", { class: "deck-grid", style: `grid-template-columns:repeat(${columns},1fr);grid-template-rows:repeat(${rows},1fr)` });
  for (const button of page.button) {
    const cell = h("div", {
      class: `cell${selection.button === button.id ? " selected" : ""}`,
      dataset: { buttonId: button.id },
      onClick: () => store.select({ page: page.id, button: button.id }),
    });
    renderPreview(cell, button);
    grid.append(cell);
  }
  grid.append(
    h(
      "button",
      { type: "button", class: "cell add-cell", title: "Add button", "aria-label": "Add button", onClick: onAddButton },
      icon("plus", { size: 24 }),
    ),
  );
  for (let filler = page.button.length + 1; filler < columns * rows; filler++) grid.append(h("div", { class: "cell empty" }));
  makeSortable(grid, { itemSelector: ".cell[data-button-id]", onReorder });
  return grid;
}

function backPreview(showLabel) {
  return h("div", { class: "tile back" }, icon("chevron-left", { size: 24 }), showLabel ? h("span", { class: "label" }, "Back") : null);
}

function freeSurface(page, columns, rows) {
  const { selection } = store.state;
  const surface = h("div", { class: "free-grid", style: `--cols:${columns};--rows:${rows};grid-template-columns:repeat(${columns},1fr);grid-template-rows:repeat(${rows},1fr)` });
  const widgets = [];
  if (page.show_back !== false) {
    widgets.push({ key: "back", label: "Move back button", rect: page.back ?? { ...DEFAULT_BACK, w: Math.min(DEFAULT_BACK.w, columns) }, content: backPreview(page.back_label !== false), selected: false });
  }
  if (page.mirror?.rect) {
    widgets.push({ key: "mirror", label: "Move mirror", rect: page.mirror.rect, content: mirrorPlaceholder(page), selected: false });
  }
  for (const button of page.button) {
    if (!button.rect) continue;
    const cell = h("div", { class: "cell" });
    renderPreview(cell, button);
    widgets.push({ key: `button:${button.id}`, label: `Move ${button.label || button.id}`, rect: button.rect, content: cell, selected: selection.button === button.id });
  }
  for (const widget of widgets) surface.append(freeItem(page, widget, surface, columns, rows));
  return surface;
}

function writeRect(draft, pageId, key, rect) {
  const page = findPage(draft.config, pageId);
  if (key === "back") page.back = rect;
  else if (key === "mirror") page.mirror.rect = rect;
  else {
    const id = key.slice("button:".length);
    findButton(draft.config, pageId, id).rect = rect;
    draft.selection = { page: pageId, button: id, server: false };
  }
}

function placeItem(item, rect) {
  item.style.gridColumn = `${rect.x + 1} / span ${rect.w}`;
  item.style.gridRow = `${rect.y + 1} / span ${rect.h}`;
}

function freeItem(page, widget, surface, columns, rows) {
  const item = h("div", { class: `free-item${widget.selected ? " selected" : ""}`, title: widget.label }, widget.content);
  const handle = h("span", { class: "free-handle", title: "Drag to resize" }, icon("move-diagonal-2", { size: 12 }));
  item.append(handle);
  placeItem(item, widget.rect);

  const startDrag = (event, resize) => {
    event.preventDefault();
    event.stopPropagation();
    const box = surface.getBoundingClientRect();
    const cell = { w: box.width / columns, h: box.height / rows };
    const origin = { x: event.clientX, y: event.clientY };
    let current = widget.rect;
    item.setPointerCapture(event.pointerId);
    const onMove = (move) => {
      const dx = Math.round((move.clientX - origin.x) / cell.w);
      const dy = Math.round((move.clientY - origin.y) / cell.h);
      const { x, y, w, h } = widget.rect;
      current = resize
        ? { x, y, w: Math.min(Math.max(1, w + dx), columns - x), h: Math.min(Math.max(1, h + dy), rows - y) }
        : clampRect({ x: x + dx, y: y + dy, w, h }, columns, rows);
      placeItem(item, current);
    };
    const onUp = () => {
      item.removeEventListener("pointermove", onMove);
      item.removeEventListener("pointerup", onUp);
      item.removeEventListener("pointercancel", onUp);
      const moved = JSON.stringify(current) !== JSON.stringify(widget.rect);
      if (moved) store.apply(resize ? "Resize widget" : "Move widget", (draft) => writeRect(draft, page.id, widget.key, current));
      else if (widget.key.startsWith("button:")) store.select({ page: page.id, button: widget.key.slice("button:".length) });
      else store.select({ page: page.id });
    };
    item.addEventListener("pointermove", onMove);
    item.addEventListener("pointerup", onUp);
    item.addEventListener("pointercancel", onUp);
  };
  item.addEventListener("pointerdown", (event) => startDrag(event, false));
  handle.addEventListener("pointerdown", (event) => startDrag(event, true));
  return item;
}

export function reorderButtons(pageId, from, to) {
  store.apply("Reorder buttons", (draft) => moveItem(findPage(draft.config, pageId).button, from, to));
}
