import { icon } from "/design-system/icon.js";
import { h } from "./dom.js";

export function field(label, control, { name, hint } = {}) {
  return h(
    "div",
    { class: "field", dataset: name ? { field: name } : {} },
    h("span", { class: "label" }, label),
    control,
    hint ? h("p", { class: "hint" }, hint) : null,
    h("p", { class: "field-error", hidden: true }),
  );
}

export function textInput({ value = "", onInput, mono = false, placeholder = "" }) {
  return h("input", {
    class: `input${mono ? " mono" : ""}`,
    type: "text",
    value,
    placeholder,
    spellcheck: "false",
    onInput: (event) => onInput(event.target.value),
  });
}

export function textArea({ value = "", onInput, mono = false }) {
  return h("textarea", {
    class: `textarea${mono ? " mono" : ""}`,
    value,
    spellcheck: "false",
    onInput: (event) => onInput(event.target.value),
  });
}

export function numberInput({ value, min, max, step = 1, placeholder = "", onInput }) {
  return h("input", {
    class: "input",
    type: "number",
    value: value ?? "",
    min,
    max,
    step,
    placeholder,
    onInput: (event) => onInput(event.target.value === "" ? undefined : Number(event.target.value)),
  });
}

export function switchInput({ checked, onChange }) {
  return h("input", {
    class: "switch",
    type: "checkbox",
    role: "switch",
    checked: Boolean(checked),
    onChange: (event) => onChange(event.target.checked),
  });
}

export function switchRow(label, control, hint) {
  return h(
    "label",
    { class: "switch-row" },
    h("span", {}, h("span", { class: "label" }, label), hint ? h("span", { class: "hint" }, hint) : null),
    control,
  );
}

export function selectInput({ value, options, onChange, disabled = false }) {
  const select = h(
    "select",
    { class: "select", disabled, onChange: (event) => onChange(event.target.value) },
    options.map((option) => h("option", { value: option.value }, option.label)),
  );
  select.value = value ?? "";
  return select;
}

export function tabs({ value, options, onChange }) {
  return h(
    "div",
    { class: "tabs", role: "tablist" },
    options.map((option) =>
      h(
        "button",
        {
          type: "button",
          role: "tab",
          "aria-selected": String(option.value === value),
          onClick: () => option.value !== value && onChange(option.value),
        },
        option.label,
      ),
    ),
  );
}

export function iconButton(name, { title, onClick, variant = "ghost", disabled = false, label = "" }) {
  return h(
    "button",
    {
      type: "button",
      class: `btn ${variant} sm${label ? "" : " icon-only"}`,
      title,
      "aria-label": title,
      disabled,
      onClick,
    },
    icon(name, { size: 16 }),
    label,
  );
}

export function decorateProblems(root, problems) {
  for (const element of root.querySelectorAll(".field[data-field]")) {
    const own = problems.filter((problem) => problem.field === element.dataset.field);
    const message = element.querySelector(":scope > .field-error");
    message.hidden = own.length === 0;
    message.textContent = own.map((problem) => problem.message).join(" · ");
    for (const control of element.querySelectorAll(":scope > input, :scope > select, :scope > textarea")) {
      control.setAttribute("aria-invalid", String(own.length > 0));
    }
  }
}
