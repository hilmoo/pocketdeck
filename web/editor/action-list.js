import { icon } from "/design-system/icon.js";
import { h } from "./dom.js";
import { field, iconButton, numberInput, selectInput, switchInput, textArea, textInput } from "./controls.js";
import { hotkeyField } from "./hotkey-field.js";
import { session, store } from "./session.js";
import { moveItem, makeSortable } from "./sortable.js";
import { findButton } from "./store.js";

const DEFAULT_INTEGER = 100;

const actionsOf = (draft, ctx) => findButton(draft.config, ctx.pageId, ctx.buttonId).actions;

export function newAction(kind = "hotkey") {
  const schema = session.schema.actions.find((action) => action.kind === kind);
  const action = { type: kind };
  for (const param of schema.params.filter((p) => p.required)) {
    if (param.kind.type === "integer") action[param.name] = Math.min(Math.max(DEFAULT_INTEGER, param.kind.min), param.kind.max);
    else if (param.kind.type === "bool") action[param.name] = false;
    else action[param.name] = "";
  }
  return action;
}

export function actionList(ctx, actions) {
  const list = h("div", { class: "action-list" });
  actions.forEach((action, index) => list.append(actionCard(ctx, action, index)));
  makeSortable(list, {
    itemSelector: ".action-card",
    handleSelector: ".grip",
    onReorder: (from, to) =>
      store.apply("Reorder actions", (draft) => moveItem(actionsOf(draft, ctx), from, to)),
  });
  return h(
    "div",
    {},
    list,
    h(
      "button",
      {
        type: "button",
        class: "btn outline sm add-action",
        onClick: () => store.apply("Add action", (draft) => actionsOf(draft, ctx).push(newAction())),
      },
      icon("plus", { size: 16 }),
      "Add action",
    ),
  );
}

function actionCard(ctx, action, index) {
  const schema = session.schema.actions.find((candidate) => candidate.kind === action.type);
  return h(
    "div",
    { class: "field action-card card", dataset: { field: `actions[${index}]` } },
    h(
      "div",
      { class: "action-head" },
      h("span", { class: "grip", title: "Drag to reorder" }, icon("grip-vertical", { size: 16 })),
      h("span", { class: "action-number" }, String(index + 1)),
      selectInput({
        value: action.type,
        options: session.schema.actions.map((a) => ({ value: a.kind, label: a.label })),
        onChange: (kind) =>
          store.apply("Change action type", (draft) => {
            actionsOf(draft, ctx)[index] = newAction(kind);
          }),
      }),
      iconButton("trash-2", {
        title: "Remove action",
        onClick: () => store.apply("Remove action", (draft) => actionsOf(draft, ctx).splice(index, 1)),
      }),
    ),
    h("div", { class: "action-body" }, ...(schema?.params ?? []).map((param) => paramField(ctx, action, index, param))),
    h("p", { class: "field-error", hidden: true }),
  );
}

function paramField(ctx, action, index, param) {
  const set = (value) =>
    store.apply(
      "Edit action",
      (draft) => {
        const target = actionsOf(draft, ctx)[index];
        const empty = value === undefined || value === "" || (param.kind.type === "bool" && value === false && !param.required);
        if (empty && !param.required) delete target[param.name];
        else target[param.name] = value ?? "";
      },
      { coalesce: `action:${ctx.buttonId}:${index}:${param.name}`, kind: "edit" },
    );
  const value = action[param.name];
  const controls = {
    text: () => textInput({ value: value ?? "", onInput: set, mono: true }),
    multiline: () => textArea({ value: value ?? "", onInput: set, mono: true }),
    hotkey: () => hotkeyField({ value: value ?? "", onInput: set }),
    bool: () => switchInput({ checked: value === true, onChange: set }),
    integer: () => numberInput({ value, min: param.kind.min, max: param.kind.max, onInput: set }),
  };
  return field(param.required ? param.label : `${param.label} (optional)`, controls[param.kind.type](), { hint: param.help });
}
