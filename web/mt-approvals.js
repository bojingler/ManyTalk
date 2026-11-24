// <mt-approvals>: the Approvals view and the banner over the tools (ADR-035 K.4 item 6 as
// amended; the administrator's decision D142; slice WS-MV3b).
//
// When Claude, through the image's MCP endpoint, would replace code another writer changed last —
// or close a unit over project files that differ from the image (checkpoint's accept) —, the image
// asks the user. Claude Code shows its dialog; this page lists the same approval, which no Claude
// Code hook can answer: the page's answer reaches the image through this tab's session, which the
// listener takes only from a live tab, never from the model. Under `--approve-in browser` the page's
// answer is the only yes the image takes.
//
// This module keeps the pending approvals of the image (approvalLog): when the tab's session
// attaches it subscribes (approvals.subscribe answers the pending ones), and it follows the
// approval events — asked, answered, settled — reading the list again after a gap. The banner over
// the tools says how many wait while any does, and Review opens the view; the view shows each
// approval: its number, who asks (the workspace), the tool, the dialog's text with the difference
// of the two versions, how long it stays answerable, and its two choices — Replace and Keep, or
// Accept the files and Keep. Operations (docs/web-tools.md):
//   approvals.subscribe {}                       → { approvals }; events approval { kind: asked,
//                                                  approval } | { kind: answered, approval,
//                                                  decision, session } | { kind: settled, approval,
//                                                  how } | { kind: gap, lost }
//   approvals.list      {}                       → { approvals }
//   approvals.answer    { approval, decision }   → { approval, decision }
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live in
// style.css under .mt-approvals-*. Every text from the image is set as textContent, never as
// markup. No method of this class carries a DOM method name.

import { client, EventBus, selectView } from './app.js';

const TICK_MS = 1_000;

/** "4 min 05 s" for a span of milliseconds (0 or more). Pure: mirrored by tools/browser_check.py. */
export function timeLeftLabel(millis) {
  const seconds = Math.max(0, Math.floor(millis / 1000));
  const minutes = Math.floor(seconds / 60);
  const rest = String(seconds % 60).padStart(2, '0');
  return minutes > 0 ? `${minutes} min ${rest} s` : `${seconds % 60} s`;
}

/** The banner's text for `count` pending approvals, or '' for none. Pure. */
export function bannerText(count) {
  if (count <= 0) {
    return '';
  }
  return count === 1
    ? 'Claude asks your approval: 1 change waits for your answer'
    : `Claude asks your approval: ${count} changes wait for your answer`;
}

/** The button label of a choice word: replace → Replace, accept → Accept the files, keep → Keep. Pure. */
export function choiceLabel(word) {
  if (word === 'accept') {
    return 'Accept the files';
  }
  return typeof word === 'string' && word !== '' ? word[0].toUpperCase() + word.slice(1) : String(word);
}

/** The pending approvals of this tab's image, by number, kept from the approval events. */
class ApprovalLog {
  #approvals = new Map();
  events = new EventBus();

  /** Every approval kept, oldest first. */
  get approvals() {
    return [...this.#approvals.values()].sort((a, b) => a.approval - b.approval);
  }

  get pendingCount() {
    return this.approvals.filter((each) => each.state === 'pending').length;
  }

  constructor() {
    client.events.on('session.attached', () => this.#subscribe());
    client.events.on('approval', (data) => this.#take(data ?? {}));
    if (client.isConnected && client.session) {
      this.#subscribe();
    }
  }

  async #subscribe() {
    try {
      const answer = await client.request('approvals.subscribe');
      this.#replace(answer?.approvals);
    } catch {
      // No listener answers approvals (a session the page cannot subscribe): nothing to show.
      this.#replace([]);
    }
  }

  async refresh() {
    try {
      const answer = await client.request('approvals.list');
      this.#replace(answer?.approvals);
    } catch {
      // Kept as it was: the next attach subscribes again.
    }
  }

  #replace(list) {
    this.#approvals.clear();
    for (const each of Array.isArray(list) ? list : []) {
      if (Number.isInteger(each?.approval)) {
        this.#approvals.set(each.approval, { ...each });
      }
    }
    this.events.emit('changed');
  }

  #take(data) {
    if (data.kind === 'asked' && Number.isInteger(data.approval?.approval)) {
      this.#approvals.set(data.approval.approval, { ...data.approval });
    } else if (data.kind === 'answered' && this.#approvals.has(data.approval)) {
      const kept = this.#approvals.get(data.approval);
      kept.state = 'answered';
      kept.decision = data.decision === 'yes' ? kept.choices?.yes : kept.choices?.no;
      kept.answeredBy = data.session;
    } else if (data.kind === 'settled') {
      this.#approvals.delete(data.approval);
    } else if (data.kind === 'gap') {
      this.refresh();
      return;
    } else {
      return;
    }
    this.events.emit('changed');
  }

  /** The user's answer `decision` (a choice word) to approval `number`; answers the reply or throws. */
  async answer(number, decision) {
    const reply = await client.request('approvals.answer', { approval: number, decision });
    const kept = this.#approvals.get(number);
    if (kept) {
      kept.state = 'answered';
      kept.decision = decision;
      kept.answeredBy = client.session?.number ?? null;
      this.events.emit('changed');
    }
    return reply;
  }
}

export const approvalLog = new ApprovalLog();

// The banner over the tools (index.html's #approvals-banner), in every view.
const banner = document.getElementById('approvals-banner');
const bannerLabel = document.getElementById('approvals-banner-text');
const bannerReview = document.getElementById('approvals-review');
const menuItem = document.getElementById('menu-approvals');

function updateBanner() {
  const count = approvalLog.pendingCount;
  if (banner && bannerLabel) {
    banner.hidden = count === 0;
    bannerLabel.textContent = bannerText(count);
  }
  if (menuItem) {
    menuItem.textContent = count > 0 ? `Approvals (${count})` : 'Approvals';
    menuItem.dataset.pending = String(count);
  }
}

approvalLog.events.on('changed', updateBanner);
if (bannerReview) {
  bannerReview.addEventListener('click', () => selectView('approvals'));
}

class MtApprovals extends HTMLElement {
  #list = null;
  #note = null;
  #timer = 0;
  #offChanged = null;
  #errors = new Map();

  connectedCallback() {
    if (this.#list === null) {
      this.classList.add('mt-tool', 'mt-approvals');
      this.#note = document.createElement('p');
      this.#note.className = 'mt-approvals-note';
      this.#note.textContent = 'Claude asks here, as in Claude Code\'s dialog, before it replaces code another writer changed last. Your answer here reaches the image, never the model.';
      this.#list = document.createElement('ol');
      this.#list.className = 'mt-list mt-approvals-list';
      this.#list.setAttribute('aria-label', 'Pending approvals');
      this.append(this.#note, this.#list);
    }
    this.#offChanged = approvalLog.events.on('changed', () => this.#render());
    this.#timer = setInterval(() => this.#tick(), TICK_MS);
    this.#render();
  }

  disconnectedCallback() {
    if (this.#offChanged) {
      this.#offChanged();
      this.#offChanged = null;
    }
    clearInterval(this.#timer);
    this.#timer = 0;
  }

  /** What the view shows: [{ approval, state, tool, workspace, choices, decision?, error? }]. */
  get shown() {
    return approvalLog.approvals.map((each) => ({
      approval: each.approval,
      state: each.state,
      tool: each.tool,
      workspace: each.workspace,
      choices: each.choices,
      decision: each.decision ?? null,
      error: this.#errors.get(each.approval) ?? null,
    }));
  }

  /** Answers approval `number` with the choice word `decision`, as its button does. */
  async choose(number, decision) {
    this.#errors.delete(number);
    try {
      await approvalLog.answer(number, decision);
    } catch (error) {
      this.#errors.set(number, `${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`);
      this.#render();
    }
  }

  #tick() {
    for (const item of this.#list?.querySelectorAll('[data-expires]') ?? []) {
      item.textContent = `answerable for ${timeLeftLabel(Number(item.dataset.expires) - Date.now())}`;
    }
  }

  #render() {
    if (this.#list === null) {
      return;
    }
    const approvals = approvalLog.approvals;
    if (approvals.length === 0) {
      const empty = document.createElement('li');
      empty.className = 'mt-list-item mt-approvals-empty';
      empty.textContent = 'Nothing waits for your approval.';
      this.#list.replaceChildren(empty);
      return;
    }
    this.#list.replaceChildren(...approvals.map((each) => this.#item(each)));
  }

  #item(each) {
    const li = document.createElement('li');
    li.className = 'mt-list-item mt-approvals-item';
    li.dataset.approval = String(each.approval);
    li.dataset.state = each.state;
    const heading = document.createElement('h3');
    heading.className = 'mt-approvals-heading';
    const who = Number.isInteger(each.session) ? `Claude, workspace session ${each.session}` : 'Claude';
    heading.textContent = `Approval ${each.approval} · ${each.tool} · ${who}`;
    const text = document.createElement('pre');
    text.className = 'mt-diff mt-approvals-text';
    for (const line of String(each.message ?? '').split('\n')) {
      const span = document.createElement('span');
      span.className = 'mt-diff-line';
      span.dataset.op = line.startsWith('+ ') ? 'add' : line.startsWith('- ') ? 'del' : 'same';
      span.textContent = `${line}\n`;
      text.append(span);
    }
    const status = document.createElement('p');
    status.className = 'mt-approvals-status';
    const actions = document.createElement('div');
    actions.className = 'mt-toolbar mt-approvals-actions';
    if (each.state === 'pending') {
      if (Number.isFinite(each.expiresAt)) {
        status.dataset.expires = String(each.expiresAt);
        status.textContent = `answerable for ${timeLeftLabel(each.expiresAt - Date.now())}`;
      }
      for (const [word, means] of [[each.choices?.yes, each.choices?.yesMeans], [each.choices?.no, each.choices?.noMeans]]) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'mt-button';
        button.dataset.decision = String(word);
        button.textContent = choiceLabel(word);
        button.title = String(means ?? '');
        button.addEventListener('click', () => this.choose(each.approval, word));
        actions.append(button);
      }
    } else {
      const by = Number.isInteger(each.answeredBy) ? ` in browser session ${each.answeredBy}` : '';
      status.textContent = `Answered ${each.decision ?? ''}${by}: the image settles it when Claude's call comes back.`;
    }
    const error = this.#errors.get(each.approval);
    const parts = [heading, text, status, actions];
    if (error) {
      const note = document.createElement('p');
      note.className = 'mt-approvals-error';
      note.setAttribute('role', 'alert');
      note.textContent = error;
      parts.push(note);
    }
    li.append(...parts);
    return li;
  }
}

customElements.define('mt-approvals', MtApprovals);
