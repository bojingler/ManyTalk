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
// An evaluation that waits at its error (the administrator's decisions D243 and D267; ADR-035's
// notes on it): `eval.evaluate` with waitAtError may answer { waiting }, and the evaluation then
// stands at its error until `eval.choose` says how it goes on. For whoever asked for it nothing has
// come back yet: the promise of request('eval.evaluate') stays open over every wait and settles with
// the evaluation's end, which arrives as the reply to a choice or as `eval.completed`. The client
// keeps the wait (`client.waiting`), tells of it with 'client.waiting', sends a choice (choose) and
// counts the time down itself ('client.waitTick', once a second, no request).
//
// The tool modules (`mt-transcript.js`, `mt-workspace.js`, `mt-browser.js`, `mt-processes.js`,
// `mt-regions.js`, `mt-inspector.js`, since slice WS-E10.2 `mt-system.js`) import `client` from
// this module (`mt-workspace.js` also `selectView`, to open the Inspector from Inspect it); this
// module imports none of them, so there is no import cycle (`mt-workspace.js` also asks
// `mt-inspector.js` for the object that is open there, `mt-processes.js` and
// `mt-inspector.js` also import the generic record helpers of `mt-regions.js`, which imports
// nothing but this module).
//
// The main menu (`<nav class="mt-menu" role="tablist">` in index.html) selects one view:
// Browser (first, selected when the page opens), Workspace (workspace and transcript side by
// side), Transcript (full width), Processes, Regions (the region and lease inspector),
// Inspector (the object inspector, ADR-021 D.3; the workspace's Inspect it opens it) or, since
// slice WS-E10.2, System (the System reporter). Showing a view dispatches an `mt-view` event on
// the document with the view's name, which the Processes, Regions and System views use to
// refresh. While an evaluation waits at its error, a banner over every other view's title leads back to
// the Workspace, and it stays there once the evaluation has ended without a choice. The selection is remembered per tab in sessionStorage; the menu is keyboard operable as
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
// Whether this tab shows a wait: a page loaded after its end can say that nobody chose.
const WAITING_KEY = 'manytalk.waiting';
// secondsLeft is rounded up and the end of the time travels a moment: a wait that ends without a
// choice this close to its time has ended by it.
const TIME_IS_UP_MS = 2_000;
// How long the page waits for a word from a server that has not opened the connection.
const ANSWER_WAIT_MS = 5_000;
// The image notices a closed connection a moment later than the page.
const AWAY_MARGIN_MS = 1_000;
// The answers to eval.choose that refuse the choice: the evaluation waits on, or its end is on its way.
const CHOICE_REFUSED = ['badRequest', 'evaluationNotWaiting'];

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

/** Whether this tab showed a wait last whose end it has not heard. */
function remembersWait() {
  try {
    return sessionStorage.getItem(WAITING_KEY) !== null;
  } catch {
    return false;
  }
}

function rememberWait(on) {
  try {
    if (on) {
      sessionStorage.setItem(WAITING_KEY, 'yes');
    } else {
      sessionStorage.removeItem(WAITING_KEY);
    }
  } catch {
    // Storage unavailable: a page loaded after the wait's end shows the error alone.
  }
}

/** The time a wait has left, as 9:58 or 1:02:05; 0:00 once it is up. */
export function timeLeft(wait) {
  const seconds = Math.max(0, Math.ceil((wait.until - performance.now()) / 1000));
  const two = (number) => String(number).padStart(2, '0');
  const minutes = Math.floor(seconds / 60);
  return minutes < 60
    ? `${minutes}:${two(seconds % 60)}`
    : `${Math.floor(minutes / 60)}:${two(minutes % 60)}:${two(seconds % 60)}`;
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
 * 'takenOver' (a newer tab took this tab's session over: waits for reconnectHere or newSession),
 * 'restarted' (another start of the server answers at this address, which does not know this page's
 * token: the end, for nobody but a person can learn the new token).
 * Local events on `events`: 'client.state' with the new state, 'client.evaluating' with whether
 * an evaluation of the session runs, 'client.worked' as somebody first evaluates or saves
 * something, 'session.attached' with the session (its id left out); 'client.waiting' with the wait
 * of an evaluation that stands at its error (see waiting), or null as it ends, 'client.waitTick' as a
 * second of it has passed, and 'client.waitEnded' when no choice of this page ended it, with why:
 * 'time', 'cancelled', 'away' (this page was gone and nobody chose), or the tag of what ended the
 * session's connection to this page ('sessionEnded', 'takenOver', 'restarted', ...).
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
  #waiting = null;
  #choice = null;
  #outcome = null;
  #tickTimer = 0;
  #awayTimer = 0;
  #graceMillis = 60_000;
  #refusals = 0;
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

  /** How long the image keeps a session whose page has gone, and a wait in it, in milliseconds. */
  get graceMillis() {
    return this.#graceMillis;
  }

  /**
   * The wait of this session's evaluation at its error, or null: what the image tells of it (number,
   * text, stack, restarts, resumable, sendAgain, borrows, ...), `purpose`, what the evaluation was asked
   * for, `until`, when its time is up on this page's clock, and `choosing`, whether a choice is on its
   * way.
   */
  get waiting() {
    return this.#waiting === null ? null : { ...this.#waiting, choosing: this.#choice !== null };
  }

  /**
   * Says how the waiting evaluation goes on: `choice` holds eval.choose's arguments but the number.
   * Resolves once the evaluation has gone on to its end or to its next error; rejects with why the
   * choice is refused, the evaluation waiting as before (badRequest) or no longer there.
   */
  choose(choice) {
    return new Promise((resolve, reject) => {
      if (this.#waiting === null) {
        reject(new MtError('evaluationNotWaiting', 'The evaluation no longer waits.'));
        return;
      }
      if (this.#choice !== null) {
        reject(new MtError('evaluating', 'A choice is on its way.'));
        return;
      }
      if (!this.isConnected || this.#session === null) {
        reject(new MtError('disconnected', 'Not connected to the image.'));
        return;
      }
      const id = this.#nextId;
      this.#nextId += 1;
      this.#choice = { id, resolve, reject };
      this.#socket.send(JSON.stringify({ id, op: 'eval.choose', args: { number: this.#waiting.number, ...choice } }));
      // Its reply may miss this page, and then the evaluation has not ended for want of a choice.
      rememberWait(false);
      this.events.emit('client.waiting', this.waiting);
    });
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
    let opened = false;
    this.#setState('connecting');
    socket.addEventListener('open', () => {
      if (socket !== this.#socket) {
        return;
      }
      opened = true;
      this.#refusals = 0;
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
      const chosen = this.#choice !== null;
      if (chosen) {
        // The choice may have been taken: from here on the evaluation runs, for all this page knows.
        this.#forgetWait();
      }
      this.#failPending('disconnected', 'the connection to the image closed');
      if (this.#evaluation !== null) {
        // The session lives on: the evaluation's outcome comes after the reattach (eval.completed).
        this.#evaluation.detached = true;
      }
      if (this.#awayTimer === 0 && (chosen || this.#waiting !== null)) {
        const left = chosen ? Infinity : Math.max(0, this.#waiting.until - performance.now());
        this.#awayTimer = setTimeout(() => this.#awayTooLong(), Math.min(this.#graceMillis, left) + AWAY_MARGIN_MS);
      }
      if (this.#state === 'takenOver') {
        return;
      }
      if (this.#authorized) {
        this.#setState('disconnected');
        this.#tryAgain(opened);
      } else {
        this.#giveUpEvaluation('unauthorized', 'the image refused the session token');
        this.#setState('unauthorized');
      }
    });
  }

  /**
   * Connects again after a while. A browser does not say why a connection did not open. If the server
   * answers all the same, twice, with a style sheet for which nobody needs the token, the page asks for
   * itself: the server refuses that when it is another start, for each start makes a new token.
   */
  async #tryAgain(opened) {
    const answers = !opened && (await this.#ask('/web/style.css')) === 200;
    this.#refusals = answers ? this.#refusals + 1 : 0;
    const refused = this.#refusals > 1 && (await this.#ask(`/?token=${encodeURIComponent(this.#token)}`)) === 403;
    if (this.#state !== 'disconnected' || this.#socket !== null) {
      return; // Somebody connected or disconnected meanwhile.
    }
    if (refused) {
      this.#giveUpEvaluation('restarted', 'the server that it ran in has ended');
      this.#setState('restarted');
      return;
    }
    clearTimeout(this.#retryTimer);
    this.#retryTimer = setTimeout(() => this.connect(), this.#refusals === 1 ? RECONNECT_MIN_MS : this.#retryMs);
    this.#retryMs = Math.min(this.#retryMs * 2, RECONNECT_MAX_MS);
  }

  /** The status with which the server answers a request for `path`, or null if it does not answer. */
  async #ask(path) {
    try {
      const answer = await fetch(path, { cache: 'no-store', signal: AbortSignal.timeout(ANSWER_WAIT_MS) });
      await answer.text();
      return answer.status;
    } catch {
      return null;
    }
  }

  /** Why nothing is sent now. */
  #notConnected() {
    return new MtError('disconnected', this.#state === 'restarted'
      ? 'ManyTalk was started again, and this page belongs to the start before'
      : 'not connected to the image');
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
        reject(this.#notConnected());
        return;
      }
      if (op === 'eval.evaluate' && this.#waiting !== null) {
        reject(new MtError('evaluationWaiting', 'Not run: an evaluation waits at its error in the Workspace. Choose there how it goes on.'));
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
        this.#evaluation = { id, resolve, reject, detached: false, purpose: args.purpose ?? null, waits: args.waitAtError === true };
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
      } else if (message.event === 'eval.waiting') {
        this.#waits(message.data?.waiting, message.data?.purpose ?? null);
      } else {
        this.events.emit(message.event, message.data);
      }
      return;
    }
    if (this.#choice !== null && message.id === this.#choice.id) {
      this.#chosen(message);
      return;
    }
    if (this.#evaluation !== null && message.id === this.#evaluation.id) {
      if (this.#evaluation.waits && !message.error && message.result?.waiting) {
        this.#waits(message.result.waiting, this.#evaluation.purpose);
        return;
      }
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
    clearTimeout(this.#completionTimer);
    this.#forgetAway();
    if (typeof data.session === 'string' && data.session !== '') {
      this.#sessionId = data.session;
      rememberSession(data.session);
    }
    const { session: _id, waiting, purpose, ...visible } = data;
    if (visible.graceMillis > 0) {
      this.#graceMillis = visible.graceMillis;
    }
    this.#session = visible;
    if (visible.resumed !== true) {
      // A new session: an evaluation an earlier connection started ended with its session.
      this.#resumed = false;
      rememberWait(false);
      this.#giveUpEvaluation('sessionEnded', 'the session this tab belonged to has ended: this is a new session (an evaluation it ran, the inspector\'s objects and the kept regions went with it)');
    } else if (visible.evaluating === true) {
      if (this.#evaluation === null) {
        this.#resumed = true;
      }
      if (!waiting && this.#waiting !== null) {
        // Its time was up meanwhile, and the evaluation is on its way out.
        this.#forgetWait();
        rememberWait(true);
      }
    } else if (this.#evaluation !== null ? this.#evaluation.detached : this.#resumed) {
      this.#completionTimer = setTimeout(
        () => this.#lose('the evaluation ended while the connection was closed, and its answer did not reach this page'), COMPLETION_WAIT_MS);
    }
    this.events.emit('client.evaluating', this.evaluating);
    this.events.emit('session.attached', { ...visible });
    if (waiting) {
      this.#waits(waiting, purpose ?? null);
    }
  }

  /** The outcome of the evaluation that ran when the connection closed does not come any more. */
  #lose(text) {
    if (this.#evaluation !== null) {
      this.#settleEvaluation(new MtError('disconnected', text));
    } else if (this.#resumed) {
      this.#endResumed({ error: { tag: 'disconnected', text }, purpose: null, waitEnded: null });
    }
  }

  #forgetAway() {
    clearTimeout(this.#awayTimer);
    this.#awayTimer = 0;
  }

  /**
   * The connection has been closed for as long as the image waits for a page to come back, or for a
   * choice: the evaluation has given up, and this page ends its wait as the image did. Its outcome comes
   * with the next connection, if there is one. After a choice (no wait is known then) the outcome is not
   * waited for any longer either, so that the page can be used again.
   */
  #awayTooLong() {
    this.#awayTimer = 0;
    const wait = this.#waiting;
    if (wait === null) {
      this.#lose('the connection to the image closed');
      return;
    }
    this.#waitEnded('away');
    const error = { tag: 'evaluationFailed', text: wait.text, stack: wait.stack };
    if (this.#evaluation !== null) {
      this.#settleEvaluation(errorOf(error));
    } else {
      this.#endResumed({ error, purpose: wait.purpose, waitEnded: 'away' });
    }
    rememberWait(true);
  }

  /** The evaluation stands at its error, or still does: `waiting` is the image's description of it. */
  #waits(waiting, purpose) {
    if (typeof waiting !== 'object' || waiting === null || !Number.isInteger(waiting.number)) {
      return;
    }
    if (this.#evaluation === null) {
      this.#resumed = true;
    }
    const { secondsLeft, ...told } = waiting;
    this.#waiting = { ...told, purpose, until: performance.now() + 1000 * (Number(secondsLeft) || 0) };
    rememberWait(true);
    this.events.emit('client.waiting', this.waiting);
    this.#tick();
  }

  /** Tells once a second that a second of the wait has passed, while there is time left. */
  #tick() {
    clearTimeout(this.#tickTimer);
    if (this.#waiting === null) {
      return;
    }
    this.events.emit('client.waitTick', this.waiting);
    const left = this.#waiting.until - performance.now();
    if (left > 0) {
      this.#tickTimer = setTimeout(() => this.#tick(), (left % 1000) + 1);
    }
  }

  /** The reply to eval.choose: the choice refused, the evaluation's next wait, or its end. */
  #chosen(message) {
    const choice = this.#choice;
    this.#choice = null;
    const error = message.error ? errorOf(message.error) : null;
    if (error !== null && CHOICE_REFUSED.includes(error.tag)) {
      if (this.#waiting !== null) {
        rememberWait(true);
        this.events.emit('client.waiting', this.waiting);
      }
      choice.reject(error);
      return;
    }
    choice.resolve();
    const purpose = this.#waiting?.purpose ?? null;
    if (error === null && message.result?.waiting) {
      this.#waits(message.result.waiting, purpose);
      return;
    }
    if (this.#evaluation !== null) {
      this.#settleEvaluation(error, message.result);
      return;
    }
    this.#endResumed(message.error ? { error: message.error, purpose } : { result: message.result, purpose });
  }

  /** The wait is over; whoever shows it hears so. */
  #forgetWait() {
    clearTimeout(this.#tickTimer);
    this.#forgetAway();
    rememberWait(false);
    if (this.#waiting !== null) {
      this.#waiting = null;
      this.events.emit('client.waiting', null);
    }
  }

  /** The wait is over without a choice of this page: `reason` as 'client.waitEnded' tells it. */
  #waitEnded(reason) {
    this.#forgetWait();
    this.events.emit('client.waitEnded', reason);
  }

  /** Why a wait, one this page or an earlier one of the tab showed, ended with `error` and no choice. */
  #reasonOfEnd(error) {
    if (error !== null && error.tag === 'evaluationCancelled') {
      return 'cancelled';
    }
    return this.#waiting !== null && this.#waiting.until - performance.now() < TIME_IS_UP_MS ? 'time' : 'away';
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
    // A choice of this page that is taken brings the end in its own reply; one that was under way as
    // the connection closed has left no wait here.
    const unchosen = this.#waiting !== null || remembersWait();
    const waitEnded = unchosen && error !== null ? this.#reasonOfEnd(error) : null;
    if (waitEnded !== null) {
      this.#waitEnded(waitEnded);
    }
    if (this.#evaluation !== null) {
      this.#settleEvaluation(error, data.result);
      return;
    }
    this.#endResumed({ ...data, waitEnded });
  }

  /** The end of an evaluation that an earlier page of this tab asked for: kept until it is taken. */
  #endResumed(data) {
    this.#forgetWait();
    this.#resumed = false;
    this.#outcome = data;
    this.events.emit('client.evaluating', false);
    this.events.emit('eval.completed', data);
  }

  /**
   * The outcome that 'eval.completed' tells of, once, or null: { result | error, purpose, waitEnded },
   * waitEnded as 'client.waitEnded' tells it, if at all. It may have come before the workspace's module.
   */
  takeOutcome() {
    const outcome = this.#outcome;
    this.#outcome = null;
    return outcome;
  }

  #settleEvaluation(error, result) {
    this.#forgetWait();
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
    if (this.#waiting !== null) {
      this.#waitEnded(tag);
    }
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
    if (this.#choice !== null) {
      const choice = this.#choice;
      this.#choice = null;
      choice.reject(new MtError(tag, text));
    }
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
  restarted: 'Not connected: ManyTalk was started again',
};

const form = document.getElementById('token-form');
const input = document.getElementById('token');
const status = document.getElementById('status');
const notice = document.getElementById('session-notice');
const restart = document.getElementById('restart-notice');

/** How long the notice of a take-over stays (slice WS-MV10). */
const FLOOR_NOTICE_MS = 60000;
let floorTimer = null;

/**
 * Who writes the project, for somebody who works with this page: { who, then }, `then` what makes this
 * page the writer. The image's words (`writer`, ADR-035 K6 (b)) are for an agent as well, and name its
 * endpoint: "process 4711 — manytalk serve --mcp on port 8796: attach to its server to write (…)".
 * Pure: mirrored by tools/browser_check.py, whose tests hold it against the words in the command's source.
 */
export function writerInWords(writer) {
  const what = writer.replace(/^(?:process \d+|another process) — /, '');
  const port = /^manytalk serve\b.* on port (\d+)\b/.exec(what);
  if (port !== null) {
    return { who: `ManyTalk on port ${port[1]}`, then: 'Work in that one\'s page, or stop it: then this page can save.' };
  }
  return what.startsWith('manytalk mcp')
    ? { who: 'Claude Code', then: 'This page can save once that session of Claude Code has ended.' }
    : { who: 'Another ManyTalk', then: 'This page can save once that one has ended.' };
}

/**
 * The banner of the project's floor (ADR-035 K6 (b), K.7): read-only, naming who writes the project;
 * gone once this server writes — after a take-over (slice WS-MV10) it says so for a while, naming the
 * writer that ended and where the files that writer changed are taken in.
 */
function showFloor(writer, before, setAside = null) {
  const floor = document.getElementById('floor-notice');
  if (!floor) {
    return;
  }
  const text = floor.querySelector('.mt-floor-notice-text');
  clearTimeout(floorTimer);
  floor.dataset.state = writer === null ? 'writes' : 'readOnly';
  floor.hidden = writer === null && before === null;
  if (!text) {
    return;
  }
  if (writer !== null) {
    const { who, then } = writerInWords(writer);
    text.textContent = `Read-only: ${who} is writing this project${before === null ? '' : ' now'}. You can read, evaluate and test here, but not save. ${then}`;
    return;
  }
  if (before === null) {
    text.textContent = '';
    return;
  }
  // The review of slice WS-MV10: a session the writer left without its stop was set aside.
  const aside = setAside === null ? ''
    : ` It was cut off: code that it had changed and that is in no file is lost. What it did is kept under ${setAside}.`;
  text.textContent = `You can save here now: ${writerInWords(before).who} has ended.${aside} If it changed files, the Browser lists them: Load from disk… takes them in.`;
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
    if (restart) {
      restart.hidden = state !== 'restarted';
      if (state === 'restarted') {
        // What these said was of the server that has ended.
        showFloor(null, null);
        showLowSpace(null);
      }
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

const NOT_PRINTED = 'This is no address that ManyTalk printed. Copy the whole one that it shows now, from http:// to its end.';

/**
 * The address for a fresh page in what somebody pasted, an address or the line that holds it: { address,
 * token }, or { problem } with what to do instead. `here` is this page's location. The address is opened as
 * it was pasted and never put together from this page's own: a page that was opened as localhost may
 * talk to another program by now, one that listens at [::1] beside the server's 127.0.0.1, and that one
 * must not be given the new token. So only the name that the server listens at and prints is opened.
 */
export function freshAddress(text, here = location) {
  let address = null;
  try {
    address = new URL(/http:\/\/\S+/.exec(text)?.[0] ?? text.trim());
  } catch {
    return { problem: NOT_PRINTED };
  }
  const token = address.searchParams.get('token') ?? '';
  if (address.protocol !== 'http:' || !['127.0.0.1', 'localhost'].includes(address.hostname) || address.pathname !== '/'
      || !/^[0-9a-f]{32}$/i.test(token)) {
    return { problem: NOT_PRINTED };
  }
  if (address.port !== here.port) {
    return { problem: 'This address is another server\'s. Open it in a new tab of your browser.' };
  }
  if (address.hostname !== '127.0.0.1' || address.hostname !== here.hostname) {
    return { problem: `This page was opened as ${here.hostname}, and ManyTalk answers at 127.0.0.1. Open the address in a new tab yourself, as ManyTalk shows it.` };
  }
  return { address: address.href, token };
}

if (restart) {
  const field = document.getElementById('restart-address');
  const note = document.getElementById('restart-note');
  document.getElementById('restart-form').addEventListener('submit', (event) => {
    event.preventDefault();
    const found = freshAddress(field.value);
    field.value = '';
    if (found.problem) {
      note.textContent = found.problem;
      return;
    }
    if (found.token === rememberedToken()) {
      note.textContent = 'This is the address from before. Copy the one that ManyTalk shows now.';
      return;
    }
    // A tab of its own, so that this page and every text in it stay. The browser gives the new tab a copy
    // of what this one keeps (sessionStorage), and so the Workspace's text comes along.
    const opened = window.open(found.address, '_blank');
    note.textContent = opened === null
      ? 'Your browser did not let this page open a tab. Open the address in a new tab yourself.'
      : 'The fresh page is open in a tab of its own. This page stays as it is: close it once you have copied what you need.';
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

// ---------------------------------------------------------------------------------------------
// The way back to an evaluation that waits at its error, over the title of every view but the
// Workspace, which shows the wait itself. It takes no room of its own, so that nothing moves when a
// wait begins or ends while somebody works in another view; and it stays, saying that the evaluation
// has ended, until the Workspace is opened.

const waitBanner = document.getElementById('wait-banner');
const WAIT_ENDS = {
  time: 'The waiting evaluation gave up.',
  away: 'The waiting evaluation gave up.',
  cancelled: 'The waiting evaluation was cancelled.',
  sessionEnded: 'The waiting evaluation ended with its session.',
  restarted: 'The waiting evaluation ended with its server.',
};
let waitEnd = null;

function updateWaitBanner() {
  if (!waitBanner) {
    return;
  }
  const wait = client.waiting?.choosing === false ? client.waiting : null;
  if (wait !== null || selectedView() === 'workspace') {
    waitEnd = null;
  }
  const text = wait !== null ? 'An evaluation waits at its error' : waitEnd;
  waitBanner.hidden = text === null || selectedView() === 'workspace';
  waitBanner.querySelector('.mt-wait-banner-text').textContent = text ?? '';
  waitBanner.querySelector('.mt-wait-banner-time').textContent = wait === null || !client.isConnected ? '' : `${timeLeft(wait)} left`;
}

if (waitBanner) {
  client.events.on('client.waiting', updateWaitBanner);
  client.events.on('client.waitTick', updateWaitBanner);
  client.events.on('client.state', updateWaitBanner);
  client.events.on('client.waitEnded', (reason) => {
    waitEnd = WAIT_ENDS[reason] ?? null;
    updateWaitBanner();
  });
  document.addEventListener('mt-view', updateWaitBanner);
  document.getElementById('wait-go').addEventListener('click', () => {
    selectView('workspace');
    document.dispatchEvent(new CustomEvent('mt-wait'));
  });
}
