const TOKEN_KEY = "pocketdeck-editor-token";

export class ApiError extends Error {
  constructor(status, body) {
    super(body?.error ?? `Request failed (${status})`);
    this.status = status;
    this.body = body;
  }
}

function readToken() {
  const fromUrl = new URLSearchParams(location.hash.slice(1)).get("token");
  try {
    if (fromUrl) {
      sessionStorage.setItem(TOKEN_KEY, fromUrl);
      history.replaceState(null, "", location.pathname);
    }
    return fromUrl ?? sessionStorage.getItem(TOKEN_KEY);
  } catch {
    return fromUrl;
  }
}

const token = readToken();

async function request(method, path, body) {
  const response = await fetch(path, {
    method,
    headers: {
      Authorization: `Bearer ${token ?? ""}`,
      ...(body === undefined ? {} : { "Content-Type": "application/json" }),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = await response.json().catch(() => null);
  if (!response.ok) throw new ApiError(response.status, payload);
  return payload;
}

export const api = {
  hasToken: Boolean(token),
  getConfig: () => request("GET", "/api/config"),
  saveConfig: (config, revision) => request("PUT", "/api/config", { config, revision }),
  validate: (config) => request("POST", "/api/validate", { config }),
  getSchema: () => request("GET", "/api/schema"),
  testActions: (actions) => request("POST", "/api/test-actions", { actions }),
};
