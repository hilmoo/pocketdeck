import { icon } from "/design-system/icon.js";

const FALLBACK_ASPECT = 16 / 9;

/** `previewImage` is what the editor shows in place of the live stream. */
export function mirrorWidget({ type, label, waitingText, previewImage }) {
  return {
    type,
    label,
    renderPreview(element) {
      const image = document.createElement("img");
      image.className = "mirror-sample";
      image.src = previewImage;
      image.alt = "";
      const card = document.createElement("div");
      card.className = "mirror-card mocked";
      card.style.setProperty("--aspect", String(FALLBACK_ASPECT));
      card.append(image);
      const preview = document.createElement("div");
      preview.className = "mirror-preview";
      preview.append(card);
      element.append(preview);
    },
    render(host, config, api) {
      host.classList.add("mirror-slot");
      const element = document.createElement("div");
      element.className = "mirror";
      host.append(element);
      element.style.setProperty("--aspect", String(config.aspect ?? FALLBACK_ASPECT));
      const canvas = document.createElement("canvas");
      const waiting = document.createElement("div");
      waiting.className = "mirror-waiting";
      const text = document.createElement("span");
      text.textContent = waitingText;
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
        if (header.id !== config.id) return;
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
        if (message.mirror === config.id) waiting.hidden = false;
      });

      const subscribe = () => api.send({ t: "subscribe", mirror: config.id });
      api.on("connected", subscribe);
      if (api.isConnected()) subscribe();

      canvas.addEventListener("pointerdown", (event) => {
        const box = canvas.getBoundingClientRect();
        api.send({
          t: "tap",
          mirror: config.id,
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
}
