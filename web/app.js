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
// Durable sessions (the owner's decision D42, slice WS-E9.0). The server gives every new session
// an id (16 bytes of operating-system entropy, as the token): the first push on a connection,
// `session.attached { session, number, resumed, evaluating, evaluator, graceMillis }`, carries it,
// and this client keeps it in the tab's sessionStorage (`manytalk.session`) — never in the DOM,
// never shown or logged — and presents it as the `session` query parameter beside the token when
// it connects, so that a reload or a reconnection reattaches to the same session: its inspector's
// objects, its kept regions, its transcript queue and an evaluation that is still running. A
// missing or unknown id starts a new session (resumed false), whose id the client then stores.
// One evaluation at a time per session: while one runs (`client.evaluating`, the event
// 'client.evaluating') the workspace and the inspector are busy; an evaluation outlives a closed
// socket (its request stays pending), and its outcome arrives after the reattach as the push
// `eval.completed { result | error, purpose }`, which resolves the pending request or, after a
// reload, reaches the workspace through the event of the same name. When a newer tab presents
// the same id — Chrome's Duplicate tab copies sessionStorage — the server takes the session over:
// this tab gets `session.takenOver`, enters the state 'takenOver' and does not reconnect by
// itself; the notice offers to take the session back (reconnectHere) or to start a new one
// (newSession).
//
// The tool modules (`mt-transcript.js`, `mt-workspace.js`, `mt-browser.js`, `mt-processes.js`,
// `mt-regions.js`, `mt-inspector.js`, since slice WS-E10.2 `mt-system.js`) import `client` from
// this module (`mt-workspace.js` also `selectView`, to open the Inspector from Inspect it); this
// module imports none of them, so there is no import cycle (`mt-processes.js` and
// `mt-inspector.js` also import the generic record helpers of `mt-regions.js`, which imports
// nothing but this module).
//
// The main menu (`<nav class="mt-menu" role="tablist">` in index.html) selects one view:
// Browser (first, selected when the page opens), Workspace (workspace and transcript side by
// side), Transcript (full width), Processes, Regions (the region and lease inspector),
// Inspector (the object inspector, ADR-021 D.3; the workspace's Inspect it opens it) or, since
// slice WS-E10.2, System (the System reporter). Showing a view dispatches an `mt-view` event on
// the document with the view's name, which the Processes, Regions and System views use to
// refresh. The selection is remembered per tab in sessionStorage; the menu is keyboard operable as
// a tablist (Tab reaches the selected item, Left/Right/Home/End move and select). The one
// <mt-transcript> element is moved into the pane of the view that shows it, so its contents
// survive switching views.

const RECONNECT_MIN_MS = 500;
const RECONNECT_MAX_MS = 10_000;
// How long a connection may stay without session.attached before the client closes it and
// reconnects (a socket the server could not hand to its session).
const ATTACH_TIMEOUT_MS = 5_000;
// How long a reattached client waits for eval.completed when the session says its evaluation has
// ended: the push follows session.attached at once, unless the answer went to the closed socket.
const COMPLETION_WAIT_MS = 1_500;
const TOKEN_KEY = 'manytalk.sessionToken';
const SESSION_KEY = 'manytalk.session';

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

/** The MtError of a protocol error object. */
function errorOf(error) {
  const object = typeof error === 'object' && error !== null ? error : {};
  const warnings = Array.isArray(object.warnings) ? object.warnings.map(String) : [];
  return new MtError(String(object.tag ?? 'error'), String(object.text ?? ''), warnings, object);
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

function rememberedSession() {
  try {
    return sessionStorage.getItem(SESSION_KEY) || '';
  } catch {
    return '';
  }
}

function rememberSession(id) {
  try {
    if (id) {
      sessionStorage.setItem(SESSION_KEY, id);
    } else {
      sessionStorage.removeItem(SESSION_KEY);
    }
  } catch {
    // Storage unavailable: the id lives in memory for this page only.
  }
}

const WORKED_KEY = 'manytalk.worked';
/** The requests by which somebody works in the image, rather than looks at it. */
const WORK = ['eval.evaluate', 'code.save', 'code.defineClass', 'code.definePackage'];

function rememberedWork() {
  try {
    return localStorage.getItem(WORKED_KEY) !== null;
  } catch {
    return false;
  }
}

/**
 * The connection to the image. States: 'disconnected' (will reconnect), 'connecting',
 * 'connected', 'unauthorized' (no token, or the token was refused: waits for a new one),
 * 'takenOver' (a newer tab took this tab's session over: waits for reconnectHere or newSession).
 * Local events on `events`: 'client.state' with the new state, 'client.evaluating' with whether
 * an evaluation of the session runs, 'client.worked' as somebody first evaluates or saves
 * something, 'session.attached' with the session (its id left out).
 * Server push events are emitted under their own names ('transcript.output', ...);
 * 'eval.completed' only when no request of this page waits for it (a reloaded page).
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
  #attachTimer = 0;
  #completionTimer = 0;
  #sessionId = '';
  #session = null;
  #evaluation = null;
  #resumed = false;
  #hasWorked = rememberedWork();

  constructor(url) {
    this.#url = url;
    this.#sessionId = rememberedSession();
  }

  get state() {
    return this.#state;
  }

  get isConnected() {
    return this.#state === 'connected';
  }

  /**
   * The session this tab is attached to, as the last session.attached described it — { number,
   * resumed, evaluating, evaluator, graceMillis }, never its id —, or null before the first.
   */
  get session() {
    return this.#session === null ? null : { ...this.#session };
  }

  /** Whether an evaluation of this tab's session runs: one this page asked for, or after a reload one an earlier page did. */
  get evaluating() {
    return this.#evaluation !== null || this.#resumed;
  }

  /**
   * Whether somebody has worked in a page of this address: evaluated or saved something. The browser's
   * line on where to begin goes by it. Kept beyond the tab (localStorage), a yes and nothing else.
   */
  get hasWorked() {
    return this.#hasWorked;
  }

  #worked() {
    if (this.#hasWorked) {
      return;
    }
    this.#hasWorked = true;
    try {
      localStorage.setItem(WORKED_KEY, 'yes');
    } catch {
      // Storage unavailable: known for this page only.
    }
    this.events.emit('client.worked', true);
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
      this.#giveUpEvaluation('unauthorized', 'not connected to the image');
      this.#setState('unauthorized');
      return;
    }
    const session = this.#sessionId ? `&session=${encodeURIComponent(this.#sessionId)}` : '';
    const socket = new WebSocket(`${this.#url}?token=${encodeURIComponent(this.#token)}${session}`);
    this.#socket = socket;
    this.#setState('connecting');
    socket.addEventListener('open', () => {
      if (socket !== this.#socket) {
        return;
      }
      this.#authorized = true;
      this.#retryMs = RECONNECT_MIN_MS;
      clearTimeout(this.#attachTimer);
      this.#attachTimer = setTimeout(() => {
        if (socket === this.#socket && this.#session === null) {
          socket.close();
        }
      }, ATTACH_TIMEOUT_MS);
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
      clearTimeout(this.#attachTimer);
      this.#session = null;
      this.#failPending('disconnected', 'the connection to the image closed');
      if (this.#evaluation !== null) {
        // The session lives on: the evaluation's outcome comes after the reattach (eval.completed).
        this.#evaluation.detached = true;
      }
      if (this.#state === 'takenOver') {
        return;
      }
      if (this.#authorized) {
        this.#setState('disconnected');
        this.#retryTimer = setTimeout(() => this.connect(), this.#retryMs);
        this.#retryMs = Math.min(this.#retryMs * 2, RECONNECT_MAX_MS);
      } else {
        this.#giveUpEvaluation('unauthorized', 'the image refused the session token');
        this.#setState('unauthorized');
      }
    });
  }

  /** Closes the connection and stops reconnecting. */
  disconnect() {
    clearTimeout(this.#retryTimer);
    this.#dropSocket();
    this.#failPending('disconnected', 'disconnected');
    this.#giveUpEvaluation('disconnected', 'disconnected');
    this.#setState('disconnected');
  }

  /** In a tab whose session a newer tab took over: connect again presenting the id, which takes the session back. */
  reconnectHere() {
    this.#retryMs = RECONNECT_MIN_MS;
    this.connect();
  }

  /** Forget this tab's session and connect anew: a new session, with its own id. */
  newSession() {
    this.#sessionId = '';
    rememberSession('');
    this.#retryMs = RECONNECT_MIN_MS;
    this.connect();
  }

  /** Sends a request; resolves with the result or rejects with an MtError. */
  request(op, args = {}) {
    return new Promise((resolve, reject) => {
      if (!this.isConnected || this.#socket === null) {
        reject(new MtError('disconnected', 'not connected to the image'));
        return;
      }
      if (op === 'eval.evaluate' && this.evaluating) {
        reject(new MtError('evaluating', 'an evaluation of this session runs: wait for its answer, or cancel it in the Processes view'));
        return;
      }
      if (WORK.includes(op)) {
        this.#worked();
      }
      const id = this.#nextId;
      this.#nextId += 1;
      if (op === 'eval.evaluate') {
        this.#evaluation = { id, resolve, reject, detached: false };
        this.events.emit('client.evaluating', true);
      } else {
        this.#pending.set(id, { resolve, reject });
      }
      this.#socket.send(JSON.stringify({ id, op, args }));
    });
  }

  #dropSocket() {
    const socket = this.#socket;
    if (socket !== null) {
      this.#socket = null;
      clearTimeout(this.#attachTimer);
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
      if (message.event === 'session.attached') {
        this.#attached(message.data ?? {});
      } else if (message.event === 'session.takenOver') {
        this.#takenOver();
      } else if (message.event === 'eval.completed') {
        this.#completed(message.data ?? {});
      } else {
        this.events.emit(message.event, message.data);
      }
      return;
    }
    if (this.#evaluation !== null && message.id === this.#evaluation.id) {
      this.#settleEvaluation(message.error ? errorOf(message.error) : null, message.result);
      return;
    }
    const pending = this.#pending.get(message.id);
    if (!pending) {
      return;
    }
    this.#pending.delete(message.id);
    if (message.error) {
      pending.reject(errorOf(message.error));
    } else {
      pending.resolve(message.result);
    }
  }

  /** session.attached: keep the id (never shown), describe the session, and settle what a new session ends. */
  #attached(data) {
    clearTimeout(this.#attachTimer);
    if (typeof data.session === 'string' && data.session !== '') {
      this.#sessionId = data.session;
      rememberSession(data.session);
    }
    const { session: _id, ...visible } = data;
    this.#session = visible;
    if (visible.resumed !== true) {
      // A new session: an evaluation an earlier connection started ended with its session.
      this.#resumed = false;
      this.#giveUpEvaluation('sessionEnded', 'the session this tab belonged to has ended: this is a new session (an evaluation it ran, the inspector\'s objects and the kept regions went with it)');
    } else if (visible.evaluating === true) {
      if (this.#evaluation === null) {
        this.#resumed = true;
      }
    } else if (this.#evaluation !== null && this.#evaluation.detached) {
      clearTimeout(this.#completionTimer);
      this.#completionTimer = setTimeout(() => {
        if (this.#evaluation !== null && this.#evaluation.detached) {
          this.#settleEvaluation(new MtError('disconnected', 'the evaluation ended while the connection was closed, and its answer did not reach this page'));
        }
      }, COMPLETION_WAIT_MS);
    }
    this.events.emit('client.evaluating', this.evaluating);
    this.events.emit('session.attached', { ...visible });
  }

  /** session.takenOver: a newer tab took the session over; this tab does not reconnect by itself. */
  #takenOver() {
    this.#resumed = false;
    this.#failPending('takenOver', 'this session continues in another tab');
    this.#giveUpEvaluation('takenOver', 'this session continues in another tab, which shows the evaluation\'s outcome');
    this.#setState('takenOver');
  }

  /** eval.completed: the outcome of an evaluation an earlier connection of the session started. */
  #completed(data) {
    clearTimeout(this.#completionTimer);
    const error = data.error ? errorOf(data.error) : null;
    if (this.#evaluation !== null) {
      this.#settleEvaluation(error, data.result);
      return;
    }
    this.#resumed = false;
    this.events.emit('client.evaluating', false);
    this.events.emit('eval.completed', data);
  }

  #settleEvaluation(error, result) {
    const evaluation = this.#evaluation;
    this.#evaluation = null;
    this.#resumed = false;
    this.events.emit('client.evaluating', false);
    if (evaluation === null) {
      return;
    }
    if (error) {
      evaluation.reject(error);
    } else {
      evaluation.resolve(result);
    }
  }

  #giveUpEvaluation(tag, text) {
    if (this.#evaluation !== null) {
      this.#settleEvaluation(new MtError(tag, text));
    } else if (this.#resumed) {
      this.#resumed = false;
      this.events.emit('client.evaluating', false);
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
  takenOver: 'This session continues in another tab',
};

const form = document.getElementById('token-form');
const input = document.getElementById('token');
const status = document.getElementById('status');
const notice = document.getElementById('session-notice');

/** How long the notice of a take-over stays (slice WS-MV10). */
const FLOOR_NOTICE_MS = 60000;
let floorTimer = null;

/**
 * The banner of the project's floor (ADR-035 K6 (b), K.7): read-only, naming the process that
 * writes the project; gone once this server writes — after a take-over (slice WS-MV10) it says so
 * for a while, naming the writer that ended and where the files that writer changed are taken in.
 */
function showFloor(writer, before, setAside = null) {
  const floor = document.getElementById('floor-notice');
  if (!floor) {
    return;
  }
  const text = floor.querySelector('.mt-floor-notice-text');
  clearTimeout(floorTimer);
  floor.dataset.state = writer === null ? 'writes' : 'readOnly';
  if (writer !== null) {
    floor.hidden = false;
    if (text) {
      text.textContent = before === null
        ? `Read-only: ${writer}. This server browses, evaluates and tests; every save is refused.`
        : `Read-only: the writer changed, ${writer} writes the project now. Every save here is still refused.`;
    }
    return;
  }
  if (before === null) {
    floor.hidden = true;
    if (text) {
      text.textContent = '';
    }
    return;
  }
  floor.hidden = false;
  if (text) {
    // The review of slice WS-MV10: a session the writer left without its stop was set aside.
    const aside = setAside === null ? ''
      : ` It ended without its stop: its change journal was not recovered — what it installed by evaluation and did not write is gone — and is kept under ${setAside}.`;
    text.textContent = `This server writes the project now: ${before} ended.${aside} Saves are written; a file the writer before changed is listed above the browser — Load from disk… takes it in.`;
  }
  floorTimer = setTimeout(() => { floor.hidden = true; }, FLOOR_NOTICE_MS);
}

/**
 * The low-space banner (ADR-032 E.11.10; the administrator's decision D200; slice WS-LS4): over
 * the tools while the heap is low or critical, gone when it is back to normal. `reading` is
 * system.lowSpace's data or session.attached's lowSpace — { state, episodes, criticals, liveWords,
 * boundWords, lowestRoomWords } —, or null for normal.
 */
function showLowSpace(reading) {
  const banner = document.getElementById('low-space-notice');
  if (!banner) {
    return;
  }
  const state = reading && typeof reading.state === 'string' ? reading.state : 'normal';
  banner.dataset.state = state;
  banner.hidden = state !== 'low' && state !== 'critical';
  const text = banner.querySelector('.mt-floor-notice-text');
  if (!text) {
    return;
  }
  const live = Number(reading?.liveWords);
  const bound = Number(reading?.boundWords);
  const share = bound > 0 ? `${Math.floor((100 * live) / bound)} % of the heap's bound live` : 'the heap near its bound';
  text.textContent = state === 'critical'
    ? `Critical: collections in a row freed almost nothing — the image is at its memory bound (${share}). A larger --heap-limit at the next start, or less held in the image, would help.`
    : state === 'low'
      ? `Low space: ${share} after a collection (episode ${reading?.episodes ?? '?'}).`
      : '';
}

// Slice WS-LS4 (ADR-032 E.11.10): the heap's low-space level changed while this tab was attached.
client.events.on('system.lowSpace', (data) => showLowSpace(data ?? null));

// Slice WS-MV10 (ADR-035 K.7): the floor changed while this tab was attached.
client.events.on('session.floor', (data) => {
  showFloor(typeof data?.readOnly === 'string' ? data.readOnly : null,
    typeof data?.before === 'string' ? data.before : null,
    typeof data?.setAside === 'string' ? data.setAside : null);
});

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
    const number = client.session?.number;
    status.textContent = state === 'connected' && Number.isInteger(number)
      ? `Connected, session ${number}`
      : STATE_LABELS[state] ?? state;
    status.dataset.state = state;
    form.hidden = state !== 'unauthorized';
    if (notice) {
      notice.hidden = state !== 'takenOver';
    }
    if (state === 'unauthorized') {
      input.focus();
    }
  });

  client.events.on('session.attached', (session) => {
    // ADR-035 K6 (b) (slice WS-MV5): a server on a project another process writes serves it read-only.
    showFloor(typeof session.readOnly === 'string' ? session.readOnly : null, null);
    // ADR-032 E.11.10 (slice WS-LS4): a tab that (re)attaches while the heap is low learns it.
    showLowSpace(session.lowSpace ?? null);
    if (client.isConnected && Number.isInteger(session.number)) {
      status.textContent = `Connected, session ${session.number}`;
      status.title = session.resumed
        ? `This tab reattached to its session ${session.number}: its inspector's objects, its kept regions and a running evaluation went on`
        : `This tab's session ${session.number} is new`;
    }
  });
}

if (notice) {
  const back = document.getElementById('session-back');
  const fresh = document.getElementById('session-new');
  if (back) {
    back.addEventListener('click', () => client.reconnectHere());
  }
  if (fresh) {
    fresh.addEventListener('click', () => client.newSession());
  }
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
