// ManyTalk web tools: the WebSocket client and the page glue (ADR-008).
//
// Protocol, one WebSocket per tab:
//   request      { "id": n, "op": "ns.name", "args": { ... } }
//   reply        { "id": n, "result": ... } or { "id": n, "error": { "tag": "...", "text": "..." } }
//   server push  { "event": "ns.name", "data": ... }
//
// The session token is presented once, as the `token` query parameter of the upgrade request.
// It comes from the page URL (`/?token=...`, the URL `manytalk serve` prints; the server opens
// the page itself only with it, so the query stays in the address bar and a reload works),
// from this tab's sessionStorage, or from the token form; it is never shown in a prompt() or
// logged.
//
// The tool modules (`mt-transcript.js`, `mt-workspace.js`, `mt-browser.js`, `mt-processes.js`,
// `mt-regions.js`, `mt-inspector.js`) import `client` from this module (`mt-workspace.js` also
// `selectView`, to open the Inspector from Inspect it); this module imports none of them, so there
// is no import cycle (`mt-processes.js` and `mt-inspector.js` also import the generic record
// helpers of `mt-regions.js`, which imports nothing but this module).
//
// The main menu (`<nav class="mt-menu" role="tablist">` in index.html) selects one view:
// Browser (first, selected when the page opens), Workspace (workspace and transcript side by
// side), Transcript (full width), Processes, Regions (the region and lease inspector) or
// Inspector (the object inspector, ADR-021 D.3; the workspace's Inspect it opens it). Showing
// a view dispatches an `mt-view` event on the document with the view's name, which the
// Processes and Regions views use to refresh. The selection is remembered per tab in sessionStorage;
// the menu is keyboard operable as a tablist (Tab reaches the selected item, Left/Right/Home/End
// move and select). The one <mt-transcript> element is moved into the pane of the view that
// shows it, so its contents survive switching views.

const RECONNECT_MIN_MS = 500;
const RECONNECT_MAX_MS = 10_000;
const TOKEN_KEY = 'manytalk.sessionToken';

/**
 * An error reported by the server or by the connection itself: the tag and text of the protocol's
 * error object, the compiler's warnings when it carries them, and `details`, the whole error
 * object for the keys some tags add (compileFailed's line and column, stale's epoch, refused's
 * reason and properties; ADR-021 D.1).
 */
export class MtError extends Error {
  constructor(tag, text, warnings = [], details = {}) {
    super(text);
    this.name = 'MtError';
    this.tag = tag;
    this.warnings = warnings;
    this.details = details;
  }
}

/** A minimal event bus: `on` returns the matching unsubscribe function. */
export class EventBus {
  #handlers = new Map();

  on(name, handler) {
    if (!this.#handlers.has(name)) {
      this.#handlers.set(name, new Set());
    }
    this.#handlers.get(name).add(handler);
    return () => this.off(name, handler);
  }

  off(name, handler) {
    const handlers = this.#handlers.get(name);
    if (handlers) {
      handlers.delete(handler);
      if (handlers.size === 0) {
        this.#handlers.delete(name);
      }
    }
  }

  emit(name, data) {
    const handlers = this.#handlers.get(name);
    if (!handlers) {
      return;
    }
    for (const handler of [...handlers]) {
      try {
        handler(data);
      } catch (error) {
        console.error(`handler for ${name} failed`, error);
      }
    }
  }
}

/**
 * The connection to the image. States: 'disconnected' (will reconnect), 'connecting',
 * 'connected', 'unauthorized' (no token, or the token was refused: waits for a new one).
 * Local events on `events`: 'client.state' with the new state. Server push events are emitted
 * under their own names ('transcript.output', ...).
 */
export class MtClient {
  events = new EventBus();
  #url;
  #token = '';
  #socket = null;
  #state = 'disconnected';
  #authorized = false;
  #nextId = 1;
  #pending = new Map();
  #retryMs = RECONNECT_MIN_MS;
  #retryTimer = 0;

  constructor(url) {
    this.#url = url;
  }

  get state() {
    return this.#state;
  }

  get isConnected() {
    return this.#state === 'connected';
  }

  /** Connects with `token` (or, without an argument, with the token used before). */
  connect(token) {
    if (token !== undefined) {
      this.#token = token;
      this.#authorized = false;
    }
    clearTimeout(this.#retryTimer);
    this.#dropSocket();
    if (!this.#token) {
      this.#setState('unauthorized');
      return;
    }
    const socket = new WebSocket(`${this.#url}?token=${encodeURIComponent(this.#token)}`);
    this.#socket = socket;
    this.#setState('connecting');
    socket.addEventListener('open', () => {
      if (socket !== this.#socket) {
        return;
      }
      this.#authorized = true;
      this.#retryMs = RECONNECT_MIN_MS;
      this.#setState('connected');
    });
    socket.addEventListener('message', (event) => {
      if (socket === this.#socket) {
        this.#receive(event.data);
      }
    });
    socket.addEventListener('close', () => {
      if (socket !== this.#socket) {
        return;
      }
      this.#socket = null;
      this.#failPending('disconnected', 'the connection to the image closed');
      if (this.#authorized) {
        this.#setState('disconnected');
        this.#retryTimer = setTimeout(() => this.connect(), this.#retryMs);
        this.#retryMs = Math.min(this.#retryMs * 2, RECONNECT_MAX_MS);
      } else {
        this.#setState('unauthorized');
      }
    });
  }

  /** Closes the connection and stops reconnecting. */
  disconnect() {
    clearTimeout(this.#retryTimer);
    this.#dropSocket();
    this.#failPending('disconnected', 'disconnected');
    this.#setState('disconnected');
  }

  /** Sends a request; resolves with the result or rejects with an MtError. */
  request(op, args = {}) {
    return new Promise((resolve, reject) => {
      if (!this.isConnected || this.#socket === null) {
        reject(new MtError('disconnected', 'not connected to the image'));
        return;
      }
      const id = this.#nextId;
      this.#nextId += 1;
      this.#pending.set(id, { resolve, reject });
      this.#socket.send(JSON.stringify({ id, op, args }));
    });
  }

  #dropSocket() {
    const socket = this.#socket;
    if (socket !== null) {
      this.#socket = null;
      socket.close();
    }
  }

  #receive(text) {
    let message;
    try {
      message = JSON.parse(text);
    } catch {
      console.error('unreadable message from the image');
      return;
    }
    if (typeof message !== 'object' || message === null) {
      return;
    }
    if (typeof message.event === 'string') {
      this.events.emit(message.event, message.data);
      return;
    }
    const pending = this.#pending.get(message.id);
    if (!pending) {
      return;
    }
    this.#pending.delete(message.id);
    if (message.error) {
      const warnings = Array.isArray(message.error.warnings) ? message.error.warnings.map(String) : [];
      const details = typeof message.error === 'object' && message.error !== null ? message.error : {};
      pending.reject(new MtError(String(message.error.tag ?? 'error'), String(message.error.text ?? ''), warnings, details));
    } else {
      pending.resolve(message.result);
    }
  }

  #failPending(tag, text) {
    for (const { reject } of this.#pending.values()) {
      reject(new MtError(tag, text));
    }
    this.#pending.clear();
  }

  #setState(state) {
    this.#state = state;
    this.events.emit('client.state', state);
  }
}

function webSocketUrl() {
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
  return `${scheme}://${location.host}/ws`;
}

/** The one client of this tab. */
export const client = new MtClient(webSocketUrl());

// ---------------------------------------------------------------------------------------------
// Token handling and page glue.

function tokenFromQuery() {
  return new URLSearchParams(location.search).get('token') ?? '';
}

function rememberToken(token) {
  try {
    sessionStorage.setItem(TOKEN_KEY, token);
  } catch {
    // Storage unavailable: the token lives in memory for this page only.
  }
}

function rememberedToken() {
  try {
    return sessionStorage.getItem(TOKEN_KEY) || '';
  } catch {
    return '';
  }
}

const STATE_LABELS = {
  disconnected: 'Disconnected, reconnecting',
  connecting: 'Connecting',
  connected: 'Connected',
  unauthorized: 'Not connected: enter the session token printed at startup',
};

const form = document.getElementById('token-form');
const input = document.getElementById('token');
const status = document.getElementById('status');

if (form && input && status) {
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    const token = input.value.trim();
    input.value = '';
    if (!token) {
      return;
    }
    rememberToken(token);
    client.connect(token);
  });

  client.events.on('client.state', (state) => {
    status.textContent = STATE_LABELS[state] ?? state;
    status.dataset.state = state;
    form.hidden = state !== 'unauthorized';
    if (state === 'unauthorized') {
      input.focus();
    }
  });
}

const initialToken = tokenFromQuery() || rememberedToken();
if (initialToken) {
  rememberToken(initialToken);
}
client.connect(initialToken);

// ---------------------------------------------------------------------------------------------
// Main menu: one view at a time.

const VIEW_KEY = 'manytalk.view';
const menu = document.querySelector('.mt-menu');

/** Selects the view `name`; answers the name actually selected. */
export function selectView(name, focusItem = false) {
  if (!menu) {
    return null;
  }
  const items = [...menu.querySelectorAll('[role="tab"]')];
  const names = items.map((item) => item.dataset.view);
  const chosen = names.includes(name) ? name : names[0];
  for (const item of items) {
    const selected = item.dataset.view === chosen;
    item.setAttribute('aria-selected', String(selected));
    item.tabIndex = selected ? 0 : -1;
    if (selected && focusItem) {
      item.focus();
    }
  }
  for (const panel of document.querySelectorAll('.mt-view')) {
    panel.hidden = panel.dataset.view !== chosen;
  }
  const transcript = document.querySelector('mt-transcript');
  const host = document.querySelector(`.mt-view[data-view="${chosen}"] .mt-transcript-host`);
  if (transcript && host && transcript.parentElement !== host) {
    host.append(transcript);
  }
  try {
    sessionStorage.setItem(VIEW_KEY, chosen);
  } catch {
    // Storage unavailable: the selection lives for this page only.
  }
  document.dispatchEvent(new CustomEvent('mt-view', { detail: chosen }));
  return chosen;
}

/** The view selected now, or null without a menu. */
export function selectedView() {
  const item = menu ? menu.querySelector('[role="tab"][aria-selected="true"]') : null;
  return item ? item.dataset.view : null;
}

if (menu) {
  menu.addEventListener('click', (event) => {
    const item = event.target.closest('[role="tab"]');
    if (item && menu.contains(item)) {
      selectView(item.dataset.view);
    }
  });
  menu.addEventListener('keydown', (event) => {
    const items = [...menu.querySelectorAll('[role="tab"]')];
    const current = items.findIndex((item) => item.getAttribute('aria-selected') === 'true');
    let next = current;
    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
      next = (current + 1) % items.length;
    } else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
      next = (current - 1 + items.length) % items.length;
    } else if (event.key === 'Home') {
      next = 0;
    } else if (event.key === 'End') {
      next = items.length - 1;
    } else {
      return;
    }
    event.preventDefault();
    selectView(items[next].dataset.view, true);
  });
  let remembered = '';
  try {
    remembered = sessionStorage.getItem(VIEW_KEY) || '';
  } catch {
    remembered = '';
  }
  selectView(remembered || 'browser');
}
