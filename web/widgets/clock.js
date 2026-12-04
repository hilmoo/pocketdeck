import { readoutTile, tickEvery } from "./ticking.js";

const SECOND_MS = 1000;
const MINUTE_MS = 60 * SECOND_MS;

const FORMATS = {
  "24h": { hour: "2-digit", minute: "2-digit", hour12: false },
  "12h": { hour: "numeric", minute: "2-digit", hour12: true },
  "24h_seconds": { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false },
  "12h_seconds": { hour: "numeric", minute: "2-digit", second: "2-digit", hour12: true },
};

export default {
  type: "clock",
  label: "Clock",
  formatLabels: {
    "24h": "24-hour",
    "12h": "12-hour",
    "24h_seconds": "24-hour with seconds",
    "12h_seconds": "12-hour with seconds",
  },
  render(element, config) {
    const options = FORMATS[config.format] ?? FORMATS["24h"];
    const { tile, value } = readoutTile(config, "clock");
    const formatter = new Intl.DateTimeFormat(undefined, options);
    element.append(tile);
    return tickEvery(options.second ? SECOND_MS : MINUTE_MS, (now) => (value.textContent = formatter.format(now)));
  },
};
