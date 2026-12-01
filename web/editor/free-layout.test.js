import assert from "node:assert/strict";
import { test } from "node:test";
import { clampRect, enterFreeLayout, findFreeSpot, mirrorRect } from "./free-layout.js";

test("clampRect keeps rectangles inside the grid", () => {
  assert.deepEqual(clampRect({ x: 30, y: -2, w: 4, h: 2 }, 24, 12), { x: 20, y: 0, w: 4, h: 2 });
  assert.deepEqual(clampRect({ x: 0, y: 0, w: 0, h: 99 }, 24, 12), { x: 0, y: 0, w: 1, h: 12 });
});

test("findFreeSpot skips occupied cells", () => {
  assert.deepEqual(findFreeSpot([{ x: 0, y: 0, w: 4, h: 2 }], 8, 4, { w: 4, h: 2 }), { x: 4, y: 0 });
  assert.deepEqual(findFreeSpot([{ x: 0, y: 0, w: 8, h: 4 }], 8, 4, { w: 4, h: 2 }), { x: 0, y: 0 });
});

test("mirrorRect is centered and fits", () => {
  const rect = mirrorRect(420 / 240, 24, 12);
  assert.equal(rect.h, 8);
  assert.ok(Math.abs(rect.x + rect.w / 2 - 12) <= 0.5);
});

test("entering free layout places every widget without overlap", () => {
  const page = {
    columns: 4,
    button: [{ id: "a" }, { id: "b" }],
    mirror: { preset: "metrolist" },
  };
  enterFreeLayout(page, 1.75);
  assert.equal(page.free, true);
  assert.equal(page.rows, 12);
  const rects = [page.back, page.mirror.rect, ...page.button.map((b) => b.rect)];
  for (const rect of rects) assert.deepEqual(clampRect(rect, 24, 12), rect);
  assert.notDeepEqual(page.button[0].rect, page.button[1].rect);
});
