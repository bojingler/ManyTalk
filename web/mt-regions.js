// <mt-regions>: the region and lease inspector (ADR-018 K, ADR-019 J.9, ADR-008;
// docs/understand/architecture/web-protocol.md). Two kinds of facts, labelled apart in the page:
//   lifecycle.self     {}  → { name, priority }          this connection's task (marks its rows)
//   lifecycle.regions  {}  → { kept, limit, regions: [
//                                { id, kind: 'owned', sealed, owner, registrations, grants },
//                                { id, kind: 'shared', sealed, managed, registrations, grants }
//                              ] }, registrations [{ kind, valid, first, length, target, parts }],
//                              grants [{ mode, footprintKind, holderPid, state }]
//                                                         ordinary authority state (§4.16.7's
//                                                         second treatment) of the regions this
//                                                         connection's evaluations answered: an
//                                                         OwnedRegion its task created and owns,
//                                                         a SharedRegion (§4.14.5) it manages —
//                                                         or holds only: then managed is false and
//                                                         id, registrations and grants are null —;
//                                                         at most `limit` of both kinds together,
//                                                         newest first; rendered in two groups
//   diag.grants        {}  → { leases: { total, byKind, byClass, byState, byCoverage, byDepth,
//                                        maxDepth, records: [{ kind, class, state, holderPid,
//                                        holderName, depth, coverage, transaction, regionKind,
//                                        regionId }] },
//                              scopes: { total, byKind, byState, unsettled, records: [{ kind,
//                                        state, ownerPid, ownerName, positions, unsettled,
//                                        cancelled }] },
//                              ledger: { regions, leases, leasesCapacity, scopes,
//                                        aggregatesCapacity, temporaryFootprints,
//                                        offerChannels, offers } }
//                                                         RuntimeDiagnostics leases / scopes /
//                                                         ledgerCounts: diagnostics (§31), kinds,
//                                                         states, counts and pids, never contents;
//                                                         at most 50 records of each kind, the
//                                                         active leases and the open scopes first
// Records are rendered generically: the known keys in fixed columns, every other key a record
// carries in a column of its own named after it, every value as it comes — so the lease kinds
// and the fields a later runtime adds (WS-A8's allocation leases, their temporary footprints)
// appear without a change here; a region of a kind the page does not know gets a group of its
// own. The generic helpers (formatValue, processLabel, columnsFor, describeTally, tableOf) are
// exported: <mt-processes> renders its Provisional attempts with them (ADR-019 N).
//
// A grant lives while the structured operation that lends it runs, and that operation runs in the
// lending task — for a shared region its manager, the task that created it: a tab whose
// evaluation lends is busy until the lease has returned, so the lease is watched from another
// tab, under diagnostics, where a lease over a shared region is listed among the rest — its record
// names the region it covers by its domain's kind and its diagnostic id (regionKind, regionId; the
// id the lifecycle part shows for a kept region, never an address; ADR-021 D.7, slice WS-E8.4). The view refreshes on demand ("Refresh") and, when the
// checkbox is on, every second while it is shown and the connection is up.
//
// Durable sessions (the owner's decision D42, slice WS-E9.0): the kept regions belong to the
// session's evaluator actor, whose turns run the evaluations — they survive a reload, which
// reattaches to the session —, and lifecycle.regions waits for the evaluation that runs, so while
// one runs (client.evaluating) the view asks diag.grants alone and keeps the last lifecycle part,
// saying so. A row held or owned by this tab is one of this session's front process (lifecycle.self)
// or of its evaluator's turns (named as session.attached's evaluator says).
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): classes live in
// style.css under .mt-regions-*, .mt-region* and the shared .mt-processes-* and .mt-table* rules.
// No method of this class carries a DOM method name (append, remove, ...): see mt-transcript.js
// for why.

import { client } from './app.js';

const AUTO_REFRESH_MS = 1000;

const REGISTRATION_COLUMNS = [
  { key: 'kind', title: 'Kind' },
  { key: 'first', title: 'First slot' },
  { key: 'length', title: 'Length' },
  { key: 'target', title: 'Target' },
  { key: 'parts', title: 'Parts' },
  { key: 'valid', title: 'Valid' },
];
const GRANT_COLUMNS = [
  { key: 'mode', title: 'Mode' },
  { key: 'footprintKind', title: 'Footprint' },
  { key: 'holderPid', title: 'Holder pid' },
  { key: 'state', title: 'State' },
];
const LEASE_COLUMNS = [
  { key: 'kind', title: 'Kind' },
  { key: 'class', title: 'Class' },
  { key: 'state', title: 'State' },
  { key: 'holderPid', title: 'Holder', also: ['holderName'], show: (row) => processLabel(row.holderPid, row.holderName) },
  { key: 'depth', title: 'Depth' },
  { key: 'coverage', title: 'Coverage' },
  { key: 'transaction', title: 'Transaction' },
  { key: 'regionKind', title: 'Region', also: ['regionId'], show: (row) => regionLabel(row.regionKind, row.regionId) },
];
const SCOPE_COLUMNS = [
  { key: 'kind', title: 'Kind' },
  { key: 'state', title: 'State' },
  { key: 'ownerPid', title: 'Owner', also: ['ownerName'], show: (row) => processLabel(row.ownerPid, row.ownerName) },
  { key: 'positions', title: 'Positions' },
  { key: 'unsettled', title: 'Unsettled' },
  { key: 'cancelled', title: 'Cancelled' },
];
const LEDGER_LABELS = {
  leases: 'live leases',
  leasesCapacity: 'lease capacity',
  temporaryFootprints: 'temporary footprints',
  scopes: 'live structured operations',
  aggregatesCapacity: 'aggregate capacity',
  regions: 'live regions',
  offerChannels: 'offer channels',
  offers: 'restart offers',
};
// The kinds of region lifecycle.regions answers (ADR-018 K, ADR-019 J.9), in the order the page
// shows their groups, each with its heading and the sentences that say what such a region is and
// who may allocate into it, read and write it, and register and lend it.
const REGION_KINDS = [
  {
    kind: 'owned',
    title: 'Owned regions',
    note: 'An OwnedRegion is owned storage of this connection\'s task, which created it: the'
      + ' owner allocates into it (allocateDuring:), reads and writes its objects, registers subregions'
      + ' and ranges of them and lends them to structured children through an operation\'s'
      + ' plan; no other execution accesses it but under such a borrow. Shown as its owner'
      + ' inspects it.',
    empty: 'None kept: evaluate OwnedRegion create, or a doit whose last statement is an OwnedRegion.',
  },
  {
    kind: 'shared',
    title: 'Shared regions',
    note: 'A SharedRegion is a region of ordinary objects shared by every execution: whoever'
      + ' holds the SharedRegion may allocate into it (allocateDuring:), and every execution holding a'
      + ' reference to one of its objects may read and write its slots through the objects\' methods —'
      + ' each read and each write one shared access, linearizable on its own and atomic with others'
      + ' only inside Transaction atomic:, a slot taking only values that may be shared again — unless'
      + ' a borrow suspends the access. Only its manager, the process that created it, holds its'
      + ' control: it registers subregions and ranges of the region\'s objects and lends them, and it'
      + ' alone inspects the region\'s id, registrations and grants. A region this connection holds'
      + ' without managing it shows only what any holder may know.',
    empty: 'None kept: evaluate SharedRegion create, or a doit whose last statement is a SharedRegion'
      + ' (one another process created is kept too, as a holder sees it).',
  },
];

/** The kind of a lifecycle.regions record: its kind, owned for a record without one. */
function regionKind(region) {
  return typeof region?.kind === 'string' && region.kind !== '' ? region.kind : 'owned';
}

/** A record's value as text: nothing for null, yes/no for a Boolean, an Array's elements joined. */
export function formatValue(value) {
  if (value === null || value === undefined) {
    return '';
  }
  if (typeof value === 'boolean') {
    return value ? 'yes' : 'no';
  }
  if (Array.isArray(value)) {
    return value.map(formatValue).join(', ');
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}

/**
 * A lease's region as the Region column shows it (ADR-021 D.7): its domain's kind and its
 * diagnostic id — "shared 31", "process 12", "image" for region 0 —, nothing for shared storage,
 * which has no region.
 */
export function regionLabel(kind, id) {
  if (kind === null || kind === undefined || kind === '') {
    return '';
  }
  return id === null || id === undefined ? String(kind) : `${kind} ${id}`;
}

/** A process as a holder or owner: its pid and, when it has one, its name. */
export function processLabel(pid, name) {
  if (pid === null || pid === undefined) {
    return '';
  }
  return typeof name === 'string' && name !== '' ? `${pid} '${name}'` : String(pid);
}

/** The columns of a table over records: the known ones, then every other key in name order. */
export function columnsFor(records, known) {
  const taken = new Set(known.flatMap((column) => [column.key, ...(column.also ?? [])]));
  const extra = new Set();
  for (const record of records) {
    for (const key of Object.keys(record ?? {})) {
      if (!taken.has(key)) {
        extra.add(key);
      }
    }
  }
  return [...known, ...[...extra].sort().map((key) => ({ key, title: key, extra: true }))];
}

/** A tally { value: count } as text: "2 exclusive, 1 readOnly", by value. */
export function describeTally(tally) {
  const entries = Object.entries(tally ?? {}).filter(([, count]) => Number.isInteger(count) && count > 0);
  entries.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
  return entries.map(([value, count]) => `${count} ${value}`).join(', ');
}

/** "1 lease" or "2 leases". */
function counted(count, noun, plural = `${noun}s`) {
  return `${count} ${count === 1 ? noun : plural}`;
}

/**
 * A table over records with the columns of columnsFor; mark(tr, record) sets a row's data
 * attributes. Answers the table element; its tbody carries data-count. The processes tool
 * renders diag.attempts with it too (ADR-019 N: generically, like diag.grants).
 */
export function tableOf(records, known, className, mark) {
  const columns = columnsFor(records, known);
  const table = document.createElement('table');
  table.className = `mt-table ${className}`;
  const thead = document.createElement('thead');
  const headRow = document.createElement('tr');
  for (const column of columns) {
    const th = document.createElement('th');
    th.scope = 'col';
    th.className = `mt-table-head mt-table-${column.key}${column.extra ? ' mt-table-extra' : ''}`;
    th.textContent = column.title;
    th.dataset.key = column.key;
    if (column.extra) {
      th.title = 'A field this page does not know by name: shown as the image answered it';
    }
    headRow.append(th);
  }
  thead.append(headRow);
  const tbody = document.createElement('tbody');
  tbody.className = 'mt-table-rows';
  for (const record of records) {
    const tr = document.createElement('tr');
    for (const column of columns) {
      const td = document.createElement('td');
      td.className = `mt-table-cell mt-table-${column.key}${column.extra ? ' mt-table-extra' : ''}`;
      td.textContent = column.show ? column.show(record) : formatValue(record[column.key]);
      tr.append(td);
    }
    if (mark) {
      mark(tr, record);
    }
    tbody.append(tr);
  }
  tbody.dataset.count = String(records.length);
  table.append(thead, tbody);
  return table;
}

class MtRegions extends HTMLElement {
  #status = null;
  #autoBox = null;
  #timer = 0;
  #unsubscribe = [];
  #generation = 0;
  #selfName = null;
  #lifecycle = null;
  #diagnostics = null;
  #regionsCount = null;
  #regionsList = null;
  #regionsProblem = null;
  #leasesCount = null;
  #leasesHost = null;
  #scopesCount = null;
  #scopesHost = null;
  #ledger = null;
  #diagnosticsProblem = null;

  connectedCallback() {
    if (this.#status === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          if (this.#isShown()) {
            this.refresh();
          }
          this.#schedule();
        } else {
          this.#stopTimer();
        }
      }),
    );
    document.addEventListener('mt-view', this.#onView);
    if (!client.isConnected) {
      this.#setStatus('Connecting to the image…', 'busy');
    } else if (this.#isShown()) {
      this.refresh();
      this.#schedule();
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

  /** The name of this connection's own task, as the last refresh learnt it. */
  get selfName() {
    return this.#selfName;
  }

  /** The name of this session's evaluator actor, whose turns run its evaluations, or null (slice WS-E9.0). */
  get evaluatorName() {
    const evaluator = client.session?.evaluator;
    return typeof evaluator === 'string' ? evaluator : null;
  }

  /**
   * The regions of the last lifecycle.regions answer (newest first), as plain objects, each with
   * its kind (owned or shared).
   */
  get regions() {
    const regions = this.#lifecycle && Array.isArray(this.#lifecycle.regions) ? this.#lifecycle.regions : [];
    return regions.map((region) => ({ ...JSON.parse(JSON.stringify(region)), kind: regionKind(region) }));
  }

  /** The groups the lifecycle part shows, in their order: [{ kind, count, cards }]. */
  get regionGroups() {
    if (this.#regionsList === null) {
      return [];
    }
    return [...this.#regionsList.querySelectorAll('.mt-regions-group')].map((group) => ({
      kind: group.dataset.kind,
      count: Number(group.dataset.count),
      cards: [...group.querySelectorAll('.mt-region')].map((card) => ({ ...card.dataset })),
    }));
  }

  /** The lease records shown, as plain objects (self: held by this connection's task). */
  get leases() {
    return this.#records('leases').map((row) => ({ ...row, self: this.#isSelf(row.holderName) }));
  }

  /** The structured operations shown, as plain objects (self: owned by this connection's task). */
  get scopes() {
    return this.#records('scopes').map((row) => ({ ...row, self: this.#isSelf(row.ownerName) }));
  }

  /** The totals of the last diag.grants answer's leases (everything but the records). */
  get leaseTotals() {
    return this.#totals('leases');
  }

  /** The totals of the last diag.grants answer's structured operations. */
  get scopeTotals() {
    return this.#totals('scopes');
  }

  /** The ledger counts of the last diag.grants answer. */
  get ledger() {
    const ledger = this.#diagnostics && typeof this.#diagnostics.ledger === 'object' ? this.#diagnostics.ledger : null;
    return ledger === null ? null : { ...ledger };
  }

  /** Asks the image for lifecycle.self, lifecycle.regions and diag.grants and shows the answers. */
  async refresh() {
    const generation = ++this.#generation;
    this.#setStatus('Refreshing', 'busy');
    try {
      const failed = (error) => ({ error });
      const evaluating = client.evaluating;
      const [self, lifecycle, diagnostics] = await Promise.all([
        client.request('lifecycle.self').catch(failed),
        evaluating ? Promise.resolve(null) : client.request('lifecycle.regions').catch(failed),
        client.request('diag.grants').catch(failed),
      ]);
      if (generation !== this.#generation) {
        return;
      }
      this.#selfName = self && !self.error && typeof self.name === 'string' ? self.name : null;
      if (lifecycle === null) {
        this.#regionsProblem.textContent = client.waiting === null
          ? 'An evaluation of this session runs: its kept regions belong to the evaluating process, so this part shows them again once the evaluation has answered.'
          : 'An evaluation of this session waits at its error in the Workspace: its kept regions belong to the evaluating process, so this part shows them again once it has gone on to its end.';
        this.#regionsProblem.hidden = false;
      } else {
        this.#renderLifecycle(lifecycle);
      }
      this.#renderDiagnostics(diagnostics);
      const failures = [self, lifecycle, diagnostics].filter((answer) => answer && answer.error);
      if (failures.length === 0) {
        this.#setStatus(`Refreshed ${new Date().toLocaleTimeString()}`, 'idle');
      } else {
        const error = failures[0].error;
        const tag = error && error.tag ? ` [${error.tag}]` : '';
        this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
      }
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
    if (event.detail === 'regions') {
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

  #isSelf(name) {
    return (this.#selfName !== null && name === this.#selfName)
      || (this.evaluatorName !== null && name === this.evaluatorName);
  }

  #part(name) {
    const part = this.#diagnostics && !this.#diagnostics.error ? this.#diagnostics[name] : null;
    return part && typeof part === 'object' ? part : null;
  }

  #records(name) {
    const part = this.#part(name);
    return part && Array.isArray(part.records) ? part.records.map((row) => ({ ...row })) : [];
  }

  #totals(name) {
    const part = this.#part(name);
    if (part === null) {
      return null;
    }
    const { records, ...totals } = part;
    return JSON.parse(JSON.stringify(totals));
  }

  #renderLifecycle(lifecycle) {
    this.#lifecycle = lifecycle && !lifecycle.error ? lifecycle : null;
    this.#regionsList.replaceChildren();
    if (lifecycle && lifecycle.error) {
      this.#regionsCount.textContent = '';
      this.#regionsProblem.textContent = `lifecycle.regions: ${lifecycle.error.message || lifecycle.error}`;
      this.#regionsProblem.hidden = false;
      this.#regionsList.dataset.count = '0';
      return;
    }
    this.#regionsProblem.hidden = true;
    const regions = this.#lifecycle && Array.isArray(this.#lifecycle.regions) ? this.#lifecycle.regions : [];
    const limit = this.#lifecycle && Number.isInteger(this.#lifecycle.limit) ? this.#lifecycle.limit : null;
    // One group per kind: the owned and the shared regions always (their sentences say what each
    // kind is), then any kind a later image answers, each in the answer's order (newest first).
    const kinds = REGION_KINDS.map((known) => known.kind);
    for (const region of regions) {
      if (!kinds.includes(regionKind(region))) {
        kinds.push(regionKind(region));
      }
    }
    const tally = kinds
      .map((kind) => [kind, regions.filter((region) => regionKind(region) === kind).length])
      .filter(([, count]) => count > 0)
      .map(([kind, count]) => `${count} ${kind}`);
    this.#regionsCount.textContent = regions.length === 0
      ? 'No region kept yet. Evaluate an expression whose value is an OwnedRegion or a SharedRegion in the Workspace (for example OwnedRegion create or SharedRegion create) to keep it here.'
      : `${counted(regions.length, 'region')} kept${limit === null ? '' : ` (at most ${limit} of both kinds together; a reload keeps them, its session's evaluator holding them)`}, the newest first: ${tally.join(', ')}.`;
    for (const kind of kinds) {
      this.#regionsList.append(this.#regionGroup(kind, regions.filter((region) => regionKind(region) === kind)));
    }
    this.#regionsList.dataset.count = String(regions.length);
  }

  #regionGroup(kind, regions) {
    const known = REGION_KINDS.find((each) => each.kind === kind);
    const group = document.createElement('div');
    group.className = 'mt-regions-group';
    group.dataset.kind = kind;
    group.dataset.count = String(regions.length);
    const heading = document.createElement('h4');
    heading.className = 'mt-processes-subheading mt-regions-group-heading';
    heading.textContent = known ? known.title : `Regions of kind ${kind}`;
    group.append(heading);
    if (known) {
      group.append(this.#note('mt-regions-group-note', known.note));
    }
    if (regions.length === 0) {
      group.append(this.#note('mt-regions-group-count', known ? known.empty : 'None kept.'));
      return group;
    }
    const cards = document.createElement('div');
    cards.className = 'mt-regions-cards';
    cards.dataset.kind = kind;
    for (const region of regions) {
      cards.append(this.#regionCard(region));
    }
    group.append(cards);
    return group;
  }

  #regionCard(region) {
    const kind = regionKind(region);
    const card = document.createElement('article');
    card.className = 'mt-region';
    card.dataset.kind = kind;
    card.dataset.regionId = String(region.id ?? '');
    card.dataset.sealed = String(region.sealed === true);
    const heading = document.createElement('h5');
    heading.className = 'mt-region-heading';
    const summary = document.createElement('p');
    summary.className = 'mt-processes-note mt-region-summary';
    const registrations = Array.isArray(region.registrations) ? region.registrations : [];
    const grants = Array.isArray(region.grants) ? region.grants : [];
    const lent = grants.length === 0 ? 'nothing lent now' : `${counted(grants.length, 'grant')} lent now`;
    if (kind === 'shared') {
      card.dataset.managed = String(region.managed === true);
      if (region.managed !== true) {
        heading.textContent = 'Shared region, managed elsewhere';
        summary.textContent = 'held, not managed by this connection\'s task — another process created it, and its id,'
          + ' registrations and grants are its manager\'s to inspect; like any holder, this connection may allocate into'
          + ' it and read and write its objects.';
        card.append(heading, summary);
        return card;
      }
      heading.textContent = `Shared region ${region.id ?? '?'}`;
      summary.textContent = [
        'managed by this connection\'s task',
        region.sealed ? 'sealed' : 'never sealed',
        counted(registrations.length, 'registration'),
        lent,
      ].join(' · ');
    } else {
      card.dataset.owner = String(region.owner !== false);
      heading.textContent = `${kind === 'owned' ? 'Owned region' : `Region (${kind})`} ${region.id ?? '?'}`;
      if (region.owner === false) {
        summary.textContent = `${region.sealed ? 'sealed' : 'unsealed'} · belongs to another domain now (a transfer): its registrations and grants are its owner's to inspect.`;
        card.append(heading, summary);
        return card;
      }
      summary.textContent = [
        region.sealed ? 'sealed by a transfer unit' : 'unsealed',
        counted(registrations.length, 'registration'),
        lent,
      ].join(' · ');
    }
    card.append(heading, summary);
    if (registrations.length > 0) {
      card.append(tableOf(registrations, REGISTRATION_COLUMNS, 'mt-regions-table mt-registrations', (tr, row) => {
        tr.dataset.kind = String(row.kind ?? '');
        tr.dataset.valid = String(row.valid === true);
      }));
    }
    if (grants.length > 0) {
      card.append(tableOf(grants, GRANT_COLUMNS, 'mt-regions-table mt-grants', (tr, row) => {
        tr.dataset.mode = String(row.mode ?? '');
        tr.dataset.holderPid = String(row.holderPid ?? '');
        tr.dataset.state = String(row.state ?? '');
      }));
    }
    return card;
  }

  #renderDiagnostics(diagnostics) {
    this.#diagnostics = diagnostics && !diagnostics.error ? diagnostics : null;
    if (diagnostics && diagnostics.error) {
      this.#diagnosticsProblem.textContent = `diag.grants: ${diagnostics.error.message || diagnostics.error}`;
      this.#diagnosticsProblem.hidden = false;
    } else {
      this.#diagnosticsProblem.hidden = true;
    }

    const leases = this.#part('leases') ?? {};
    const leaseRecords = this.#records('leases');
    const leaseTotal = Number.isInteger(leases.total) ? leases.total : leaseRecords.length;
    const leaseNotes = [counted(leaseTotal, 'live lease')];
    if (leaseTotal > 0) {
      const kinds = describeTally(leases.byKind);
      const classes = describeTally(leases.byClass);
      if (kinds) {
        leaseNotes[0] += `: ${kinds}`;
      }
      if (classes) {
        leaseNotes.push(`grant class ${classes}`);
      }
      if (Number.isInteger(leases.maxDepth)) {
        leaseNotes.push(`the deepest at depth ${leases.maxDepth} of its lease tree`);
      }
      const ranges = leases.byCoverage && Number.isInteger(leases.byCoverage.range) ? leases.byCoverage.range : 0;
      if (ranges > 0) {
        leaseNotes.push(`${ranges} over ranges`);
      }
    }
    if (leaseTotal > leaseRecords.length) {
      leaseNotes.push(`showing ${leaseRecords.length}, the active ones first`);
    }
    this.#leasesCount.textContent = `${leaseNotes.join('; ')}.`;
    this.#leasesHost.replaceChildren(leaseRecords.length === 0
      ? this.#empty('No lease is live: nothing is lent or allocated under a lease now.')
      : tableOf(leaseRecords, LEASE_COLUMNS, 'mt-leases-table', (tr, row) => {
        tr.dataset.kind = String(row.kind ?? '');
        tr.dataset.state = String(row.state ?? '');
        tr.dataset.holderPid = String(row.holderPid ?? '');
        tr.dataset.holderName = String(row.holderName ?? '');
        tr.dataset.self = String(this.#isSelf(row.holderName));
        if (tr.dataset.self === 'true') {
          tr.title = 'Held by this connection';
        }
      }));

    const scopes = this.#part('scopes') ?? {};
    const scopeRecords = this.#records('scopes');
    const scopeTotal = Number.isInteger(scopes.total) ? scopes.total : scopeRecords.length;
    const scopeNotes = [counted(scopeTotal, 'live structured operation')];
    if (scopeTotal > 0) {
      const kinds = describeTally(scopes.byKind);
      if (kinds) {
        scopeNotes[0] += `: ${kinds}`;
      }
      if (Number.isInteger(scopes.unsettled)) {
        scopeNotes.push(`${counted(scopes.unsettled, 'member')} not settled yet`);
      }
    }
    if (scopeTotal > scopeRecords.length) {
      scopeNotes.push(`showing ${scopeRecords.length}, the open ones first`);
    }
    this.#scopesCount.textContent = `${scopeNotes.join('; ')}.`;
    this.#scopesHost.replaceChildren(scopeRecords.length === 0
      ? this.#empty('No task scope, parallel collection or reduction is live.')
      : tableOf(scopeRecords, SCOPE_COLUMNS, 'mt-scopes-table', (tr, row) => {
        tr.dataset.kind = String(row.kind ?? '');
        tr.dataset.state = String(row.state ?? '');
        tr.dataset.ownerPid = String(row.ownerPid ?? '');
        tr.dataset.ownerName = String(row.ownerName ?? '');
        tr.dataset.unsettled = String(row.unsettled ?? '');
        tr.dataset.self = String(this.#isSelf(row.ownerName));
        if (tr.dataset.self === 'true') {
          tr.title = 'Owned by this connection';
        }
      }));

    // The known counts in their order, then any count a later runtime adds, under its key.
    const ledger = this.ledger ?? {};
    const known = Object.keys(LEDGER_LABELS).filter((key) => key in ledger);
    const others = Object.keys(ledger).filter((key) => !(key in LEDGER_LABELS)).sort();
    this.#ledger.replaceChildren();
    for (const key of [...known, ...others]) {
      const dt = document.createElement('dt');
      dt.textContent = LEDGER_LABELS[key] ?? key;
      const dd = document.createElement('dd');
      dd.textContent = formatValue(ledger[key]);
      dd.dataset.key = key;
      this.#ledger.append(dt, dd);
    }
  }

  #empty(text) {
    const p = document.createElement('p');
    p.className = 'mt-processes-note mt-regions-empty';
    p.textContent = text;
    return p;
  }

  #setStatus(text, kind) {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
  }

  #section(kind, title, operations, note) {
    const section = document.createElement('section');
    section.className = 'mt-processes-section mt-regions-section';
    section.dataset.kind = kind;
    const heading = document.createElement('h3');
    heading.className = 'mt-processes-heading';
    heading.textContent = title;
    const badge = document.createElement('span');
    badge.className = 'mt-kind';
    badge.dataset.kind = kind;
    badge.textContent = kind;
    badge.title = kind === 'lifecycle'
      ? `Ordinary authority state this connection's task holds: ${operations}`
      : `Implementation observations outside the logical lifecycle APIs: ${operations}`;
    heading.append(' ', badge);
    const paragraph = document.createElement('p');
    paragraph.className = 'mt-processes-note';
    paragraph.textContent = note;
    section.append(heading, paragraph);
    return section;
  }

  #line(className) {
    const p = document.createElement('p');
    p.className = `mt-processes-note ${className}`;
    return p;
  }

  #note(className, text) {
    const p = this.#line(className);
    p.textContent = text;
    return p;
  }

  #build() {
    this.classList.add('mt-tool', 'mt-regions');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    const refreshButton = document.createElement('button');
    refreshButton.type = 'button';
    refreshButton.className = 'mt-button';
    refreshButton.textContent = 'Refresh';
    refreshButton.title = 'Ask the image for this connection\'s regions and the image\'s leases and structured operations now';
    refreshButton.addEventListener('click', () => this.refresh());
    const autoLabel = document.createElement('label');
    autoLabel.className = 'mt-check';
    autoLabel.title = 'Ask again every second while this view is shown';
    this.#autoBox = document.createElement('input');
    this.#autoBox.type = 'checkbox';
    this.#autoBox.addEventListener('change', () => this.#schedule());
    autoLabel.append(this.#autoBox, document.createTextNode(' Auto-refresh every second'));
    bar.append(refreshButton, autoLabel);

    const body = document.createElement('div');
    body.className = 'mt-processes-body mt-regions-body';

    const regionsSection = this.#section('lifecycle', 'This connection\'s regions', 'lifecycle.regions',
      'Ordinary authority state: the regions this connection\'s evaluations answered, kept by its session — the owned regions as their owner inspects them, the shared regions as their manager, or any holder, may — with their registrations (subregions and ranges) and the ordinary grants lent from them now, reported without claiming that an access is available; a transaction in progress is never shown here. A grant lives while the operation lending it runs, which is the lending tab\'s own evaluation: watch it from another tab, under Leases.');
    this.#regionsCount = this.#line('mt-regions-count');
    this.#regionsList = document.createElement('div');
    this.#regionsList.className = 'mt-regions-list';
    this.#regionsList.dataset.count = '0';
    this.#regionsProblem = this.#line('mt-regions-problem');
    this.#regionsProblem.hidden = true;
    regionsSection.append(this.#regionsCount, this.#regionsList, this.#regionsProblem);

    const leasesSection = this.#section('diagnostics', 'Leases', 'diag.grants',
      'Diagnostics: what RuntimeDiagnostics leases answers for the whole image — every live lease, borrowed or allocating, with its grant class, state, holder, depth in its lease tree and coverage; counts and pids, never contents. A lease over a shared region\'s subregion or range is listed among the rest; every lease names the region it covers by its domain\'s kind and its diagnostic id (Region: shared, process, actor, image …, with the id the lifecycle part shows; never an address). A grant a plan makes inside a transaction is of the class transactionLocal, with the age of its transaction: it is shown only here and in Provisional attempts, never under lifecycle.');
    leasesSection.classList.add('mt-leases');
    this.#leasesCount = this.#line('mt-leases-count');
    this.#leasesHost = document.createElement('div');
    this.#leasesHost.className = 'mt-regions-host';
    leasesSection.append(this.#leasesCount, this.#leasesHost);

    const scopesSection = this.#section('diagnostics', 'Structured operations', 'diag.grants',
      'Diagnostics: what RuntimeDiagnostics scopes answers — the live task scopes, parallel collections and reductions by kind and state, with their owners and the members not settled yet.');
    scopesSection.classList.add('mt-scopes');
    this.#scopesCount = this.#line('mt-scopes-count');
    this.#scopesHost = document.createElement('div');
    this.#scopesHost.className = 'mt-regions-host';
    scopesSection.append(this.#scopesCount, this.#scopesHost);

    const ledgerSection = this.#section('diagnostics', 'Counts', 'diag.grants',
      'The ledger\'s counts of regions, leases, structured operations and temporary footprints, with the capacities that bound them (RuntimeDiagnostics ledgerCounts).');
    this.#ledger = document.createElement('dl');
    this.#ledger.className = 'mt-processes-ledger mt-regions-ledger';
    this.#diagnosticsProblem = this.#line('mt-regions-problem');
    this.#diagnosticsProblem.hidden = true;
    ledgerSection.append(this.#ledger, this.#diagnosticsProblem);

    body.append(regionsSection, leasesSection, scopesSection, ledgerSection);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-processes-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(bar, body, this.#status);
  }
}

customElements.define('mt-regions', MtRegions);
