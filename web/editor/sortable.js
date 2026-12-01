const DRAG_THRESHOLD_PX = 5;
const DEFAULT_IGNORE = "input, select, textarea, [data-no-drag]";

/** Drag-to-reorder for lists and grids: the item nearest the pointer on release becomes the new position. */
export function makeSortable(container, { itemSelector, handleSelector = null, ignoreSelector = DEFAULT_IGNORE, onReorder }) {
  container.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const item = event.target.closest(itemSelector);
    if (!item || !container.contains(item) || event.target.closest(ignoreSelector)) return;
    if (handleSelector && !event.target.closest(handleSelector)) return;

    const items = [...container.querySelectorAll(itemSelector)];
    const from = items.indexOf(item);
    const centers = items.map((element) => {
      const box = element.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    });
    const start = { x: event.clientX, y: event.clientY };
    let dragging = false;
    let target = from;

    const move = (moveEvent) => {
      const dx = moveEvent.clientX - start.x;
      const dy = moveEvent.clientY - start.y;
      if (!dragging) {
        if (Math.hypot(dx, dy) < DRAG_THRESHOLD_PX) return;
        dragging = true;
        item.classList.add("dragging");
        container.classList.add("sorting");
      }
      item.style.transform = `translate(${dx}px, ${dy}px)`;
      target = nearest(centers, moveEvent.clientX, moveEvent.clientY);
      items.forEach((element, index) => element.classList.toggle("drop-target", index === target && index !== from));
    };

    const finish = () => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", finish);
      document.removeEventListener("pointercancel", finish);
      if (!dragging) return;
      item.classList.remove("dragging");
      item.style.transform = "";
      container.classList.remove("sorting");
      items.forEach((element) => element.classList.remove("drop-target"));
      const swallow = (clickEvent) => clickEvent.stopPropagation();
      container.addEventListener("click", swallow, true);
      setTimeout(() => container.removeEventListener("click", swallow, true));
      if (target !== from) onReorder(from, target);
    };

    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", finish);
    document.addEventListener("pointercancel", finish);
  });
}

function nearest(centers, x, y) {
  let best = 0;
  let bestDistance = Infinity;
  centers.forEach((center, index) => {
    const distance = Math.hypot(center.x - x, center.y - y);
    if (distance < bestDistance) {
      best = index;
      bestDistance = distance;
    }
  });
  return best;
}

export function moveItem(list, from, to) {
  const [moved] = list.splice(from, 1);
  list.splice(to, 0, moved);
}
