import { h } from "./dom.js";

/** Shows a modal with one button per choice and resolves with the chosen value (null when dismissed). */
export function askDialog({ title, body, choices }) {
  return new Promise((resolve) => {
    let answer = null;
    const dialog = h(
      "dialog",
      { class: "dialog" },
      h(
        "div",
        { class: "dialog-body" },
        h("h2", { class: "dialog-title" }, title),
        h("p", { class: "dialog-text" }, body),
        h(
          "div",
          { class: "dialog-actions" },
          choices.map((choice) =>
            h(
              "button",
              {
                type: "button",
                class: `btn ${choice.variant ?? "outline"}`,
                onClick: () => {
                  answer = choice.value;
                  dialog.close();
                },
              },
              choice.label,
            ),
          ),
        ),
      ),
    );
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(answer);
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}

export async function confirmDialog({ title, body, confirmLabel, destructive = false }) {
  const answer = await askDialog({
    title,
    body,
    choices: [
      { label: "Cancel", value: false },
      { label: confirmLabel, value: true, variant: destructive ? "destructive" : "default" },
    ],
  });
  return answer === true;
}
