// <mt-inspector>: the object inspector (ADR-021 D.3, ADR-008; docs/understand/architecture/web-protocol.md). It shows one
// object at a time, reached through the handles the image's session hands out:
//   eval.evaluate    { source }  → { printString, className, object? }   object: the handle of the
//                                                                          value, when it has state
//   inspect.object   { ref }     → { ref, className, printString, kind, identityHash, hash, isValue,
//                                    retired, descriptor?: { version, fields, equalityKey, domain } }
//   inspect.fields   { ref }     → [{ name, className, printString, readable, ref? }]
//   inspect.elements { ref, from, limit } → { ref, size, from, limit, elements: [{ index, name,
//                                    className, printString, readable, ref? }] }   a page of the
//                                    indexed elements (slice WS-E9.2; at most 256 a request)
//   inspect.id       { ref }     → { id }               the numeric object ID, on request only (§2.5)
//   inspect.release  { ref }     → true
//   diag.owner       { ref }     → { domain, pid, actor, referenceFree }   a diagnostic (§31)
// The inspect.* answers are lifecycle facts: the connection's task reads what it holds under its own
// authority (§28.1, §28.2), so an object it may not read answers the error notReadable { reason,
// className } — shown as "not readable from this session" —, a released or unknown handle notFound,
// inspect.id of a value refused. diag.owner is an implementation observation and has a section of
// its own under the badge diagnostics. A handle belongs to the tab's session (the owner's decision
// D42, slice WS-E9.0): the session's evaluator actor keeps the objects, so a reload or a
// reconnection that reattaches to the session keeps them — the view reopens the object it showed,
// whose handle it keeps in the tab's sessionStorage (`manytalk.inspector`) — while a new session's
// handles start afresh, and the view says so. While an evaluation of the session runs, the
// inspector does not react (its buttons disabled, the busy cursor; data-busy, style.css): its
// requests would wait for the evaluation, whose process holds the objects.
//
// The workspace's Inspect it (Ctrl/Cmd-I) evaluates and dispatches an `mt-inspect` event on the
// document with { ref, printString, className }; this element listens to it and opens the object.
// Fields with state carry a handle of their own, so the fields table navigates (Inspect), and Back
// returns along the trail. The indexed elements are shown a page of ELEMENTS_PAGE at a time
// (inspect.elements, since slice WS-E9.2: the paging the owner cut from 0.1), Previous and Next
// moving along them; an element with state has a handle of its own, as a field does. Observe ID asks inspect.id: the page never shows an ID unasked, since
// observing one reserves it for good. Release gives the handle back.
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): classes live in
// style.css under .mt-inspector-* and the shared .mt-processes-*, .mt-kind and .mt-table* rules.
// No method of this class carries a DOM method name (append, remove, ...): see mt-transcript.js for
// why. The helpers kindLabel, ownerSentence and describeDescriptor are exported, and
// tools/browser_check.py mirrors them to check the rendering of synthetic answers.

import { client } from './app.js';
import { changeLog } from './mt-changes.js';
import { formatValue } from './mt-regions.js';

const KIND_LABELS = {
  identity: 'identity object',
  value: 'value',
  class: 'class',
  protocol: 'protocol object',
};

// The summary rows of inspect.object's answer in their order; any other key an answer carries gets
// a row of its own under its name, after them, as the diagnostics tables show unknown fields.
const OBJECT_ROWS = [
  { key: 'className', title: 'Class' },
  { key: 'kind', title: 'Kind', show: (object) => kindLabel(object.kind) },
  { key: 'printString', title: 'Print string', pre: true },
  { key: 'identityHash', title: 'Identity hash' },
  { key: 'hash', title: 'Hash', show: (object) => (object.hash === null || object.hash === undefined ? 'not computable here' : String(object.hash)) },
  { key: 'isValue', title: 'Value', show: (object) => formatValue(object.isValue) },
  { key: 'retired', title: 'Retired version', show: (object) => (object.retired ? 'yes: its name is bound to another class now' : 'no') },
  { key: 'descriptor', title: 'Descriptor', show: (object) => describeDescriptor(object.descriptor) },
];
const OWNER_KEYS = ['domain', 'pid', 'actor', 'referenceFree'];
// How many indexed elements one page shows (inspect.elements' limit; the image answers at most 256).
export const ELEMENTS_PAGE = 64;
// How many handles Back remembers: the session keeps at most 64 objects, so an older handle would
// name nothing any more.
const TRAIL_LIMIT = 64;
// What the view says while an evaluation of the session waits at its error (D243).
const WAITING_NOTE = 'An evaluation waits at its error in the Workspace: it holds this session\'s objects, so none can be read until it has gone on.';
// Where the shown handle and the trail are kept for this tab, so that a reloaded page reattached to
// its session reopens them (slice WS-E9.0).
const INSPECTOR_KEY = 'manytalk.inspector';

/** The page's name for a kind of inspect.object: identity object, value, class, protocol object. */
export function kindLabel(kind) {
  return Object.prototype.hasOwnProperty.call(KIND_LABELS, kind) ? KIND_LABELS[kind] : String(kind ?? '');
}

/** A value descriptor as one line: its version, fields, equality key and equality domain. */
export function describeDescriptor(descriptor) {
  if (!descriptor || typeof descriptor !== 'object') {
    return '';
  }
  const list = (names) => (Array.isArray(names) && names.length > 0 ? names.join(', ') : 'none');
  const domain = typeof descriptor.domain === 'number' ? `nominal domain ${descriptor.domain}` : `${descriptor.domain} domain`;
  return `version ${descriptor.version} · fields ${list(descriptor.fields)} · equality key ${list(descriptor.equalityKey)} · ${domain}`;
}

/** What diag.owner's record says, as one sentence: the owning domain, with its pid or actor. */
export function ownerSentence(owner) {
  if (!owner || typeof owner !== 'object') {
    return '';
  }
  let sentence;
  switch (owner.domain) {
    case 'process':
      sentence = owner.pid === null || owner.pid === undefined ? 'Owned by a process.' : `Owned by process ${owner.pid}.`;
      break;
    case 'actor':
      sentence = owner.actor === null || owner.actor === undefined
        ? 'Owned by an actor.'
        : `Owned by the actor whose reference hash is ${owner.actor} (the referenceHash of the Processes view's Actors).`;
      break;
    case 'shared':
      sentence = 'In a shared region of ordinary objects: every execution holding a reference may read and write it.';
      break;
    case 'image':
      sentence = 'In region 0, the boot\'s shared storage: the globals, the class-side bindings and their facilities.';
      break;
    case 'value':
      sentence = 'A value: no owner.';
      break;
    case 'runtime':
      sentence = 'Runtime-protected metadata: a class, a method or another object the runtime keeps.';
      break;
    case 'readOnly':
      sentence = 'A read-only identity object: a literal or a descriptor.';
      break;
    case 'escrow':
      sentence = 'A transfer unit in escrow, between its producer and its recipient.';
      break;
    case 'discarded':
      sentence = 'A discarded transfer unit.';
      break;
    case 'retired':
      sentence = 'Retired: its region went with its owner.';
      break;
    default:
      sentence = `Owned by the domain ${owner.domain}.`;
  }
  return owner.referenceFree === true ? `${sentence} Reference-free.` : sentence;
}

class MtInspector extends HTMLElement {
  #status = null;
  #heading = null;
  #lead = null;
  #summary = null;
  #idLine = null;
  #fieldsNote = null;
  #fieldsHost = null;
  #elementsNote = null;
  #elementsHost = null;
  #previousPage = null;
  #nextPage = null;
  #ownerText = null;
  #ownerList = null;
  #backButton = null;
  #refreshButton = null;
  #idButton = null;
  #releaseButton = null;
  #unsubscribe = [];
  #generation = 0;
  #trail = [];
  #ref = null;
  #state = 'empty';
  #object = null;
  #fields = null;
  #elements = null;
  #owner = null;
  #refusal = null;
  #observed = null;
  #reopen = null;

  connectedCallback() {
    if (this.#status === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('session.attached', (session) => this.#onAttached(session ?? {})),
      client.events.on('client.evaluating', (on) => this.#setBusy(on)),
      client.events.on('client.waiting', () => this.#setBusy(client.evaluating)),
      changeLog.events.on('change', (data) => this.#onCodeChange(data)),
    );
    document.addEventListener('mt-inspect', this.#onInspect);
    this.#setBusy(client.evaluating);
    this.#render();
    // The modules load beside the WebSocket: the session may have attached before this element.
    if (client.session !== null) {
      this.#onAttached(client.session);
    }
  }

  /** Whether the inspector is busy: an evaluation of its session runs, or waits at its error. */
  get busy() {
    return this.dataset.busy === 'true';
  }

  /** Whether an evaluation of the session waits at its error: the objects are out of reach until it goes on, and the view says so. */
  get #isWaiting() {
    return client.waiting?.choosing === false;
  }

  /**
   * A connection attached to the tab's session: a new session's handles start afresh, so what the
   * view shows is forgotten; a reattached session keeps them, and a page that shows nothing yet —
   * a reload — reopens the handle it kept.
   */
  #onAttached(session) {
    if (session.resumed !== true) {
      this.#reopen = null;
      if (this.#ref !== null) {
        this.#forget('This tab is connected to a new session, whose handles start afresh. Inspect a value again from the Workspace.');
      }
      forgetInspection();
      return;
    }
    if (this.#ref !== null) {
      return;
    }
    this.#reopen = keptInspection();
    this.#reopenWhenIdle();
  }

  /**
   * A class got new instance variables, and so did its objects (§28.3, D274): the object shown, which
   * may be one, is asked for again. While an evaluation of the session holds the objects, the shown
   * fields stay as they are; Refresh asks for them.
   */
  #onCodeChange(data) {
    const properties = Array.isArray(data?.properties) ? data.properties : [];
    if (data?.kind === 'classChanged' && properties.includes('instanceVariables') && this.#state === 'shown' && !this.busy) {
      this.refresh();
    }
  }

  /** Reopens the handle a reloaded page kept, once no evaluation of the session runs. */
  #reopenWhenIdle() {
    const kept = this.#reopen;
    if (kept === null || client.evaluating || !client.isConnected) {
      return;
    }
    this.#reopen = null;
    if (this.#ref === null) {
      this.#trail = kept.trail;
      this.#load(kept.ref);
    }
  }

  #setBusy(on) {
    if (this.#status === null) {
      return;
    }
    this.dataset.busy = String(on === true);
    this.setAttribute('aria-busy', String(on === true && !this.#isWaiting));
    this.dataset.waiting = String(this.#isWaiting);
    if (this.#isWaiting) {
      this.#setStatus(WAITING_NOTE, 'idle');
    } else if (this.#status.textContent === WAITING_NOTE) {
      this.#setStatus('', 'idle');
    }
    this.#render();
    if (on !== true) {
      this.#reopenWhenIdle();
    }
  }

  /**
   * Keeps the shown handle and the trail in the tab's sessionStorage, or forgets them once the
   * handle is released or names nothing; a view that shows nothing yet — a page still connecting —
   * leaves what was kept alone.
   */
  #keep() {
    if (this.#ref === null) {
      return;
    }
    if (this.#state === 'released' || this.#state === 'notFound') {
      forgetInspection();
      return;
    }
    const className = this.#state === 'shown' ? String(this.#object?.className ?? '') : '';
    try {
      sessionStorage.setItem(INSPECTOR_KEY, JSON.stringify({ ref: this.#ref, trail: this.#trail, className }));
    } catch {
      // Storage unavailable: the view's handles live for this page only.
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    document.removeEventListener('mt-inspect', this.#onInspect);
  }

  /** The handle shown, or null. */
  get ref() {
    return this.#ref;
  }

  /**
   * What the view shows: 'empty' (nothing inspected), 'loading', 'shown', 'notReadable', 'released',
   * 'notFound' (the session keeps nothing under the handle) or 'error'.
   */
  get state() {
    return this.#state;
  }

  /** The last inspect.object answer, as a plain object, or null. */
  get object() {
    return this.#object === null ? null : JSON.parse(JSON.stringify(this.#object));
  }

  /** The last inspect.fields answer, as plain objects, or null. */
  get fields() {
    return this.#fields === null ? null : JSON.parse(JSON.stringify(this.#fields));
  }

  /**
   * The page of indexed elements shown (inspect.elements' last answer, slice WS-E9.2): { ref, size,
   * from, limit, elements }, or null.
   */
  get elements() {
    return this.#elements === null ? null : JSON.parse(JSON.stringify(this.#elements));
  }

  /**
   * Shows the page of indexed elements from the index `from` on (inspect.elements, ELEMENTS_PAGE
   * at a time; slice WS-E9.2); answers whether the image answered it.
   */
  async page(from) {
    const ref = this.#ref;
    if (ref === null || this.#state !== 'shown' || !Number.isInteger(from) || from < 1) {
      return false;
    }
    this.#setStatus(`Elements from ${from}`, 'busy');
    try {
      const answer = await client.request('inspect.elements', { ref, from, limit: ELEMENTS_PAGE });
      if (ref !== this.#ref) {
        return false;
      }
      this.#elements = answer;
      const shown = answer.elements.length === 0 ? 'none' : `${from}–${from + answer.elements.length - 1}`;
      this.#setStatus(`Elements ${shown} of ${answer.size}`, 'idle');
      this.#renderElements();
      return true;
    } catch (error) {
      if (ref === this.#ref) {
        this.#setStatus(`${error.message} [${error.tag}]`, 'error');
      }
      return false;
    }
  }

  /** The last diag.owner answer, as a plain object, or null. */
  get owner() {
    return this.#owner === null ? null : { ...this.#owner };
  }

  /** The error of the last refused inspect.object (notReadable, notFound, ...): { tag, reason, className, text }. */
  get refusal() {
    return this.#refusal === null ? null : { ...this.#refusal };
  }

  /** The answer of the last Observe ID for the shown object: { id } or { tag, text }, or null. */
  get observedId() {
    return this.#observed === null ? null : { ...this.#observed };
  }

  /** The handles visited, the shown one last. */
  get trail() {
    return [...this.#trail];
  }

  /** Opens the object kept under `ref`: its description, its fields and, apart, its owner. */
  async inspect(ref) {
    if (!Number.isInteger(ref) || this.#isWaiting) {
      return;
    }
    if (this.#trail[this.#trail.length - 1] !== ref) {
      this.#trail.push(ref);
      if (this.#trail.length > TRAIL_LIMIT) {
        this.#trail.shift();
      }
    }
    await this.#load(ref);
  }

  /** Returns to the object shown before the current one along the trail. */
  async back() {
    const previous = this.#previous();
    if (previous === null) {
      return;
    }
    if (this.#trail[this.#trail.length - 1] === this.#ref) {
      this.#trail.pop();
    }
    await this.#load(previous);
  }

  /** Asks the image for the shown object again. */
  async refresh() {
    if (this.#ref !== null) {
      await this.#load(this.#ref);
    }
  }

  /** Observe ID: asks inspect.id for the shown object — observing an ID reserves it (§2.5). */
  async observeId() {
    const ref = this.#ref;
    if (ref === null) {
      return;
    }
    this.#setStatus('Observing the object ID', 'busy');
    try {
      const answer = await client.request('inspect.id', { ref });
      if (ref !== this.#ref) {
        return;
      }
      this.#observed = { id: answer.id };
      this.#setStatus(`Object ID observed: ${answer.id}`, 'idle');
    } catch (error) {
      if (ref !== this.#ref) {
        return;
      }
      this.#observed = { tag: error.tag, text: error.message };
      this.#setStatus(`${error.message} [${error.tag}]`, 'error');
    }
    this.#renderId();
  }

  /** Release: gives the shown handle back; the session keeps the object no longer. */
  async releaseObject() {
    const ref = this.#ref;
    if (ref === null) {
      return;
    }
    try {
      await client.request('inspect.release', { ref });
      this.#trail = this.#trail.filter((each) => each !== ref);
      this.#object = null;
      this.#fields = null;
      this.#elements = null;
      this.#owner = null;
      this.#state = 'released';
      this.#setStatus(`Released handle ${ref}`, 'idle');
    } catch (error) {
      this.#state = error.tag === 'notFound' ? 'notFound' : 'error';
      this.#refusal = { tag: error.tag, text: error.message };
      this.#setStatus(`${error.message} [${error.tag}]`, 'error');
    }
    this.#render();
  }

  // -------------------------------------------------------------------------------------------

  /** The handle Back returns to: the trail's entry before the shown one (which a release removed), or null. */
  #previous() {
    const trail = this.#trail;
    const end = trail[trail.length - 1] === this.#ref ? trail.length - 1 : trail.length;
    return end > 0 ? trail[end - 1] : null;
  }

  #onInspect = (event) => {
    const ref = event.detail ? event.detail.ref : null;
    if (Number.isInteger(ref)) {
      this.inspect(ref);
    }
  };

  #forget(note) {
    this.#trail = [];
    this.#ref = null;
    this.#object = null;
    this.#fields = null;
    this.#elements = null;
    this.#owner = null;
    this.#refusal = null;
    this.#observed = null;
    this.#state = 'empty';
    this.#setStatus(note, 'idle');
    this.#render();
  }

  async #load(ref) {
    const generation = ++this.#generation;
    this.#ref = ref;
    this.#state = 'loading';
    this.#observed = null;
    this.#setStatus(`Inspecting handle ${ref}`, 'busy');
    this.#render();
    const failed = (error) => ({ error });
    const [object, fields, elements, owner] = await Promise.all([
      client.request('inspect.object', { ref }).catch(failed),
      client.request('inspect.fields', { ref }).catch(failed),
      client.request('inspect.elements', { ref, from: 1, limit: ELEMENTS_PAGE }).catch(failed),
      client.request('diag.owner', { ref }).catch(failed),
    ]);
    if (generation !== this.#generation) {
      return;
    }
    this.#owner = owner && !owner.error ? owner : null;
    if (object && object.error) {
      const error = object.error;
      this.#object = null;
      this.#fields = null;
      this.#elements = null;
      this.#refusal = { tag: error.tag, text: error.message, reason: error.details?.reason ?? null, className: error.details?.className ?? null };
      this.#state = error.tag === 'notReadable' ? 'notReadable' : error.tag === 'notFound' ? 'notFound' : 'error';
      this.#setStatus(error.tag === 'notReadable' ? 'Not readable from this session' : `${error.message} [${error.tag}]`, error.tag === 'notReadable' ? 'idle' : 'error');
    } else {
      this.#object = object;
      this.#fields = Array.isArray(fields) ? fields : null;
      this.#elements = elements && !elements.error && Array.isArray(elements.elements) ? elements : null;
      this.#refusal = null;
      this.#state = 'shown';
      this.#setStatus(`Inspected ${new Date().toLocaleTimeString()}`, 'idle');
    }
    this.#render();
  }

  #render() {
    if (this.#heading === null) {
      return;
    }
    const state = this.#state;
    const busy = this.busy;
    this.dataset.state = state;
    this.dataset.ref = this.#ref === null ? '' : String(this.#ref);
    this.#backButton.disabled = busy || this.#previous() === null;
    this.#refreshButton.disabled = busy || this.#ref === null || state === 'released';
    this.#idButton.disabled = busy || state !== 'shown';
    this.#releaseButton.disabled = busy || this.#ref === null || state === 'released' || state === 'notFound' || state === 'loading';
    this.#keep();
    this.#summary.replaceChildren();
    this.#fieldsHost.replaceChildren();
    this.#elementsHost.replaceChildren();
    this.#elementsNote.textContent = '';
    this.#previousPage.disabled = true;
    this.#nextPage.disabled = true;
    this.#idLine.textContent = '';
    this.#heading.dataset.kind = '';
    this.#lead.dataset.kind = '';
    if (state === 'empty') {
      this.#heading.textContent = 'Nothing inspected';
      this.#lead.textContent = this.#isWaiting && this.#reopen !== null
        ? `The object that was open here${this.#reopen.className ? `, ${article(this.#reopen.className)} ${this.#reopen.className},` : ''} comes back once the waiting evaluation has gone on.`
        : 'Evaluate an expression in the Workspace and press Inspect it (Ctrl/Cmd-I): its value opens here, with its fields, each with state one click away.';
      this.#fieldsNote.textContent = '';
      this.#renderOwner();
      return;
    }
    if (state === 'loading') {
      this.#heading.textContent = `Handle ${this.#ref}`;
      this.#lead.textContent = 'Asking the image…';
      this.#fieldsNote.textContent = '';
      this.#renderOwner();
      return;
    }
    if (state === 'released') {
      this.#heading.textContent = `Handle ${this.#ref}, released`;
      this.#lead.textContent = 'Released: this session keeps the object no longer, and the handle names nothing from now on.';
      this.#fieldsNote.textContent = '';
      this.#renderOwner();
      return;
    }
    if (state === 'notReadable') {
      const refusal = this.#refusal ?? {};
      const className = refusal.className ? `${article(refusal.className) === 'an' ? 'An' : 'A'} ${refusal.className}` : 'An object';
      this.#heading.textContent = `${refusal.className ?? 'Object'} (handle ${this.#ref}), not readable`;
      this.#lead.textContent = `${className}, not readable from this session${refusal.reason ? ` (${refusal.reason})` : ''}: its contents belong to another principal or a live grant suspends the access, and every read of the inspector runs under this connection's task's authority — nothing of its state is shown.`;
      this.#lead.dataset.kind = 'notReadable';
      this.#fieldsNote.textContent = '';
      this.#renderOwner();
      return;
    }
    if (state !== 'shown' || this.#object === null) {
      const refusal = this.#refusal ?? {};
      this.#heading.textContent = `Handle ${this.#ref}`;
      this.#lead.textContent = refusal.tag === 'notFound'
        ? 'This session keeps no object under this handle: it was released, or dropped as the least recently handed out of 64, or it belongs to an earlier session.'
        : `The image answered ${refusal.tag ?? 'an error'}: ${refusal.text ?? ''}`;
      this.#lead.dataset.kind = 'error';
      this.#fieldsNote.textContent = '';
      this.#renderOwner();
      return;
    }
    const object = this.#object;
    this.#heading.textContent = `${object.className} (handle ${this.#ref})`;
    this.#heading.dataset.kind = String(object.kind ?? '');
    const badge = document.createElement('span');
    badge.className = 'mt-kind mt-inspector-kind';
    badge.dataset.kind = String(object.kind ?? '');
    badge.textContent = kindLabel(object.kind);
    this.#heading.append(' ', badge);
    this.#lead.textContent = object.retired
      ? 'A retired version: its class\'s name is bound to another class now; the object keeps its class, descriptor and equality.'
      : 'Read under this connection\'s task\'s authority through logical reflection: no transaction in progress, no address, no other principal\'s contents.';
    this.#lead.dataset.kind = object.retired ? 'retired' : '';
    this.#renderSummary(object);
    this.#renderId();
    this.#renderFields();
    this.#renderElements();
    this.#renderOwner();
  }

  #renderSummary(object) {
    const rows = [...OBJECT_ROWS];
    const known = new Set([...rows.map((row) => row.key), 'ref']);
    for (const key of Object.keys(object).sort()) {
      if (!known.has(key)) {
        rows.push({ key, title: key, extra: true });
      }
    }
    for (const row of rows) {
      if (!(row.key in object)) {
        continue;
      }
      const dt = document.createElement('dt');
      dt.textContent = row.title;
      const dd = document.createElement('dd');
      dd.className = 'mt-inspector-value';
      dd.dataset.key = row.key;
      if (row.extra) {
        dt.className = 'mt-table-extra';
        dt.title = 'A field this page does not know by name: shown as the image answered it';
      }
      const text = row.show ? row.show(object) : formatValue(object[row.key]);
      if (row.pre) {
        const pre = document.createElement('pre');
        pre.className = 'mt-inspector-print';
        pre.textContent = text;
        dd.append(pre);
      } else {
        dd.textContent = text;
      }
      this.#summary.append(dt, dd);
    }
  }

  #renderId() {
    if (this.#state !== 'shown') {
      this.#idLine.textContent = '';
      return;
    }
    const observed = this.#observed;
    if (observed === null) {
      this.#idLine.textContent = 'Object ID: not observed — Observe ID asks for it, and observing an ID reserves it for good.';
      this.#idLine.dataset.kind = 'unobserved';
    } else if (Number.isInteger(observed.id)) {
      this.#idLine.textContent = `Object ID: ${observed.id}`;
      this.#idLine.dataset.kind = 'observed';
    } else {
      this.#idLine.textContent = `Object ID: none — ${observed.text}`;
      this.#idLine.dataset.kind = 'refused';
    }
  }

  #renderFields() {
    const fields = this.#fields ?? [];
    if (fields.length === 0) {
      this.#fieldsNote.textContent = this.#object && this.#object.kind === 'protocol'
        ? 'No named instance variables: a protocol object keeps its state behind its protocol.'
        : 'No named instance variables.';
      return;
    }
    const readable = fields.filter((field) => field.readable !== false).length;
    const className = this.#object?.className;
    this.#fieldsNote.textContent = className === 'BlockClosure'
      ? 'The variables that the block uses of the scopes around it, as they were when it was answered, and its method. A block found inside another object shows the names alone: only the evaluation that made it can read them.'
      : className === 'Context'
        ? 'The method alone: only the process whose activation it is can read its variables, while it runs.'
        : `${fields.length} named instance variable${fields.length === 1 ? '' : 's'} in slot order${readable < fields.length ? `, ${fields.length - readable} not readable from this session` : ''}; Inspect opens a field with state.`;
    const table = document.createElement('table');
    table.className = 'mt-table mt-inspector-fields';
    const head = document.createElement('thead');
    const headRow = document.createElement('tr');
    for (const title of ['Name', 'Class', 'Value', '']) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = 'mt-table-head';
      th.textContent = title;
      headRow.append(th);
    }
    head.append(headRow);
    const body = document.createElement('tbody');
    body.className = 'mt-table-rows';
    for (const field of fields) {
      const tr = document.createElement('tr');
      tr.dataset.name = String(field.name ?? '');
      tr.dataset.readable = String(field.readable !== false);
      tr.dataset.ref = Number.isInteger(field.ref) ? String(field.ref) : '';
      const name = document.createElement('td');
      name.className = 'mt-table-cell mt-inspector-field-name';
      name.textContent = String(field.name ?? '');
      const className = document.createElement('td');
      className.className = 'mt-table-cell';
      className.textContent = String(field.className ?? '');
      const value = document.createElement('td');
      value.className = 'mt-table-cell mt-inspector-field-value';
      value.textContent = field.readable === false ? 'not readable from this session' : String(field.printString ?? '');
      const open = document.createElement('td');
      open.className = 'mt-table-cell';
      if (Number.isInteger(field.ref)) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'mt-button mt-button-small';
        button.textContent = 'Inspect';
        button.title = `Open the field ${field.name} (handle ${field.ref})`;
        button.addEventListener('click', () => this.inspect(field.ref));
        open.append(button);
      }
      tr.append(name, className, value, open);
      body.append(tr);
    }
    body.dataset.count = String(fields.length);
    table.append(head, body);
    this.#fieldsHost.append(table);
  }

  /**
   * The Elements section (inspect.elements, slice WS-E9.2): the page shown, Previous and Next along
   * the indexed elements, an element with state with Inspect.
   */
  #renderElements() {
    this.#elementsHost.replaceChildren();
    const answer = this.#elements;
    const busy = this.busy;
    if (answer === null || !Number.isInteger(answer.size)) {
      this.#elementsNote.textContent = this.#state === 'shown' ? 'The image answered no indexed elements.' : '';
      this.#previousPage.disabled = true;
      this.#nextPage.disabled = true;
      return;
    }
    const elements = Array.isArray(answer.elements) ? answer.elements : [];
    const from = Number.isInteger(answer.from) ? answer.from : 1;
    const last = from + elements.length - 1;
    this.#previousPage.disabled = busy || from <= 1;
    this.#nextPage.disabled = busy || last >= answer.size;
    this.dataset.elementsFrom = String(from);
    if (answer.size === 0) {
      this.#elementsNote.textContent = this.#object && this.#object.kind === 'protocol'
        ? 'No indexed elements shown: a protocol object keeps its state behind its protocol.'
        : 'No indexed elements.';
      return;
    }
    const plural = answer.size === 1 ? '' : 's';
    this.#elementsNote.textContent = elements.length === 0
      ? `${answer.size} indexed element${plural}; none from ${from} on.`
      : `${answer.size} indexed element${plural}; showing ${from}–${last}, ${ELEMENTS_PAGE} a page, read through basicAt:; Inspect opens an element with state.`;
    const table = document.createElement('table');
    table.className = 'mt-table mt-inspector-elements';
    const head = document.createElement('thead');
    const headRow = document.createElement('tr');
    for (const title of ['Index', 'Class', 'Value', '']) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = 'mt-table-head';
      th.textContent = title;
      headRow.append(th);
    }
    head.append(headRow);
    const body = document.createElement('tbody');
    body.className = 'mt-table-rows';
    for (const element of elements) {
      const tr = document.createElement('tr');
      tr.dataset.index = String(element.index ?? '');
      tr.dataset.readable = String(element.readable !== false);
      tr.dataset.ref = Number.isInteger(element.ref) ? String(element.ref) : '';
      const index = document.createElement('td');
      index.className = 'mt-table-cell mt-inspector-element-index';
      index.textContent = String(element.index ?? '');
      const className = document.createElement('td');
      className.className = 'mt-table-cell';
      className.textContent = String(element.className ?? '');
      const value = document.createElement('td');
      value.className = 'mt-table-cell mt-inspector-field-value';
      value.textContent = element.readable === false ? 'not readable from this session' : String(element.printString ?? '');
      const open = document.createElement('td');
      open.className = 'mt-table-cell';
      if (Number.isInteger(element.ref)) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'mt-button mt-button-small';
        button.textContent = 'Inspect';
        button.title = `Open the element ${element.index} (handle ${element.ref})`;
        button.addEventListener('click', () => this.inspect(element.ref));
        open.append(button);
      }
      tr.append(index, className, value, open);
      body.append(tr);
    }
    body.dataset.count = String(elements.length);
    table.append(head, body);
    this.#elementsHost.append(table);
  }

  #renderOwner() {
    const owner = this.#owner;
    this.#ownerList.replaceChildren();
    if (owner === null) {
      this.#ownerText.textContent = this.#ref === null || this.#state === 'released'
        ? 'Nothing inspected.'
        : 'No owner diagnostic for this handle.';
      return;
    }
    this.#ownerText.textContent = ownerSentence(owner);
    const keys = [...OWNER_KEYS, ...Object.keys(owner).filter((key) => !OWNER_KEYS.includes(key)).sort()];
    for (const key of keys) {
      if (!(key in owner)) {
        continue;
      }
      const dt = document.createElement('dt');
      dt.textContent = key;
      const dd = document.createElement('dd');
      dd.dataset.key = key;
      dd.textContent = formatValue(owner[key]);
      this.#ownerList.append(dt, dd);
    }
  }

  #setStatus(text, kind) {
    if (this.#status !== null) {
      this.#status.textContent = text;
      this.#status.dataset.kind = kind;
    }
  }

  #section(kind, title, operations, note) {
    const section = document.createElement('section');
    section.className = 'mt-processes-section mt-inspector-section';
    section.dataset.kind = kind;
    const heading = document.createElement('h3');
    heading.className = 'mt-processes-heading';
    heading.textContent = title;
    const badge = document.createElement('span');
    badge.className = 'mt-kind';
    badge.dataset.kind = kind;
    badge.textContent = kind;
    badge.title = kind === 'lifecycle'
      ? `What this connection's task reads of the objects it holds, under its own authority: ${operations}`
      : `Implementation observations outside the logical lifecycle APIs: ${operations}`;
    heading.append(' ', badge);
    const paragraph = document.createElement('p');
    paragraph.className = 'mt-processes-note';
    paragraph.textContent = note;
    section.append(heading, paragraph);
    return section;
  }

  #button(label, title, onClick) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'mt-button';
    button.textContent = label;
    button.title = title;
    button.addEventListener('click', onClick);
    return button;
  }

  #build() {
    this.classList.add('mt-tool', 'mt-inspector');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    this.#backButton = this.#button('Back', 'Return to the object shown before this one', () => this.back());
    this.#refreshButton = this.#button('Refresh', 'Ask the image for this object again', () => this.refresh());
    this.#idButton = this.#button('Observe ID', 'Ask for the numeric object ID: observing it reserves it for good, so it is never shown unasked', () => this.observeId());
    this.#releaseButton = this.#button('Release', 'Give the handle back: this session keeps the object no longer', () => this.releaseObject());
    bar.append(this.#backButton, this.#refreshButton, this.#idButton, this.#releaseButton);

    const body = document.createElement('div');
    body.className = 'mt-processes-body mt-inspector-body';

    const objectSection = this.#section('lifecycle', 'Object', 'inspect.object, inspect.id, inspect.release',
      'What this connection\'s task may read of an object it holds — its class, print string, kind, identity hash and hash, whether it is a value and its descriptor, whether its class is a retired version —, never bypassing an authority rule: an object another principal owns, or one a live grant suspends, is shown as not readable from this session.');
    objectSection.classList.add('mt-inspector-object');
    this.#heading = document.createElement('h4');
    this.#heading.className = 'mt-inspector-heading';
    this.#lead = document.createElement('p');
    this.#lead.className = 'mt-processes-note mt-inspector-lead';
    this.#summary = document.createElement('dl');
    this.#summary.className = 'mt-inspector-summary';
    this.#idLine = document.createElement('p');
    this.#idLine.className = 'mt-processes-note mt-inspector-id';
    objectSection.append(this.#heading, this.#lead, this.#summary, this.#idLine);

    const fieldsSection = this.#section('lifecycle', 'Fields', 'inspect.fields',
      'The named instance variables in slot order, read through instVarAt:; a field with state has a handle of its own.');
    fieldsSection.classList.add('mt-inspector-fields-section');
    this.#fieldsNote = document.createElement('p');
    this.#fieldsNote.className = 'mt-processes-note mt-inspector-fields-note';
    this.#fieldsHost = document.createElement('div');
    this.#fieldsHost.className = 'mt-inspector-fields-host';
    fieldsSection.append(this.#fieldsNote, this.#fieldsHost);

    const elementsSection = this.#section('lifecycle', 'Elements', 'inspect.elements',
      'The indexed elements, a page at a time, read through basicSize and basicAt: under this connection\'s task\'s authority; an element with state has a handle of its own.');
    elementsSection.classList.add('mt-inspector-elements-section');
    this.#elementsNote = document.createElement('p');
    this.#elementsNote.className = 'mt-processes-note mt-inspector-elements-note';
    const pager = document.createElement('div');
    pager.className = 'mt-toolbar mt-inspector-pager';
    const pageFrom = (delta) => (this.#elements && Number.isInteger(this.#elements.from) ? this.#elements.from : 1) + delta;
    this.#previousPage = this.#button('Previous', `The ${ELEMENTS_PAGE} elements before these`, () => this.page(Math.max(1, pageFrom(-ELEMENTS_PAGE))));
    this.#previousPage.classList.add('mt-inspector-previous');
    this.#nextPage = this.#button('Next', `The ${ELEMENTS_PAGE} elements after these`, () => this.page(pageFrom(ELEMENTS_PAGE)));
    this.#nextPage.classList.add('mt-inspector-next');
    pager.append(this.#previousPage, this.#nextPage);
    this.#elementsHost = document.createElement('div');
    this.#elementsHost.className = 'mt-inspector-elements-host';
    elementsSection.append(this.#elementsNote, pager, this.#elementsHost);

    const ownerSection = this.#section('diagnostics', 'Owner', 'diag.owner',
      'Diagnostics: the domain that owns the object as RuntimeDiagnostics ownerOf: answers it — a process with its pid, an actor with its reference hash, a shared region, region 0, a value without owner, runtime metadata — and whether it is reference-free; never a worker, a tag or an address. An implementation observation, not a lifecycle fact: shown for an object this session may not read as well, since it reads none of its contents.');
    ownerSection.classList.add('mt-inspector-owner');
    this.#ownerText = document.createElement('p');
    this.#ownerText.className = 'mt-processes-self mt-inspector-owner-text';
    this.#ownerList = document.createElement('dl');
    this.#ownerList.className = 'mt-processes-ledger mt-inspector-owner-list';
    ownerSection.append(this.#ownerText, this.#ownerList);

    body.append(objectSection, fieldsSection, elementsSection, ownerSection);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-processes-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(bar, body, this.#status);
  }
}

/**
 * The object open in this tab's Inspector, { ref, name }, its name 'an OrderedCollection', or null: as the
 * view keeps it, so that a reloaded page, whose Inspector can't ask for it while an evaluation waits, still
 * names it.
 */
export function inspectedObject() {
  const kept = keptInspection();
  return kept !== null && kept.className !== '' ? { ref: kept.ref, name: `${article(kept.className)} ${kept.className}` } : null;
}

/** The handle and the trail this tab's inspector kept, or null (slice WS-E9.0). */
function keptInspection() {
  try {
    const kept = JSON.parse(sessionStorage.getItem(INSPECTOR_KEY) || 'null');
    if (kept && Number.isInteger(kept.ref)) {
      return {
        ref: kept.ref,
        trail: Array.isArray(kept.trail) ? kept.trail.filter((each) => Number.isInteger(each)) : [kept.ref],
        className: typeof kept.className === 'string' ? kept.className : '',
      };
    }
  } catch {
    // Unreadable: nothing kept.
  }
  return null;
}

/** Forgets the handle and the trail this tab's inspector kept. */
function forgetInspection() {
  try {
    sessionStorage.removeItem(INSPECTOR_KEY);
  } catch {
    // Storage unavailable: nothing kept.
  }
}

/** "a" or "an" before a class name. */
function article(name) {
  return /^[AEIOU]/.test(String(name)) ? 'an' : 'a';
}

customElements.define('mt-inspector', MtInspector);
