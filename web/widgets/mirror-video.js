import { icon } from "/design-system/icon.js";

const WAITING_TEXT = "Open the Metrolist miniplayer on your PC";

export default {
  type: "mirror-video",
  render(element, config, api) {
    element.className = "mirror";
    element.style.setProperty("--aspect", String(config.aspect));
    const canvas = document.createElement("canvas");
    const waiting = document.createElement("div");
    waiting.className = "mirror-waiting";
    const text = document.createElement("span");
    text.textContent = WAITING_TEXT;
    waiting.append(icon("loader-circle", { size: 24, className: "spinner" }), text);
    element.append(canvas, waiting);
    const context = canvas.getContext("2d");
    let newestRequested = 0;
    let newestDrawn = 0;
    let latest = null;

    const redraw = () => {
      if (!latest) return;
      const box = canvas.getBoundingClientRect();
      const ratio = window.devicePixelRatio || 1;
      const width = Math.round(box.width * ratio);
      const height = Math.round(box.height * ratio);
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      context.imageSmoothingQuality = "high";
      context.drawImage(latest, 0, 0, width, height);
    };
    const resizeObserver = new ResizeObserver(redraw);
    resizeObserver.observe(canvas);

    api.on("mirror_frame", async ({ header, data }) => {
      if (header.id !== config.source) return;
      const order = ++newestRequested;
      const bitmap = await createImageBitmap(new Blob([data], { type: "image/jpeg" }));
      if (order < newestDrawn) return;
      newestDrawn = order;
      element.style.setProperty("--aspect", String(bitmap.width / bitmap.height));
      latest?.close();
      latest = bitmap;
      redraw();
      waiting.hidden = true;
    });
    api.on("mirror_status", (message) => {
      if (message.mirror === config.source) waiting.hidden = false;
    });

    const subscribe = () => api.send({ t: "subscribe", mirror: config.source });
    api.on("connected", subscribe);
    if (api.isConnected()) subscribe();

    canvas.addEventListener("pointerdown", (event) => {
      const box = canvas.getBoundingClientRect();
      api.send({
        t: "tap",
        mirror: config.source,
        x: (event.clientX - box.left) / box.width,
        y: (event.clientY - box.top) / box.height,
      });
    });

    return () => {
      resizeObserver.disconnect();
      api.send({ t: "unsubscribe" });
    };
  },
};
