import { icon } from "/design-system/icon.js";
import { widgets, widgetsByType } from "/widgets/index.js";
import { api } from "./api.js";
import { actionList, newAction } from "./action-list.js";
import { decorateProblems, field, iconButton, numberInput, selectInput, tabs, textInput } from "./controls.js";
import { confirmDialog } from "./dialogs.js";
import { h } from "./dom.js";
import { mirrorRect, newButtonRect } from "./free-layout.js";
import { DEFAULT_MIRROR, mirrorFields } from "./mirror-fields.js";
import { pickIcon } from "./icon-picker.js";
import { rectFields } from "./rect-fields.js";
import { session, store } from "./session.js";
import { allButtonIds, findButton, findPage, isAutoId, slugify, uniqueId } from "./store.js";

const SWATCHES = ["#ef4444", "#f97316", "#eab308", "#22c55e", "#14b8a6", "#3b82f6", "#8b5cf6", "#ec4899", "#64748b", "#27272a"];
const HEX_COLOR = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i;

export function buttonInspector(pageId, buttonId) {
  const ctx = { pageId, buttonId };
  const config = store.state.config;
  const button = findButton(config, pageId, buttonId);
  const edit = (label, mutate, options) =>
    store.apply(label, (draft) => mutate(findButton(draft.config, ctx.pageId, ctx.buttonId), draft), options);

  const idInput = textInput({ value: button.id, mono: true, onInput: (value) => renameId(value) });
  function renameId(value) {
    edit(
      "Rename button id",
      (target, draft) => {
        target.id = value;
        draft.selection.button = value;
      },
      { coalesce: `button-id:${buttonId}`, kind: "edit" },
    );
    ctx.buttonId = value;
  }

  const labelInput = textInput({
    value: button.label,
    placeholder: "Label",
    onInput: (value) => {
      const previous = findButton(store.state.config, ctx.pageId, ctx.buttonId);
      const followsLabel = isAutoId(previous.id, previous.label, "button");
      const taken = allButtonIds(store.state.config);
      taken.delete(previous.id);
      const nextId = followsLabel ? uniqueId(slugify(value, "button"), taken) : previous.id;
      edit(
        "Edit label",
        (target, draft) => {
          target.label = value;
          target.id = nextId;
          draft.selection.button = nextId;
        },
        { coalesce: `button-label:${buttonId}`, kind: "edit" },
      );
      ctx.buttonId = nextId;
      idInput.value = nextId;
    },
  });

  const iconSlot = h(
    "button",
    {
      type: "button",
      class: "btn outline icon-field",
      onClick: async () => {
        const picked = await pickIcon(findButton(store.state.config, ctx.pageId, ctx.buttonId).icon);
        if (picked === undefined) return;
        edit("Change icon", (target) => {
          if (picked === null) delete target.icon;
          else target.icon = picked;
        });
      },
    },
    button.icon ? icon(button.icon, { size: 18 }) : icon("image-plus", { size: 18 }),
    h("span", { class: button.icon ? "mono" : "hint" }, button.icon ?? "Choose icon…"),
  );

  const colorInput = textInput({
    value: button.color ?? "",
    mono: true,
    placeholder: "#rrggbb",
    onInput: (value) => {
      const trimmed = value.trim();
      if (trimmed && !HEX_COLOR.test(trimmed) && !trimmed.startsWith("#")) return;
      edit(
        "Change colour",
        (target) => {
          if (trimmed) target.color = trimmed;
          else delete target.color;
        },
        { coalesce: `button-color:${buttonId}`, kind: "edit" },
      );
    },
  });
  const swatches = h(
    "div",
    { class: "swatches" },
    SWATCHES.map((color) =>
      h("button", {
        type: "button",
        class: `swatch${button.color === color ? " selected" : ""}`,
        style: `background:${color}`,
        title: color,
        onClick: () => edit("Change colour", (target) => (target.color = color)),
      }),
    ),
    iconButton("x", { title: "Clear colour", onClick: () => edit("Clear colour", (target) => delete target.color) }),
  );

  const kind = button.widget ?? "button";
  const traits = (type) => session.schema.widgets[type] ?? {};
  const ownPage = findPage(config, pageId);
  const typeTabs = tabs({
    value: kind,
    options: widgets.filter((widget) => ownPage.free || !traits(widget.type).mirrors).map((widget) => ({ value: widget.type, label: widget.label })),
    onChange: (next) =>
      edit("Change widget type", (target) => {
        delete target.format;
        delete target.font_scale;
        for (const key of Object.keys(DEFAULT_MIRROR)) delete target[key];
        if (traits(next).mirrors) {
          Object.assign(target, DEFAULT_MIRROR);
          target.rect = mirrorRect(traits(next).aspect_ratio, ownPage.columns, ownPage.rows);
        }
        if (traits(next).interactive) {
          delete target.widget;
          target.actions = [newAction()];
          return;
        }
        target.widget = next;
        target.actions = [];
        delete target.open_page;
        delete target.state;
        delete target.icon;
      }),
  });
  const formatOptions = traits(kind).formats ?? [];
  const formatSelect = field(
    "Format",
    selectInput({
      value: button.format ?? formatOptions[0],
      options: formatOptions.map((value) => ({ value, label: widgetsByType.get(kind)?.formatLabels?.[value] ?? value })),
      onChange: (value) => edit("Change format", (target) => (target.format = value)),
    }),
    { name: "format" },
  );

  const scaleRange = session.schema.font_scale_percent;
  const sizeInput = field(
    "Text size (%)",
    numberInput({
      value: button.font_scale,
      min: scaleRange.min,
      max: scaleRange.max,
      step: 10,
      placeholder: "100",
      onInput: (value) =>
        edit("Change text size", (target) => {
          if (value === undefined) delete target.font_scale;
          else target.font_scale = Math.round(value);
        }),
    }),
    { name: "font_scale", hint: "Relative to the automatic size, which still follows the tile." },
  );

  const behaviour = button.open_page !== undefined ? "page" : "actions";
  const otherPages = config.page.filter((page) => page.id !== pageId);
  const behaviourTabs = tabs({
    value: behaviour,
    options: [
      { value: "actions", label: "Actions" },
      { value: "page", label: "Open page" },
    ],
    onChange: (next) =>
      edit("Change behaviour", (target) => {
        if (next === "page") {
          target.actions = [];
          target.open_page = otherPages[0]?.id ?? "";
          delete target.state;
        } else {
          delete target.open_page;
          target.actions = [newAction()];
        }
      }),
  });

  const behaviourBody =
    behaviour === "page"
      ? field(
          "Page to open",
          selectInput({
            value: button.open_page,
            options: [{ value: "", label: "Choose a page…" }, ...otherPages.map((page) => ({ value: page.id, label: page.title || page.id }))],
            onChange: (value) => edit("Change target page", (target) => (target.open_page = value)),
          }),
          { name: "open_page" },
        )
      : h("div", { class: "field", dataset: { field: "actions" } }, actionList(ctx, button.actions), h("p", { class: "field-error", hidden: true }));

  const stateSelect = field(
    "State",
    selectInput({
      value: button.state ?? "",
      disabled: behaviour === "page",
      options: [{ value: "", label: "None" }, ...session.schema.state_sources.map((s) => ({ value: s.id, label: s.label }))],
      onChange: (value) =>
        edit("Change state", (target) => {
          if (value) target.state = value;
          else delete target.state;
        }),
    }),
    { name: "state", hint: "Latch toggles on each press; System mute follows the Windows mute state." },
  );

  const page = findPage(config, pageId);
  const positionFields = page.free
    ? rectFields("Position and size (cells)", button.rect ?? newButtonRect(page), {
        columns: page.columns,
        rows: page.rows,
        name: "rect",
        onChange: (rect) => edit("Change position", (target) => (target.rect = rect), { coalesce: `button-rect:${buttonId}`, kind: "edit" }),
      })
    : null;

  const moveTargets = config.page.filter((target) => target.id !== pageId && (target.free || !traits(kind).mirrors));
  const moveSelect = field(
    "Move to page",
    selectInput({
      value: "",
      disabled: moveTargets.length === 0,
      options: [{ value: "", label: "Choose a page…" }, ...moveTargets.map((page) => ({ value: page.id, label: page.title || page.id }))],
      onChange: (targetPage) => {
        if (!targetPage) return;
        store.apply("Move button", (draft) => {
          const source = findPage(draft.config, ctx.pageId);
          const index = source.button.findIndex((b) => b.id === ctx.buttonId);
          const [moved] = source.button.splice(index, 1);
          const destination = findPage(draft.config, targetPage);
          if (destination.free) moved.rect = newButtonRect(destination);
          destination.button.push(moved);
          draft.selection = { page: targetPage, button: moved.id, server: false };
        });
      },
    }),
  );

  const testButton = h(
    "button",
    {
      type: "button",
      class: "btn secondary",
      disabled: behaviour === "page" || button.actions.length === 0,
      onClick: async () => {
        const current = findButton(store.state.config, ctx.pageId, ctx.buttonId);
        try {
          await api.testActions(current.actions);
          session.toast({ level: "info", msg: "Ran the actions on this PC" });
        } catch (err) {
          session.toast({ level: "error", msg: err.message });
        }
      },
    },
    icon("play", { size: 16 }),
    "Test",
  );
  const deleteButton = h(
    "button",
    {
      type: "button",
      class: "btn outline",
      onClick: async () => {
        const current = findButton(store.state.config, ctx.pageId, ctx.buttonId);
        const ok = await confirmDialog({
          title: `Delete “${current.label || current.id}”?`,
          body: "You can undo this until you close the editor.",
          confirmLabel: "Delete",
          destructive: true,
        });
        if (!ok) return;
        store.apply(`Delete button “${current.label || current.id}”`, (draft) => {
          const page = findPage(draft.config, ctx.pageId);
          page.button = page.button.filter((b) => b.id !== ctx.buttonId);
          draft.selection.button = null;
        });
      },
    },
    icon("trash-2", { size: 16 }),
    "Delete",
  );

  const isButton = Boolean(traits(kind).interactive);
  const isMirrored = Boolean(traits(kind).mirrors);
  const hasFormats = formatOptions.length > 0;
  const hasTextScale = Boolean(traits(kind).text_scale);
  const root = h(
    "div",
    { class: "inspector-form" },
    h("h2", { class: "inspector-title" }, widgetsByType.get(kind)?.label ?? kind),
    h("div", { class: "field" }, h("span", { class: "label" }, "Type"), typeTabs),
    field("Label", labelInput, { name: "label" }),
    isButton ? field("Icon", iconSlot, { name: "icon" }) : null,
    hasFormats ? formatSelect : null,
    hasTextScale ? sizeInput : null,
    isMirrored ? mirrorFields(button, edit) : null,
    field("Colour", h("div", { class: "color-field" }, colorInput, swatches), { name: "color" }),
    isButton ? h("div", { class: "field" }, h("span", { class: "label" }, "Does"), behaviourTabs) : null,
    positionFields,
    isButton ? behaviourBody : null,
    isButton ? stateSelect : null,
    moveSelect,
    h("details", { class: "advanced" }, h("summary", {}, "Advanced"), field("Button id", idInput, { name: "id", hint: "Used internally and for latch state." })),
    h("div", { class: "inspector-actions" }, isButton ? testButton : null, deleteButton),
  );
  return root;
}

export function showButtonProblems(root, pageId, buttonId) {
  const problems = store.state.problems.filter((problem) => problem.page === pageId && problem.button === buttonId);
  decorateProblems(root, problems);
}
