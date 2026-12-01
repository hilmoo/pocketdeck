const CODE_LENGTH = 6;

export function showPairing(onPaired) {
  const overlay = document.createElement("div");
  overlay.className = "pairing";
  const card = document.createElement("form");
  card.className = "card pairing-card";

  const title = document.createElement("h1");
  title.textContent = "Pair with your PC";
  const help = document.createElement("p");
  help.className = "hint";
  help.textContent = "Right-click the PocketDeck tray icon on your PC, choose “Pair a phone…”, and enter the code it shows.";
  const input = document.createElement("input");
  input.className = "input pairing-code";
  input.inputMode = "numeric";
  input.autocomplete = "one-time-code";
  input.maxLength = CODE_LENGTH + 1;
  input.placeholder = "000 000";
  input.setAttribute("aria-label", "Pairing code");
  const error = document.createElement("p");
  error.className = "pairing-error";
  error.hidden = true;
  const submit = document.createElement("button");
  submit.className = "btn";
  submit.type = "submit";
  submit.textContent = "Pair";

  card.append(title, help, input, error, submit);
  overlay.append(card);
  document.body.append(overlay);
  input.focus();

  let busy = false;
  card.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (busy) return;
    busy = true;
    submit.disabled = true;
    error.hidden = true;
    try {
      const response = await fetch("/auth/pair", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ code: input.value }),
      });
      if (response.ok) {
        overlay.remove();
        onPaired();
        return;
      }
      error.textContent = "That code didn’t work. Ask the PC for a new one.";
    } catch {
      error.textContent = "Can’t reach the PC.";
    }
    error.hidden = false;
    input.value = "";
    busy = false;
    submit.disabled = false;
  });
}
