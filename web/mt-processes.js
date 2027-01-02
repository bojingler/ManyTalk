// <mt-processes>: the processes tool (ADR-008, ADR-011 H.10, ADR-017 J, ADR-019 N;
// docs/understand/architecture/web-protocol.md). Two kinds of facts, labelled as such in the page:
//   lifecycle.self   {}  → { name, priority }            the session's own task: logical lifecycle
//                                                        state it holds authority for (§8.11.7)
//   diag.processes   {}  → { processes: [{ pid, name, band, pool, state, waitKind, steps,
//                                          inTransaction, workers, workerParts, localWords,
//                                          localFreezes }],
//                            ledger: { children, childrenCapacity, ... } }
//   diag.attempts    {}  → { total, byState, retries, families, members, byMember,
//                             attempts: [{ pid, name, retries, state, waitKind, reads, redo,
//                             undo, grants, layers, parent, position, mode, member, outcome,
//                             reexecutions, family, depth }] } — family { owner, positions,
//                             frontier, succeeded, failed, cancelled, invalidations,
//                             reexecutions, window, unstarted, doomed, members } on a parent's
//                             record, the records in the order of their tree
//   diag.actors      {}  → { total, terminated, reclaimed, capacity, actors: [{ name, state,
//                             activeTurn, queued, capacity, pendingSenders, turns, failures,
//                             referenceHash }] }
//   diag.waitChains  {}  → { total, cycles, chains: [{ cycle, edges: [{ pid, actor, waitKind,
//                             request, target, targetPid, known }] }] }
//   diag.collections {}  → { count, totalMillis, maxMillis, lastLiveWords, lastRootsVisited,
//                             byThreshold, byRequest, byIdle, bySave, byBackstop,
//                             byLocalSpaceFull, byLayoutChange, pausesBelow1Ms, pauses1To10Ms,
//                             pauses10To50Ms, pauses50To100Ms, pausesFrom100Ms }
//                             (the collector's counters, ADR-021 D.7, E.1: counts only; the
//                             triggers and the pause buckets since slice WS-E11, ADR-032 E)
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
// <mt-regions> (whose helpers this module imports): a field a later runtime appends gets a column
// of its own. The processes table marks a process that runs a transaction (inTransaction); no
// lifecycle operation shows an attempt.
// Families (ADR-020 N.2, §20.12.1; slice WS-E7.1): the members of a parallel collection or
// reduction inside a transaction are listed as a tree under their parent's attempt — the
// parent's row, then a row with its family's counts (positions, frontier, the established
// successes, failures and cancellations, invalidations and re-executions, the window, the
// positions not started), then its members indented one level per family, each marked head or
// candidate with its state, a complete member's candidate outcome marked provisional (it is
// established in logical order, and then the member leaves the list). The transaction-local
// grants a process holds are a column of their own, under this section's diagnostics badge:
// lifecycle shows neither a member nor such a grant (§4.16.7).
// The Actors section lists the actors that exist (counts and pids, never contents) — a terminated
// actor's record is reclaimed once nothing refers to it, and the totals line counts the
// reclaimed ones (ADR-017, M4 slice 0) — and the known wait chains, a waiting shared-storage
// access among them (waitKind access: a known edge to a holder of a grant that suspends it, or to
// the access queued ahead of it; ADR-019 I.4, §31); a chain that returns to a process or actor
// already on it is a cycle — a logical deadlock the runtime names but does not resolve (§15.9.1)
// — and is highlighted, together with the rows of the actors, processes and attempts on it.
// "Stop server…" asks the listener actor to stop (server.stop, after a confirmation): every
// connection closes, this one included, and manytalk serve exits. "Cancel…" on another
// connection's row asks the listener actor to cancel that connection's task (server.cancelConnection
// { pid }, after a confirmation; ADR-021 D.5, slice WS-E8.4): its evaluation ends with the
// cancellation and its tab reconnects — a control of the server over its own connection tasks, not
// a debugger: nothing of that process is shown or read. This connection's own row has no such
// button (the image refuses it, ownConnection). The Collections section shows the collector's
// counters (diag.collections) under the diagnostics badge.
// Durable sessions (the owner's decision D42, slice WS-E9.0): a tab's session is two processes —
// its front process, the task named "session <n>" that serves the socket and every tool, and its
// evaluator actor "session <n> evaluations", whose turns run the evaluations and hold the
// inspector's objects. server.evaluations {} → { evaluations: [{ pid, session, evaluator, own }] }
// names the turns the sessions' evaluators run now; the row of each, this tab's own included,
// gets "Cancel…" in the Server control column: after a confirmation, server.cancelEvaluation
// { pid } cancels that evaluation alone — the session, its tab, its other tools and its
// inspector's other objects go on, and that tab's workspace says the evaluation was cancelled —,
// through the session that started it (another tab's through the listener actor). The rows of
// another session's front process keep their "Cancel…" (server.cancelConnection), which ends that
// session, as a connection task's row does.
// MCP workspaces (ADR-035 C.4; slice WS-MC1a): an agent's workspace is a durable session too, its
// front process named "session <n> mcp <name>" and its evaluator "session <n> evaluations"; the
// row calls it Claude, workspace <n>, with the name that the agent gave it, and an evaluation of such a session says
// so. A workspace is the MCP endpoint's, not a connection of the listener: its row has no
// server.cancelConnection, while its evaluation's row keeps Cancel… (server.cancelEvaluation).
// The view refreshes on demand ("Refresh") and, when the checkbox is on, every second while the
// view is shown and the connection is up. The row of this connection's own task (the name
// lifecycle.self answers) is marked, so two tabs show each other as "session <n>" rows.
// Processes in the state "terminal" (a host's settled process stays in its slot for the host to
// read; a settled child, a connection's task included, is forgotten, ADR-011 A.2) are hidden
// unless "Show ended processes" is on; they stay in the table's DOM, so `processes` reports them.
// The pool column names the pool a process is eligible for (§6.6: "default", or "secondary" when
// the image runs with `--secondary-pool N`; a logical association, never a worker).
// The 0.1.x cuts and the Workers column (ADR-022 J row 9 and L.5 as amended by the owner's
// decision D43; slice WS-E9.2):
//   diag.workers     {}  → { executor, total, busy, attempts, spinning, sleeping, pools: [{ pool,
//                             workers, busy, attempts, spinning, sleeping }] }   counts only
//   lifecycle.actors {}  → { kept, limit, actors: [{ ref, name, role, state, turn, control,
//                             closable, reason }] }
//   lifecycle.closeActor { ref } → { ref, state }
// diag.processes' rows carry `workers` — the workers active for the process: the one running it,
// those running its speculative attempts, those running the members of its structured operations —
// and `workerParts { running, attempts, members }`; the Workers column shows the number (its title
// the parts), the line above the table the busy workers of the total, and a process another worker
// runs is listed with its name and steps. "This session's actors" (badge lifecycle) lists the
// session's evaluator, the listener and the actors its evaluations answered, each one row with the
// pid of its current turn, and Close… (lifecycle.closeActor, after a confirmation) where the
// session may close it (§15.7: its spawning process or the actor itself, ADR-017 E.2).
// Restricted Level 0 (ADR-022 N.1, N.3; slice WS-E9.2):
//   diag.levelZero   {}  → { mode, candidates, attempts, accepted, dropped, droppedByGuard,
//                             droppedByException, droppedByEpoch, droppedByCancellation,
//                             droppedByPressure, helped, waited, rewinds, suppressed,
//                             liveAttempts }                      the session's mode and counts
// diag.attempts lists the live speculative attempts of restricted Level 0 beside the transactions
// (`kind: 'level0'`, `class`, `selector`, `slot`; a transaction's record has no kind) and counts
// them apart (`level0`, `level0ByState`; `byState` counts the transactions). While the session
// runs restricted Level 0 (`manytalk serve --level0`: the mode `restricted`) — or since slice
// WS-K12 broader Level 0 (`--level0=broad`: the mode `broad`, ADR-028 A.2, O.4) — Provisional attempts
// carries the badge *Level 0* beside *diagnostics* and a line of the session's counts; each
// attempt's row is marked Level 0 in the Kind column with its method (`Class>>selector`) and its
// slot — counts and names, never a value: implementation observations outside the refinement
// guarantee (§21.6), never used for decisions.
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): classes live in
// style.css under .mt-processes-*, .mt-attempts-* and .mt-table*. No method of this class carries
// a DOM method name (append, remove, ...): see mt-transcript.js for why.

import { client } from './app.js';
import { describeTally, formatValue, processLabel, tableOf } from './mt-regions.js';

// The name of an MCP workspace's front process (ToolSession class >> processNameFor:role:name:).
const MCP_SESSION = /^session (\d+) mcp (.+)$/;
/** What an agent's workspace is called, here as in the other views (mt-changes.js's originLabel). */
const workspaceLabel = (number) => `Claude, workspace ${number}`;

const COLUMNS = [
  ['pid', 'Pid'],
  ['name', 'Name'],
  ['band', 'Band'],
  ['pool', 'Pool'],
  ['state', 'State'],
  ['waitKind', 'Wait'],
  ['steps', 'Steps'],
  ['workers', 'Workers'],
  ['inTransaction', 'Transaction'],
  ['localWords', 'Local words'],
  ['localFreezes', 'Local freezes'],
];
// The columns of "This session's actors" (lifecycle.actors; slice WS-E9.2).
const SESSION_ACTOR_COLUMNS = [
  ['name', 'Name'],
  ['role', 'Role'],
  ['state', 'State'],
  ['turn', 'Current turn'],
];
// What each role of lifecycle.actors is, as the Role column words it.
const ACTOR_ROLES = {
  evaluator: 'this session\'s evaluator',
  listener: 'the server\'s listener',
  sourcesWriter: 'the sources writer',
  kept: 'answered by an evaluation',
};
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
  // A transaction, or a speculative attempt of restricted Level 0 with its method and slot
  // (ADR-022 N.1; slice WS-E9.2), the row's badge added by #markLevelZero.
  { key: 'kind', title: 'Kind', also: ['class', 'selector', 'slot'], show: (row) => describeAttemptKind(row) },
  {
    key: 'member',
    title: 'Member',
    also: ['parent', 'position', 'mode', 'outcome', 'reexecutions', 'family', 'depth'],
    show: (row) => describeMember(row),
  },
  { key: 'state', title: 'State' },
  { key: 'waitKind', title: 'Wait' },
  { key: 'retries', title: 'Retries' },
  { key: 'reads', title: 'Read set' },
  { key: 'redo', title: 'Redo buffer' },
  { key: 'undo', title: 'Undo log' },
  { key: 'layers', title: 'Layers' },
  { key: 'grants', title: 'Local grants' },
];
// The states of a family member (ADR-020 N.1) as the Member column words them.
const MEMBER_STATES = {
  running: 'running',
  complete: 'complete',
  awaitingTurn: 'awaiting its turn',
  reexecuting: 're-executing',
  abandoning: 'abandoning (transaction doomed)',
};
// The collector's counters of diag.collections (ADR-021 E.1, D.7) as the Collections section
// words them; a key a later runtime adds is listed under its own name.
const COLLECTION_LABELS = {
  count: 'collections',
  totalMillis: 'total pause (ms)',
  maxMillis: 'longest pause (ms)',
  lastLiveWords: 'live words after the last',
  lastRootsVisited: 'root slots the last visited',
  // Slice WS-E11 (ADR-032 E, E.10): what asked for them and their pauses, each summing to the
  // collections; the System view groups them.
  byThreshold: 'by the threshold',
  byRequest: 'requested',
  byIdle: 'by the idle trigger',
  bySave: 'by a save',
  byBackstop: 'by the memory backstop',
  byLocalSpaceFull: 'by the young space\'s space 3 full',
  byLayoutChange: 'by a change of a class\'s variables',
  pausesBelow1Ms: 'pauses below 1 ms',
  pauses1To10Ms: 'pauses of 1 to 10 ms',
  pauses10To50Ms: 'pauses of 10 to 50 ms',
  pauses50To100Ms: 'pauses of 50 to 100 ms',
  pausesFrom100Ms: 'pauses of 100 ms and more',
};
// The counts of diag.levelZero (ADR-022 N.1) as the Level 0 line words them, in the record's
// order: [key, singular, plural]; the drops by cause follow the drops, the non-zero ones only.
const LEVEL0_COUNTS = [
  ['candidates', 'candidate send', 'candidate sends'],
  ['attempts', 'attempt issued', 'attempts issued'],
  ['accepted', 'accepted', 'accepted'],
  ['dropped', 'dropped', 'dropped'],
  ['helped', 'observation helped', 'observations helped'],
  ['waited', 'observation waited', 'observations waited'],
  ['rewinds', 'rewind', 'rewinds'],
  ['suppressed', 'suppressed by the predictor', 'suppressed by the predictor'],
  ['liveAttempts', 'live', 'live'],
];
const LEVEL0_DROP_CAUSES = [
  ['droppedByGuard', 'by a guard'],
  ['droppedByException', 'by an exception'],
  ['droppedByEpoch', 'by a code change'],
  ['droppedByCancellation', 'by a cancellation'],
  ['droppedByPressure', 'by resource pressure'],
];
const IN_TRANSACTION_TEXT = 'attempt';
const AUTO_REFRESH_MS = 1000;

/** "1 transaction" or "2 transactions". */
function counted(count, noun, plural = `${noun}s`) {
  return `${count} ${count === 1 ? noun : plural}`;
}

/** Whether a diag.attempts record is a speculative attempt of restricted Level 0 (ADR-022 N.1). */
export function isLevelZeroAttempt(row) {
  return Boolean(row) && row.kind === 'level0';
}

/**
 * A diag.attempts record's Kind column (ADR-022 N.1; slice WS-E9.2): "transaction" for a
 * transaction's record (it has no kind), and for a speculative attempt of restricted Level 0 its
 * method — `Class>>selector`, the class side as "Foo class" — and the slot of its owner's table.
 */
export function describeAttemptKind(row) {
  if (!isLevelZeroAttempt(row)) {
    return typeof row?.kind === 'string' && row.kind !== '' ? row.kind : 'transaction';
  }
  const method = `${typeof row.class === 'string' ? row.class : '?'}>>${typeof row.selector === 'string' ? row.selector : '?'}`;
  return Number.isInteger(row.slot) ? `${method}, slot ${row.slot}` : method;
}

/**
 * The Level 0 line's opening for each form of the flag (ADR-022 A.1, ADR-028 A.2): the mode
 * diag.levelZero answers and how the line names it. Since slice WS-K12 (ADR-028 O.4) the line shows
 * under `serve --level0=broad` too, whose mode is `broad`.
 */
const LEVEL0_FORMS = {
  restricted: 'Restricted Level 0 (serve --level0)',
  broad: 'Broader Level 0 (serve --level0=broad)',
};

/**
 * diag.levelZero's record as the Level 0 line says it (ADR-022 N.1, N.3; slice WS-E9.2): the
 * session's counts in the record's order, the drops by their non-zero causes, after the form's
 * name. Empty unless the mode is a form of Level 0 — restricted, or since slice WS-K12 broad.
 */
export function describeLevelZero(record) {
  const form = record && Object.hasOwn(LEVEL0_FORMS, record.mode) ? LEVEL0_FORMS[record.mode] : null;
  if (form === null) {
    return '';
  }
  const number = (key) => (Number.isInteger(record[key]) ? record[key] : 0);
  const parts = LEVEL0_COUNTS.map(([key, one, many]) => {
    let text = counted(number(key), one, many);
    if (key === 'dropped') {
      const causes = LEVEL0_DROP_CAUSES.filter(([cause]) => number(cause) > 0)
        .map(([cause, words]) => `${number(cause)} ${words}`);
      if (causes.length > 0) {
        text += ` (${causes.join(', ')})`;
      }
    }
    return text;
  });
  return `${form}: ${parts.join(', ')} — the session's counts, implementation observations outside the refinement guarantee.`;
}

/**
 * A diag.attempts record's member part as the Member column shows it (ADR-020 N.1, N.2): its
 * position as C<i>, its state and, for a complete member, its candidate outcome, its
 * re-executions, and its parent when that is not listed above it — its mode (head or candidate)
 * and the "provisional" mark of a candidate outcome (§20.12.1) are badges of their own. Empty for
 * an outer attempt.
 */
export function describeMember(row) {
  if (!row || typeof row.member !== 'string') {
    return '';
  }
  const parts = [];
  if (Number.isInteger(row.position)) {
    parts.push(`C${row.position}`);
  }
  let state = MEMBER_STATES[row.member] ?? row.member;
  if (row.member === 'complete') {
    state = typeof row.outcome === 'string' ? `complete: ${row.outcome}` : 'complete, being established';
  }
  parts.push(state);
  if (Number.isInteger(row.reexecutions) && row.reexecutions > 0) {
    parts.push(`re-executed ${counted(row.reexecutions, 'time')}`);
  }
  if (row.depth === 0 && Number.isInteger(row.parent)) {
    parts.push(`member of process ${row.parent}`);
  }
  return parts.join(' · ');
}

/**
 * A family entry of diag.attempts as a sentence (ADR-020 N.1): its positions and frontier, the
 * outcomes established so far, the invalidations and re-executions, the window and the positions
 * not started.
 */
export function describeFamily(family) {
  const number = (key) => (Number.isInteger(family?.[key]) ? family[key] : 0);
  const established = `${number('succeeded')} succeeded, ${number('failed')} failed, ${number('cancelled')} cancelled`;
  const window = number('window') === 0
    ? 'window 0: one member after another'
    : `window ${number('window')}: candidates may run ahead of the frontier`;
  const parts = [
    `Family of ${counted(number('positions'), 'position')}, ${number('frontier')} established in logical order (${established})`,
    `${counted(number('invalidations'), 'invalidation')}, ${counted(number('reexecutions'), 're-execution')}`,
    window,
    `${number('unstarted')} not started`,
  ];
  if (family?.doomed === true) {
    parts.push('the transaction is doomed: it retries');
  }
  return `${parts.join(' · ')}.`;
}

/**
 * The line above the processes table (the owner's decision D43; slice WS-E9.2): diag.workers'
 * busy workers of the total, with those running speculative attempts, the idle ones and the
 * pools — counts only, never which worker runs what.
 */
export function describeWorkers(workers) {
  if (!workers || typeof workers !== 'object' || !Number.isInteger(workers.total)) {
    return 'Workers: not available.';
  }
  const number = (key) => (Number.isInteger(workers[key]) ? workers[key] : 0);
  const executor = workers.executor === 'parallel' ? 'the parallel executor' : 'the reference executor';
  const parts = [`Workers: ${number('busy')} of ${workers.total} busy`];
  if (number('attempts') > 0) {
    parts[0] += ` (${counted(number('attempts'), 'running a speculative attempt', 'running speculative attempts')})`;
  }
  parts.push(`${number('spinning')} polling for work, ${number('sleeping')} asleep`);
  const pools = Array.isArray(workers.pools) ? workers.pools : [];
  const described = pools.map((pool) => `${pool.pool ?? 'a'} pool ${counted(Number.isInteger(pool.workers) ? pool.workers : 0, 'worker')}, ${Number.isInteger(pool.busy) ? pool.busy : 0} busy`);
  parts.push(`${executor}${described.length > 0 ? `: ${described.join('; ')}` : ''}`);
  return `${parts.join(' · ')}.`;
}

/**
 * A Workers cell's title (slice WS-E9.2; ADR-022 L.5 as amended by D43): who the workers active
 * for a process are — the one running it, those running its speculative attempts, those running
 * the members of its structured operations.
 */
export function describeWorkerParts(parts) {
  const number = (key) => (parts && Number.isInteger(parts[key]) ? parts[key] : 0);
  const sentences = [];
  if (number('running') > 0) {
    sentences.push('a worker runs it');
  }
  if (number('attempts') > 0) {
    sentences.push(`${counted(number('attempts'), 'worker runs', 'workers run')} its speculative attempts`);
  }
  if (number('members') > 0) {
    sentences.push(`${counted(number('members'), 'worker runs', 'workers run')} members of its structured operations`);
  }
  return sentences.length === 0 ? 'No worker runs it, its attempts or its operations\' members now' : `${sentences.join('; ')} (diagnostics)`;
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

const ACTIVITY_LIMIT = 50;

/**
 * An activity event in words (ADR-035 K.3; slice WS-MV2): { kind, session, role, name } — kind one
 * of sessionOpened, sessionClosed, workspaceOpened, workspaceClosed, evaluationStarted,
 * evaluationEnded, evaluationCancelled, gap — as "session 3 (this tab) opened", "an evaluation
 * started in Claude's workspace 5". Pure: mirrored by tools/browser_check.py.
 */
export function activityText(event, ownSession = null) {
  const kind = String(event.kind ?? '');
  if (kind === 'gap') {
    return `${event.lost ?? 'some'} more went by unheard: the tables are sampled`;
  }
  const who = `${event.role === 'mcp' ? 'Claude\'s workspace' : 'session'} ${event.session ?? '?'}${event.session === ownSession && event.role !== 'mcp' ? ' (this tab)' : ''}${event.name && event.name !== String(event.session) ? ` (${event.name})` : ''}`;
  switch (kind) {
    case 'sessionOpened':
    case 'workspaceOpened':
      return `${who} opened`;
    case 'sessionClosed':
    case 'workspaceClosed':
      return `${who} closed`;
    case 'evaluationStarted':
      return `an evaluation started in ${who}`;
    case 'evaluationEnded':
      return `an evaluation ended in ${who}`;
    case 'evaluationCancelled':
      return `an evaluation was cancelled in ${who}`;
    default:
      return `${kind} in ${who}`;
  }
}

class MtProcesses extends HTMLElement {
  #rows = null;
  #processesTable = null;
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
  #familyData = [];
  #collections = null;
  #collectionData = null;
  #self = null;
  #status = null;
  #autoBox = null;
  #endedBox = null;
  #timer = 0;
  #unsubscribe = [];
  #selfName = null;
  #evaluationData = [];
  #generation = 0;
  #workersLine = null;
  #workersData = null;
  #sessionActorRows = null;
  #sessionActorsNote = null;
  #sessionActorData = [];
  #levelZeroData = null;
  #level0Line = null;
  #level0Badge = null;
  #activityList = null;
  #activityNote = null;
  #activityData = [];
  #activityTimer = 0;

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
      client.events.on('session.attached', () => this.#subscribeActivity()),
      client.events.on('activity', (data) => this.#onActivity(data ?? {})),
    );
    document.addEventListener('mt-view', this.#onView);
    if (client.session !== null) {
      // The session attached before this element ran: subscribe now, not at the next attach.
      this.#subscribeActivity();
    }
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

  /** The evaluations the last refresh learnt (server.evaluations): [{ pid, session, evaluator, own }]. */
  get evaluations() {
    return this.#evaluationData.map((row) => ({ ...row }));
  }

  /**
   * The last diag.workers answer (slice WS-E9.2), with the line shown above the processes table:
   * { executor, total, busy, attempts, spinning, sleeping, pools, text }, or null.
   */
  get workers() {
    return this.#workersData === null ? null : { ...JSON.parse(JSON.stringify(this.#workersData)), text: this.#workersLine.textContent };
  }

  /**
   * This session's actors as the last lifecycle.actors answer listed them (slice WS-E9.2): [{ ref,
   * name, role, state, turn, control, closable, reason }].
   */
  get sessionActors() {
    return this.#sessionActorData.map((row) => ({ ...row }));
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

  /**
   * The totals of the last diag.attempts answer: { total, byState, retries, families, members,
   * byMember, level0, level0ByState } — byState and the other totals the transactions', level0
   * the speculative attempts of restricted Level 0 and level0ByState their states.
   */
  get attemptTotals() {
    return this.#attemptTotals === null ? null : JSON.parse(JSON.stringify(this.#attemptTotals));
  }

  /**
   * The last diag.levelZero answer (ADR-022 N.1; slice WS-E9.2), with the Level 0 line and whether
   * the badge *Level 0* is shown: { mode, candidates, …, liveAttempts, text, badge }, or null.
   */
  get levelZero() {
    return this.#levelZeroData === null
      ? null
      : { ...JSON.parse(JSON.stringify(this.#levelZeroData)), text: this.#level0Line.textContent, badge: !this.#level0Badge.hidden };
  }

  /**
   * The families shown (ADR-020 N.2), as plain objects: each family entry with its parent's pid
   * (owner), the pids of its listed members (members), the sentence of its row (text) and the
   * depth of its members (depth).
   */
  get families() {
    return this.#familyData.map((family) => ({ ...family, members: [...(family.members ?? [])] }));
  }

  /** The activity heard (activity events, newest first): [{ kind, session, role, name, time, text }]. */
  get activity() {
    return this.#activityData.map((entry) => ({ ...entry }));
  }

  /** The last diag.collections answer shown, as a plain object, or null. */
  get collections() {
    return this.#collectionData === null ? null : { ...this.#collectionData };
  }

  /** The rows shown, as plain objects. */
  get processes() {
    return [...this.#rows.children].map((tr) => ({
      pid: Number(tr.dataset.pid),
      name: tr.dataset.name === '' ? null : tr.dataset.name,
      state: tr.dataset.state,
      pool: tr.dataset.pool === '' ? null : tr.dataset.pool,
      waitKind: tr.dataset.waitKind === '' ? null : tr.dataset.waitKind,
      steps: tr.dataset.steps === '' ? null : Number(tr.dataset.steps),
      workers: Number(tr.dataset.workers || '0'),
      workerParts: tr.dataset.workerParts ? JSON.parse(tr.dataset.workerParts) : null,
      inTransaction: tr.dataset.transaction === 'true',
      cycle: tr.dataset.cycle === 'true',
      self: tr.dataset.self === 'true',
      evaluation: tr.dataset.evaluation === '' ? null : tr.dataset.evaluation,
      control: tr.querySelector('.mt-table-control button')?.dataset.control ?? null,
    }));
  }

  /** Asks the image for lifecycle.self and the diagnostics and shows the answers. */
  async refresh() {
    const generation = ++this.#generation;
    this.#setStatus('Refreshing', 'busy');
    try {
      const failed = (error) => ({ error });
      const [self, diagnostics, attempts, actors, chains, collections, evaluations, workers, sessionActors, levelZero] = await Promise.all([
        client.request('lifecycle.self'),
        client.request('diag.processes'),
        client.request('diag.attempts').catch(failed),
        client.request('diag.actors').catch(failed),
        client.request('diag.waitChains').catch(failed),
        client.request('diag.collections').catch(failed),
        client.request('server.evaluations').catch(failed),
        client.request('diag.workers').catch(failed),
        client.request('lifecycle.actors').catch(failed),
        client.request('diag.levelZero').catch(failed),
      ]);
      if (generation !== this.#generation) {
        return;
      }
      this.#evaluationData = evaluations && Array.isArray(evaluations.evaluations)
        ? evaluations.evaluations.filter((row) => row && Number.isInteger(row.pid))
        : [];
      this.#render(self, diagnostics);
      this.#renderWorkers(workers);
      this.#renderSessionActors(sessionActors);
      this.#renderAttempts(attempts, levelZero);
      this.#renderActors(actors, chains);
      this.#renderCollections(collections);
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

  /** Subscribes this session to the server's activity (activity.subscribe; ADR-035 K.3): what happens to the sessions arrives as it happens, the rest is sampled. */
  async #subscribeActivity() {
    try {
      await client.request('activity.subscribe');
      this.#activityNote.textContent = 'Heard as it happens (activity events): sessions and MCP workspaces opened and closed, evaluations and test runs started, ended and cancelled; the tables above are samples.';
    } catch (error) {
      this.#activityNote.textContent = `No activity heard: ${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}.`;
    }
  }

  /** An activity event: listed newest first (activityText), and the view refreshed soon when it is shown, so that the samples follow what happened. */
  #onActivity(data) {
    const entry = { ...data, text: activityText(data, client.session?.number ?? null), receivedAt: Date.now() };
    this.#activityData.unshift(entry);
    if (this.#activityData.length > ACTIVITY_LIMIT) {
      this.#activityData.length = ACTIVITY_LIMIT;
    }
    this.#renderActivity();
    if (this.#isShown() && client.isConnected && this.#activityTimer === 0) {
      this.#activityTimer = setTimeout(() => {
        this.#activityTimer = 0;
        this.refresh();
      }, 300);
    }
  }

  #renderActivity() {
    if (this.#activityList === null) {
      return;
    }
    this.#activityList.replaceChildren(...this.#activityData.map((entry) => {
      const li = document.createElement('li');
      li.className = 'mt-activity-item';
      li.dataset.kind = entry.kind;
      const time = Number.isFinite(entry.time) ? new Date(entry.time) : new Date(entry.receivedAt);
      li.textContent = `${time.toLocaleTimeString()}  ${entry.text}`;
      return li;
    }));
    this.#activityList.dataset.count = String(this.#activityData.length);
  }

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
    const evaluator = client.session?.evaluator;
    this.#self.textContent = typeof evaluator === 'string'
      ? `This connection runs in the task ${name}${priority}; its session's evaluations run in the turns of the actor ${evaluator}, which holds the inspector's objects.`
      : `This connection runs in the task ${name}${priority}.`;

    const processes = Array.isArray(diagnostics && diagnostics.processes) ? diagnostics.processes : [];
    this.#processData = processes;
    // The sessions that are MCP workspaces, by number (slice WS-MC1a): their role word.
    const workspaces = new Map();
    for (const row of processes) {
      const match = typeof row.name === 'string' ? MCP_SESSION.exec(row.name) : null;
      if (match !== null) {
        workspaces.set(Number(match[1]), match[2]);
      }
    }
    // The local columns (ADR-037, slice WS-Y4) only where some process has a local domain, that
    // is under --low-latency: without it they are blank and would only push the Server control
    // column out of a narrow window.
    const local = processes.some(
      (row) => Number.isInteger(row.localWords) || Number.isInteger(row.localFreezes));
    this.#processesTable.dataset.local = local ? 'on' : 'off';
    this.#rows.replaceChildren();
    for (const row of processes) {
      const tr = document.createElement('tr');
      const isSelf = this.#selfName !== null && row.name === this.#selfName;
      tr.dataset.pid = String(row.pid ?? '');
      tr.dataset.name = row.name ?? '';
      tr.dataset.state = row.state ?? '';
      tr.dataset.pool = row.pool ?? '';
      tr.dataset.waitKind = row.waitKind ?? '';
      tr.dataset.steps = Number.isInteger(row.steps) ? String(row.steps) : '';
      tr.dataset.workers = String(Number.isInteger(row.workers) ? row.workers : 0);
      tr.dataset.workerParts = row.workerParts && typeof row.workerParts === 'object' ? JSON.stringify(row.workerParts) : '';
      tr.dataset.transaction = String(row.inTransaction === true);
      tr.dataset.self = String(isSelf);
      const evaluation = this.#evaluationOf(row.pid);
      tr.dataset.evaluation = evaluation === null ? '' : evaluation.own ? 'own' : 'other';
      const workspace = typeof row.name === 'string' ? MCP_SESSION.exec(row.name) : null;
      tr.dataset.role = workspace !== null ? 'mcp' : '';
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
            td.title = 'Runs a transaction — inside an attempt, at its retry point or as a member of a closed-child family —, provisional until it commits: see Provisional attempts (diagnostics)';
          }
        } else if (key === 'workers') {
          // The owner's decision D43 (slice WS-E9.2): the workers active for the process — the one
          // running it, its speculative attempts', its structured operations' members' —, blank
          // when none.
          td.textContent = Number.isInteger(value) && value > 0 ? String(value) : '';
          td.title = describeWorkerParts(row.workerParts);
        } else if (key === 'localWords' || key === 'localFreezes') {
          // ADR-037 (slice WS-Y4): the process's local domain under --low-latency, blank without it.
          td.textContent = Number.isInteger(value) ? value.toLocaleString('en-US') : '';
          td.title = key === 'localWords'
            ? 'The words of the chunks the process\'s local domain holds now (--low-latency), as its last refill, collection or freeze published them'
            : 'The freezes of the process\'s local domain so far: by marking (an attempt\'s entry, an unaudited primitive, a native step, the live bound) and whole (the footprint bound) (--low-latency)';
        } else {
          td.textContent = value === null || value === undefined ? (key === 'name' ? '(unnamed)' : '') : String(value);
        }
        if (key === 'name' && workspace !== null) {
          td.textContent = `${workspaceLabel(workspace[1])}${workspace[2] === workspace[1] ? '' : ` (${workspace[2]})`}`;
          td.title = `An agent's durable session (role mcp), the MCP endpoint's: the process ${row.name}`;
        }
        if (key === 'name' && isSelf) {
          td.textContent += '  ← this connection';
        } else if (key === 'name' && evaluation !== null) {
          const whose = workspaces.has(evaluation.session) ? workspaceLabel(evaluation.session) : `session ${evaluation.session}`;
          td.textContent += evaluation.own ? '  ← this tab\'s evaluation' : `  ← ${whose}'s evaluation`;
        }
        tr.append(td);
      }
      tr.append(this.#controlCell(row, isSelf));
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

  /** The evaluation server.evaluations named for pid, or null. */
  #evaluationOf(pid) {
    return this.#evaluationData.find((row) => row.pid === pid) ?? null;
  }

  /**
   * The server-control cell of a process row: "Cancel…" for an evaluation of a session — this
   * tab's own included (server.cancelEvaluation, slice WS-E9.0) —, and for the front process of
   * another session or another connection's task (a name "session <n>" or "connection <handle>"
   * that is not this connection's; server.cancelConnection); nothing otherwise.
   */
  #controlCell(row, isSelf) {
    const td = document.createElement('td');
    td.className = 'mt-table-cell mt-table-control';
    if (!Number.isInteger(row.pid) || row.state === 'terminal') {
      return td;
    }
    const evaluation = this.#evaluationOf(row.pid);
    if (evaluation !== null) {
      const label = evaluation.own ? 'this tab\'s evaluation' : `the evaluation of session ${evaluation.session}`;
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'mt-button mt-button-small mt-cancel-evaluation';
      button.textContent = 'Cancel…';
      button.title = `Cancel ${label} (server.cancelEvaluation): that evaluation alone ends; its session, its tab, its other tools and its inspector's other objects go on — a control of the server, not a debugger`;
      button.dataset.pid = String(row.pid);
      button.dataset.control = evaluation.own ? 'ownEvaluation' : 'evaluation';
      button.addEventListener('click', () => this.cancelEvaluation(row.pid, evaluation));
      td.append(button);
      return td;
    }
    const isConnection = typeof row.name === 'string'
      && (row.name.startsWith('connection ') || /^session \d+$/.test(row.name));
    if (isConnection && !isSelf) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'mt-button mt-button-small mt-cancel-connection';
      button.textContent = 'Cancel…';
      button.title = `Cancel the task of ${row.name} (server.cancelConnection): its session ends, an evaluation it runs with it, and its tab reconnects to a new session — a control of the server over its own connection tasks, not a debugger`;
      button.dataset.pid = String(row.pid);
      button.dataset.control = 'connection';
      button.addEventListener('click', () => this.cancelConnection(row.pid, row.name));
      td.append(button);
    }
    return td;
  }

  /**
   * Cancels the evaluation of pid (server.cancelEvaluation, slice WS-E9.0), after a confirmation
   * unless confirmed is true; answers whether the image accepted it. The evaluation alone ends:
   * its session, its tab and the inspector's other objects go on.
   */
  async cancelEvaluation(pid, evaluation = null, confirmed = false) {
    const known = evaluation ?? this.#evaluationOf(pid);
    const label = known === null ? `the evaluation in process ${pid}` : known.own ? 'this tab\'s evaluation' : `the evaluation of session ${known.session}`;
    if (!confirmed && !window.confirm(`Cancel ${label}? The evaluation alone ends; its session, its tab and its other objects go on, and its workspace says that the evaluation was cancelled.`)) {
      return false;
    }
    this.#setStatus(`Cancelling ${label}`, 'busy');
    try {
      await client.request('server.cancelEvaluation', { pid });
      this.#setStatus(`Cancelled ${label}: its session goes on.`, 'idle');
      if (client.isConnected) {
        await this.refresh();
        this.#setStatus(`Cancelled ${label}: its session goes on.`, 'idle');
      }
      return true;
    } catch (error) {
      const tag = error && error.tag ? ` [${error.tag}]` : '';
      this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
      return false;
    }
  }

  /**
   * Asks the listener actor to cancel the connection task of pid (server.cancelConnection, ADR-021
   * D.5), after a confirmation unless confirmed is true; answers whether the image accepted it.
   */
  async cancelConnection(pid, name, confirmed = false) {
    const label = typeof name === 'string' ? name : `process ${pid}`;
    if (!confirmed && !window.confirm(`Cancel ${label}? Its session ends, an evaluation it runs with it, and its tab reconnects to a new session.`)) {
      return false;
    }
    this.#setStatus(`Cancelling ${label}`, 'busy');
    try {
      await client.request('server.cancelConnection', { pid });
      this.#setStatus(`Cancelled ${label}: its tab reconnects.`, 'idle');
      if (client.isConnected) {
        await this.refresh();
        this.#setStatus(`Cancelled ${label}: its tab reconnects.`, 'idle');
      }
      return true;
    } catch (error) {
      const tag = error && error.tag ? ` [${error.tag}]` : '';
      this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
      return false;
    }
  }

  /**
   * Closes the actor this session keeps under ref (lifecycle.closeActor, slice WS-E9.2; §15.7),
   * after a confirmation unless confirmed is true; answers whether the image closed it.
   */
  async closeActor(ref, name = null, confirmed = false) {
    const label = typeof name === 'string' ? `the actor '${name}'` : `the actor ${ref}`;
    if (!confirmed && !window.confirm(`Close ${label}? New messages fail, queued ones never start, and a running turn is cancelled.`)) {
      return false;
    }
    this.#setStatus(`Closing ${label}`, 'busy');
    try {
      const closed = await client.request('lifecycle.closeActor', { ref });
      this.#setStatus(`Closed ${label}: ${closed.state}.`, 'idle');
      if (client.isConnected) {
        await this.refresh();
        this.#setStatus(`Closed ${label}: ${closed.state}.`, 'idle');
      }
      return true;
    } catch (error) {
      const tag = error && error.tag ? ` [${error.tag}]` : '';
      this.#setStatus(`${error.message || String(error)}${tag}`, 'error');
      return false;
    }
  }

  /** The line above the processes table over diag.workers (D43; slice WS-E9.2). */
  #renderWorkers(workers) {
    const failedAnswer = !workers || workers.error;
    this.#workersData = failedAnswer ? null : { ...workers };
    this.#workersLine.textContent = failedAnswer
      ? `Workers: not available (${workers && workers.error ? (workers.error.message || workers.error) : 'no answer'}).`
      : describeWorkers(workers);
    this.#workersLine.dataset.busy = failedAnswer ? '' : String(workers.busy ?? '');
    this.#workersLine.dataset.total = failedAnswer ? '' : String(workers.total ?? '');
  }

  /**
   * "This session's actors" over lifecycle.actors (ADR-021 D.7 as ADR-022 J row 9 ships it; E9.0's
   * note; slice WS-E9.2): the session's evaluator, the server's listener and the actors its
   * evaluations answered, each one row whose current turn changes, Close… where the session may
   * close it.
   */
  #renderSessionActors(answer) {
    this.#sessionActorRows.replaceChildren();
    const failedAnswer = !answer || answer.error;
    const rows = !failedAnswer && Array.isArray(answer.actors) ? answer.actors : [];
    this.#sessionActorData = rows.map((row) => ({ ...row }));
    if (failedAnswer) {
      this.#sessionActorsNote.textContent = `lifecycle.actors: ${answer && answer.error ? (answer.error.message || answer.error) : 'no answer'}`;
    } else {
      const kept = Number.isInteger(answer.kept) ? answer.kept : 0;
      this.#sessionActorsNote.textContent = `${counted(kept, 'actor')} kept of an evaluation's answers (at most ${answer.limit ?? '?'}, the oldest dropped).`;
    }
    for (const row of rows) {
      const tr = document.createElement('tr');
      tr.dataset.name = row.name ?? '';
      tr.dataset.role = row.role ?? '';
      tr.dataset.state = row.state ?? '';
      tr.dataset.turn = Number.isInteger(row.turn) ? String(row.turn) : '';
      tr.dataset.closable = String(row.closable === true);
      for (const [key] of SESSION_ACTOR_COLUMNS) {
        const td = document.createElement('td');
        td.className = `mt-table-cell mt-table-${key}`;
        const value = row[key];
        if (key === 'role') {
          td.textContent = ACTOR_ROLES[value] ?? String(value ?? '');
        } else if (key === 'turn') {
          td.textContent = Number.isInteger(value) ? `process ${value}` : 'idle';
          td.title = 'The pid of the turn the actor runs now (each turn a fresh process, listed under the actor\'s name above)';
        } else {
          td.textContent = value === null || value === undefined ? (key === 'name' ? '(unnamed)' : '') : String(value);
        }
        tr.append(td);
      }
      const control = document.createElement('td');
      control.className = 'mt-table-cell mt-table-control';
      if (row.closable === true && Number.isInteger(row.ref)) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'mt-button mt-button-small mt-close-actor';
        button.textContent = 'Close…';
        button.title = 'Close this actor (lifecycle.closeActor): a request to end it, through the control this session holds as its principal';
        button.dataset.ref = String(row.ref);
        button.addEventListener('click', () => this.closeActor(row.ref, row.name));
        control.append(button);
      } else if (typeof row.reason === 'string') {
        control.title = row.reason;
        control.textContent = '—';
      }
      tr.append(control);
      this.#sessionActorRows.append(tr);
    }
    this.#sessionActorRows.dataset.count = String(rows.length);
  }

  /** The Collections section over diag.collections (ADR-021 E.1, D.7): the counters, labelled. */
  #renderCollections(collections) {
    this.#collections.replaceChildren();
    if (!collections || collections.error || typeof collections !== 'object') {
      this.#collectionData = null;
      const problem = collections && collections.error ? (collections.error.message || String(collections.error)) : 'no answer';
      this.#collections.dataset.state = 'unavailable';
      const dt = document.createElement('dt');
      dt.textContent = 'not available';
      const dd = document.createElement('dd');
      dd.textContent = problem;
      this.#collections.append(dt, dd);
      return;
    }
    this.#collectionData = { ...collections };
    this.#collections.dataset.state = 'shown';
    const keys = [...Object.keys(COLLECTION_LABELS), ...Object.keys(collections).filter((key) => !(key in COLLECTION_LABELS)).sort()];
    for (const key of keys) {
      if (!(key in collections)) {
        continue;
      }
      const dt = document.createElement('dt');
      dt.textContent = COLLECTION_LABELS[key] ?? key;
      const dd = document.createElement('dd');
      const value = collections[key];
      dd.textContent = typeof value === 'number' && !Number.isInteger(value) ? value.toFixed(3) : formatValue(value);
      dd.dataset.key = key;
      this.#collections.append(dt, dd);
    }
  }

  /**
   * The Provisional attempts section over diag.attempts (ADR-019 N, ADR-020 N.2), rendered
   * generically, the families as a tree: each parent's row, its family's row, its members'
   * rows indented by their depth, a complete member's candidate outcome marked provisional. Since
   * slice WS-E9.2 the speculative attempts of restricted Level 0 among them, counted apart and
   * marked, with diag.levelZero's line and the badge *Level 0* while the mode is restricted
   * (ADR-022 N.3) or, since slice WS-K12, broad (ADR-028 A.2).
   */
  #renderAttempts(attempts, levelZero) {
    const failedAnswer = attempts && attempts.error;
    const records = !failedAnswer && attempts && Array.isArray(attempts.attempts) ? attempts.attempts : [];
    this.#attemptData = records.map((row) => ({ ...row }));
    this.#familyData = [];
    const restricted = this.#renderLevelZero(levelZero);
    this.#level0Badge.hidden = !restricted && !records.some(isLevelZeroAttempt);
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
    const families = Number.isInteger(attempts.families) ? attempts.families : 0;
    const members = Number.isInteger(attempts.members) ? attempts.members : 0;
    // The speculative attempts of restricted Level 0 (ADR-022 N.1), counted apart from the
    // transactions; an image before slice WS-E9.2 answers no level0, and lists none.
    const level0 = Number.isInteger(attempts.level0) ? attempts.level0 : records.filter(isLevelZeroAttempt).length;
    const transactions = Math.max(total - level0, 0);
    this.#attemptTotals = {
      total,
      byState: { ...(attempts.byState ?? {}) },
      retries,
      families,
      members,
      byMember: { ...(attempts.byMember ?? {}) },
      level0,
      level0ByState: { ...(attempts.level0ByState ?? {}) },
    };
    const notes = [counted(transactions, 'live transaction')];
    if (transactions > 0) {
      const states = describeTally(attempts.byState);
      if (states) {
        notes[0] += `: ${states}`;
      }
      if (retries !== null) {
        notes.push(`${counted(retries, 'attempt')} discarded so far`);
      }
    }
    if (families > 0 || members > 0) {
      const byMember = describeTally(attempts.byMember);
      notes.push(`${counted(families, 'family', 'families')}, ${counted(members, 'member')}${byMember ? `: ${byMember}` : ''}`);
    }
    if (level0 > 0 || restricted) {
      const states = describeTally(attempts.level0ByState);
      notes.push(`${counted(level0, 'live Level 0 attempt')}${level0 > 0 && states ? `: ${states}` : ''}`);
    }
    if (total > records.length) {
      notes.push(`showing ${records.length}, the oldest first`);
    }
    this.#attemptsCount.textContent = `${notes.join('; ')}.`;
    if (records.length === 0) {
      this.#attemptsHost.replaceChildren(this.#empty(restricted
        ? 'No transaction is in progress and no Level 0 attempt is live: no process is inside an attempt or at its retry point, and no send runs ahead of its observation.'
        : 'No transaction is in progress: no process is inside an attempt or at its retry point.'));
      return;
    }
    const parents = [];
    const table = tableOf(records, ATTEMPT_COLUMNS, 'mt-attempts-table', (tr, row) => {
      tr.dataset.pid = String(row.pid ?? '');
      tr.dataset.name = typeof row.name === 'string' ? row.name : '';
      tr.dataset.state = String(row.state ?? '');
      tr.dataset.waitKind = String(row.waitKind ?? '');
      tr.dataset.depth = String(Number.isInteger(row.depth) ? Math.min(row.depth, 4) : 0);
      tr.title = row.state === 'retrying'
        ? 'At its retry point between two attempts: rolled back, no log; it runs its block again from the start'
        : 'An attempt in progress: what it read and wrote is provisional until it commits';
      tr.dataset.kind = isLevelZeroAttempt(row) ? 'level0' : 'transaction';
      if (typeof row.member === 'string') {
        this.#markMember(tr, row);
      }
      if (isLevelZeroAttempt(row)) {
        this.#markLevelZero(tr, row);
      }
      if (row.family && typeof row.family === 'object') {
        parents.push([tr, row]);
      }
    });
    const width = table.querySelectorAll('thead th').length;
    for (const [tr, row] of parents) {
      tr.after(this.#familyRow(row, width));
    }
    this.#attemptsHost.replaceChildren(table);
  }

  /**
   * diag.levelZero's line (ADR-022 N.1, N.3; slice WS-E9.2): the session's counts while it runs
   * restricted Level 0 or, since slice WS-K12, broader Level 0, hidden otherwise — an image without
   * the operation answers an error and shows none. Answers whether the mode is one of the two.
   */
  #renderLevelZero(levelZero) {
    const record = levelZero && !levelZero.error && typeof levelZero === 'object' ? levelZero : null;
    this.#levelZeroData = record === null ? null : { ...record };
    const text = describeLevelZero(record);
    this.#level0Line.textContent = text;
    this.#level0Line.hidden = text === '';
    return text !== '';
  }

  /**
   * Marks the row of a speculative attempt of restricted Level 0 (ADR-022 N.1, N.3; slice
   * WS-E9.2): the badge *Level 0* in its Kind column, its method and slot as data attributes, and
   * a title saying what it is — counts and names, never its value.
   */
  #markLevelZero(tr, row) {
    tr.classList.add('mt-level0-row');
    tr.dataset.selector = typeof row.selector === 'string' ? row.selector : '';
    tr.dataset.methodClass = typeof row.class === 'string' ? row.class : '';
    tr.dataset.slot = Number.isInteger(row.slot) ? String(row.slot) : '';
    const method = describeAttemptKind(row);
    tr.title = `A speculative attempt of restricted Level 0: the send of ${method}, issued ahead of its first observation and run under its owner's pid — provisional until the owner accepts its result at that observation, or drops it and executes the send itself`;
    const cell = tr.querySelector('.mt-table-kind');
    if (cell !== null) {
      const badge = document.createElement('span');
      badge.className = 'mt-kind mt-level0-kind';
      badge.dataset.kind = 'level0';
      badge.textContent = 'Level 0';
      badge.title = 'A speculative attempt of restricted Level 0 (manytalk serve --level0): diagnostics, never a value';
      cell.prepend(badge, ' ');
    }
  }

  /**
   * Marks a family member's row (ADR-020 N.2): its mode and state, and a complete member's
   * candidate outcome as provisional until its establishment (§20.12.1), with a badge.
   */
  #markMember(tr, row) {
    tr.classList.add('mt-member-row');
    tr.dataset.member = row.member;
    tr.dataset.mode = String(row.mode ?? '');
    tr.dataset.parent = String(row.parent ?? '');
    tr.dataset.position = String(row.position ?? '');
    tr.dataset.outcome = String(row.outcome ?? '');
    const provisional = row.member === 'complete';
    tr.dataset.provisional = String(provisional);
    const parent = Number.isInteger(row.parent) ? ` of the family of process ${row.parent}` : '';
    tr.title = `Member C${row.position ?? '?'}${parent}, run as the ${row.mode === 'candidate' ? 'candidate (ahead of its turn, M6b)' : 'head (its predecessors established)'}: a closed child transaction whose work stays inside its transaction`;
    const cell = tr.querySelector('.mt-table-member');
    if (cell !== null) {
      const mode = document.createElement('span');
      mode.className = 'mt-kind mt-mode';
      mode.dataset.mode = String(row.mode ?? '');
      mode.textContent = String(row.mode ?? 'member');
      mode.title = row.mode === 'candidate'
        ? 'A candidate: started ahead of its predecessors\' establishment; validated at its turn'
        : 'The head: every predecessor was established when it started';
      cell.append(' ', mode);
      if (provisional) {
        const badge = document.createElement('span');
        badge.className = 'mt-kind mt-provisional';
        badge.textContent = 'provisional';
        badge.title = 'A candidate outcome, detected when the member completed: provisional until its family\'s owner establishes it in logical order, when the member leaves this list and its family counts it';
        cell.append(' ', badge);
      }
    }
  }

  /** The row of a family under its parent's row (ADR-020 N.1, N.2), spanning the table. */
  #familyRow(parent, width) {
    const family = parent.family;
    const depth = Math.min((Number.isInteger(parent.depth) ? parent.depth : 0) + 1, 4);
    const text = describeFamily(family);
    this.#familyData.push({ ...family, owner: family.owner ?? parent.pid, text, depth });
    const tr = document.createElement('tr');
    tr.className = 'mt-family-row';
    tr.dataset.owner = String(family.owner ?? parent.pid ?? '');
    tr.dataset.depth = String(depth);
    tr.dataset.doomed = String(family.doomed === true);
    const td = document.createElement('td');
    td.className = 'mt-table-cell mt-family-cell';
    td.colSpan = width;
    const badge = document.createElement('span');
    badge.className = 'mt-kind mt-family-kind';
    badge.textContent = 'family';
    badge.title = 'A closed-child family: the members of a parallel collection or reduction inside this transaction, established by its owner in logical order';
    td.append(badge, ' ', text);
    tr.append(td);
    return tr;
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
        tr.title = 'On a wait cycle: a logical deadlock';
      }
    };
    for (const tr of this.#rows.children) {
      mark(tr);
    }
    for (const tr of this.#attemptsHost.querySelectorAll('tbody tr:not(.mt-family-row)')) {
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
        tr.title = 'On a wait cycle: a logical deadlock';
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
        badge.title = 'The chain returns to a process or actor already on it: a logical deadlock the runtime does not resolve';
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
      const missing = await client.request('server.stop');
      if (Array.isArray(missing)) {
        this.#setStatus(`The server is stopping. Not everything that was saved is in the files. ${missing.join('. ')}.`, 'error');
      } else {
        this.#setStatus('The server is stopping: this page disconnects.', 'idle');
      }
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
    selfKind.title = 'Logical lifecycle state the session holds authority for: lifecycle.self';
    selfHeading.append(' ', selfKind);
    this.#self = document.createElement('p');
    this.#self.className = 'mt-processes-self';
    selfSection.append(selfHeading, this.#self);

    // This session's actors (lifecycle.actors; ADR-021 D.7 as ADR-022 J row 9 ships it, E9.0's
    // note; slice WS-E9.2): one row per actor, its current turn's pid beside it.
    const actorsOwnSection = document.createElement('section');
    actorsOwnSection.className = 'mt-processes-section mt-session-actors';
    actorsOwnSection.dataset.kind = 'lifecycle';
    const actorsOwnHeading = document.createElement('h3');
    actorsOwnHeading.className = 'mt-processes-heading';
    actorsOwnHeading.textContent = 'This session\'s actors';
    const actorsOwnKind = document.createElement('span');
    actorsOwnKind.className = 'mt-kind';
    actorsOwnKind.dataset.kind = 'lifecycle';
    actorsOwnKind.textContent = 'lifecycle';
    actorsOwnKind.title = 'The actors this session holds a handle for, as their holders see them (lifecycle.actors): name and state, with the pid of the turn each runs now';
    actorsOwnHeading.append(' ', actorsOwnKind);
    const actorsOwnNote = document.createElement('p');
    actorsOwnNote.className = 'mt-processes-note';
    actorsOwnNote.textContent = 'The session\'s evaluator actor, the server\'s listener and the actors this session\'s evaluations answered (Actor spawn: answers the control), each one row: an actor\'s turns are fresh processes, so its current turn\'s pid changes from turn to turn — the processes table lists that turn under the actor\'s name. Close… asks the actor to end, offered where this session may make it: only the process that spawned an actor, or the actor itself, may close it, and an evaluation runs in a turn of its own.';
    this.#sessionActorsNote = document.createElement('p');
    this.#sessionActorsNote.className = 'mt-processes-note mt-session-actors-count';
    const actorsOwnTable = document.createElement('table');
    actorsOwnTable.className = 'mt-table mt-session-actors-table';
    const actorsOwnHead = document.createElement('thead');
    const actorsOwnHeadRow = document.createElement('tr');
    for (const [key, title] of SESSION_ACTOR_COLUMNS) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = `mt-table-head mt-table-${key}`;
      th.textContent = title;
      actorsOwnHeadRow.append(th);
    }
    const actorsOwnControl = document.createElement('th');
    actorsOwnControl.scope = 'col';
    actorsOwnControl.className = 'mt-table-head mt-table-control';
    actorsOwnControl.textContent = 'Close';
    actorsOwnHeadRow.append(actorsOwnControl);
    actorsOwnHead.append(actorsOwnHeadRow);
    this.#sessionActorRows = document.createElement('tbody');
    this.#sessionActorRows.className = 'mt-session-actor-rows';
    this.#sessionActorRows.dataset.count = '0';
    actorsOwnTable.append(actorsOwnHead, this.#sessionActorRows);
    actorsOwnSection.append(actorsOwnHeading, actorsOwnNote, this.#sessionActorsNote, actorsOwnTable);

    const tableSection = document.createElement('section');
    tableSection.className = 'mt-processes-section';
    tableSection.dataset.kind = 'diagnostics';
    const tableHeading = document.createElement('h3');
    tableHeading.className = 'mt-processes-heading';
    tableHeading.textContent = 'Processes of the scheduler';
    tableHeading.append(' ', this.#kindBadge());
    const note = document.createElement('p');
    note.className = 'mt-processes-note';
    note.textContent = 'Diagnostics: what RuntimeDiagnostics processes answers — pids, bands, pools, scheduler states, wait kinds and step counts are implementation observations outside the logical lifecycle APIs, not facts to decide on. Every tab\'s session runs in a task named session <n>, which serves its connection and every tool, and its evaluations in the turns of an actor named session <n> evaluations, which holds its inspector\'s objects (a connection runs in a task named connection <handle> until its session takes it). Cancel… on an evaluation\'s row — this tab\'s too — cancels that evaluation alone (server.cancelEvaluation): its session and its objects go on. Cancel… on another session\'s row cancels that task (server.cancelConnection): the session ends, and its tab reconnects to a new one. Workers counts the workers active for a process now — the one running it, those running its speculative attempts and those running the members of its structured operations, at any depth, so an evaluation running a parallelCollect: over fifteen workers shows 15 —, and the line above the table the busy workers of the total; a process another worker runs is listed with its name and steps. A process that runs a transaction is marked "attempt" (see Provisional attempts); ended processes (state terminal) are hidden unless shown.';
    const table = document.createElement('table');
    table.className = 'mt-table';
    table.dataset.local = 'off';
    this.#processesTable = table;
    // The table scrolls sideways where the window is narrower than its columns, so that every
    // row's Server control stays within reach.
    const tableScroll = document.createElement('div');
    tableScroll.className = 'mt-table-scroll';
    tableScroll.append(table);
    const thead = document.createElement('thead');
    const headRow = document.createElement('tr');
    for (const [key, title] of COLUMNS) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = `mt-table-head mt-table-${key}`;
      th.textContent = title;
      headRow.append(th);
    }
    const controlHead = document.createElement('th');
    controlHead.scope = 'col';
    controlHead.className = 'mt-table-head mt-table-control';
    controlHead.textContent = 'Server control';
    controlHead.title = 'server.cancelEvaluation: cancel a session\'s evaluation alone; server.cancelConnection: cancel another session\'s task — controls of the server, not lifecycle or debug operations';
    headRow.append(controlHead);
    thead.append(headRow);
    this.#rows = document.createElement('tbody');
    this.#rows.className = 'mt-table-rows';
    this.#rows.dataset.count = '0';
    table.append(thead, this.#rows);
    // The busy workers of the total (diag.workers; the owner's decision D43, slice WS-E9.2).
    this.#workersLine = document.createElement('p');
    this.#workersLine.className = 'mt-processes-note mt-workers-line';
    this.#workersLine.title = 'diag.workers: the executor\'s workers by number — busy, polling for work, asleep — never which worker runs what';
    tableSection.append(tableHeading, note, this.#workersLine, tableScroll);

    const attemptsSection = document.createElement('section');
    attemptsSection.className = 'mt-processes-section mt-attempts';
    attemptsSection.dataset.kind = 'diagnostics';
    const attemptsHeading = document.createElement('h3');
    attemptsHeading.className = 'mt-processes-heading';
    attemptsHeading.textContent = 'Provisional attempts';
    // ADR-022 N.3 (slice WS-E9.2): the badge Level 0 beside diagnostics while the session runs
    // restricted Level 0 or lists one of its attempts.
    this.#level0Badge = document.createElement('span');
    this.#level0Badge.className = 'mt-kind mt-level0-badge';
    this.#level0Badge.dataset.kind = 'level0';
    this.#level0Badge.textContent = 'Level 0';
    this.#level0Badge.title = 'The session runs restricted Level 0 (manytalk serve --level0): its speculative attempts are listed here beside the transactions (diag.attempts, diag.levelZero)';
    this.#level0Badge.hidden = true;
    attemptsHeading.append(' ', this.#kindBadge('diag.attempts, diag.levelZero'), ' ', this.#level0Badge);
    const attemptsNote = document.createElement('p');
    attemptsNote.className = 'mt-processes-note';
    attemptsNote.textContent = 'Diagnostics: what RuntimeDiagnostics attempts answers — the transactions in progress, whose reads and writes stay provisional until they commit: each with its process, the attempts it discarded so far, its state (running, parked, committing, or retrying at its retry point between two attempts), the wait kind of a parked one, the sizes of its read set, redo buffer and undo log, its open atomicNested: layers and the transaction-local grants it holds; counts and pids, never contents, locations or versions. Inside a transaction a parallel collection or reduction runs its invocations as a family of closed children: each family is shown under its parent\'s attempt with its counts, its members below it — head or candidate, running, complete, awaiting their turn or re-executing —, a complete member\'s candidate outcome provisional until the family\'s owner establishes it in logical order. Under manytalk serve --level0 (restricted Level 0, badge Level 0) the speculative attempts are listed beside the transactions — the owner\'s pid and name, the state (issued, running, done or dropped), the method and its slot — with the session\'s counts above the table: an attempt runs a send ahead of its first observation, which accepts its result or drops it and executes the send itself; counts and names, never a value. No logical lifecycle operation shows an attempt, a member or a transaction-local grant.';
    this.#attemptsCount = document.createElement('p');
    this.#attemptsCount.className = 'mt-processes-note mt-attempts-count';
    this.#level0Line = document.createElement('p');
    this.#level0Line.className = 'mt-processes-note mt-level0-line';
    this.#level0Line.hidden = true;
    this.#attemptsHost = document.createElement('div');
    this.#attemptsHost.className = 'mt-attempts-host';
    this.#attemptsStatus = document.createElement('p');
    this.#attemptsStatus.className = 'mt-processes-note mt-attempts-problem';
    this.#attemptsStatus.hidden = true;
    attemptsSection.append(attemptsHeading, attemptsNote, this.#attemptsCount, this.#level0Line, this.#attemptsHost, this.#attemptsStatus);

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
    actorsNote.textContent = 'Diagnostics: what RuntimeDiagnostics actors and waitChains answer — counts and pids, never actor contents. A wait chain follows each waiting process through the dependencies the runtime knows (a request to an actor, a future, a mailbox, a structured operation\'s member, and a waiting shared-storage access to a holder of a grant that suspends it); a chain that returns to a process or actor already on it is a cycle, a logical deadlock that the runtime names but does not resolve, highlighted with the actors, processes and attempts on it.';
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

    const collectionsSection = document.createElement('section');
    collectionsSection.className = 'mt-processes-section mt-collections';
    collectionsSection.dataset.kind = 'diagnostics';
    const collectionsHeading = document.createElement('h3');
    collectionsHeading.className = 'mt-processes-heading';
    collectionsHeading.textContent = 'Collections';
    collectionsHeading.append(' ', this.#kindBadge('diag.collections'));
    const collectionsNote = document.createElement('p');
    collectionsNote.className = 'mt-processes-note';
    collectionsNote.textContent = 'Diagnostics: the stop-the-world collector\'s counters RuntimeDiagnostics collections answers — the collections so far, their total and longest pause, the words the last one left live and the root slots it visited, and what asked for them and their pauses in buckets (the System view groups them); counts only.';
    this.#collections = document.createElement('dl');
    this.#collections.className = 'mt-collections-counters';
    collectionsSection.append(collectionsHeading, collectionsNote, this.#collections);

    // The server's activity (ADR-035 K.3; slice WS-MV2): what happens to the sessions, as it happens.
    const activitySection = document.createElement('section');
    activitySection.className = 'mt-processes-section mt-activity';
    activitySection.dataset.kind = 'diagnostics';
    const activityHeading = document.createElement('h3');
    activityHeading.className = 'mt-processes-heading';
    activityHeading.textContent = 'Activity';
    // Not lifecycle (the review of slice WS-MV2): what the listener tells of every session — its
    // own and the others' — is an observation of the server, as the tables are, no fact this
    // session holds authority for (§8.11.7).
    const activityKind = this.#kindBadge('activity.subscribe: the server\'s listener tells of its sessions — sessions and workspaces opened and closed, evaluations started, ended and cancelled');
    activityHeading.append(' ', activityKind);
    this.#activityNote = document.createElement('p');
    this.#activityNote.className = 'mt-processes-note';
    this.#activityList = document.createElement('ol');
    this.#activityList.className = 'mt-activity-list';
    this.#activityList.setAttribute('aria-label', 'Activity, newest first');
    this.#activityList.dataset.count = '0';
    activitySection.append(activityHeading, this.#activityNote, this.#activityList);
    body.append(selfSection, actorsOwnSection, tableSection, attemptsSection, actorsSection, ledgerSection, collectionsSection, activitySection);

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
    badge.title = `Implementation observations outside the logical lifecycle APIs: ${operations}`;
    return badge;
  }
}

customElements.define('mt-processes', MtProcesses);
