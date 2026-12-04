import { icon } from "/design-system/icon.js";
import { confirmDialog } from "./dialogs.js";
import { h } from "./dom.js";
import { iconButton } from "./controls.js";
import { session, store } from "./session.js";
import { moveItem, makeSortable } from "./sortable.js";
import { allButtonIds, allPageIds, findPage, slugify, uniqueId } from "./store.js";

export function newPage(config) {
  const id = uniqueId("new_page", allPageIds(config));
  return { id, title: "New page", columns: 4, button: [] };
}

function duplicatePage(config, source) {
  const copy = structuredClone(source);
  copy.id = uniqueId(`${source.id}_copy`, allPageIds(config));
  copy.title = `${source.title || source.id} copy`;
  const taken = allButtonIds(config);
  for (const button of copy.button) {
    button.id = uniqueId(`${slugify(button.id, "button")}_copy`, taken);
    taken.add(button.id);
  }
  return copy;
}

export function renderPagesPanel(root) {
  const { config, selection, problems } = store.state;
  const list = h("div", { class: "page-list" });
  config.page.forEach((page, index) => {
    const selected = selection.page === page.id && !selection.server;
    const hasProblem = problems.some((problem) => problem.page === page.id);
    list.append(
      h(
        "div",
        { class: `page-row${selected ? " selected" : ""}`, dataset: { pageId: page.id }, onClick: () => store.select({ page: page.id }) },
        icon(index === 0 ? "house" : "grip-vertical", { size: 16 }),
        h("span", { class: "page-name" }, page.title || page.id),
        hasProblem ? h("span", { class: "problem-dot", title: "This page has problems" }) : null,
        page.button.some((button) => session.schema.widgets[button.widget]?.mirrors) ? h("span", { title: "Shows a live PC window" }, icon("cast", { size: 14 })) : null,
        page.hidden ? h("span", { title: "Hidden from tabs" }, icon("eye-off", { size: 14 })) : null,
        h(
          "span",
          { class: "row-actions", dataset: { noDrag: "" } },
          iconButton("copy", {
            title: "Duplicate page",
            onClick: (event) => {
              event.stopPropagation();
              store.apply(`Duplicate page “${page.title || page.id}”`, (draft) => {
                const copy = duplicatePage(draft.config, findPage(draft.config, page.id));
                draft.config.page.splice(index + 1, 0, copy);
                draft.selection = { page: copy.id, button: null, server: false };
              });
            },
          }),
          iconButton("trash-2", {
            title: "Delete page",
            disabled: config.page.length === 1,
            onClick: (event) => {
              event.stopPropagation();
              deletePage(page);
            },
          }),
        ),
      ),
    );
  });
  makeSortable(list, {
    itemSelector: ".page-row",
    onReorder: (from, to) => store.apply("Reorder pages", (draft) => moveItem(draft.config.page, from, to)),
  });

  root.replaceChildren(
    h("div", { class: "panel-head" }, h("span", { class: "panel-title" }, "Pages"), h("span", { class: "hint" }, "First page is home")),
    list,
    h(
      "button",
      {
        type: "button",
        class: "btn outline sm add-page",
        onClick: () =>
          store.apply("Add page", (draft) => {
            const page = newPage(draft.config);
            draft.config.page.push(page);
            draft.selection = { page: page.id, button: null, server: false };
          }),
      },
      icon("plus", { size: 16 }),
      "Add page",
    ),
    h("hr", { class: "separator" }),
    h(
      "div",
      { class: `page-row server-row${selection.server ? " selected" : ""}`, onClick: () => store.select({ server: true }) },
      icon("settings", { size: 16 }),
      h("span", { class: "page-name" }, "Server"),
    ),
  );
}

async function deletePage(page) {
  const { config } = store.state;
  const pointing = config.page.flatMap((other) => other.button.filter((button) => button.open_page === page.id));
  const warning = pointing.length
    ? ` ${pointing.length} button${pointing.length === 1 ? " opens" : "s open"} this page and will need a new target.`
    : "";
  const ok = await confirmDialog({
    title: `Delete page “${page.title || page.id}”?`,
    body: `Its ${page.button.length} button${page.button.length === 1 ? "" : "s"} will be removed too.${warning} You can undo this until you close the editor.`,
    confirmLabel: "Delete page",
    destructive: true,
  });
  if (!ok) return;
  store.apply(`Delete page “${page.title || page.id}”`, (draft) => {
    draft.config.page = draft.config.page.filter((other) => other.id !== page.id);
  });
}
