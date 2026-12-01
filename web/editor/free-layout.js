export const FREE_COLUMNS = 24;
export const FREE_ROWS = 12;
export const DEFAULT_BUTTON_SIZE = { w: 4, h: 2 };
export const DEFAULT_BACK = { x: 0, y: 0, w: 4, h: 2 };
export const LANDSCAPE_RATIO = 20 / 9;
const MIRROR_ROWS = 8;

const overlaps = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export function clampRect(rect, columns, rows) {
  const w = Math.min(Math.max(1, rect.w), columns);
  const h = Math.min(Math.max(1, rect.h), rows);
  return { x: Math.min(Math.max(0, rect.x), columns - w), y: Math.min(Math.max(0, rect.y), rows - h), w, h };
}

export function findFreeSpot(taken, columns, rows, { w, h }) {
  for (let y = 0; y + h <= rows; y++) {
    for (let x = 0; x + w <= columns; x++) {
      if (!taken.some((rect) => overlaps({ x, y, w, h }, rect))) return { x, y };
    }
  }
  return { x: 0, y: 0 };
}

export function mirrorRect(aspect, columns, rows) {
  const h = Math.min(MIRROR_ROWS, rows);
  const w = Math.min(columns, Math.max(1, Math.round((h * aspect * columns) / (LANDSCAPE_RATIO * rows))));
  return { x: Math.floor((columns - w) / 2), y: Math.floor((rows - h) / 2), w, h };
}

export function placedRects(page) {
  return [page.show_back === false ? null : page.back, page.mirror?.rect, ...page.button.map((button) => button.rect)].filter(Boolean);
}

export function enterFreeLayout(page, mirrorAspect) {
  page.free = true;
  page.columns = FREE_COLUMNS;
  page.rows = FREE_ROWS;
  delete page.portrait_columns;
  delete page.portrait_rows;
  page.back ??= { ...DEFAULT_BACK };
  if (page.mirror) page.mirror.rect ??= mirrorRect(mirrorAspect, FREE_COLUMNS, FREE_ROWS);
  for (const button of page.button) {
    button.rect ??= newButtonRect(page);
  }
}

export function leaveFreeLayout(page) {
  delete page.free;
  delete page.rows;
}

export function newButtonRect(page) {
  return { ...findFreeSpot(placedRects(page), page.columns, page.rows, DEFAULT_BUTTON_SIZE), ...DEFAULT_BUTTON_SIZE };
}
