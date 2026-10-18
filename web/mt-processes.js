// <mt-processes>: the processes tool (ADR-008, ADR-011 H.10; docs/web-tools.md). Two kinds of
// facts, labelled as such in the page:
//   lifecycle.self   {}  → { name, priority }            the session's own task: logical lifecycle
//                                                        state it holds authority for (§8.11.7)
//   diag.processes   {}  → { processes: [{ pid, name, band, pool, state, waitKind, steps }],
//                            ledger: { children, childrenCapacity, ... } }
//                                                        RuntimeDiagnostics processes / ledgerCounts:
//                                                        implementation observations (§31), not
//                                                        lifecycle APIs — never used for decisions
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
// style.css under .mt-processes-* and .mt-table*. No method of this class carries a DOM method
// name (append, remove, ...): see mt-transcript.js for why.

import { client } from './app.js';

const COLUMNS = [
  ['pid', 'Pid'],
  ['name', 'Name'],
  ['band', 'Band'],
  ['pool', 'Pool'],
  ['state', 'State'],
  ['waitKind', 'Wait'],
  ['steps', 'Steps'],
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
const AUTO_REFRESH_MS = 1000;

class MtProcesses extends HTMLElement {
  #rows = null;
  #ledger = null;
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

  /** The rows shown, as plain objects. */
  get processes() {
    return [...this.#rows.children].map((tr) => ({
      pid: Number(tr.dataset.pid),
      name: tr.dataset.name === '' ? null : tr.dataset.name,
      state: tr.dataset.state,
      pool: tr.dataset.pool === '' ? null : tr.dataset.pool,
      self: tr.dataset.self === 'true',
    }));
  }

  /** Asks the image for lifecycle.self and diag.processes and shows the answers. */
  async refresh() {
    const generation = ++this.#generation;
    this.#setStatus('Refreshing', 'busy');
    try {
      const [self, diagnostics] = await Promise.all([
        client.request('lifecycle.self'),
        client.request('diag.processes'),
      ]);
      if (generation !== this.#generation) {
        return;
      }
      this.#render(self, diagnostics);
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
    this.#rows.replaceChildren();
    for (const row of processes) {
      const tr = document.createElement('tr');
      const isSelf = this.#selfName !== null && row.name === this.#selfName;
      tr.dataset.pid = String(row.pid ?? '');
      tr.dataset.name = row.name ?? '';
      tr.dataset.state = row.state ?? '';
      tr.dataset.pool = row.pool ?? '';
      tr.dataset.self = String(isSelf);
      if (isSelf) {
        tr.title = 'This connection';
      }
      for (const [key] of COLUMNS) {
        const td = document.createElement('td');
        td.className = `mt-table-cell mt-table-${key}`;
        const value = row[key];
        td.textContent = value === null || value === undefined ? (key === 'name' ? '(unnamed)' : '') : String(value);
        if (key === 'name' && isSelf) {
          td.textContent += '  ← this connection';
        }
        tr.append(td);
      }
      this.#rows.append(tr);
    }
    this.#rows.dataset.count = String(processes.length);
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
    refreshButton.title = 'Ask the image for its processes and ledger counts now';
    refreshButton.addEventListener('click', () => this.refresh());
    const [autoLabel, autoBox] = this.#checkbox('Auto-refresh every second',
      'Ask again every second while this view is shown', () => this.#schedule());
    this.#autoBox = autoBox;
    const [endedLabel, endedBox] = this.#checkbox('Show ended processes',
      'Include processes in the state terminal: a host process stays in its slot once settled; a settled task is forgotten',
      () => this.#applyEnded());
    this.#endedBox = endedBox;
    bar.append(refreshButton, autoLabel, endedLabel);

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
    note.textContent = 'Diagnostics (§31): what RuntimeDiagnostics processes answers — pids, bands, pools, scheduler states, wait kinds and step counts are implementation observations outside the logical lifecycle APIs, not facts to decide on. Every connection runs in its own task named connection <handle>; ended processes (state terminal) are hidden unless shown.';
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

    body.append(selfSection, tableSection, ledgerSection);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-processes-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(bar, body, this.#status);
  }

  #kindBadge() {
    const badge = document.createElement('span');
    badge.className = 'mt-kind';
    badge.dataset.kind = 'diagnostics';
    badge.textContent = 'diagnostics';
    badge.title = 'Implementation observations outside the logical lifecycle APIs (§31): diag.processes';
    return badge;
  }
}

customElements.define('mt-processes', MtProcesses);
