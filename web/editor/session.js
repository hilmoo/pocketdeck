import { createToaster } from "/design-system/toast.js";
import { createStore } from "./store.js";

export const store = createStore();

export const session = {
  schema: null,
  toast: createToaster(document.getElementById("toast")),
};
