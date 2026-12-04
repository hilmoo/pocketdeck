import { readoutTile, tickEvery } from "./ticking.js";

const MINUTE_MS = 60 * 1000;
const pad = (number) => String(number).padStart(2, "0");

const FORMATTERS = {
  long: (now) => new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" }).format(now),
  short: (now) => new Intl.DateTimeFormat(undefined, { weekday: "short", day: "numeric", month: "short" }).format(now),
  numeric: (now) => `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`,
};

export default {
  type: "date",
  label: "Date",
  formatLabels: {
    long: "Long (Tuesday, 1 December)",
    short: "Short (Tue, 1 Dec)",
    numeric: "Numeric (2026-12-01)",
  },
  render(element, config) {
    const format = FORMATTERS[config.format] ?? FORMATTERS.long;
    const { tile, value } = readoutTile(config, "date");
    element.append(tile);
    return tickEvery(MINUTE_MS, (now) => (value.textContent = format(now)));
  },
};
