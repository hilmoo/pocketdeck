const TOAST_DURATION_MS = 4000;

export function createToaster(element) {
  let timer = null;
  return function showToast({ level, msg }) {
    element.textContent = msg;
    element.className = `toast ${level}`;
    element.hidden = false;
    clearTimeout(timer);
    timer = setTimeout(() => (element.hidden = true), TOAST_DURATION_MS);
  };
}
