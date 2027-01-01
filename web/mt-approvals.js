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
// Accept the files and Keep.
//
// Since slice WS-MV7 (the administrator's decision D145) an overwrite asked for a Claude Code
// session offers a third choice, "Replace, and don't ask again for this session": a grant to that
// session to replace other writers' versions without asking while it works in this image — not the
// image's own code, which still asks. The view lists the grants in force under Standing grants,
// each with Revoke, which ends it; a grant also ends with the session's last workspace and with a
// restart of the image. Since slice WS-MV8 (D146), where the image was given one writer name for
// all of one's Claude Code sessions, the grant is that writer's, every session under the name, and
// its words and the grant's line name it ("Claude Code ClaudeMCP"). Operations (docs/understand/architecture/web-protocol.md):
//   approvals.subscribe {}                       → { approvals, grants }; events approval { kind:
//                                                  asked, approval } | { kind: answered, approval,
//                                                  decision, session } | { kind: settled, approval,
//                                                  how } | { kind: granted, grant } | { kind:
//                                                  grantEnded, grant, how } | { kind: gap, lost }
//   approvals.list      {}                       → { approvals, grants }
//   approvals.answer    { approval, decision }   → { approval, decision }
//   approvals.revoke    { grant }                → { grant }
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

/**
 * What a standing grant says (slice WS-MV7; D145): its writer — the Claude Code session, or since
 * slice WS-MV8 the one writer name of all of one's sessions (D146) —, who gave it and when. Pure.
 */
export function grantText(grant) {
  const session = typeof grant?.client === 'string' ? grant.client : '?';
  const writer = typeof grant?.writer === 'string' ? grant.writer : `Claude Code session ${session}`;
  const by = typeof grant?.by === 'string' ? ` · given ${grant.by === 'the dialog' ? "in Claude Code's dialog" : `in ${grant.by}`}` : '';
  return `${writer} replaces other writers' versions without asking (not the image's own code)${by}`;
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
  #grants = new Map();
  events = new EventBus();

  /** Every approval kept, oldest first. */
  get approvals() {
    return [...this.#approvals.values()].sort((a, b) => a.approval - b.approval);
  }

  /** The grants in force (D145), oldest first. */
  get grants() {
    return [...this.#grants.values()].sort((a, b) => a.grant - b.grant);
  }

  get pendingCount() {
    return this.approvals.filter((each) => each.state === 'pending').length;
  }

  constructor() {
    client.events.on('session.attached', () => this.#subscribe());
    client.events.on('approval', (data) => this.#take(data ?? {}));
    client.events.on('client.state', (state) => {
      if (state === 'restarted') {
        // Nobody can answer them any more.
        this.#replace([], []);
      }
    });
    if (client.isConnected && client.session) {
      this.#subscribe();
    }
  }

  async #subscribe() {
    try {
      const answer = await client.request('approvals.subscribe');
      this.#replace(answer?.approvals, answer?.grants);
    } catch {
      // No listener answers approvals (a session the page cannot subscribe): nothing to show.
      this.#replace([], []);
    }
  }

  async refresh() {
    try {
      const answer = await client.request('approvals.list');
      this.#replace(answer?.approvals, answer?.grants);
    } catch {
      // Kept as it was: the next attach subscribes again.
    }
  }

  #replace(list, grants) {
    this.#approvals.clear();
    for (const each of Array.isArray(list) ? list : []) {
      if (Number.isInteger(each?.approval)) {
        this.#approvals.set(each.approval, { ...each });
      }
    }
    this.#grants.clear();
    for (const each of Array.isArray(grants) ? grants : []) {
      if (Number.isInteger(each?.grant)) {
        this.#grants.set(each.grant, { ...each });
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
      kept.decision = data.decision === 'yes' ? kept.choices?.yes : data.decision === 'grant' ? kept.choices?.grant : kept.choices?.no;
      kept.answeredBy = data.session;
    } else if (data.kind === 'settled') {
      this.#approvals.delete(data.approval);
    } else if (data.kind === 'granted' && Number.isInteger(data.grant?.grant)) {
      this.#grants.set(data.grant.grant, { ...data.grant });
    } else if (data.kind === 'grantEnded') {
      this.#grants.delete(data.grant);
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

  /** The user's Revoke of grant `number` (D145); answers the reply or throws. The grantEnded event removes it. */
  async revoke(number) {
    return client.request('approvals.revoke', { grant: number });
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
  #grantsHeading = null;
  #grantsList = null;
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
      this.#grantsHeading = document.createElement('h3');
      this.#grantsHeading.className = 'mt-approvals-grants-heading';
      this.#grantsHeading.textContent = 'Standing grants';
      this.#grantsList = document.createElement('ol');
      this.#grantsList.className = 'mt-list mt-approvals-grants';
      this.#grantsList.setAttribute('aria-label', 'Standing grants');
      this.append(this.#note, this.#list, this.#grantsHeading, this.#grantsList);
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

  /** What the view shows of the grants: [{ grant, client, by, error? }]. */
  get shownGrants() {
    return approvalLog.grants.map((each) => ({
      grant: each.grant,
      client: each.client,
      by: each.by,
      error: this.#errors.get(`grant ${each.grant}`) ?? null,
    }));
  }

  /** Revokes grant `number`, as its Revoke button does. */
  async revoke(number) {
    this.#errors.delete(`grant ${number}`);
    try {
      await approvalLog.revoke(number);
    } catch (error) {
      this.#errors.set(`grant ${number}`, `${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`);
      this.#render();
    }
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
    this.#renderGrants();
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

  #renderGrants() {
    const grants = approvalLog.grants;
    this.#grantsHeading.hidden = grants.length === 0;
    this.#grantsList.hidden = grants.length === 0;
    this.#grantsList.replaceChildren(...grants.map((each) => {
      const li = document.createElement('li');
      li.className = 'mt-list-item mt-approvals-grant';
      li.dataset.grant = String(each.grant);
      const text = document.createElement('p');
      text.className = 'mt-approvals-grant-text';
      text.textContent = grantText(each);
      const revoke = document.createElement('button');
      revoke.type = 'button';
      revoke.className = 'mt-button';
      revoke.dataset.revoke = String(each.grant);
      revoke.textContent = 'Revoke';
      revoke.title = 'End the grant: its writer\'s next write over another writer\'s version asks again';
      revoke.addEventListener('click', () => this.revoke(each.grant));
      const parts = [text, revoke];
      const error = this.#errors.get(`grant ${each.grant}`);
      if (error) {
        const note = document.createElement('p');
        note.className = 'mt-approvals-error';
        note.setAttribute('role', 'alert');
        note.textContent = error;
        parts.push(note);
      }
      li.append(...parts);
      return li;
    }));
  }

  #item(each) {
    const li = document.createElement('li');
    li.className = 'mt-list-item mt-approvals-item';
    li.dataset.approval = String(each.approval);
    li.dataset.state = each.state;
    const heading = document.createElement('h3');
    heading.className = 'mt-approvals-heading';
    const who = Number.isInteger(each.session) ? `Claude, workspace ${each.session}` : 'Claude';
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
        if (Number.isFinite(each.askedAt)) {
          // The text says how long before the question something was changed.
          status.title = `Asked at ${new Date(each.askedAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`;
        }
      }
      const offered = [[each.choices?.yes, each.choices?.yesMeans]];
      if (typeof each.choices?.grant === 'string') {
        // D145 (slice WS-MV7): replace, and don't ask again for this session.
        offered.push([each.choices.grant, each.choices.grantMeans]);
      }
      offered.push([each.choices?.no, each.choices?.noMeans]);
      for (const [word, means] of offered) {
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
