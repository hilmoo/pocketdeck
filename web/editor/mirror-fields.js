import { field, switchInput, switchRow } from "./controls.js";
import { h } from "./dom.js";
import { session } from "./session.js";

export const DEFAULT_MIRROR = { hide_on_pc: true, fps: 15, quality: 92 };

export function mirrorFields(button, edit) {
  const { ranges } = session.schema.mirror;
  const current = { ...DEFAULT_MIRROR, ...button };
  const set = (label, key) => (value) => edit(label, (target) => (target[key] = value));

  const slider = (label, key, [min, max]) => {
    const readout = h("span", { class: "mono slider-value" }, String(current[key]));
    const input = h("input", {
      class: "slider",
      type: "range",
      min,
      max,
      step: 1,
      value: current[key],
      onInput: (event) => (readout.textContent = event.target.value),
      onChange: (event) => set(`Change ${label.toLowerCase()}`, key)(Number(event.target.value)),
    });
    return field(label, h("div", { class: "slider-row" }, input, readout), { name: key });
  };

  return h(
    "div",
    { class: "mirror-fields" },
    switchRow("Hide window on PC", switchInput({ checked: current.hide_on_pc, onChange: set("Toggle hide on PC", "hide_on_pc") })),
    slider("Frames per second", "fps", ranges.fps),
    slider("JPEG quality", "quality", ranges.quality),
  );
}
