import { field, numberInput } from "./controls.js";
import { clampRect } from "./free-layout.js";
import { h } from "./dom.js";

const AXES = [
  ["x", "X"],
  ["y", "Y"],
  ["w", "Width"],
  ["h", "Height"],
];

/** X, Y, width and height in grid cells; `onChange` receives a rectangle already clamped to the grid. */
export function rectFields(label, rect, { columns, rows, name, onChange }) {
  const group = h(
    "div",
    { class: "grid-fields rect-fields" },
    AXES.map(([key, axisLabel]) =>
      field(
        axisLabel,
        numberInput({
          value: rect[key],
          min: key === "w" || key === "h" ? 1 : 0,
          max: key === "x" || key === "w" ? columns : rows,
          onInput: (value) => value !== undefined && onChange(clampRect({ ...rect, [key]: value }, columns, rows)),
        }),
      ),
    ),
  );
  return field(label, group, { name });
}
