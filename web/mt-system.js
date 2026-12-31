// <mt-system>: the System reporter (slice WS-E10.2; ADR-008; docs/use/web-tools.md "The System
// reporter"). What the session runs with and what its heap does now, every number an
// implementation observation (§31), labelled as such in the page — never a fact to decide on:
//   diag.system {} → { wordBytes,
//                      options: { executor, workers, pools, secondaryPool, seed, levelZero,
//                                 speculationWindow, ledgerCapacities, mailboxCapacity,
//                                 ceilingWords, fixedWords, copyThreads, breakEvenWords, knee,
//                                 countedUp, placement, compaction,
//                                 methodCache: { sets, fixed, methods } (slice WS-M2) },
//                      heap: { liveWords, thresholdWords, carvedWords, touchedWords,
//                              sideTableWords, switched, collections, lastMillis, maxMillis,
//                              totalMillis, elapsedMillis, pauseShare, compactions,
//                              compactionLastMillis, compactionMaxMillis, switches },
//                      collections, compactions, copyThreads, ledger, actors, weakReferences,
//                      levelZero (null without a Level 0 form),
//                      localSpace: { on } without --low-latency, else { on, inForce, words,
//                                  freezes, collections, escapes, now, stops, topRows,
//                                  checks } (slice WS-Y4; ToolSession localSpaceDiagnostics),
//                      triggers: { threshold, requested, idle, save, backstop, localSpaceFull },
//                      pauses: { below1Ms, from1To10Ms, from10To50Ms, from50To100Ms, from100Ms,
//                                hiccups } (slice WS-E11, group C; ToolSession triggersOver:,
//                                pausesOver:),
//                      idleTrigger: { on, collections, waits, backstops, backstopWaits,
//                                     unworthy, unfit, pendingTurns, deferred,
//                                     lastPredictedMicros, lastMicros, longestPredictedMicros,
//                                     longestMicros } (group A),
//                      transactions: { commits, retries, conflicts, waits, aborts,
//                                      abortsByException, abortsByCancellation,
//                                      abortsByExhaustion } (group D),
//                      jit: { setting, entries, compiled, compiledBytes, usedBytes, budgetBytes,
//                             limitBytes, flushes, grows, full, exits: [{ cause, count }] or
//                             null } (group D; ToolSession jitDiagnostics),
//                      tunables: [{ name, value, kind, min, max, choices, settable, reason,
//                                   option }] }
//                                         one reply, built from RuntimeDiagnostics workers,
//                                         seed, levelZeroMode, speculationWindow, ledgerCounts,
//                                         actorCounts, heap, collections, compactions,
//                                         copyThreads, weakReferences, levelZero, localSpace,
//                                         idleTrigger, transactions and jit
//   system.collectGarbage { compacting } → { compacting, compacted, collections, pauseMillis,
//                                            before, after } — before and after { liveWords,
//                                            carvedWords, touchedWords, thresholdWords,
//                                            sideTableWords }: RuntimeDiagnostics
//                                            collectGarbage or collectGarbageCompacting (ADR-034
//                                            B.4), the pause it took and the heap around it
//   system.set { name, value } → { name, value, previous } — a tunable parameter changed at run
//                                  time (copyThreads: --gc-threads' meaning, 1 to 4 096;
//                                  compaction: --gc-compact's, auto, always or never), applied
//                                  from the next collection, never inside one; refused { reason,
//                                  text } where the runtime refuses it (ADR-032 B, D.4 and ADR-034
//                                  B.1 as amended by slice WS-E10.2)
// Ten sections, each under the diagnostics badge: Options in effect (the session's runtime options,
// docs/use/cli.md: the executor and its workers, the secondary pool, the seed, Level 0's mode, the
// speculation window, the ledger's capacities, the mailbox capacity, the heap's ceiling or fixed
// size, the copy threads in force with the start's knee, V₀, the placement, --gc-compact's
// setting in force and the method cache's sets), The heap now (live words, threshold, carved and touched words, the side
// tables, the collections with their last, longest and total pause and the share of the session's
// wall time in pauses, the compactions and auto's switches), Collections by trigger and pause
// (slice WS-E11, the counters' plan's group C: the collections by what asked for them — the heap
// rule's threshold, a request, the idle trigger, a save, its memory backstop, the young space's
// full space 3 — and by their pause in five buckets, with the hiccups of 50 ms and more), The idle
// trigger (group A: its collections and those a process waited for, the backstop's, the gaps it
// declined by reason, the decisions a timer put off, the last and the longest predicted pause
// against the actual one), The process-local young space (slice WS-Y4, ADR-037 under --low-latency:
// what is in force, the words allocated locally and those the route left global by reason with the
// local share, the freezes by cause — the footprint bound's first, the fragmentation pressure of
// the administrator's decision D193 (6) —, the local collections, the escapes, the space now, the
// global stops' take, the Freeze rows that froze the most and the checks; a line saying it is not
// engaged without the switch), The copy threads' count-up (RuntimeDiagnostics copyThreads with its
// steps), Transactions over the session (group D: the commits, the retries — conflicts and waits —,
// the aborts by cause, beside the Processes view's live attempts), The JIT (group D: the setting,
// the code table's entries and those compiled, the code's bytes against the region's size and
// --jit-code-limit, flushes and growths, and the exits to the interpreter by cause where
// MANYTALK_JIT_STATS merges them), Counts (the admission ledger, the actors, the weak references
// and, under a Level 0 form, Level 0's counts) and Tunables (one row a parameter: its value in
// force, its allowed range, a new value and Apply). Words are shown with MiB beside them, times in
// ms, the share in per cent. Every record is read generically: a key a later runtime adds is listed
// under its own name.
// Collect garbage and Collect garbage, compacting run one collection each and show the pause it
// took and the heap before and after; under --gc-compact never the compacting one is disabled (a
// requested compaction copies there, ADR-034 B.4).
// The view settings — auto-refresh, its interval (1, 2, 5 or 10 s) and which sections are shown —
// are kept per tab in sessionStorage ('manytalk.system'), as the other tools keep theirs; the view
// refreshes on demand (Refresh), when it is shown, and with auto-refresh on while it is shown and
// the connection is up.

import { client } from './app.js';

const SETTINGS_KEY = 'manytalk.system';
const INTERVALS = [1, 2, 5, 10];
const MIB = 1024 * 1024;

/** The sections in their order: the key the settings and the DOM use, the heading. */
export const SECTIONS = [
  ['options', 'Options in effect'],
  ['heap', 'The heap now'],
  ['collector', 'Collections by trigger and pause'],
  ['idleTrigger', 'The idle trigger'],
  ['localSpace', 'The process-local young space'],
  ['copyThreads', 'The copy threads\' count-up'],
  ['transactions', 'Transactions over the session'],
  ['jit', 'The JIT'],
  ['counts', 'Counts'],
  ['tunables', 'Tunables'],
];

const DEFAULT_SETTINGS = {
  auto: false,
  interval: 1,
  sections: Object.fromEntries(SECTIONS.map(([key]) => [key, true])),
};

/** An integer grouped by thousands, a float with three decimals, anything else as text. */
export function formatNumber(value) {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return String(value);
  }
  return Number.isInteger(value) ? value.toLocaleString('en-US') : value.toFixed(3);
}

/** A generic value: null as a dash, a Boolean as yes or no, an array or object as JSON. */
export function formatGeneric(value) {
  if (value === null || value === undefined) {
    return '—';
  }
  if (typeof value === 'boolean') {
    return value ? 'yes' : 'no';
  }
  if (typeof value === 'number') {
    return formatNumber(value);
  }
  if (typeof value === 'string') {
    return value;
  }
  return JSON.stringify(value);
}

/** Words with MiB beside them: "1,376,256 words (10.50 MiB)"; a dash for null. */
export function formatWords(words, wordBytes = 8) {
  if (typeof words !== 'number' || !Number.isFinite(words)) {
    return formatGeneric(words);
  }
  return `${formatNumber(words)} words (${formatMiB(words, wordBytes)})`;
}

/** Words as MiB, two decimals: "10.50 MiB". */
export function formatMiB(words, wordBytes = 8) {
  return `${((words * wordBytes) / MIB).toFixed(2)} MiB`;
}

/** Milliseconds with three decimals: "1.234 ms"; a dash for null. */
export function formatMillis(millis) {
  if (typeof millis !== 'number' || !Number.isFinite(millis)) {
    return formatGeneric(millis);
  }
  return `${millis.toFixed(3)} ms`;
}

/** Bytes with MiB beside them: "1,048,576 bytes (1.00 MiB)"; a dash for null. */
export function formatBytes(bytes) {
  if (typeof bytes !== 'number' || !Number.isFinite(bytes)) {
    return formatGeneric(bytes);
  }
  return `${formatNumber(bytes)} bytes (${(bytes / MIB).toFixed(2)} MiB)`;
}

/** Microseconds as milliseconds with three decimals: "1.234 ms"; a dash for null. */
export function formatMicros(micros) {
  return typeof micros === 'number' && Number.isFinite(micros) ? formatMillis(micros / 1000) : formatGeneric(micros);
}

/** A share (0 to 1) in per cent with two decimals: "0.42 %"; a dash for null. */
export function formatShare(share) {
  if (typeof share !== 'number' || !Number.isFinite(share)) {
    return formatGeneric(share);
  }
  return `${(share * 100).toFixed(2)} %`;
}

/** The heap before and after a collection as one line: live, carved and touched words. */
export function describeCollection(reply, wordBytes = 8) {
  if (!reply || typeof reply !== 'object') {
    return '';
  }
  const before = reply.before || {};
  const after = reply.after || {};
  const change = (key, label) => `${label} ${formatWords(before[key], wordBytes)} → ${formatWords(after[key], wordBytes)}`;
  const what = reply.compacting
    ? (reply.compacted ? 'Compacting collection' : 'Compacting collection (copied: a requested compaction copies under never)')
    : 'Collection';
  return `${what} ${formatGeneric(reply.collections)}: pause ${formatMillis(reply.pauseMillis)} · `
    + `${change('liveWords', 'live')} · ${change('carvedWords', 'carved')} · ${change('touchedWords', 'touched')}`;
}

/** The view settings read from this tab's sessionStorage, the defaults filled in. */
function loadSettings() {
  const settings = JSON.parse(JSON.stringify(DEFAULT_SETTINGS));
  try {
    const stored = JSON.parse(sessionStorage.getItem(SETTINGS_KEY) || 'null');
    if (stored && typeof stored === 'object') {
      settings.auto = stored.auto === true;
      if (INTERVALS.includes(stored.interval)) {
        settings.interval = stored.interval;
      }
      if (stored.sections && typeof stored.sections === 'object') {
        for (const [key] of SECTIONS) {
          if (typeof stored.sections[key] === 'boolean') {
            settings.sections[key] = stored.sections[key];
          }
        }
      }
    }
  } catch {
    // Storage unavailable or unreadable: the defaults.
  }
  return settings;
}

function saveSettings(settings) {
  try {
    sessionStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Storage unavailable: the settings live for this page only.
  }
}

/** Keys in their documented order, each shown under its own name: rows for rowsOf. */
function inOrder(keys) {
  return keys.map((key) => [key, key, (v, r, w) => (/Words$/.test(key) && typeof v === 'number' ? formatWords(v, w) : formatGeneric(v))]);
}

// The orders of RuntimeDiagnostics' records (their class comments): a JSON object from the image
// carries its keys in no particular order.
const CAPACITY_ORDER = ['children', 'endpoints', 'actors', 'leases', 'aggregates'];
const LEDGER_ROWS = inOrder(['children', 'childrenCapacity', 'endpoints', 'endpointsCapacity', 'pendingEndpoints',
  'readyEndpoints', 'abandonedEndpoints', 'discardedUnits', 'regions', 'sharedStorages', 'leases', 'leasesCapacity',
  'scopes', 'aggregatesCapacity', 'temporaryFootprints', 'offerChannels', 'offers']);
const ACTOR_ROWS = inOrder(['existing', 'reclaimed', 'capacity']);
const WEAK_ROWS = inOrder(['cleared', 'ephemeronsCleared', 'symbolsDropped', 'actorsCollected']);
const LEVEL0_ROWS = inOrder(['mode', 'candidates', 'attempts', 'accepted', 'dropped', 'droppedByGuard',
  'droppedByException', 'droppedByEpoch', 'droppedByCancellation', 'droppedByPressure', 'helped', 'waited', 'rewinds',
  'suppressed', 'liveAttempts', 'segments', 'released', 'recovered', 'recoveredByInterference', 'recoveredByDrop',
  'recoveredByEpoch', 'recoveredByAuthority', 'recoveredByCancellation', 'recoveredByExhaustion', 'storesLogged',
  'sharedReads', 'sharedWrites', 'writesReleased', 'resolvedByStepBound', 'resolvedAtPickEnd']);

/** A record's entries, the keys of `order` first in that order, then the others. */
function orderedEntries(record, order) {
  const known = order.filter((key) => key in record).map((key) => [key, record[key]]);
  return known.concat(Object.entries(record).filter(([key]) => !order.includes(key)));
}

/** The labels of the options' keys, each with a formatter of the value and the record. */
const OPTION_ROWS = [
  ['executor', 'Executor', (v, r) => `${formatGeneric(v)} (${formatGeneric(r.workers)} worker${r.workers === 1 ? '' : 's'})`],
  ['workers', 'Worker threads', (v) => formatGeneric(v)],
  ['pools', 'Pools', (v) => Array.isArray(v) ? v.map((p) => `${formatGeneric(p && p.pool)} ${formatGeneric(p && p.workers)}`).join(' · ') : formatGeneric(v)],
  ['secondaryPool', 'Secondary pool (--secondary-pool)', (v) => (v === null ? 'none' : `${formatGeneric(v)} workers`)],
  ['seed', 'Seed (--seed)', (v, r) => `${formatGeneric(v)}${r.executor === 'parallel' ? ' — a label of the repetition under the parallel executor' : ' — every scheduling decision of the reference executor'}`],
  ['levelZero', 'Level 0 (--level0)', (v) => ({ disabled: 'disabled', restricted: 'restricted (--level0)', broad: 'broad (--level0=broad)' }[v] ?? formatGeneric(v))],
  ['speculationWindow', 'Speculation window (--speculation-window)', (v) => `${formatGeneric(v)} positions`],
  ['ledgerCapacities', 'Ledger capacities (--ledger-*)', (v) => (v && typeof v === 'object' ? orderedEntries(v, CAPACITY_ORDER).map(([k, n]) => `${k} ${formatGeneric(n)}`).join(' · ') : formatGeneric(v))],
  ['mailboxCapacity', 'Mailbox capacity (--mailbox-capacity)', (v) => `${formatGeneric(v)} messages`],
  ['ceilingWords', 'Heap ceiling (--heap-limit)', (v, r, w) => (v === null ? 'none' : formatWords(v, w))],
  ['fixedWords', 'Fixed heap (--heap-fixed)', (v, r, w) => (v === null ? 'not held' : formatWords(v, w))],
  ['copyThreads', 'Copy threads in force (--gc-threads)', (v, r) => `${formatGeneric(v)}${v !== r.knee ? ` — set at run time; the start's ${r.countedUp ? 'knee' : 'count'} ${formatGeneric(r.knee)}` : ''}`],
  ['knee', 'Copy threads at the start', (v, r) => `${formatGeneric(v)} (${r.countedUp ? 'the count-up\'s knee' : 'not counted up: --gc-threads, or one thread where a seed must repeat'})`],
  ['countedUp', 'Counted up at the start', (v) => formatGeneric(v)],
  ['breakEvenWords', 'Break-even volume V₀ in force', (v, r, w) => (v === 0 ? '0: every collection at the count in force' : formatWords(v, w))],
  ['placement', 'Placement (--gc-placement)', (v) => formatGeneric(v)],
  ['compaction', 'Compaction (--gc-compact)', (v) => formatGeneric(v)],
  ['methodCache', 'Method cache (--method-cache-sets)', (v) => (v && typeof v === 'object' ? `${formatGeneric(v.sets)} sets a worker (${v.fixed ? 'fixed for the session' : `by the image's ${formatGeneric(v.methods)} methods`})` : formatGeneric(v))],
];

const HEAP_ROWS = [
  ['liveWords', 'Live after the last collection', (v, r, w) => formatWords(v, w)],
  ['thresholdWords', 'Threshold (live words and the budget above them)', (v, r, w) => formatWords(v, w)],
  ['carvedWords', 'Carved in the active semispace', (v, r, w) => formatWords(v, w)],
  ['touchedWords', 'Touched or planned, both semispaces', (v, r, w) => formatWords(v, w)],
  ['sideTableWords', 'Side tables', (v, r, w) => formatWords(v, w)],
  ['switched', 'Auto\'s switch', (v) => (v ? 'switched: a compacting heap\'s pages until a full collection returns to the copy (ADR-034 B.2)' : 'not switched')],
  ['collections', 'Collections', (v) => formatGeneric(v)],
  ['lastMillis', 'Last pause', (v) => formatMillis(v)],
  ['maxMillis', 'Longest pause', (v) => formatMillis(v)],
  ['totalMillis', 'Pauses in all', (v) => formatMillis(v)],
  ['elapsedMillis', 'Session\'s wall time', (v) => (typeof v === 'number' ? `${(v / 1000).toFixed(1)} s` : formatGeneric(v))],
  ['pauseShare', 'Share of the time in pauses', (v) => formatShare(v)],
  ['compactions', 'Compactions', (v) => formatGeneric(v)],
  ['compactionLastMillis', 'Last compaction\'s pause', (v) => formatMillis(v)],
  ['compactionMaxMillis', 'Longest compaction\'s pause', (v) => formatMillis(v)],
  ['switches', 'Auto\'s switches', (v) => formatGeneric(v)],
  // ADR-032 E.11.4 part 1 (slice WS-LS2): the low-space level, its episodes and the least room.
  ['lowSpace', 'Low space (ADR-032 E.11)', (v) => (LOW_SPACE_STATES[v] || formatGeneric(v))],
  ['lowSpaceEpisodes', 'Low-space episodes (entries into critical)', (v, r) => `${formatGeneric(v)} (${formatGeneric(r.lowSpaceCriticals)})`],
  ['lowestRoomWords', 'Least room of the last episode', (v, r, w) => (r.lowSpaceEpisodes ? formatWords(v, w) : '—')],
];

/** The low-space levels as the page names them (ADR-032 E.11.2, E.11.3). */
const LOW_SPACE_STATES = {
  normal: 'normal',
  low: 'low: 3/4 or more of the heap\'s bound live after a collection',
  critical: 'critical: collections free almost nothing',
};

const COPY_ROWS = [
  ['knee', 'Knee (the most threads a collection copies with at the start)', (v) => formatGeneric(v)],
  ['breakEvenWords', 'Break-even volume V₀', (v, r, w) => (v === 0 ? '0: no count-up' : formatWords(v, w))],
  ['placement', 'Placement', (v) => formatGeneric(v)],
  ['countUpMicros', 'Count-up\'s time', (v) => (v === null ? 'no count-up' : formatMillis(v / 1000))],
  ['ended', 'Why it ended', (v) => (v === null ? 'no count-up' : formatGeneric(v))],
  ['lastThreads', 'Threads of the last collection', (v, r) => `${formatGeneric(v)} of ${formatGeneric(r.lastPlanned)} offered`],
  ['lastPlanned', 'Threads offered to the last collection', (v) => formatGeneric(v)],
  ['observed', 'Collections the observer compared', (v) => formatGeneric(v)],
  ['lastSlowdownPermille', 'Last slowdown against the count-up', (v) => (v === null ? '—' : `${formatGeneric(v)} ‰`)],
  ['mismatch', 'Observer\'s mismatch', (v) => formatGeneric(v)],
];

// The process-local young space's parts (slice WS-Y4; ToolSession localSpaceDiagnostics).
const LOCAL_IN_FORCE_ROWS = [
  ['budgetWords', 'Budget (--gc-local-budget)', (v, r, w) => formatWords(v, w)],
  ['liveBoundWords', 'Live bound (four budgets)', (v, r, w) => formatWords(v, w)],
  ['footprintBoundWords', 'Footprint bound', (v, r, w) => (v === 0 ? 'none' : formatWords(v, w))],
  ['sizeCutWords', 'Size cut (larger objects go global)', (v, r, w) => formatWords(v, w)],
];
const LOCAL_WORDS_ROWS = [
  ['localShare', 'Share of the words allocated locally', (v) => formatShare(v)],
  ['localWords', 'Words allocated locally', (v, r, w) => formatWords(v, w)],
  ['localObjects', 'Objects allocated locally', (v) => formatGeneric(v)],
  ['globalWords', 'Words the route left global', (v, r, w) => formatWords(v, w)],
  ['global', 'Global by reason', (v, r, w) => (v && typeof v === 'object'
    ? Object.entries(v).filter(([, n]) => n > 0).map(([k, n]) => `${k} ${formatWords(n, w)}`).join(' · ') || 'none'
    : formatGeneric(v))],
];
const LOCAL_FREEZE_ROWS = [
  ['footprint', 'Footprint bound — fragmentation pressure (D193 (6))', (v) => formatGeneric(v)],
  ['bound', 'Live bound', (v) => formatGeneric(v)],
  ['attempt', 'An attempt\'s entry', (v) => formatGeneric(v)],
  ['primitive', 'An unaudited primitive (Freeze row)', (v) => formatGeneric(v)],
  ['native', 'A native step', (v) => formatGeneric(v)],
  ['overflow', 'The escape walk\'s overflow', (v) => formatGeneric(v)],
  ['reflection', 'Reflection across processes', (v) => formatGeneric(v)],
  ['frozenWords', 'Words frozen whole', (v, r, w) => formatWords(v, w)],
];
const LOCAL_COLLECTION_ROWS = [
  ['count', 'Local collections', (v) => formatGeneric(v)],
  ['totalMillis', 'Their time in all', (v) => formatMillis(v)],
  ['longestMillis', 'The longest', (v) => formatMillis(v)],
  ['overOneMs', 'Over 1 ms', (v) => formatGeneric(v)],
  ['markedWords', 'Words marked', (v, r, w) => formatWords(v, w)],
  ['framesRead', 'Frames their roots read', (v) => formatGeneric(v)],
];
const LOCAL_ESCAPE_ROWS = [
  ['walks', 'Escaping stores and crossings walked', (v) => formatGeneric(v)],
  ['escapedObjects', 'Objects escaped', (v) => formatGeneric(v)],
  ['escapedWords', 'Words escaped', (v, r, w) => formatWords(v, w)],
  ['largestWalk', 'The largest walk', (v, r, w) => formatWords(v, w)],
  ['crossings', 'Escapes at the runtime\'s crossings', (v) => formatGeneric(v)],
];
const LOCAL_NOW_ROWS = [
  ['domains', 'Domains alive', (v) => formatGeneric(v)],
  ['carvedWords', 'Words carved in space 3', (v, r, w) => formatWords(v, w)],
  ['frozenPendingWords', 'Frozen words awaiting the next global stop', (v, r, w) => formatWords(v, w)],
  ['poolWords', 'Free pool', (v, r, w) => formatWords(v, w)],
];
const LOCAL_STOP_ROWS = [
  ['stops', 'Global stops that took the space', (v) => formatGeneric(v)],
  ['chunkWords', 'Chunk words they took', (v, r, w) => formatWords(v, w)],
  ['copiedWords', 'Live local words they took out', (v, r, w) => formatWords(v, w)],
  ['spaceFull', 'Stops the space\'s exhaustion asked', (v) => formatGeneric(v)],
];
const LOCAL_CHECK_ROWS = inOrder(['foreign', 'violations']);

/** The Freeze rows that froze the most as rows of a list: each row's name and its freezes. */
function topRowsOf(rows) {
  return (Array.isArray(rows) ? rows : []).map((row, k) => ({
    key: `row${k + 1}`,
    label: formatGeneric(row && row.row),
    text: `${formatGeneric(row && row.freezes)} freezes`,
    value: row && row.freezes,
  }));
}

// The pressure counters (slice WS-E11; ToolSession triggersOver:, pausesOver:, idleTrigger,
// transactions, jitDiagnostics).
const TRIGGER_ROWS = [
  ['threshold', 'The heap rule\'s threshold (an allocation found the space full)', (v) => formatGeneric(v)],
  ['requested', 'Requested (collectGarbage, the test runner, GC stress)', (v) => formatGeneric(v)],
  ['idle', 'The idle trigger (a quiet image)', (v) => formatGeneric(v)],
  ['save', 'An image\'s save', (v) => formatGeneric(v)],
  ['backstop', 'The idle trigger\'s memory backstop', (v) => formatGeneric(v)],
  ['localSpaceFull', 'The young space\'s space 3 full (--low-latency)', (v) => formatGeneric(v)],
];
const PAUSE_ROWS = [
  ['below1Ms', 'Below 1 ms', (v) => formatGeneric(v)],
  ['from1To10Ms', '1 to 10 ms', (v) => formatGeneric(v)],
  ['from10To50Ms', '10 to 50 ms', (v) => formatGeneric(v)],
  ['from50To100Ms', '50 to 100 ms', (v) => formatGeneric(v)],
  ['from100Ms', '100 ms and more', (v) => formatGeneric(v)],
  ['hiccups', 'Hiccups (50 ms and more)', (v) => formatGeneric(v)],
];
const IDLE_ROWS = [
  ['on', 'On (--gc-idle)', (v) => formatGeneric(v)],
  ['collections', 'Idle collections', (v) => formatGeneric(v)],
  ['waits', 'Of them, a process waited for', (v) => formatGeneric(v)],
  ['backstops', 'The memory backstop\'s compactions', (v) => formatGeneric(v)],
  ['backstopWaits', 'Of them, a process waited for', (v) => formatGeneric(v)],
  ['unworthy', 'Gaps declined: not worthwhile', (v) => formatGeneric(v)],
  ['unfit', 'Gaps declined: the predicted pause past the bound', (v) => formatGeneric(v)],
  ['pendingTurns', 'Gaps declined: an actor\'s turn pending', (v) => formatGeneric(v)],
  ['deferred', 'Decisions a timer put off', (v) => formatGeneric(v)],
  ['lastPredictedMicros', 'Last idle pause, predicted', (v) => formatMicros(v)],
  ['lastMicros', 'Last idle pause, actual', (v) => formatMicros(v)],
  ['longestPredictedMicros', 'Longest idle pause, predicted', (v) => formatMicros(v)],
  ['longestMicros', 'Longest idle pause, actual', (v) => formatMicros(v)],
];
const TRANSACTION_ROWS = [
  ['commits', 'Committed', (v) => formatGeneric(v)],
  ['retries', 'Retried', (v) => formatGeneric(v)],
  ['conflicts', 'Of them, a conflict (no wait)', (v) => formatGeneric(v)],
  ['waits', 'Of them, waiting for a grant or a pending state', (v) => formatGeneric(v)],
  ['aborts', 'Aborted', (v) => formatGeneric(v)],
  ['abortsByException', 'By an exception that crossed', (v) => formatGeneric(v)],
  ['abortsByCancellation', 'By a cancellation', (v) => formatGeneric(v)],
  ['abortsByExhaustion', 'By a witness exhaustion', (v) => formatGeneric(v)],
];
const JIT_ROWS = [
  ['setting', 'Setting (--jit)', (v) => formatGeneric(v)],
  ['entries', 'Code table entries (a method in a mode each)', (v) => formatGeneric(v)],
  ['compiled', 'Of them, with code', (v) => formatGeneric(v)],
  ['compiledBytes', 'Their code', (v) => formatBytes(v)],
  ['usedBytes', 'Code published in the region', (v) => formatBytes(v)],
  ['budgetBytes', 'The region\'s size now', (v) => formatBytes(v)],
  ['limitBytes', 'Its limit (--jit-code-limit)', (v) => formatBytes(v)],
  ['flushes', 'Flushes', (v) => formatGeneric(v)],
  ['grows', 'Growths', (v) => formatGeneric(v)],
  ['full', 'Full (waiting for its payback)', (v) => formatGeneric(v)],
];

/** The JIT's exits by cause as rows of a list, or one row saying where they are counted. */
function exitsOf(exits) {
  if (!Array.isArray(exits)) {
    return [{
      key: 'exits',
      label: 'Exits by cause',
      text: 'counted on each worker alone; shown while MANYTALK_JIT_STATS merges them',
      value: null,
    }];
  }
  return exits.map((exit, k) => ({
    key: `exit${k + 1}`,
    label: formatGeneric(exit && exit.cause),
    text: formatGeneric(exit && exit.count),
    value: exit && exit.count,
  }));
}

const WORD_KEYS = /Words$/;

/** Rows for a record: the known keys in their order, then every other key under its own name. */
function rowsOf(record, known, wordBytes, skip = []) {
  const rows = [];
  if (!record || typeof record !== 'object') {
    return rows;
  }
  const seen = new Set(skip);
  for (const [key, label, format] of known) {
    if (key in record) {
      seen.add(key);
      rows.push({ key, label, text: format(record[key], record, wordBytes), value: record[key] });
    }
  }
  for (const [key, value] of Object.entries(record)) {
    if (!seen.has(key)) {
      const text = WORD_KEYS.test(key) && typeof value === 'number' ? formatWords(value, wordBytes) : formatGeneric(value);
      rows.push({ key, label: key, text, value });
    }
  }
  return rows;
}

class MtSystem extends HTMLElement {
  #settings = loadSettings();
  #data = null;
  #lastCollection = null;
  #generation = 0;
  #timer = 0;
  #unsubscribe = [];
  #status = null;
  #autoBox = null;
  #intervalSelect = null;
  #sectionBoxes = new Map();
  #sections = new Map();
  #lists = new Map();
  #collectButton = null;
  #compactButton = null;
  #collectLine = null;
  #stepsBody = null;
  #levelZeroPart = null;
  #localParts = null;
  #localNote = null;
  #tunableRows = null;
  #tunableState = new Map();
  #busy = false;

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
    if (client.isConnected) {
      if (this.#isShown()) {
        this.refresh();
      }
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

  /** The last diag.system answer, a copy, or null before the first. */
  get data() {
    return this.#data === null ? null : JSON.parse(JSON.stringify(this.#data));
  }

  /** The last system.collectGarbage reply, a copy, or null before the first. */
  get lastCollection() {
    return this.#lastCollection === null ? null : JSON.parse(JSON.stringify(this.#lastCollection));
  }

  /** The view settings: { auto, interval (seconds), sections: { key: shown } }, a copy. */
  get settings() {
    return JSON.parse(JSON.stringify(this.#settings));
  }

  /** What each shown section lists: { section: [{ key, label, text }] } and the tunables' rows. */
  get shown() {
    const lists = {};
    for (const [key, dl] of this.#lists) {
      lists[key] = [...dl.querySelectorAll('dd')].map((dd) => ({
        key: dd.dataset.key, label: dd.previousElementSibling?.textContent ?? null, text: dd.textContent,
      }));
    }
    const sections = {};
    for (const [key, section] of this.#sections) {
      sections[key] = !section.hidden;
    }
    const tunables = [...this.#tunableRows.querySelectorAll('tr[data-name]')].map((tr) => ({
      name: tr.dataset.name,
      value: tr.querySelector('.mt-system-tunable-value')?.textContent ?? null,
      range: tr.querySelector('.mt-system-tunable-range')?.textContent ?? null,
      settable: !(tr.querySelector('.mt-system-apply')?.disabled ?? true),
      result: tr.querySelector('.mt-system-tunable-result')?.textContent ?? null,
      resultKind: tr.querySelector('.mt-system-tunable-result')?.dataset.kind ?? null,
    }));
    return {
      lists,
      sections,
      tunables,
      steps: this.#stepsBody ? this.#stepsBody.children.length : 0,
      levelZero: this.#levelZeroPart ? !this.#levelZeroPart.hidden : false,
      collectLine: this.#collectLine.textContent,
      compactDisabled: this.#compactButton.disabled,
      compactTitle: this.#compactButton.title,
      status: this.#status.textContent,
    };
  }

  /** Asks the image for diag.system and shows the answer. */
  async refresh() {
    const generation = ++this.#generation;
    this.#setStatus('Refreshing', 'busy');
    try {
      const data = await client.request('diag.system');
      if (generation !== this.#generation) {
        return;
      }
      this.#data = data && typeof data === 'object' ? data : {};
      this.#render();
      this.#setStatus(`Refreshed ${new Date().toLocaleTimeString()}`, 'idle');
    } catch (error) {
      if (generation !== this.#generation) {
        return;
      }
      this.#setStatus(this.#errorText(error), 'error');
    }
  }

  /** Runs one collection (compacting or not) through system.collectGarbage and shows its reply. */
  async collect(compacting = false) {
    if (this.#busy) {
      return null;
    }
    this.#busy = true;
    this.#collectButton.disabled = true;
    this.#compactButton.disabled = true;
    this.#setStatus(compacting ? 'Collecting garbage, compacting…' : 'Collecting garbage…', 'busy');
    try {
      const reply = await client.request('system.collectGarbage', { compacting: Boolean(compacting) });
      this.#lastCollection = reply;
      this.#collectLine.textContent = describeCollection(reply, this.#wordBytes());
      this.#collectLine.dataset.kind = 'result';
      this.#collectLine.dataset.compacting = String(Boolean(compacting));
      await this.refresh();
      return reply;
    } catch (error) {
      this.#collectLine.textContent = this.#errorText(error);
      this.#collectLine.dataset.kind = 'error';
      this.#setStatus(this.#errorText(error), 'error');
      return null;
    } finally {
      this.#busy = false;
      this.#collectButton.disabled = false;
      this.#applyCompactState();
    }
  }

  /**
   * Sets the tunable parameter `name` to `value` through system.set and refreshes; answers the
   * reply, or the error ({ tag, text }) when the image refused it.
   */
  async apply(name, value) {
    const row = this.#tunableRows.querySelector(`tr[data-name="${CSS.escape(name)}"]`);
    const result = row ? row.querySelector('.mt-system-tunable-result') : null;
    if (result) {
      result.textContent = 'Applying…';
      result.dataset.kind = 'busy';
    }
    let answer;
    try {
      const reply = await client.request('system.set', { name, value });
      answer = reply;
      const state = this.#tunableState.get(name);
      if (state) {
        state.dirty = false;
      }
      if (result) {
        result.textContent = `Set from ${formatGeneric(reply && reply.previous)} to ${formatGeneric(reply && reply.value)}: it applies from the next collection.`;
        result.dataset.kind = 'result';
      }
    } catch (error) {
      answer = { error: { tag: error && error.tag ? error.tag : null, text: error && error.message ? error.message : String(error) } };
      if (result) {
        result.textContent = this.#errorText(error);
        result.dataset.kind = 'error';
      }
    }
    await this.refresh();
    return answer;
  }

  // -------------------------------------------------------------------------------------------

  #onView = (event) => {
    if (event.detail === 'system') {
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
    if (this.#settings.auto && client.isConnected && this.#isShown()) {
      this.#timer = setInterval(() => {
        if (client.isConnected && this.#isShown()) {
          if (!this.#busy) {
            this.refresh();
          }
        } else {
          this.#stopTimer();
        }
      }, this.#settings.interval * 1000);
    }
  }

  #stopTimer() {
    if (this.#timer !== 0) {
      clearInterval(this.#timer);
      this.#timer = 0;
    }
  }

  #changeSettings(change) {
    change(this.#settings);
    saveSettings(this.#settings);
    this.#applySections();
    this.#schedule();
  }

  #wordBytes() {
    const bytes = this.#data && this.#data.wordBytes;
    return typeof bytes === 'number' && bytes > 0 ? bytes : 8;
  }

  #errorText(error) {
    const tag = error && error.tag ? ` [${error.tag}]` : '';
    return `${error && error.message ? error.message : String(error)}${tag}`;
  }

  #setStatus(text, kind) {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
  }

  #render() {
    const data = this.#data;
    const wordBytes = this.#wordBytes();
    this.#fill('options', rowsOf(data.options, OPTION_ROWS, wordBytes));
    // The entries into critical stand beside the episodes' row (slice WS-LS2).
    this.#fill('heap', rowsOf(data.heap, HEAP_ROWS, wordBytes, ['lowSpaceCriticals']));
    this.#fill('triggers', rowsOf(data.triggers, TRIGGER_ROWS, wordBytes));
    this.#fill('pauses', rowsOf(data.pauses, PAUSE_ROWS, wordBytes));
    this.#fill('idleTrigger', rowsOf(data.idleTrigger, IDLE_ROWS, wordBytes));
    this.#fill('transactions', rowsOf(data.transactions, TRANSACTION_ROWS, wordBytes));
    this.#fill('jit', rowsOf(data.jit, JIT_ROWS, wordBytes, ['exits']));
    this.#fill('jitExits', data.jit && typeof data.jit === 'object' ? exitsOf(data.jit.exits) : []);
    this.#renderLocalSpace(data.localSpace, wordBytes);
    // RV-K99's nit (slice WS-LS2): the job slot's refused claims are a diagnostic's count alone; the
    // section shows no claim's counter, so the page leaves it out.
    this.#fill('copyThreads', rowsOf(data.copyThreads, COPY_ROWS, wordBytes, ['steps', 'refusedClaims']));
    this.#renderSteps(data.copyThreads && Array.isArray(data.copyThreads.steps) ? data.copyThreads.steps : [], wordBytes);
    this.#fill('ledger', rowsOf(data.ledger, LEDGER_ROWS, wordBytes));
    this.#fill('actors', rowsOf(data.actors, ACTOR_ROWS, wordBytes));
    this.#fill('weakReferences', rowsOf(data.weakReferences, WEAK_ROWS, wordBytes));
    const levelZero = data.levelZero && typeof data.levelZero === 'object' ? data.levelZero : null;
    this.#levelZeroPart.hidden = levelZero === null;
    this.#fill('levelZero', levelZero === null ? [] : rowsOf(levelZero, LEVEL0_ROWS, wordBytes));
    this.#renderTunables(Array.isArray(data.tunables) ? data.tunables : []);
    // Sections a later runtime adds to the answer: listed generically under Counts.
    const known = new Set(['wordBytes', 'options', 'heap', 'collections', 'compactions', 'copyThreads', 'ledger',
      'actors', 'weakReferences', 'levelZero', 'tunables', 'localSpace', 'triggers', 'pauses', 'idleTrigger',
      'transactions', 'jit']);
    const extra = Object.entries(data).filter(([key]) => !known.has(key))
      .map(([key, value]) => ({ key, label: key, text: formatGeneric(value), value }));
    this.#fill('other', extra);
    this.#lists.get('other').parentElement.hidden = extra.length === 0;
    this.#applyCompactState();
  }

  /** The local space's parts (slice WS-Y4), or the line that it is not engaged. */
  #renderLocalSpace(local, wordBytes) {
    const on = Boolean(local && typeof local === 'object' && local.on === true);
    this.#localParts.hidden = !on;
    this.#localNote.textContent = on
      ? 'Engaged (--low-latency): each process collects its own short-lived objects; the stop-the-world collector runs for what processes share and keep.'
      : 'Not engaged: the session runs without --low-latency, and nothing of the local space is counted.';
    const part = (key) => (on && local[key] && typeof local[key] === 'object' ? local[key] : null);
    this.#fill('localInForce', rowsOf(part('inForce'), LOCAL_IN_FORCE_ROWS, wordBytes));
    this.#fill('localWords', rowsOf(part('words'), LOCAL_WORDS_ROWS, wordBytes));
    this.#fill('localFreezes', rowsOf(part('freezes'), LOCAL_FREEZE_ROWS, wordBytes));
    this.#fill('localCollections', rowsOf(part('collections'), LOCAL_COLLECTION_ROWS, wordBytes));
    this.#fill('localEscapes', rowsOf(part('escapes'), LOCAL_ESCAPE_ROWS, wordBytes));
    this.#fill('localNow', rowsOf(part('now'), LOCAL_NOW_ROWS, wordBytes));
    this.#fill('localStops', rowsOf(part('stops'), LOCAL_STOP_ROWS, wordBytes));
    this.#fill('localTopRows', on ? topRowsOf(local.topRows) : []);
    this.#fill('localChecks', rowsOf(part('checks'), LOCAL_CHECK_ROWS, wordBytes));
  }

  #fill(key, rows) {
    const dl = this.#lists.get(key);
    if (!dl) {
      return;
    }
    const children = [];
    for (const row of rows) {
      const dt = document.createElement('dt');
      dt.textContent = row.label;
      const dd = document.createElement('dd');
      dd.dataset.key = row.key;
      dd.textContent = row.text;
      children.push(dt, dd);
    }
    dl.replaceChildren(...children);
    dl.dataset.count = String(rows.length);
  }

  #renderSteps(steps, wordBytes) {
    const rows = steps.map((step) => {
      const tr = document.createElement('tr');
      const words = step && typeof step.words === 'number' ? step.words : null;
      const nanos = step && typeof step.nanos === 'number' ? step.nanos : null;
      for (const [cls, text] of [
        ['threads', formatGeneric(step && step.threads)],
        ['words', formatGeneric(words)],
        ['mib', words === null ? '—' : formatMiB(words, wordBytes)],
        ['millis', nanos === null ? '—' : formatMillis(nanos / 1e6)],
      ]) {
        const td = document.createElement('td');
        td.className = `mt-table-cell mt-system-step-${cls}`;
        td.textContent = text;
        tr.append(td);
      }
      return tr;
    });
    this.#stepsBody.replaceChildren(...rows);
    this.#stepsBody.dataset.count = String(rows.length);
  }

  #renderTunables(tunables) {
    const names = tunables.map((t) => `${t && t.name}:${t && t.kind}`).join(',');
    if (this.#tunableRows.dataset.shape !== names) {
      this.#tunableRows.replaceChildren(...tunables.map((t) => this.#tunableRow(t)));
      this.#tunableRows.dataset.shape = names;
    }
    for (const tunable of tunables) {
      if (!tunable || typeof tunable.name !== 'string') {
        continue;
      }
      const tr = this.#tunableRows.querySelector(`tr[data-name="${CSS.escape(tunable.name)}"]`);
      const state = this.#tunableState.get(tunable.name);
      if (!tr || !state) {
        continue;
      }
      tr.querySelector('.mt-system-tunable-value').textContent = formatGeneric(tunable.value);
      tr.querySelector('.mt-system-tunable-range').textContent = tunable.kind === 'choice'
        ? (Array.isArray(tunable.choices) ? tunable.choices.join(', ') : '—')
        : `${formatGeneric(tunable.min)} to ${formatGeneric(tunable.max)}`;
      const settable = tunable.settable !== false;
      state.input.disabled = !settable;
      state.apply.disabled = !settable;
      state.apply.title = settable
        ? `Set ${tunable.option || tunable.name} at run time (system.set): it applies from the next collection, never inside one`
        : (tunable.reason || 'Not settable in this session');
      if (!state.dirty && document.activeElement !== state.input) {
        state.input.value = String(tunable.value ?? '');
      }
      const result = tr.querySelector('.mt-system-tunable-result');
      if (!settable && result.dataset.kind !== 'error') {
        result.textContent = tunable.reason || 'Not settable in this session.';
        result.dataset.kind = 'reason';
      } else if (settable && result.dataset.kind === 'reason') {
        result.textContent = '';
        result.dataset.kind = '';
      }
    }
  }

  #tunableRow(tunable) {
    const tr = document.createElement('tr');
    const name = tunable && typeof tunable.name === 'string' ? tunable.name : String(tunable && tunable.name);
    tr.dataset.name = name;
    const cell = (cls, text = '') => {
      const td = document.createElement('td');
      td.className = `mt-table-cell ${cls}`;
      td.textContent = text;
      tr.append(td);
      return td;
    };
    cell('mt-system-tunable-name', name);
    cell('mt-system-tunable-option', tunable && tunable.option ? tunable.option : '—');
    cell('mt-system-tunable-value');
    cell('mt-system-tunable-range');
    const inputCell = cell('mt-system-tunable-input');
    let input;
    if (tunable && tunable.kind === 'choice' && Array.isArray(tunable.choices)) {
      input = document.createElement('select');
      for (const choice of tunable.choices) {
        const option = document.createElement('option');
        option.value = String(choice);
        option.textContent = String(choice);
        input.append(option);
      }
    } else {
      input = document.createElement('input');
      input.type = 'number';
      if (typeof tunable?.min === 'number') {
        input.min = String(tunable.min);
      }
      if (typeof tunable?.max === 'number') {
        input.max = String(tunable.max);
      }
      input.step = '1';
    }
    input.className = 'mt-system-tunable-field';
    input.setAttribute('aria-label', `New value of ${name}`);
    const apply = document.createElement('button');
    apply.type = 'button';
    apply.className = 'mt-button mt-button-small mt-system-apply';
    apply.textContent = 'Apply';
    const state = { input, apply, dirty: false, kind: tunable && tunable.kind };
    input.addEventListener('input', () => {
      state.dirty = true;
    });
    input.addEventListener('change', () => {
      state.dirty = true;
    });
    input.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && !apply.disabled) {
        event.preventDefault();
        apply.click();
      }
    });
    apply.addEventListener('click', () => {
      const raw = input.value;
      const value = state.kind === 'integer' ? Number(raw) : raw;
      this.apply(name, value);
    });
    inputCell.append(input);
    cell('mt-system-tunable-apply').append(apply);
    const result = cell('mt-system-tunable-result');
    result.setAttribute('role', 'status');
    this.#tunableState.set(name, state);
    return tr;
  }

  #applyCompactState() {
    if (this.#busy) {
      return;
    }
    const setting = this.#data && this.#data.options ? this.#data.options.compaction : null;
    const never = setting === 'never';
    this.#compactButton.disabled = never;
    this.#compactButton.title = never
      ? 'Disabled under --gc-compact never: there a requested compaction copies (ADR-034 B.4); Collect garbage runs the same copy'
      : 'Run one collection that compacts the heap in place and gives memory back (RuntimeDiagnostics collectGarbageCompacting, ADR-034 B.4): the pause and the heap before and after';
  }

  #applySections() {
    for (const [key, section] of this.#sections) {
      section.hidden = !this.#settings.sections[key];
    }
    for (const [key, box] of this.#sectionBoxes) {
      box.checked = Boolean(this.#settings.sections[key]);
    }
    this.#autoBox.checked = this.#settings.auto;
    this.#intervalSelect.value = String(this.#settings.interval);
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

  #button(label, title, onClick) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'mt-button';
    button.textContent = label;
    button.title = title;
    button.addEventListener('click', onClick);
    return button;
  }

  #kindBadge(operations) {
    const badge = document.createElement('span');
    badge.className = 'mt-kind';
    badge.dataset.kind = 'diagnostics';
    badge.textContent = 'diagnostics';
    badge.title = `Implementation observations outside the logical lifecycle APIs (§31): ${operations} — never facts to decide on`;
    return badge;
  }

  #section(key, title, operations, noteText) {
    const section = document.createElement('section');
    section.className = 'mt-processes-section mt-system-section';
    section.dataset.kind = 'diagnostics';
    section.dataset.section = key;
    const heading = document.createElement('h3');
    heading.className = 'mt-processes-heading';
    heading.textContent = title;
    heading.append(' ', this.#kindBadge(operations));
    const note = document.createElement('p');
    note.className = 'mt-processes-note';
    note.textContent = noteText;
    section.append(heading, note);
    this.#sections.set(key, section);
    return section;
  }

  #list(key) {
    const dl = document.createElement('dl');
    dl.className = 'mt-collections-counters mt-system-list';
    dl.dataset.list = key;
    dl.dataset.count = '0';
    this.#lists.set(key, dl);
    return dl;
  }

  #part(title, dl) {
    const part = document.createElement('div');
    part.className = 'mt-system-part';
    const heading = document.createElement('h4');
    heading.className = 'mt-processes-subheading';
    heading.textContent = title;
    part.append(heading, dl);
    return part;
  }

  #build() {
    this.classList.add('mt-tool', 'mt-system');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-system-toolbar';
    const refreshButton = this.#button('Refresh',
      'Ask the image for diag.system now: the options in effect, the heap, the count-up, the counts and the tunables',
      () => this.refresh());
    const [autoLabel, autoBox] = this.#checkbox('Auto-refresh every',
      'Ask again at the interval while this view is shown (kept for this tab)',
      () => this.#changeSettings((s) => {
        s.auto = autoBox.checked;
      }));
    this.#autoBox = autoBox;
    const intervalSelect = document.createElement('select');
    intervalSelect.className = 'mt-system-interval';
    intervalSelect.setAttribute('aria-label', 'Auto-refresh interval');
    intervalSelect.title = 'The auto-refresh interval (kept for this tab)';
    for (const seconds of INTERVALS) {
      const option = document.createElement('option');
      option.value = String(seconds);
      option.textContent = `${seconds} s`;
      intervalSelect.append(option);
    }
    intervalSelect.addEventListener('change', () => this.#changeSettings((s) => {
      s.interval = Number(intervalSelect.value);
    }));
    this.#intervalSelect = intervalSelect;
    autoLabel.append(intervalSelect);
    this.#collectButton = this.#button('Collect garbage',
      'Run one stop-the-world collection (RuntimeDiagnostics collectGarbage): the pause it took and the heap before and after',
      () => this.collect(false));
    this.#collectButton.classList.add('mt-system-collect');
    this.#compactButton = this.#button('Collect garbage, compacting', '', () => this.collect(true));
    this.#compactButton.classList.add('mt-system-compact');
    const show = document.createElement('fieldset');
    show.className = 'mt-system-show';
    const legend = document.createElement('legend');
    legend.textContent = 'Show';
    show.append(legend);
    for (const [key, title] of SECTIONS) {
      const [label, box] = this.#checkbox(title, `Show the section ${title} (kept for this tab)`,
        () => this.#changeSettings((s) => {
          s.sections[key] = box.checked;
        }));
      box.dataset.section = key;
      this.#sectionBoxes.set(key, box);
      show.append(label);
    }
    bar.append(refreshButton, autoLabel, this.#collectButton, this.#compactButton, show);

    this.#collectLine = document.createElement('p');
    this.#collectLine.className = 'mt-processes-note mt-system-collect-line';
    this.#collectLine.setAttribute('role', 'status');
    this.#collectLine.textContent = 'Collect garbage runs one collection and shows the pause it took and the heap before and after it.';

    const body = document.createElement('div');
    body.className = 'mt-processes-body mt-system-body';

    const options = this.#section('options', 'Options in effect',
      'diag.system (RuntimeDiagnostics workers, seed, levelZeroMode, speculationWindow, ledgerCounts, actorCounts, heap, copyThreads, compactions, methodCache; Actor defaultMailboxCapacity)',
      'Diagnostics (§31): what the session runs with — its runtime options as docs/use/cli.md lists them, read back from inside the image. The copy threads and the compaction setting are the ones in force now: --gc-threads\' and --gc-compact\'s, or what Tunables set at run time.');
    options.append(this.#list('options'));

    const heap = this.#section('heap', 'The heap now',
      'diag.system (RuntimeDiagnostics heap, collections, compactions)',
      'Diagnostics (§29.1, §31): the live words the last collection left, the threshold (the live words and the budget the heap rule placed above them), the words carved and the pages touched or planned as the heap\'s marks hold them, the collections with their pauses and the share of the session\'s wall time spent in them, the compactions and auto\'s switches (ADR-032 E, ADR-034 B), and the heap\'s low-space level with its episodes and least room (ADR-032 E.11). Counts only, never an address.');
    heap.append(this.#list('heap'));

    const collector = this.#section('collector', 'Collections by trigger and pause',
      'diag.system (RuntimeDiagnostics collections)',
      'Diagnostics (ADR-032 E, E.10, §29.1, §31): every global collection counted once by what asked for it and once by its pause, at its end — the heap rule\'s threshold, a request, the idle trigger, an image\'s save, the idle trigger\'s memory backstop and, under --low-latency, the young space\'s space 3 full; the pauses in five buckets, 50 ms and more the hiccups. Each column sums to the collections. Counts only.');
    const collectorParts = document.createElement('div');
    collectorParts.className = 'mt-system-parts';
    collectorParts.append(
      this.#part('By trigger', this.#list('triggers')),
      this.#part('By pause', this.#list('pauses')),
    );
    collector.append(collectorParts);

    const idle = this.#section('idleTrigger', 'The idle trigger',
      'diag.system (RuntimeDiagnostics idleTrigger)',
      'Diagnostics (ADR-032 E.10, §31): the collections a quiet image ran (on by default under serve and mcp) and those a process waited for, the memory backstop\'s compactions, the quiet gaps it declined by reason, the decisions a timer put off, and the last and the longest idle collection\'s predicted pause against the actual one. Counts only.');
    idle.append(this.#list('idleTrigger'));

    const local = this.#section('localSpace', 'The process-local young space',
      'diag.system (RuntimeDiagnostics localSpace)',
      'Diagnostics (ADR-037, §29.1, §31): under --low-latency what is in force, the share of the words allocated locally and those the route left global by reason, the freezes by cause — the footprint bound\'s first, the fragmentation pressure (the administrator\'s decision D193 (6)) —, the local collections, the escapes, the space now, what the global stops took, the Freeze rows that froze the most (B.2\'s audit\'s next candidates) and the checks. Counts only, never an object or an address.');
    this.#localNote = document.createElement('p');
    this.#localNote.className = 'mt-processes-note mt-system-local-note';
    this.#localNote.setAttribute('role', 'status');
    this.#localParts = document.createElement('div');
    this.#localParts.className = 'mt-system-parts mt-system-local-parts';
    this.#localParts.hidden = true;
    this.#localParts.append(
      this.#part('In force', this.#list('localInForce')),
      this.#part('Words', this.#list('localWords')),
      this.#part('Freezes by cause', this.#list('localFreezes')),
      this.#part('Local collections', this.#list('localCollections')),
      this.#part('Escapes', this.#list('localEscapes')),
      this.#part('The space now', this.#list('localNow')),
      this.#part('Global stops', this.#list('localStops')),
      this.#part('Freeze rows that froze the most', this.#list('localTopRows')),
      this.#part('Checks', this.#list('localChecks')),
    );
    local.append(this.#localNote, this.#localParts);

    const copy = this.#section('copyThreads', 'The copy threads\' count-up',
      'diag.system (RuntimeDiagnostics copyThreads)',
      'Diagnostics (ADR-032 D.3 to D.5, §31): the count-up at the session\'s start — its knee, the break-even volume V₀, the placement, its time and why it ended, its steps — and the threads the last collection copied with, with the observer\'s comparison. The start\'s knee stays reported when Tunables sets the count.');
    const stepsTable = document.createElement('table');
    stepsTable.className = 'mt-table mt-system-steps';
    const stepsHead = document.createElement('thead');
    const stepsHeadRow = document.createElement('tr');
    for (const title of ['Threads', 'Words', 'MiB', 'Time']) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = 'mt-table-head';
      th.textContent = title;
      stepsHeadRow.append(th);
    }
    stepsHead.append(stepsHeadRow);
    this.#stepsBody = document.createElement('tbody');
    this.#stepsBody.className = 'mt-system-step-rows';
    this.#stepsBody.dataset.count = '0';
    stepsTable.append(stepsHead, this.#stepsBody);
    const stepsHeading = document.createElement('h4');
    stepsHeading.className = 'mt-processes-subheading';
    stepsHeading.textContent = 'Steps: the copy beyond the caches at each count';
    copy.append(this.#list('copyThreads'), stepsHeading, stepsTable);

    const transactions = this.#section('transactions', 'Transactions over the session',
      'diag.system (RuntimeDiagnostics transactions)',
      'Diagnostics (ADR-019 N, §31: attempts and retries, conflict metadata): the session\'s transactions committed, retried — a conflict, or a wait for a grant or a pending state — and aborted by cause, counted where an attempt ends; the Processes view lists the live attempts. Counts only.');
    transactions.append(this.#list('transactions'));

    const jit = this.#section('jit', 'The JIT',
      'diag.system (RuntimeDiagnostics jit)',
      'Diagnostics (ADR-036, §31): the JIT\'s setting, the code table\'s entries and those compiled, the code\'s bytes against the region\'s size and its limit, the flushes and growths, and the exits from compiled code to the interpreter by cause — counted on each worker, shown only while MANYTALK_JIT_STATS merges them. Counts only, never a method or an address.');
    const jitParts = document.createElement('div');
    jitParts.className = 'mt-system-parts';
    jitParts.append(
      this.#part('The code region', this.#list('jit')),
      this.#part('Exits to the interpreter by cause', this.#list('jitExits')),
    );
    jit.append(jitParts);

    const counts = this.#section('counts', 'Counts',
      'diag.system (RuntimeDiagnostics ledgerCounts, actorCounts, weakReferences, levelZero)',
      'Diagnostics (§31, §31.1, §21.6): the admission ledger\'s counts with their capacities, the actors that exist, were reclaimed and may exist, the weak references the collections cleared and, under a Level 0 form, Level 0\'s counts — implementation observations outside the refinement guarantee.');
    this.#levelZeroPart = this.#part('Level 0', this.#list('levelZero'));
    this.#levelZeroPart.hidden = true;
    const other = this.#part('Other readings', this.#list('other'));
    other.hidden = true;
    const countsGrid = document.createElement('div');
    countsGrid.className = 'mt-system-parts';
    countsGrid.append(
      this.#part('Admission ledger', this.#list('ledger')),
      this.#part('Actors', this.#list('actors')),
      this.#part('Weak references', this.#list('weakReferences')),
      this.#levelZeroPart,
      other,
    );
    counts.append(countsGrid);

    const tunables = this.#section('tunables', 'Tunables',
      'diag.system tunables; system.set (RuntimeDiagnostics copyThreads:, compactionSetting:)',
      'Parameters the session may change while it runs, each with its value in force and its allowed range: a new value applies from the next collection, never inside one (ADR-032 B, D.4 and ADR-034 B.1 as amended). Where the runtime refuses a value — copy threads above the processors less one or where a seed must repeat, never while auto has switched or where the heap holds more than never from the start would — the row says why. Diagnostics: no decision of an application may depend on them.');
    const tunablesTable = document.createElement('table');
    tunablesTable.className = 'mt-table mt-system-tunables';
    const tunablesHead = document.createElement('thead');
    const tunablesHeadRow = document.createElement('tr');
    for (const title of ['Parameter', 'Option', 'In force', 'Allowed', 'New value', '', 'Result']) {
      const th = document.createElement('th');
      th.scope = 'col';
      th.className = 'mt-table-head';
      th.textContent = title;
      tunablesHeadRow.append(th);
    }
    tunablesHead.append(tunablesHeadRow);
    this.#tunableRows = document.createElement('tbody');
    this.#tunableRows.className = 'mt-system-tunable-rows';
    tunablesTable.append(tunablesHead, this.#tunableRows);
    tunables.append(tunablesTable);

    body.append(options, heap, collector, idle, local, copy, transactions, jit, counts, tunables);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-processes-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(bar, this.#collectLine, body, this.#status);
    this.#applySections();
    this.#applyCompactState();
  }
}

customElements.define('mt-system', MtSystem);
