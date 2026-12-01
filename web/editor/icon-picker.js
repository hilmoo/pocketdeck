import { icon } from "/design-system/icon.js";
import { h } from "./dom.js";

const MAX_RENDERED = 300;
let tagIndex = null;
let dialog = null;

async function loadTags() {
  tagIndex ??= fetch("/lucide/tags.json").then((response) => response.json());
  return tagIndex;
}

export function searchIcons(tags, query) {
  const q = query.trim().toLowerCase();
  const names = Object.keys(tags);
  if (!q) return names;
  const scored = [];
  for (const name of names) {
    let score = null;
    if (name === q) score = 0;
    else if (name.startsWith(q)) score = 1;
    else if (name.includes(q)) score = 2;
    else if (tags[name].includes(q)) score = 3;
    else if (tags[name].some((tag) => tag.includes(q))) score = 4;
    if (score !== null) scored.push([score, name]);
  }
  return scored.sort((a, b) => a[0] - b[0] || a[1].localeCompare(b[1])).map(([, name]) => name);
}

/** Resolves with the chosen icon name, null to clear the icon, or undefined when dismissed. */
export async function pickIcon(current) {
  const tags = await loadTags();
  return new Promise((resolve) => {
    let answer;
    const search = h("input", { class: "input", type: "search", placeholder: "Search icons…", spellcheck: "false", autocomplete: "off" });
    const grid = h("div", { class: "icon-grid", role: "listbox" });
    const count = h("p", { class: "hint icon-count" });
    const choose = (value) => {
      answer = value;
      dialog.close();
    };

    function render() {
      const results = searchIcons(tags, search.value);
      grid.replaceChildren(
        ...results.slice(0, MAX_RENDERED).map((name) =>
          h(
            "button",
            {
              type: "button",
              class: `icon-cell${name === current ? " selected" : ""}`,
              title: name,
              role: "option",
              "aria-selected": String(name === current),
              onClick: () => choose(name),
            },
            icon(name, { size: 22, strokeWidth: 1.75 }),
          ),
        ),
      );
      count.textContent =
        results.length > MAX_RENDERED
          ? `Showing ${MAX_RENDERED} of ${results.length} icons. Refine the search to see more.`
          : `${results.length} icons`;
    }

    function columns() {
      const cell = grid.firstElementChild;
      return cell ? Math.max(1, Math.round(grid.clientWidth / cell.offsetWidth)) : 1;
    }

    dialog = h(
      "dialog",
      { class: "dialog icon-dialog" },
      h(
        "div",
        { class: "dialog-body" },
        h("h2", { class: "dialog-title" }, "Choose an icon"),
        search,
        grid,
        count,
        h(
          "div",
          { class: "dialog-actions" },
          h("button", { type: "button", class: "btn ghost", onClick: () => choose(null) }, "No icon"),
          h("button", { type: "button", class: "btn outline", onClick: () => choose(undefined) }, "Cancel"),
        ),
      ),
    );
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(answer);
    });
    search.addEventListener("input", render);
    dialog.addEventListener("keydown", (event) => {
      const cells = [...grid.children];
      const index = cells.indexOf(document.activeElement);
      const inSearch = document.activeElement === search;
      if (event.key === "Enter" && inSearch && cells[0]) {
        event.preventDefault();
        cells[0].click();
        return;
      }
      const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns(), ArrowUp: -columns() }[event.key];
      if (step === undefined) return;
      if (inSearch && event.key !== "ArrowDown") return;
      event.preventDefault();
      if (inSearch) return cells[0]?.focus();
      const next = index + step;
      if (next < 0) search.focus();
      else cells[Math.min(next, cells.length - 1)]?.focus();
    });
    render();
    document.body.append(dialog);
    dialog.showModal();
    search.focus();
    grid.querySelector(".selected")?.scrollIntoView({ block: "center" });
  });
}
