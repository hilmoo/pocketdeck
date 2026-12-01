export default {
  type: "placeholder",
  render(element, config) {
    const tile = document.createElement("div");
    tile.className = "tile";
    tile.textContent = `Unknown widget: ${config.widget}`;
    element.append(tile);
  },
};
