// ManyTalk web tools: the WebSocket client and the page glue (ADR-008).
//
// Protocol, one WebSocket per tab:
//   request      { "id": n, "op": "ns.name", "args": { ... } }
//   reply        { "id": n, "result": ... } or { "id": n, "error": { "tag": "...", "text": "..." } }
//   server push  { "event": "ns.name", "data": ... }
//
// The session token is presented once, as the `token` query parameter of the upgrade request.
// It comes from the URL hash (`#token=...`, removed from the address bar once read), from this
// tab's sessionStorage, or from the token form; it is never shown in a prompt() or logged.
//
// The tool modules (`mt-transcript.js`, `mt-workspace.js`) import `client` from this module;
// this module imports none of them, so there is no import cycle.

const RECONNECT_MIN_MS = 500;
const RECONNECT_MAX_MS = 10_000;
const TOKEN_KEY = 'manytalk.sessionToken';

/** An error reported by the server or by the connection itself. */
export class MtError extends Error {
  constructor(tag, text) {
    super(text);
    this.name = 'MtError';
    this.tag = tag;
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
      pending.reject(new MtError(String(message.error.tag ?? 'error'), String(message.error.text ?? '')));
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

function tokenFromHash() {
  const match = /(?:^#|&)token=([^&]+)/.exec(location.hash);
  if (!match) {
    return '';
  }
  history.replaceState(null, '', location.pathname + location.search);
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return '';
  }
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

const initialToken = tokenFromHash() || rememberedToken();
if (initialToken) {
  rememberToken(initialToken);
}
client.connect(initialToken);
