/** Calls `update` now and then at the start of each `periodMs` of the wall clock; returns a stop function. */
export function tickEvery(periodMs, update) {
  let timer = null;
  const tick = () => {
    update(new Date());
    timer = setTimeout(tick, periodMs - (Date.now() % periodMs) + 5);
  };
  tick();
  return () => clearTimeout(timer);
}

export function readoutTile(config, className) {
  const tile = document.createElement("div");
  tile.className = `tile readout ${className}`;
  if (config.color) tile.style.setProperty("--tile-color", config.color);
  if (config.font_scale) tile.style.setProperty("--font-scale", config.font_scale / 100);
  const value = document.createElement("span");
  value.className = "readout-value";
  tile.append(value);
  if (config.label) {
    const label = document.createElement("span");
    label.className = "label";
    label.textContent = config.label;
    tile.append(label);
  }
  return { tile, value };
}
