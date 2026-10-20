// <mt-processes>: the processes tool (ADR-008, ADR-011 H.10, ADR-017 J, ADR-019 N;
// docs/web-tools.md). Two kinds of facts, labelled as such in the page:
//   lifecycle.self   {}  → { name, priority }            the session's own task: logical lifecycle
//                                                        state it holds authority for (§8.11.7)
//   diag.processes   {}  → { processes: [{ pid, name, band, pool, state, waitKind, steps,
//                                          inTransaction }],
//                            ledger: { children, childrenCapacity, ... } }
//   diag.attempts    {}  → { total, byState, retries, attempts: [{ pid, name, retries, state,
//                             waitKind, reads, redo, undo }] }
//   diag.actors      {}  → { total, terminated, reclaimed, capacity, actors: [{ name, state,
//                             activeTurn, queued, capacity, pendingSenders, turns, failures,
//                             referenceHash }] }
//   diag.waitChains  {}  → { total, cycles, chains: [{ cycle, edges: [{ pid, actor, waitKind,
//                             request, target, targetPid, known }] }] }
//                                                        (bounded: at most 50 records, the
//                                                        live actors and the cycles first, the
//                                                        attempts oldest first)
//                                                        RuntimeDiagnostics processes / attempts /
//                                                        ledgerCounts / actors / waitChains:
//                                                        implementation observations (§31,
//                                                        §31.1), not lifecycle APIs — never used
//                                                        for decisions
// Provisional attempts (ADR-019 N, §4.16.7): a transaction in progress is provisional state, shown
// only here, under diagnostics — the live transactions with their process, the attempts discarded
// so far, their state (running, parked, committing, or retrying at the retry point between two
// attempts), the wait kind of a parked one and the sizes of their read set, redo buffer and undo
// log; counts and pids, never contents. The records are rendered generically, like diag.grants in
// <mt-regions> (whose helpers this module imports): a field a later runtime appends (M6's
// transaction-local grants) gets a column of its own. The processes table marks a process that
// runs a transaction (inTransaction); no lifecycle operation shows an attempt.
// The Actors section lists the actors that exist (counts and pids, never contents) — a terminated
// actor's record is reclaimed once nothing refers to it, and the totals line counts the
// reclaimed ones (ADR-017, M4 slice 0) — and the known wait chains, a waiting shared-storage
// access among them (waitKind access: a known edge to a holder of a grant that suspends it, or to
// the access queued ahead of it; ADR-019 I.4, §31); a chain that returns to a process or actor
// already on it is a cycle — a logical deadlock the runtime names but does not resolve (§15.9.1)
// — and is highlighted, together with the rows of the actors, processes and attempts on it.
// "Stop server…" asks the listener actor to stop (server.stop, after a confirmation): every
// connection closes, this one included, and manytalk serve exits.
// The view refreshes on demand ("Refresh") and, when the checkbox is on, every second while the
// view is shown and the connection is up. The row of this connection's own task (the name
// lifecycle.self answers) is marked, so two tabs show each other as "connection <n>" rows.
// Processes in the state "terminal" (a host's settled process stays in its slot for the host to
// read; a settled child, a connection's task included, is forgotten, ADR-011 A.2) are hidden
// unless "Show ended processes" is on; they stay in the table's DOM, so `processes` reports them.
// The pool column names the pool a process is eligible for (§6.6: "default", or "secondary" when
// the image runs with `--secondary-pool N`; a logical association, never a worker).
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): classes live in
// style.css under .mt-processes-*, .mt-attempts-* and .mt-table*. No method of this class carries
// a DOM method name (append, remove, ...): see mt-transcript.js for why.

import { client } from './app.js';
import { describeTally, formatValue, processLabel, tableOf } from './mt-regions.js';

const COLUMNS = [
  ['pid', 'Pid'],
  ['name', 'Name'],
  ['band', 'Band'],
  ['pool', 'Pool'],
  ['state', 'State'],
  ['waitKind', 'Wait'],
  ['steps', 'Steps'],
  ['inTransaction', 'Transaction'],
];
const LEDGER_LABELS = {
  children: 'children',
  childrenCapacity: 'children capacity',
  endpoints: 'endpoints',
  endpointsCapacity: 'endpoints capacity',
  pendingEndpoints: 'pending endpoints',
  readyEndpoints: 'ready endpoints',
  abandonedEndpoints: 'abandoned endpoints',
  discardedUnits: 'discarded units',
  regions: 'regions',
  sharedStorages: 'shared storages',
};
const ACTOR_COLUMNS = [
  ['name', 'Name'],
  ['state', 'State'],
  ['activeTurn', 'Active turn'],
  ['queued', 'Queued'],
  ['capacity', 'Capacity'],
  ['pendingSenders', 'Waiting senders'],
  ['turns', 'Turns'],
  ['failures', 'Failures'],
];
// The known fields of a RuntimeDiagnostics attempts record (ADR-019 N); every other key a record
// carries is shown in a column of its own (columnsFor in mt-regions.js).
const ATTEMPT_COLUMNS = [
  { key: 'pid', title: 'Pid' },
  { key: 'name', title: 'Name', show: (row) => (typeof row.name === 'string' ? row.name : '(unnamed)') },
  { key: 'state', title: 'State' },
  { key: 'waitKind', title: 'Wait' },
  { key: 'retries', title: 'Retries' },
  { key: 'reads', title: 'Read set' },
  { key: 'redo', title: 'Redo buffer' },
  { key: 'undo', title: 'Undo log' },
];
const IN_TRANSACTION_TEXT = 'attempt';
const AUTO_REFRESH_MS = 1000;

/** "1 transaction" or "2 transactions". */
function counted(count, noun, plural = `${noun}s`) {
  return `${count} ${count === 1 ? noun : plural}`;
}

/**
 * One wait edge of diag.waitChains as a sentence (the terms of ADR-017 F.2 and ADR-019 I.4).
 * `context` may carry `names` (a Map from pid to the process name diag.processes shows), which
 * names the processes of an edge outside an actor's turn, and `retrying` (the pids of the
 * transactions at their retry point, from diag.attempts).
 */
export function describeEdge(edge, context = {}) {
  const names = context.names instanceof Map ? context.names : new Map();
  const process = (pid) => `process ${processLabel(pid, names.get(pid))}`;
  if (edge.waitKind === 'access') {
    return describeAccessEdge(edge, context, process);
  }
  const who = edge.actor ? `process ${edge.pid} (turn of '${edge.actor}')` : process(edge.pid);
  if (!edge.known) {
    return `${who} waits on a ${edge.waitKind ?? 'wait'} — unknown dependency`;
  }
  const behind = edge.targetPid === null || edge.targetPid === undefined ? '' : ` (turn ${edge.targetPid})`;
  if (edge.target) {
    if (edge.request === 'pending') {
      return `${who} waits for room in the mailbox of '${edge.target}'${behind}`;
    }
    const where = edge.request === 'queued' ? 'queued behind its active turn' : (edge.request ?? 'request');
    return `${who} waits for a request to '${edge.target}', ${where}${behind}`;
  }
  if (edge.targetPid !== null && edge.targetPid !== undefined) {
    return `${who} waits on a ${edge.waitKind} produced by ${process(edge.targetPid)}`;
  }
  return `${who} waits on a ${edge.waitKind}`;
}

/**
 * A waiting shared-storage access (ADR-019 I.4, §31: "a known dependency on the holders of the
 * ordinary grants that suspend it"). The edge does not say whether its target holds a suspending
 * grant or is the access queued ahead of it in the storage's queue (only while it waits for its
 * turn); a transaction at its retry point always waits for a holder (I.3).
 */
function describeAccessEdge(edge, context, process) {
  const retrying = context.retrying instanceof Set && context.retrying.has(edge.pid);
  const who = retrying ? `${process(edge.pid)}, a transaction at its retry point,` : process(edge.pid);
  if (!edge.known || edge.targetPid === null || edge.targetPid === undefined) {
    return `${who} waits for access to a shared storage — unknown dependency`;
  }
  return retrying
    ? `${who} waits for access to a shared storage that a grant held by ${process(edge.targetPid)} suspends`
    : `${who} waits for access to a shared storage on ${process(edge.targetPid)}, which holds a grant suspending it or is queued ahead of it`;
}

class MtProcesses extends HTMLElement {
  #rows = null;
  #ledger = null;
  #actorRows = null;
  #chains = null;
  #actorsStatus = null;
  #actorsCount = null;
  #actorData = [];
  #actorTotals = null;
  #chainData = [];
  #processData = [];
  #attemptsCount = null;
  #attemptsHost = null;
  #attemptsStatus = null;
  #attemptData = [];
  #attemptTotals = null;
  #self = null;
  #status = null;
  #autoBox = null;
  #endedBox = null;
  #timer = 0;
  #unsubscribe = [];
  #selfName = null;
  #generation = 0;

  connectedCallback() {
    if (this.#rows === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          this.refresh();
          this.#schedule();
        } else {
          this.#stopTimer();
        }
      }),
    );
    document.addEventListener('mt-view', this.#onView);
    if (client.isConnected) {
      this.refresh();
      this.#schedule();
    } else {
      this.#setStatus('Connecting to the image…', 'busy');
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    document.removeEventListener('mt-view', this.#onView);
    this.#stopTimer();
  }

  /** Whether the view refreshes itself every second. */
  get autoRefresh() {
    return this.#autoBox !== null && this.#autoBox.checked;
  }

  set autoRefresh(on) {
    if (this.#autoBox !== null) {
      this.#autoBox.checked = Boolean(on);
    }
    this.#schedule();
  }

  /** Whether processes in the state terminal are shown. */
  get showEnded() {
    return this.#endedBox !== null && this.#endedBox.checked;
  }

  set showEnded(on) {
    if (this.#endedBox !== null) {
      this.#endedBox.checked = Boolean(on);
    }
    this.#applyEnded();
  }

  /** The name of this connection's own task, as the last refresh learnt it. */
  get selfName() {
    return this.#selfName;
  }

  /** The actors shown, as plain objects (cycle: the actor is on a highlighted cycle). */
  get actors() {
    return this.#actorData.map((row) => ({ ...row, cycle: this.#cycleActors().has(row.name) }));
  }

  /** The totals of the last diag.actors answer: { total, terminated, reclaimed, capacity }. */
  get actorTotals() {
    return this.#actorTotals === null ? null : { ...this.#actorTotals };
  }

  /** The wait chains shown, as diag.waitChains answered them. */
  get waitChains() {
    return this.#chainData.map((chain) => ({ cycle: chain.cycle === true, edges: [...(chain.edges ?? [])] }));
  }

  /**
   * The provisional attempts shown (diag.attempts' records, oldest first), as plain objects
   * (cycle: the attempt's process is on a highlighted cycle).
   */
  get attempts() {
    const onCycle = this.#cyclePids();
    return this.#attemptData.map((row) => ({ ...row, cycle: onCycle.has(row.pid) }));
  }

  /** The totals of the last diag.attempts answer: { total, byState, retries }. */
  get attemptTotals() {
    return this.#attemptTotals === null ? null : JSON.parse(JSON.stringify(this.#attemptTotals));
  }

  /** The rows shown, as plain objects. */
  get processes() {
    return [...this.#rows.children].map((tr) => ({
      pid: Number(tr.dataset.pid),
      name: tr.dataset.name === '' ? null : tr.dataset.name,
      state: tr.dataset.state,
      pool: tr.dataset.pool === '' ? null : tr.dataset.pool,
      waitKind: tr.dataset.waitKind === '' ? null : tr.dataset.waitKind,
      inTransaction: tr.dataset.transaction === 'true',
      cycle: tr.dataset.cycle === 'true',
      self: tr.dataset.self === 'true',
    }));
  }

  /** Asks the image for lifecycle.self and the diagnostics and shows the answers. */
  async refresh() {
    const generation = ++this.#generation;
    this.#setStatus('Refreshing', 'busy');
    try {
      const failed = (error) => ({ error });
      const [self, diagnostics, attempts, actors, chains] = await Promise.all([
        client.request('lifecycle.self'),
        client.request('diag.processes'),
        client.request('diag.attempts').catch(failed),
        client.request('diag.actors').catch(failed),
        client.request('diag.waitChains').catch(failed),
      ]);
      if (generation !== this.#generation) {
        return;
      }
      this.#render(self, diagnostics);
      this.#renderAttempts(attempts);
      this.#renderActors(actors, chains);
      this.#markCycles();
      this.#setStatus(`Refreshed ${new Date().toLocaleTimeString()}`, 'idle');
    } catch (error) {
      if (generation !== this.#generation) {
        return;
      }
      const tag = error && error.tag ? ` [${error.tag}]` : '';
      this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
    }
  }

  // -------------------------------------------------------------------------------------------

  #onView = (event) => {
    if (event.detail === 'processes') {
      if (client.isConnected) {
        this.refresh();
      }
      this.#schedule();
    } else {
      this.#stopTimer();
    }
  };

  #isShown() {
    const panel = this.closest('.mt-view');
    return panel === null || !panel.hidden;
  }

  #schedule() {
    this.#stopTimer();
    if (this.autoRefresh && client.isConnected && this.#isShown()) {
      this.#timer = setInterval(() => {
        if (client.isConnected && this.#isShown()) {
          this.refresh();
        } else {
          this.#stopTimer();
        }
      }, AUTO_REFRESH_MS);
    }
  }

  #stopTimer() {
    if (this.#timer !== 0) {
      clearInterval(this.#timer);
      this.#timer = 0;
    }
  }

  #render(self, diagnostics) {
    this.#selfName = self && typeof self.name === 'string' ? self.name : null;
    const name = this.#selfName ?? '(unnamed)';
    const priority = self && self.priority !== undefined && self.priority !== null ? `, priority ${self.priority}` : '';
    this.#self.textContent = `This connection runs in the task ${name}${priority}.`;

    const processes = Array.isArray(diagnostics && diagnostics.processes) ? diagnostics.processes : [];
    this.#processData = processes;
    this.#rows.replaceChildren();
    for (const row of processes) {
      const tr = document.createElement('tr');
      const isSelf = this.#selfName !== null && row.name === this.#selfName;
      tr.dataset.pid = String(row.pid ?? '');
      tr.dataset.name = row.name ?? '';
      tr.dataset.state = row.state ?? '';
      tr.dataset.pool = row.pool ?? '';
      tr.dataset.waitKind = row.waitKind ?? '';
      tr.dataset.transaction = String(row.inTransaction === true);
      tr.dataset.self = String(isSelf);
      if (isSelf) {
        tr.title = 'This connection';
      }
      for (const [key] of COLUMNS) {
        const td = document.createElement('td');
        td.className = `mt-table-cell mt-table-${key}`;
        const value = row[key];
        if (key === 'inTransaction') {
          td.textContent = value === true ? IN_TRANSACTION_TEXT : '';
          if (value === true) {
            td.title = 'Runs a transaction — inside an attempt or at its retry point —, provisional until it commits: see Provisional attempts (diagnostics, §4.16.7)';
          }
        } else {
          td.textContent = value === null || value === undefined ? (key === 'name' ? '(unnamed)' : '') : String(value);
        }
        if (key === 'name' && isSelf) {
          td.textContent += '  ← this connection';
        }
        tr.append(td);
      }
      this.#rows.append(tr);
    }
    this.#rows.dataset.count = String(processes.length);
    this.#rows.dataset.transactions = String(processes.filter((row) => row.inTransaction === true).length);
    this.#applyEnded();

    const ledger = diagnostics && typeof diagnostics.ledger === 'object' && diagnostics.ledger !== null ? diagnostics.ledger : {};
    this.#ledger.replaceChildren();
    for (const [key, label] of Object.entries(LEDGER_LABELS)) {
      if (!(key in ledger)) {
        continue;
      }
      const dt = document.createElement('dt');
      dt.textContent = label;
      const dd = document.createElement('dd');
      dd.textContent = String(ledger[key]);
      dd.dataset.key = key;
      this.#ledger.append(dt, dd);
    }
  }

  /** The Provisional attempts section over diag.attempts (ADR-019 N), rendered generically. */
  #renderAttempts(attempts) {
    const failedAnswer = attempts && attempts.error;
    const records = !failedAnswer && attempts && Array.isArray(attempts.attempts) ? attempts.attempts : [];
    this.#attemptData = records.map((row) => ({ ...row }));
    if (failedAnswer || !attempts) {
      this.#attemptTotals = null;
      this.#attemptsCount.textContent = '';
      this.#attemptsHost.replaceChildren();
      this.#attemptsStatus.textContent = `diag.attempts: ${failedAnswer ? (attempts.error.message || attempts.error) : 'no answer'}`;
      this.#attemptsStatus.hidden = false;
      return;
    }
    this.#attemptsStatus.hidden = true;
    const total = Number.isInteger(attempts.total) ? attempts.total : records.length;
    const retries = Number.isInteger(attempts.retries) ? attempts.retries : null;
    this.#attemptTotals = { total, byState: { ...(attempts.byState ?? {}) }, retries };
    const notes = [counted(total, 'live transaction')];
    if (total > 0) {
      const states = describeTally(attempts.byState);
      if (states) {
        notes[0] += `: ${states}`;
      }
      if (retries !== null) {
        notes.push(`${counted(retries, 'attempt')} discarded so far`);
      }
    }
    if (total > records.length) {
      notes.push(`showing ${records.length}, the oldest first`);
    }
    this.#attemptsCount.textContent = `${notes.join('; ')}.`;
    this.#attemptsHost.replaceChildren(records.length === 0
      ? this.#empty('No transaction is in progress: no process is inside an attempt or at its retry point.')
      : tableOf(records, ATTEMPT_COLUMNS, 'mt-attempts-table', (tr, row) => {
        tr.dataset.pid = String(row.pid ?? '');
        tr.dataset.name = typeof row.name === 'string' ? row.name : '';
        tr.dataset.state = String(row.state ?? '');
        tr.dataset.waitKind = String(row.waitKind ?? '');
        tr.title = row.state === 'retrying'
          ? 'At its retry point between two attempts: rolled back, no log; it runs its block again from the start'
          : 'An attempt in progress: what it read and wrote is provisional until it commits';
      }));
  }

  /** The names of the actors on a chain that is a cycle. */
  #cycleActors() {
    const names = new Set();
    for (const chain of this.#chainData) {
      if (chain.cycle !== true) {
        continue;
      }
      for (const edge of chain.edges ?? []) {
        if (edge.actor) {
          names.add(edge.actor);
        }
        if (edge.target) {
          names.add(edge.target);
        }
      }
    }
    return names;
  }

  /** The pids of the processes on a chain that is a cycle: the waiting ones and their targets. */
  #cyclePids() {
    const pids = new Set();
    for (const chain of this.#chainData) {
      if (chain.cycle !== true) {
        continue;
      }
      for (const edge of chain.edges ?? []) {
        if (Number.isInteger(edge.pid)) {
          pids.add(edge.pid);
        }
        if (edge.known && Number.isInteger(edge.targetPid)) {
          pids.add(edge.targetPid);
        }
      }
    }
    return pids;
  }

  /** Marks the process and attempt rows on a cycle (the chain itself is marked when rendered). */
  #markCycles() {
    const onCycle = this.#cyclePids();
    const mark = (tr) => {
      const cycle = onCycle.has(Number(tr.dataset.pid));
      tr.dataset.cycle = String(cycle);
      if (cycle) {
        tr.title = 'On a wait cycle: a logical deadlock (§15.9.1)';
      }
    };
    for (const tr of this.#rows.children) {
      mark(tr);
    }
    for (const tr of this.#attemptsHost.querySelectorAll('tbody tr')) {
      mark(tr);
    }
  }

  /** What an access edge's sentence needs: the process names and the retrying transactions. */
  #edgeContext() {
    const names = new Map();
    for (const row of this.#processData) {
      if (Number.isInteger(row.pid) && typeof row.name === 'string') {
        names.set(row.pid, row.name);
      }
    }
    const retrying = new Set();
    for (const row of this.#attemptData) {
      if (Number.isInteger(row.pid)) {
        if (typeof row.name === 'string' && !names.has(row.pid)) {
          names.set(row.pid, row.name);
        }
        if (row.state === 'retrying') {
          retrying.add(row.pid);
        }
      }
    }
    return { names, retrying };
  }

  #renderActors(actors, chains) {
    const problems = [];
    if (actors && actors.error) {
      problems.push(`diag.actors: ${actors.error.message || actors.error}`);
    }
    if (chains && chains.error) {
      problems.push(`diag.waitChains: ${chains.error.message || chains.error}`);
    }
    const actorList = actors && Array.isArray(actors.actors) ? actors.actors : [];
    const chainList = chains && Array.isArray(chains.chains) ? chains.chains : [];
    this.#actorData = actorList;
    this.#chainData = chainList;
    const inCycle = this.#cycleActors();
    // Both answers are bounded (a session may hold as many actors as the actor table admits at
    // once): say so, with the totals — the reclaimed actors are counted, not listed (ADR-017).
    const notes = [];
    if (actors && Number.isInteger(actors.total)) {
      const count = (key) => (Number.isInteger(actors[key]) ? actors[key] : null);
      this.#actorTotals = {
        total: actors.total,
        terminated: count('terminated'),
        reclaimed: count('reclaimed'),
        capacity: count('capacity'),
      };
      const terminated = count('terminated') === null ? '' : `, ${actors.terminated} terminated`;
      const reclaimed = count('reclaimed') === null ? '' : `, ${actors.reclaimed} reclaimed`;
      const capacity = count('capacity') === null ? '' : ` (at most ${actors.capacity} at once)`;
      notes.push(actors.total > actorList.length
        ? `${actors.total} actors${terminated}${reclaimed}${capacity}; showing ${actorList.length}, the live ones first.`
        : `${actors.total} actors${terminated}${reclaimed}${capacity}.`);
    } else {
      this.#actorTotals = null;
    }
    if (chains && Number.isInteger(chains.total) && chains.total > chainList.length) {
      notes.push(`${chains.total} wait chains; showing ${chainList.length}, the cycles first.`);
    }
    this.#actorsCount.textContent = notes.join(' ');

    this.#actorRows.replaceChildren();
    for (const row of this.#actorData) {
      const tr = document.createElement('tr');
      tr.dataset.name = row.name ?? '';
      tr.dataset.state = row.state ?? '';
      tr.dataset.cycle = String(row.name !== null && row.name !== undefined && inCycle.has(row.name));
      if (tr.dataset.cycle === 'true') {
        tr.title = 'On a wait cycle: a logical deadlock (§15.9.1)';
      }
      for (const [key] of ACTOR_COLUMNS) {
        const td = document.createElement('td');
        td.className = `mt-table-cell mt-table-${key}`;
        const value = row[key];
        if (value === null || value === undefined) {
          td.textContent = key === 'name' ? '(unnamed)' : key === 'capacity' ? 'unbounded' : '';
        } else {
          td.textContent = String(value);
        }
        tr.append(td);
      }
      this.#actorRows.append(tr);
    }
    this.#actorRows.dataset.count = String(this.#actorData.length);

    const context = this.#edgeContext();
    this.#chains.replaceChildren();
    let cycles = 0;
    let accessEdges = 0;
    this.#chainData.forEach((chain, index) => {
      const li = document.createElement('li');
      li.className = 'mt-chain';
      li.dataset.cycle = String(chain.cycle === true);
      const head = document.createElement('span');
      head.className = 'mt-chain-head';
      if (chain.cycle === true) {
        cycles += 1;
        const badge = document.createElement('span');
        badge.className = 'mt-kind mt-cycle';
        badge.textContent = 'cycle';
        badge.title = 'The chain returns to a process or actor already on it: a logical deadlock the runtime does not resolve (§15.9.1)';
        head.append(`Chain ${index + 1} `, badge);
      } else {
        head.textContent = `Chain ${index + 1}`;
      }
      const edges = document.createElement('ul');
      edges.className = 'mt-chain-edges';
      for (const edge of chain.edges ?? []) {
        const item = document.createElement('li');
        item.className = 'mt-chain-edge';
        item.dataset.known = String(edge.known === true);
        item.dataset.waitKind = String(edge.waitKind ?? '');
        if (edge.waitKind === 'access') {
          accessEdges += 1;
        }
        item.textContent = describeEdge(edge, context);
        edges.append(item);
      }
      li.append(head, edges);
      this.#chains.append(li);
    });
    this.#chains.dataset.count = String(this.#chainData.length);
    this.#chains.dataset.cycles = String(cycles);
    this.#chains.dataset.accessEdges = String(accessEdges);
    if (this.#chainData.length === 0) {
      const empty = document.createElement('li');
      empty.className = 'mt-chain-empty';
      empty.textContent = 'No process waits on a known dependency.';
      this.#chains.append(empty);
    }
    this.#actorsStatus.textContent = problems.join(' · ');
    this.#actorsStatus.hidden = problems.length === 0;
  }

  async #stopServer() {
    if (!window.confirm('Stop the server? Every connection closes, this one included, and manytalk serve exits.')) {
      return;
    }
    this.#setStatus('Stopping the server', 'busy');
    try {
      await client.request('server.stop');
      this.#setStatus('The server is stopping: this page disconnects.', 'idle');
    } catch (error) {
      const tag = error && error.tag ? ` [${error.tag}]` : '';
      this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
    }
  }

  #applyEnded() {
    const show = this.showEnded;
    let hidden = 0;
    for (const tr of this.#rows.children) {
      const ended = tr.dataset.state === 'terminal';
      tr.hidden = ended && !show;
      if (tr.hidden) {
        hidden += 1;
      }
    }
    this.#rows.dataset.hidden = String(hidden);
  }

  #setStatus(text, kind) {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
  }

  #empty(text) {
    const p = document.createElement('p');
    p.className = 'mt-processes-note mt-attempts-empty';
    p.textContent = text;
    return p;
  }

  #checkbox(label, title, onChange) {
    const wrapper = document.createElement('label');
    wrapper.className = 'mt-check';
    wrapper.title = title;
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.addEventListener('change', onChange);
    wrapper.append(box, document.createTextNode(` ${label}`));
    return [wrapper, box];
  }

  #build() {
    this.classList.add('mt-tool', 'mt-processes');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    const refreshButton = document.createElement('button');
    refreshButton.type = 'button';
    refreshButton.className = 'mt-button';
    refreshButton.textContent = 'Refresh';
    refreshButton.title = 'Ask the image for its processes, provisional attempts, actors and ledger counts now';
    refreshButton.addEventListener('click', () => this.refresh());
    const [autoLabel, autoBox] = this.#checkbox('Auto-refresh every second',
      'Ask again every second while this view is shown', () => this.#schedule());
    this.#autoBox = autoBox;
    const [endedLabel, endedBox] = this.#checkbox('Show ended processes',
      'Include processes in the state terminal: a host process stays in its slot once settled; a settled task is forgotten',
      () => this.#applyEnded());
    this.#endedBox = endedBox;
    const stopButton = document.createElement('button');
    stopButton.type = 'button';
    stopButton.className = 'mt-button mt-button-danger mt-toolbar-end';
    stopButton.textContent = 'Stop server…';
    stopButton.title = 'Ask the listener actor to stop (server.stop): every connection closes and manytalk serve exits';
    stopButton.addEventListener('click', () => this.#stopServer());
    bar.append(refreshButton, autoLabel, endedLabel, stopButton);

    const body = document.createElement('div');
    body.className = 'mt-processes-body';

    const selfSection = document.createElement('section');
    selfSection.className = 'mt-processes-section';
    selfSection.dataset.kind = 'lifecycle';
    const selfHeading = document.createElement('h3');
    selfHeading.className = 'mt-processes-heading';
    selfHeading.textContent = 'This connection';
    const selfKind = document.createElement('span');
    selfKind.className = 'mt-kind';
    selfKind.dataset.kind = 'lifecycle';
    selfKind.textContent = 'lifecycle';
    selfKind.title = 'Logical lifecycle state the session holds authority for (§8.11.7): lifecycle.self';
    selfHeading.append(' ', selfKind);
    this.#self = document.createElement('p');
    this.#self.className = 'mt-processes-self';
    selfSection.append(selfHeading, this.#self);

    const tableSection = document.createElement('section');
    tableSection.className = 'mt-processes-section';
    tableSection.dataset.kind = 'diagnostics';
    const tableHeading = document.createElement('h3');
    tableHeading.className = 'mt-processes-heading';
    tableHeading.textContent = 'Processes of the scheduler';
    tableHeading.append(' ', this.#kindBadge());
    const note = document.createElement('p');
    note.className = 'mt-processes-note';
    note.textContent = 'Diagnostics (§31): what RuntimeDiagnostics processes answers — pids, bands, pools, scheduler states, wait kinds and step counts are implementation observations outside the logical lifecycle APIs, not facts to decide on. Every connection runs in its own task named connection <handle>; a process that runs a transaction is marked "attempt" (see Provisional attempts); ended processes (state terminal) are hidden unless shown.';
    const table = document.createElement('table');
    table.className = 'mt-table';
    const thead = document.createElement('thead');
    const headRow = document.createElement('tr');
    for (const [key, title] of COLUMNS) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = `mt-table-head mt-table-${key}`;
      th.textContent = title;
      headRow.append(th);
    }
    thead.append(headRow);
    this.#rows = document.createElement('tbody');
    this.#rows.className = 'mt-table-rows';
    this.#rows.dataset.count = '0';
    table.append(thead, this.#rows);
    tableSection.append(tableHeading, note, table);

    const attemptsSection = document.createElement('section');
    attemptsSection.className = 'mt-processes-section mt-attempts';
    attemptsSection.dataset.kind = 'diagnostics';
    const attemptsHeading = document.createElement('h3');
    attemptsHeading.className = 'mt-processes-heading';
    attemptsHeading.textContent = 'Provisional attempts';
    attemptsHeading.append(' ', this.#kindBadge('diag.attempts'));
    const attemptsNote = document.createElement('p');
    attemptsNote.className = 'mt-processes-note';
    attemptsNote.textContent = 'Diagnostics (§31, §4.16.7): what RuntimeDiagnostics attempts answers — the transactions in progress, whose reads and writes stay provisional until they commit: each with its process, the attempts it discarded so far, its state (running, parked, committing, or retrying at its retry point between two attempts), the wait kind of a parked one and the sizes of its read set, redo buffer and undo log; counts and pids, never contents, locations or versions. No logical lifecycle operation shows an attempt.';
    this.#attemptsCount = document.createElement('p');
    this.#attemptsCount.className = 'mt-processes-note mt-attempts-count';
    this.#attemptsHost = document.createElement('div');
    this.#attemptsHost.className = 'mt-attempts-host';
    this.#attemptsStatus = document.createElement('p');
    this.#attemptsStatus.className = 'mt-processes-note mt-attempts-problem';
    this.#attemptsStatus.hidden = true;
    attemptsSection.append(attemptsHeading, attemptsNote, this.#attemptsCount, this.#attemptsHost, this.#attemptsStatus);

    const ledgerSection = document.createElement('section');
    ledgerSection.className = 'mt-processes-section';
    ledgerSection.dataset.kind = 'diagnostics';
    const ledgerHeading = document.createElement('h3');
    ledgerHeading.className = 'mt-processes-heading';
    ledgerHeading.textContent = 'Admission ledger';
    ledgerHeading.append(' ', this.#kindBadge());
    this.#ledger = document.createElement('dl');
    this.#ledger.className = 'mt-processes-ledger';
    ledgerSection.append(ledgerHeading, this.#ledger);

    const actorsSection = document.createElement('section');
    actorsSection.className = 'mt-processes-section mt-actors';
    actorsSection.dataset.kind = 'diagnostics';
    const actorsHeading = document.createElement('h3');
    actorsHeading.className = 'mt-processes-heading';
    actorsHeading.textContent = 'Actors';
    actorsHeading.append(' ', this.#kindBadge('diag.actors, diag.waitChains'));
    const actorsNote = document.createElement('p');
    actorsNote.className = 'mt-processes-note';
    actorsNote.textContent = 'Diagnostics (§31.1): what RuntimeDiagnostics actors and waitChains answer — counts and pids, never actor contents. A wait chain follows each waiting process through the dependencies the runtime knows (a request to an actor, a future, a mailbox, a structured operation\'s member, and a waiting shared-storage access to a holder of a grant that suspends it); a chain that returns to a process or actor already on it is a cycle, a logical deadlock that the runtime names but does not resolve (§15.9.1), highlighted with the actors, processes and attempts on it.';
    const actorsTable = document.createElement('table');
    actorsTable.className = 'mt-table mt-actors-table';
    const actorsHead = document.createElement('thead');
    const actorsHeadRow = document.createElement('tr');
    for (const [key, title] of ACTOR_COLUMNS) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = `mt-table-head mt-table-${key}`;
      th.textContent = title;
      actorsHeadRow.append(th);
    }
    actorsHead.append(actorsHeadRow);
    this.#actorRows = document.createElement('tbody');
    this.#actorRows.className = 'mt-table-rows mt-actors-rows';
    this.#actorRows.dataset.count = '0';
    actorsTable.append(actorsHead, this.#actorRows);
    const chainsHeading = document.createElement('h4');
    chainsHeading.className = 'mt-processes-subheading';
    chainsHeading.textContent = 'Wait chains';
    this.#chains = document.createElement('ol');
    this.#chains.className = 'mt-chains';
    this.#chains.dataset.count = '0';
    this.#chains.dataset.cycles = '0';
    this.#chains.dataset.accessEdges = '0';
    this.#actorsStatus = document.createElement('p');
    this.#actorsStatus.className = 'mt-processes-note mt-actors-problem';
    this.#actorsStatus.hidden = true;
    this.#actorsCount = document.createElement('p');
    this.#actorsCount.className = 'mt-processes-note mt-actors-count';
    actorsSection.append(actorsHeading, actorsNote, this.#actorsCount, actorsTable, chainsHeading, this.#chains, this.#actorsStatus);

    body.append(selfSection, tableSection, attemptsSection, actorsSection, ledgerSection);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-processes-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(bar, body, this.#status);
  }

  #kindBadge(operations = 'diag.processes') {
    const badge = document.createElement('span');
    badge.className = 'mt-kind';
    badge.dataset.kind = 'diagnostics';
    badge.textContent = 'diagnostics';
    badge.title = `Implementation observations outside the logical lifecycle APIs (§31): ${operations}`;
    return badge;
  }
}

customElements.define('mt-processes', MtProcesses);
