// <mt-changes>: the Changes view (ADR-035 K.3; the administrator's decision D140; slice WS-MV2) and
// the page's log of the image's one ordered stream of code changes, which the browser reads too.
//
// The stream (WS-MV1's changes.subscribe): every change the image publishes — a method saved or
// removed, a class defined, changed, versioned or removed, a package defined or removed — numbered
// (seq) in the order the image accepted it, with who made it (origin, the change journal's writer:
// 'workspace w2' for Claude's MCP workspace, 'browser session 3' for a tab, 'evaluation in …' for an
// evaluation's), the workspace's handle and the package it concerns. This module keeps the latest
// LOG_LIMIT of them (changeLog): when the tab's session attaches it subscribes since the last seq
// it saw — the image replays what this page missed from its ring of 1 024 —, and when it has none
// yet, or the stream told of a gap (changes.gap without a view: the tab's queue ran full, or a
// change announced nothing), or the image is a new one (its seq fell, or its life changed), it reads
// the ring again (changes.list). The browser's own views hear what they registered through
// changes.watch (mt-browser.js); the events of the stream carry no view.
//
// The Changes view lists the log newest first — the time, who made the change (originLabel: Claude
// and the workspace, this tab or another browser session, an evaluation in either), the change and
// the package —, filtered by origin; choosing an entry shows the difference between the version the
// change replaced and the one it made (changes.versions: the two sources, lineDiff), and Browse opens
// it in the Browser. Follow a workspace hands the Browser that writer: each method the workspace
// saves is opened there as it saves it (MtBrowser >> follow), while the browser holds no unsaved
// text. Operations (docs/understand/architecture/web-protocol.md):
//   changes.subscribe   { since? }  → { seq, life? }; events changes.changed { kind, class, side,
//                                     selector, epoch, seq, package, origin, workspace, time? },
//                                     changes.gap { lost }
//   changes.list        { limit? }  → { seq, changes: [...] } newest first, from the ring
//   changes.versions    { seq }     → the change's fields with source and previous
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live in
// style.css under .mt-changes-*. No method of this class carries a DOM method name.

import { client, EventBus, selectView } from './app.js';

const LOG_LIMIT = 1024;
const LIST_LIMIT = 200;
const SHOWN_LIMIT = 300;
const DIFF_CELLS = 1_000_000;
const SINCE_KEY = 'manytalk.changes';
const METHOD_KINDS = ['methodAdded', 'methodChanged', 'methodRemoved'];
const WORKSPACE = 'workspace ';

/**
 * The numbers of the agents' workspaces, by handle: a record names a workspace by its handle, and a
 * person knows it by the number that every view and Claude Code's dialog give it. Read from the image
 * (server.workspaces) once a handle turns up that is not known; 'known' on `events` as there are more.
 */
class WorkspaceNumbers {
  events = new EventBus();
  #numbers = new Map();
  #asked = new Set();
  #reading = false;

  constructor() {
    // A new run of the image has new workspaces.
    client.events.on('session.attached', () => this.#asked.clear());
  }

  /** The number of the workspace, or null while it is not known. */
  get(handle) {
    return this.#numbers.get(handle) ?? null;
  }

  /** Learns the numbers of the workspaces that these words of origin name. */
  async learn(origins) {
    const unknown = origins.map(writerOf).filter((word) => word.startsWith(WORKSPACE)).map((word) => word.slice(WORKSPACE.length))
      .filter((handle) => !this.#numbers.has(handle) && !this.#asked.has(handle));
    if (unknown.length === 0 || this.#reading || !client.isConnected) {
      return;
    }
    this.#reading = true;
    unknown.forEach((handle) => this.#asked.add(handle));
    try {
      const answer = await client.request('server.workspaces');
      for (const each of answer?.workspaces ?? []) {
        this.#numbers.set(each.workspace, each.session);
      }
      this.events.emit('known');
    } catch {
      // They are called Claude without a number.
    } finally {
      this.#reading = false;
    }
  }
}

export const workspaceNumbers = new WorkspaceNumbers();

/**
 * Who made a change, in words (ADR-035 K.3: origins named), from the record's writer: 'workspace
 * w07a…' is an agent's MCP workspace, called by its number ("Claude, workspace 5"; `numbers` has it by
 * the handle, and without one it is "Claude"), 'mcp' Claude's call that named no workspace, 'browser session 3' a tab ("this tab" when `ownSession` is 3), 'evaluation in …' an
 * evaluation of either, 'recovery' the change journal's replay, 'disk' a file changed under the
 * image (K.8). Pure: mirrored by tools/browser_check.py.
 */
export function originLabel(origin, ownSession = null, numbers = workspaceNumbers) {
  const word = typeof origin === 'string' ? origin : '';
  if (word === '') {
    return 'a writer that did not say who';
  }
  const evaluation = 'evaluation in ';
  if (word.startsWith(evaluation)) {
    return `an evaluation in ${originLabel(word.slice(evaluation.length), ownSession, numbers)}`;
  }
  if (word === 'evaluation') {
    return 'an evaluation';
  }
  if (word.startsWith(WORKSPACE)) {
    const number = numbers.get(word.slice(WORKSPACE.length)) ?? null;
    return number === null ? 'Claude' : `Claude, workspace ${number}`;
  }
  if (word === 'mcp') {
    return 'Claude';
  }
  const session = /^browser session (\d+)$/.exec(word);
  if (session) {
    return Number(session[1]) === ownSession ? 'this tab' : `browser session ${session[1]}`;
  }
  if (word === 'recovery') {
    return 'the change journal\'s recovery';
  }
  if (word === 'disk') {
    return 'a file on disk';
  }
  return word;
}

/** The writer a change's origin names, without the evaluation: what Follow follows ('evaluation in workspace w2' is workspace w2's). */
export function writerOf(origin) {
  const word = typeof origin === 'string' ? origin : '';
  return word.startsWith('evaluation in ') ? word.slice('evaluation in '.length) : word;
}

/**
 * A change's kind as the Changes view shows it (slice WS-K45b): a record of a file on disk that is
 * back at its base reads returned on disk, one of a file the poll could not read not Tonel on disk.
 */
export function kindLabel(change) {
  const kind = String(change.kind ?? '');
  if (change.returned === true) {
    return `${kind}, returned on disk`;
  }
  if (change.unread === true) {
    return `${kind}, does not read as Tonel`;
  }
  return kind;
}

/**
 * What a change concerns, in words: 'Shape >> area', 'Shape class >> new', the class, or the package; for a
 * record of a file on disk (ADR-035 K.8) as for a change in the image. Pure: mirrored by tools/browser_check.py.
 */
export function changeSubject(change) {
  const kind = String(change.kind ?? '');
  if (METHOD_KINDS.includes(kind) || kind === 'methodOnDisk') {
    return `${change.class}${change.side === 'class' ? ' class' : ''} >> ${change.selector}`;
  }
  if (['packageDefined', 'packageChanged', 'packageRemoved', 'packageOnDisk'].includes(kind)) {
    return `package ${change.class}`;
  }
  return String(change.class ?? '');
}

/** When a change was made: the record's time when it carries one (milliseconds or text), else when this page received it. */
export function changeTime(change) {
  const time = change.time;
  if (Number.isFinite(time)) {
    return new Date(time);
  }
  if (typeof time === 'string' && !Number.isNaN(Date.parse(time))) {
    return new Date(time);
  }
  return Number.isFinite(change.receivedAt) ? new Date(change.receivedAt) : null;
}

/** A change's time as the page shows it, hours and minutes ('10:42'), or '' when unknown. */
export function timeLabel(change) {
  const date = changeTime(change);
  return date === null ? '' : date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

/** "changed by Claude, workspace 5, 10:42": who made a change and when, for a status line. */
export function changedBy(change, ownSession = null) {
  const time = timeLabel(change);
  return `${originLabel(change.origin, ownSession)}${time ? `, ${time}` : ''}`;
}

/**
 * The difference between two texts, line by line: [{ op, text }], op 'same', 'del' (a line of
 * `before` only) or 'add' (of `after` only), in order — the longest common subsequence of the lines,
 * deletions before additions where both fit. A missing text has no lines. Texts too long to compare
 * (more than DIFF_CELLS line pairs) are answered as all deleted, then all added. Pure: mirrored by
 * tools/browser_check.py.
 */
export function lineDiff(before, after) {
  const a = before === null || before === undefined ? [] : String(before).split('\n');
  const b = after === null || after === undefined ? [] : String(after).split('\n');
  const n = a.length;
  const m = b.length;
  if (n * m > DIFF_CELLS) {
    return [...a.map((text) => ({ op: 'del', text })), ...b.map((text) => ({ op: 'add', text }))];
  }
  const lcs = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
    }
  }
  const out = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      out.push({ op: 'same', text: a[i] });
      i += 1;
      j += 1;
    } else if (lcs[i + 1][j] >= lcs[i][j + 1]) {
      out.push({ op: 'del', text: a[i] });
      i += 1;
    } else {
      out.push({ op: 'add', text: b[j] });
      j += 1;
    }
  }
  for (; i < n; i += 1) {
    out.push({ op: 'del', text: a[i] });
  }
  for (; j < m; j += 1) {
    out.push({ op: 'add', text: b[j] });
  }
  return out;
}

/** A <pre> showing `ops` (lineDiff's), each line a span marked with its op and prefixed '+', '-' or ' '. */
export function diffElement(ops, className = 'mt-diff') {
  const pre = document.createElement('pre');
  pre.className = className;
  pre.tabIndex = 0;
  for (const { op, text } of ops) {
    const line = document.createElement('span');
    line.className = 'mt-diff-line';
    line.dataset.op = op;
    line.textContent = `${op === 'add' ? '+' : op === 'del' ? '-' : ' '} ${text}\n`;
    pre.append(line);
  }
  return pre;
}

function rememberedSince() {
  try {
    const kept = JSON.parse(sessionStorage.getItem(SINCE_KEY) || 'null');
    return kept && Number.isInteger(kept.seq) ? kept : null;
  } catch {
    return null;
  }
}

function rememberSince(seq, life) {
  try {
    sessionStorage.setItem(SINCE_KEY, JSON.stringify({ seq, life: life ?? null }));
  } catch {
    // Storage unavailable: the page reads the ring again after a reload.
  }
}

/**
 * The page's log of the stream: the latest LOG_LIMIT changes, newest first. Events on `events`:
 * 'change' (a change the stream pushed), 'reset' (the log was read again from the ring).
 */
class ChangeLog {
  events = new EventBus();
  #entries = [];
  #seq = null;
  #life = null;
  #loading = null;

  constructor() {
    const kept = rememberedSince();
    if (kept !== null) {
      this.#seq = kept.seq;
      this.#life = kept.life;
    }
    client.events.on('session.attached', () => this.#subscribe());
    if (client.session !== null) {
      queueMicrotask(() => this.#subscribe());
    }
    client.events.on('changes.changed', (data) => {
      if (data && data.view === undefined) {
        this.#add(data);
      }
    });
    client.events.on('changes.gap', (data) => {
      if (data && data.view === undefined) {
        this.reload('gap');
      }
    });
  }

  /** The changes kept, newest first (copies). */
  get entries() {
    return this.#entries.map((entry) => ({ ...entry }));
  }

  /** The seq of the latest change the page knows, or null. */
  get seq() {
    return this.#seq;
  }

  /** The latest change kept that concerns the method, or null: who made it and when. */
  latestOf(klass, side, selector) {
    return this.#entries.find((entry) => entry.class === klass && (selector === null
      ? !METHOD_KINDS.includes(entry.kind)
      : entry.side === side && entry.selector === selector)) ?? null;
  }

  /** The writers the log names, sorted ('workspace w2', 'browser session 3', …; evaluations under their writer). */
  get writers() {
    return [...new Set(this.#entries.map((entry) => writerOf(entry.origin)).filter((word) => word !== ''))].sort();
  }

  /**
   * Reads the ring again (changes.list): what the page shows after a gap or when the image is a new
   * one. Emits 'reset' with { reason }: 'load' (the page had nothing yet), 'gap' (the stream missed
   * changes — this tab's own evaluations' among them, which reach no view, so the browser resyncs
   * too), 'life' (another run of the image, whose epochs began again).
   */
  reload(reason = 'gap') {
    if (this.#loading !== null) {
      return this.#loading;
    }
    this.#loading = (async () => {
      try {
        const answer = await client.request('changes.list', { limit: LIST_LIMIT });
        const now = Date.now();
        this.#entries = (answer.changes ?? []).map((entry) => ({ ...entry, receivedAt: entry.receivedAt ?? now }));
        this.#seq = Number.isInteger(answer.seq) ? answer.seq : this.#seq;
        rememberSince(this.#seq, this.#life);
        this.events.emit('reset', { reason });
      } catch {
        // An older image answers no changes.list: the log keeps what the stream pushes.
      } finally {
        this.#loading = null;
      }
    })();
    return this.#loading;
  }

  async #subscribe() {
    const since = this.#seq;
    let answer;
    try {
      answer = await client.request('changes.subscribe', since === null ? {} : (this.#life === null ? { since } : { since, life: this.#life }));
    } catch {
      return; // An image without the stream: nothing to log.
    }
    const latest = Number.isInteger(answer?.seq) ? answer.seq : null;
    const life = answer?.life ?? null;
    const newImage = (life !== null && this.#life !== null && life !== this.#life) || (latest !== null && since !== null && latest < since);
    this.#life = life;
    if (since === null || newImage || this.#entries.length === 0) {
      await this.reload(newImage ? 'life' : 'load');
      return;
    }
    if (latest !== null && latest > this.#seq) {
      this.#seq = latest;
    }
    rememberSince(this.#seq, this.#life);
  }

  #add(data) {
    const entry = { ...data, receivedAt: Date.now() };
    if (Number.isInteger(entry.seq) && this.#entries.some((each) => each.seq === entry.seq)) {
      return;
    }
    this.#entries.unshift(entry);
    if (this.#entries.length > LOG_LIMIT) {
      this.#entries.length = LOG_LIMIT;
    }
    if (Number.isInteger(entry.seq) && (this.#seq === null || entry.seq > this.#seq)) {
      this.#seq = entry.seq;
      rememberSince(this.#seq, this.#life);
    }
    this.events.emit('change', { ...entry });
  }
}

export const changeLog = new ChangeLog();

class MtChanges extends HTMLElement {
  #list = null;
  #filter = null;
  #followSelect = null;
  #detail = null;
  #detailHeading = null;
  #detailBody = null;
  #browseButton = null;
  #status = null;
  #shown = [];
  #selected = null;
  #generation = 0;
  #unsubscribe = [];
  #renderTimer = 0;

  connectedCallback() {
    if (this.#list === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      changeLog.events.on('change', () => this.#scheduleRender()),
      changeLog.events.on('reset', () => this.#scheduleRender()),
      workspaceNumbers.events.on('known', () => this.#scheduleRender()),
    );
    document.addEventListener('mt-follow', this.#onFollow);
    document.addEventListener('mt-view', this.#onView);
    this.#render();
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    document.removeEventListener('mt-follow', this.#onFollow);
    document.removeEventListener('mt-view', this.#onView);
  }

  /** The changes listed, newest first: [{ seq, kind, class, side, selector, origin, package, label, who, time }]. */
  get shown() {
    return this.#shown.map((entry) => ({ ...entry, label: changeSubject(entry), who: originLabel(entry.origin, client.session?.number ?? null), time: timeLabel(entry) }));
  }

  /** The seq of the change shown in the detail, or null. */
  get selectedSeq() {
    return this.#selected;
  }

  /** The detail shown: { heading, lines: [{ op, text }] }, or null. */
  get detail() {
    if (this.#detail.hidden) {
      return null;
    }
    return {
      heading: this.#detailHeading.textContent,
      lines: [...this.#detailBody.querySelectorAll('.mt-diff-line')].map((line) => ({ op: line.dataset.op, text: line.textContent.slice(2, -1) })),
    };
  }

  /** Shows the change `seq`: its versions' difference (changes.versions). */
  async show(seq) {
    const entry = changeLog.entries.find((each) => each.seq === seq);
    if (!entry) {
      return;
    }
    this.#selected = seq;
    this.#markSelected();
    const generation = ++this.#generation;
    this.#detail.hidden = false;
    this.#detailHeading.textContent = `${changeSubject(entry)}  ·  ${kindLabel(entry)}  ·  ${changedBy(entry, client.session?.number ?? null)}`;
    this.#browseButton.hidden = entry.kind === 'methodRemoved' || entry.kind === 'classRemoved' || entry.kind === 'packageRemoved';
    if (!METHOD_KINDS.includes(entry.kind)) {
      this.#detailBody.replaceChildren(document.createTextNode(`${kindLabel(entry)} of ${changeSubject(entry)}${entry.package ? ` in ${entry.package}` : ''}.`));
      return;
    }
    this.#detailBody.replaceChildren(document.createTextNode('Loading the versions…'));
    try {
      const versions = await client.request('changes.versions', { seq });
      if (generation !== this.#generation) {
        return;
      }
      const ops = lineDiff(versions.previous, versions.source);
      const note = document.createElement('p');
      note.className = 'mt-changes-note';
      note.textContent = versions.previous === null || versions.previous === undefined
        ? 'A new method: every line is added.'
        : versions.source === null || versions.source === undefined
          ? 'The method was removed: every line of the version before is gone.'
          : 'The difference to the version before: - its lines, + this change\'s.';
      this.#detailBody.replaceChildren(note, diffElement(ops));
    } catch (error) {
      if (generation === this.#generation) {
        this.#detailBody.replaceChildren(document.createTextNode(`${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`));
      }
    }
  }

  /** Opens the shown change's method or class in the Browser. */
  async browse() {
    const entry = changeLog.entries.find((each) => each.seq === this.#selected);
    const browser = document.querySelector('mt-browser');
    if (!entry || !browser) {
      return;
    }
    selectView('browser');
    await browser.browseChange(entry);
  }

  // -------------------------------------------------------------------------------------------

  #onFollow = () => {
    this.#fillFollow();
  };

  #onView = (event) => {
    if (event.detail === 'changes') {
      this.#render();
    }
  };

  /** Renders a moment later, once for a burst of changes. */
  #scheduleRender() {
    if (this.#renderTimer === 0) {
      this.#renderTimer = setTimeout(() => {
        this.#renderTimer = 0;
        this.#render();
      }, 50);
    }
  }

  #render() {
    if (this.#list === null) {
      return;
    }
    const own = client.session?.number ?? null;
    const filter = this.#filter.value;
    const writers = changeLog.writers;
    workspaceNumbers.learn(writers);
    this.#fillSelect(this.#filter, [['', 'Every writer'], ...writers.map((word) => [word, originLabel(word, own)])], filter);
    this.#fillFollow();
    this.#shown = changeLog.entries.filter((entry) => filter === '' || writerOf(entry.origin) === filter).slice(0, SHOWN_LIMIT);
    this.#list.replaceChildren(...this.#shown.map((entry) => {
      const li = document.createElement('li');
      li.className = 'mt-list-item mt-changes-item';
      li.setAttribute('role', 'option');
      li.tabIndex = -1;
      li.dataset.value = String(entry.seq);
      li.dataset.kind = entry.kind;
      li.dataset.origin = writerOf(entry.origin);
      li.setAttribute('aria-selected', String(entry.seq === this.#selected));
      const label = document.createElement('span');
      label.className = 'mt-list-label';
      label.textContent = `${timeLabel(entry)}  ${changeSubject(entry)}`;
      const detail = document.createElement('span');
      detail.className = 'mt-list-detail';
      detail.textContent = `${kindLabel(entry)} · ${originLabel(entry.origin, own)}${entry.package ? ` · ${entry.package}` : ''}`;
      li.append(label, detail);
      return li;
    }));
    this.#list.dataset.count = String(this.#shown.length);
    this.#status.textContent = this.#shown.length === 0
      ? 'No change yet: what Claude, the other tabs and this one change in the code is listed here as it happens.'
      : `${this.#shown.length} change${this.#shown.length === 1 ? '' : 's'}, newest first${changeLog.seq !== null ? ` (the stream is at ${changeLog.seq})` : ''}.`;
  }

  #fillFollow() {
    const browser = document.querySelector('mt-browser');
    const following = browser?.following ?? null;
    const own = client.session?.number ?? null;
    const writers = changeLog.writers.filter((word) => word.startsWith('workspace '));
    if (following !== null && !writers.includes(following)) {
      writers.push(following);
    }
    this.#fillSelect(this.#followSelect, [['', 'Nobody'], ...writers.map((word) => [word, originLabel(word, own)])], following ?? '');
  }

  #fillSelect(select, options, value) {
    const current = [...select.options].map((option) => `${option.value}\u0000${option.textContent}`).join('\u0001');
    const wanted = options.map(([key, label]) => `${key}\u0000${label}`).join('\u0001');
    if (current !== wanted) {
      select.replaceChildren(...options.map(([key, label]) => {
        const option = document.createElement('option');
        option.value = key;
        option.textContent = label;
        return option;
      }));
    }
    select.value = options.some(([key]) => key === value) ? value : '';
  }

  #markSelected() {
    for (const item of this.#list.children) {
      item.setAttribute('aria-selected', String(Number(item.dataset.value) === this.#selected));
    }
  }

  #onListKeyDown(event) {
    const items = [...this.#list.children];
    if (items.length === 0) {
      return;
    }
    const current = items.findIndex((item) => item.getAttribute('aria-selected') === 'true');
    let next = current;
    if (event.key === 'ArrowDown') {
      next = Math.min(items.length - 1, current + 1);
    } else if (event.key === 'ArrowUp') {
      next = Math.max(0, current - 1);
    } else if (event.key === 'Home') {
      next = 0;
    } else if (event.key === 'End') {
      next = items.length - 1;
    } else if (event.key === 'Enter' && current >= 0) {
      event.preventDefault();
      this.browse();
      return;
    } else {
      return;
    }
    event.preventDefault();
    items[next].scrollIntoView({ block: 'nearest' });
    this.show(Number(items[next].dataset.value));
  }

  #build() {
    this.classList.add('mt-tool', 'mt-changes');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-changes-bar';
    const filterLabel = document.createElement('label');
    filterLabel.textContent = 'Show ';
    this.#filter = document.createElement('select');
    this.#filter.className = 'mt-changes-filter';
    this.#filter.setAttribute('aria-label', 'Show the changes of');
    this.#filter.addEventListener('change', () => this.#render());
    filterLabel.append(this.#filter);
    const followLabel = document.createElement('label');
    followLabel.textContent = 'Follow ';
    this.#followSelect = document.createElement('select');
    this.#followSelect.className = 'mt-changes-follow';
    this.#followSelect.setAttribute('aria-label', 'Follow a workspace: the Browser opens each method it saves');
    this.#followSelect.title = 'Follow a workspace: the Browser opens each method it saves as it saves it';
    this.#followSelect.addEventListener('change', () => {
      const browser = document.querySelector('mt-browser');
      if (!browser) {
        return;
      }
      const word = this.#followSelect.value || null;
      browser.follow(word);
      if (word !== null) {
        selectView('browser');
      }
    });
    followLabel.append(this.#followSelect);
    bar.append(filterLabel, followLabel);

    this.#list = document.createElement('ul');
    this.#list.className = 'mt-list mt-changes-list';
    this.#list.setAttribute('role', 'listbox');
    this.#list.setAttribute('aria-label', 'The image\'s code changes, newest first');
    this.#list.tabIndex = 0;
    this.#list.addEventListener('click', (event) => {
      const item = event.target.closest('.mt-list-item');
      if (item && this.#list.contains(item)) {
        this.show(Number(item.dataset.value));
      }
    });
    this.#list.addEventListener('dblclick', (event) => {
      if (event.target.closest('.mt-list-item')) {
        this.browse();
      }
    });
    this.#list.addEventListener('keydown', (event) => this.#onListKeyDown(event));

    this.#detail = document.createElement('div');
    this.#detail.className = 'mt-changes-detail';
    this.#detail.hidden = true;
    const detailBar = document.createElement('div');
    detailBar.className = 'mt-toolbar';
    this.#detailHeading = document.createElement('div');
    this.#detailHeading.className = 'mt-changes-heading';
    this.#browseButton = document.createElement('button');
    this.#browseButton.type = 'button';
    this.#browseButton.className = 'mt-button';
    this.#browseButton.textContent = 'Browse';
    this.#browseButton.title = 'Open it in the Browser (Enter in the list)';
    this.#browseButton.addEventListener('click', () => this.browse());
    detailBar.append(this.#detailHeading, this.#browseButton);
    this.#detailBody = document.createElement('div');
    this.#detailBody.className = 'mt-changes-body';
    this.#detail.append(detailBar, this.#detailBody);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-changes-status';
    this.#status.setAttribute('role', 'status');
    this.append(bar, this.#list, this.#detail, this.#status);
  }
}

customElements.define('mt-changes', MtChanges);
