import { icon } from "/design-system/icon.js";

const PRESS_FLASH_MS = 120;
const ICON_SIZE = 32;
const ICON_STROKE_WIDTH = 1.75;
const DARK_TEXT_LUMINANCE = 0.55;

function luminance(hex) {
  const digits = hex.slice(1);
  const full = digits.length === 3 ? [...digits].map((c) => c + c).join("") : digits;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export default {
  type: "button",
  label: "Button",
  render(element, config, api) {
    const tile = document.createElement("button");
    tile.className = "tile";
    if (config.color) {
      const dark = luminance(config.color) > DARK_TEXT_LUMINANCE;
      tile.style.setProperty("--tile-color", config.color);
      tile.style.setProperty("--tile-fg", dark ? "hsl(240 10% 3.9%)" : "hsl(0 0% 98%)");
      tile.style.setProperty("--tile-label", dark ? "hsl(240 4% 25%)" : "hsl(0 0% 90%)");
    }
    const parts = [];
    if (config.icon) parts.push(icon(config.icon, { size: ICON_SIZE, strokeWidth: ICON_STROKE_WIDTH }));
    if (config.label) {
      const label = document.createElement("span");
      label.className = "label";
      label.textContent = config.label;
      parts.push(label);
    }
    tile.append(...parts);
    tile.addEventListener("pointerdown", () => {
      tile.classList.add("pressed");
      setTimeout(() => tile.classList.remove("pressed"), PRESS_FLASH_MS);
      if (config.opens_page) api.openPage(config.opens_page);
      else api.send({ t: "press", button: config.id });
    });
    if (config.stateful) {
      api.on("button_state", (message) => tile.classList.toggle("on", Boolean(message.states[config.id])));
    }
    element.append(tile);
  },
};
