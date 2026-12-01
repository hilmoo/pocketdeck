const SPRITE_URL = "/lucide/sprite.svg";
const SVG_NS = "http://www.w3.org/2000/svg";
const DEFAULT_SIZE = 24;
const DEFAULT_STROKE_WIDTH = 2;

export function icon(name, { size = DEFAULT_SIZE, strokeWidth = DEFAULT_STROKE_WIDTH, className = "" } = {}) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", `icon ${className}`.trim());
  svg.setAttribute("width", size);
  svg.setAttribute("height", size);
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", strokeWidth);
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", `${SPRITE_URL}#${name}`);
  svg.append(use);
  return svg;
}
