import button from "./widgets/button.js";
import clock from "./widgets/clock.js";
import date from "./widgets/date.js";
import mirrorVideo from "./widgets/mirror-video.js";
import placeholder from "./widgets/placeholder.js";
import { showPairing } from "./pairing.js";
import { icon } from "/design-system/icon.js";
import { createToaster } from "/design-system/toast.js";

const widgets = new Map([button, clock, date, mirrorVideo].map((w) => [w.type, w]));
const grid = document.getElementById("grid");
const nav = document.getElementById("nav");
const connectionBadge = document.getElementById("status");
const showToast = createToaster(document.getElementById("toast"));
const portrait = matchMedia("(orientation: portrait)");
const RECONNECT_DELAY_MS = 1500;

const handlers = new Map();
const widgetSubscriptions = [];
const widgetCleanups = [];
let socket = null;
let layout = null;
let currentPageId = null;
let pageHistory = [];
let lastStates = {};
let lostConnection = false;

function subscribe(type, callback) {
  handlers.set(type, [...(handlers.get(type) ?? []), callback]);
  return () => handlers.set(type, handlers.get(type).filter((c) => c !== callback));
}

const api = {
  send(message) {
    if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(message));
  },
  on(type, callback) {
    widgetSubscriptions.push(subscribe(type, callback));
  },
  isConnected() {
    return socket?.readyState === WebSocket.OPEN;
  },
  openPage(pageId) {
    pageHistory.push(currentPageId);
    currentPageId = pageId;
    render();
  },
};

function mount(item, element) {
  const cleanup = (widgets.get(item.widget) ?? placeholder).render(element, item, api);
  if (cleanup) widgetCleanups.push(cleanup);
}

function currentPage() {
  return layout.pages.find((p) => p.id === currentPageId) ?? layout.pages.find((p) => p.id === layout.home);
}

function tabButton(text, active, onClick) {
  const element = document.createElement("button");
  element.textContent = text;
  element.setAttribute("aria-selected", String(active));
  element.addEventListener("click", onClick);
  return element;
}

function isInFolder(page) {
  return pageHistory.length > 0 || (page.hidden && page.id !== layout.home);
}

function renderNav(page) {
  const tabs = layout.pages.filter((p) => !p.hidden);
  const inFolder = isInFolder(page);
  let items = [];
  if (inFolder && (page.free || !page.show_back)) {
    nav.replaceChildren();
    nav.hidden = true;
    return;
  }
  if (inFolder) {
    const back = document.createElement("button");
    back.className = "btn ghost sm";
    back.append(icon("chevron-left", { size: 16 }), "Back");
    back.addEventListener("click", goBack);
    const title = document.createElement("span");
    title.className = "nav-title";
    title.textContent = page.title;
    items = [back, title];
  } else if (tabs.length > 1) {
    const bar = document.createElement("div");
    bar.className = "tabs";
    bar.append(...tabs.map((p) => tabButton(p.title, p.id === page.id, () => switchTab(p.id))));
    items = [bar];
  }
  nav.replaceChildren(...items);
  nav.hidden = items.length === 0;
}

function goBack() {
  currentPageId = pageHistory.pop() ?? layout.home;
  render();
}

function switchTab(pageId) {
  pageHistory = [];
  currentPageId = pageId;
  render();
}

function render() {
  if (!layout) return;
  const page = currentPage();
  currentPageId = page.id;
  const columns = portrait.matches ? page.portrait_columns : page.columns;
  const rows = portrait.matches ? page.portrait_rows : page.rows;
  widgetSubscriptions.splice(0).forEach((unsubscribe) => unsubscribe());
  widgetCleanups.splice(0).forEach((cleanup) => cleanup());
  renderNav(page);
  grid.classList.toggle("free", page.free);
  grid.classList.toggle("stage", Boolean(page.mirror) && !page.free);
  if (page.free) {
    renderFree(page);
    return;
  }
  if (page.mirror) {
    renderMirror(page.mirror);
    return;
  }
  grid.style.gridTemplateColumns = `repeat(${columns}, 1fr)`;
  grid.style.gridTemplateRows = `repeat(${rows}, 1fr)`;
  grid.replaceChildren(
    ...page.buttons.map((item) => {
      const element = document.createElement("div");
      element.style.display = "contents";
      mount(item, element);
      return element;
    }),
  );
  dispatch({ t: "button_state", states: lastStates });
}

function slot(rect, className = "slot") {
  const element = document.createElement("div");
  element.className = className;
  element.style.gridColumn = `${rect.x + 1} / span ${rect.w}`;
  element.style.gridRow = `${rect.y + 1} / span ${rect.h}`;
  return element;
}

function backTile(showLabel) {
  const tile = document.createElement("button");
  tile.className = "tile";
  const label = document.createElement("span");
  label.className = "label";
  label.textContent = "Back";
  tile.classList.add("back");
  tile.append(icon("chevron-left", { size: 24 }), ...(showLabel ? [label] : []));
  tile.addEventListener("pointerdown", goBack);
  return tile;
}

function renderFree(page) {
  grid.style.gridTemplateColumns = `repeat(${page.columns}, 1fr)`;
  grid.style.gridTemplateRows = `repeat(${page.rows}, 1fr)`;
  const slots = [];
  if (isInFolder(page) && page.show_back) {
    const back = slot(page.back);
    back.append(backTile(page.back_label));
    slots.push(back);
  }
  if (page.mirror) {
    const frame = slot(page.mirror.rect, "slot mirror-slot");
    const element = document.createElement("div");
    const cleanup = (widgets.get(page.mirror.widget) ?? placeholder).render(element, page.mirror, api);
    if (cleanup) widgetCleanups.push(cleanup);
    frame.append(element);
    slots.push(frame);
  }
  for (const item of page.buttons) {
    const element = slot(item.rect);
    mount(item, element);
    slots.push(element);
  }
  grid.replaceChildren(...slots);
  dispatch({ t: "button_state", states: lastStates });
}

function decodeFrame(buffer) {
  const bytes = new Uint8Array(buffer);
  const headerLength = bytes[0];
  const header = JSON.parse(new TextDecoder().decode(bytes.subarray(1, 1 + headerLength)));
  return { t: "mirror_frame", header, data: bytes.subarray(1 + headerLength) };
}

function renderMirror(mirror) {
  grid.style.gridTemplateColumns = "";
  grid.style.gridTemplateRows = "";
  const element = document.createElement("div");
  const cleanup = (widgets.get(mirror.widget) ?? placeholder).render(element, mirror, api);
  if (cleanup) widgetCleanups.push(cleanup);
  grid.replaceChildren(element);
}

function dispatch(message) {
  for (const callback of handlers.get(message.t) ?? []) callback(message);
}

subscribe("layout", (message) => {
  layout = message.layout;
  render();
});
subscribe("button_state", (message) => (lastStates = message.states));
subscribe("toast", showToast);
portrait.addEventListener("change", render);

async function start() {
  try {
    const response = await fetch("/auth/status", { cache: "no-store" });
    if (!(await response.json()).paired) {
      connectionBadge.hidden = true;
      showPairing(connect);
      return;
    }
  } catch {
    connectionBadge.hidden = false;
    setTimeout(start, RECONNECT_DELAY_MS);
    return;
  }
  connect();
}

function connect() {
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  socket = new WebSocket(`${scheme}://${location.host}/ws`);
  socket.binaryType = "arraybuffer";
  socket.onopen = () => {
    if (lostConnection) location.reload();
    connectionBadge.hidden = true;
    dispatch({ t: "connected" });
  };
  socket.onclose = () => {
    lostConnection = true;
    connectionBadge.hidden = false;
    setTimeout(start, RECONNECT_DELAY_MS);
  };
  socket.onmessage = (event) => {
    dispatch(typeof event.data === "string" ? JSON.parse(event.data) : decodeFrame(event.data));
  };
}

start();
