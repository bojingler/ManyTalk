// <mt-browser>: the system browser over the image's logical reflection (§28.1) and, since M7, its
// editing half (ADR-021 D.1, D.2, D.4; §28.3, §28.6): four lists (packages, classes, protocols
// with an instance/class side switch, selectors) and a source pane.
//
// Methods (slice WS-E8.1): once a selector is selected the pane is a <textarea> (monospace, Tab
// inserts a tab, Ctrl/Cmd-S saves, Ctrl/Cmd-D, -P and -I evaluate the selection as the workspace
// does, -I opening the result in the Inspector) with Save, Revert and a Protocol field, the compile
// error marked at its line under it, the warnings listed as the workspace lists them. The
// selectors' tool bar has New method… and Remove method…. A method the class header generates —
// the class side's initializeDeclaredBindings (ADR-021 F.1) — is shown derived, read-only, without
// Save.
//
// Classes and packages (slice WS-E8.2): while a class is selected without a selector the pane shows
// its header and its comment, both editable; Save classifies the header first (code.classify, a dry
// run): an ordinary change — the comment, the category, the package under equal policies, a class
// variable added — applies in place, and so do other instance variables, which the objects that exist
// get at once (§28.3), after a question where values would go, where a method has to come along
// corrected, or where a new variable may be an old one under another name (the question box under the
// pane's buttons); a descriptor-changing one is never applied to the class
// (§28.6.1) and shows the property that decides it with Create new version (code.defineClass
// newVersion: a new class under the name, the old one retired, §28.6.2) or says why there is none,
// naming the subclasses (D37 question 12), and a refused one says why. The packages' tool bar has
// New package…, Remove… and Export as Tonel, the classes' New class… (the header template of the
// selected package), Remove… and Export as Tonel. A retired version — a class whose name a new
// version took, or a removed class (ADR-021 C.5) — is listed with its version and the mark retired,
// and shown read-only.
//
// The panes (slice WS-K9): the class pane's header and comment share its height, and the Comment
// row between them is a divider — a focusable separator, the WAI-ARIA window splitter — that the
// pointer drags and Up, Down, Home, End and Enter move (dividerSplit places it), so one grows as the
// other shrinks, each within its minimum height, and the tool bar under them stays where it is; the
// split lasts while the page lives. A lone pane — the method editor above its tool bar, the export's
// text under its own — fills its space and has no grip, which would resize nothing there.
//
// The method menu (slice WS-E9.1; ADR-022 J row 7): Method ▾ in the selectors' tool bar, or a
// selector's context menu, offers Implementors and Senders of the selected method's selector — a
// retired version's and a derived method's too, the menu changing nothing —, which open a list
// above the source pane (code.implementors, code.senders: the classes that define the selector, the
// methods whose literals hold it, a page at a time with More, the note of a selector the compiler
// inlines or sends by sendSpecial); choosing one of its methods browses it — its package, class,
// side, protocol and selector selected in the four lists —, and the list stays open, asked for
// again after every method or class change, until Close.
//
// The pane menus (slice WS-E10.1; ADR-021 D): every list has a menu — its ▾ button in the column's
// head (Package ▾, Class ▾, Protocol ▾, Method ▾) or its context menu (the right button on an item,
// which selects it first; Shift+F10 or the context-menu key on the list) —, the WAI-ARIA menu button
// as the method menu was: Up, Down, Home, End and a letter move, Enter or Space choose, Escape and a
// click elsewhere close. An entry that does not apply to the selection is shown disabled
// (menuEnabled). The tool bars' buttons moved into them: Package ▾ has Find class…, New package…,
// Remove package… and Export as Tonel; Class ▾ Class references, New class…, Remove class… and
// Export as Tonel; Protocol ▾ New protocol… and Remove protocol…; Method ▾ Implementors, Senders,
// New method… and Remove method…. What changes the view stays in the column's head: the protocols'
// Instance/Class side and the classes' Flat/Hierarchy switch, which shows the package's classes
// indented under their superclasses, a superclass of another package greyed and not selectable
// (classTree), kept with the selection. Find class… opens a dialog in the page (code.findClass:
// prefix, capitals as OC for OrderedCollection, substring), and choosing a class selects its package
// and class, keeping the side. Class references lists, in the list above the source pane, the methods
// that name the class (code.references) and, after them, marked retired, those still bound to a
// removed class of the name, with the answer's text on saving them again (slice WS-K43). New protocol… adds an empty protocol that this tab keeps in
// its sessionStorage until a method is saved into it (a protocol exists through its methods'
// categories, ADR-005, and Tonel stores none empty: mergeEmptyProtocols); Remove protocol… removes an
// empty one at once and one with methods after a confirmation naming their count, the methods
// removed with it (code.removeProtocol, every check before the first removal).
//
// Files changed on disk (ADR-035 K.8; slice WS-MV5): a bar above the status line names the files of
// the sources root that changed since the image read or wrote them — read again whenever the stream
// brings a record of the writer disk (methodOnDisk, classOnDisk, packageOnDisk), which the server's
// poll publishes every two seconds while a tab is connected — with Load from disk…, a dialog that
// shows each target's difference from the image's version to the disk's and takes the disk's
// versions in (code.diskChanges, code.loadFromDisk), a target changed in both kept as the image's
// when ticked. A save of such a class is refused conflict until then. Since slice WS-K45 a changed
// package.st is taken in too, its requirements and comment as a redefinition — an unknown
// requirement or a cycle refused with the manager's text and left as it is.
//
// Edit package… (slice WS-K45; ADR-035 K.3): in the packages' menu, the package pane opened on the
// selected package's record (code.package) — the name fixed, the requirements and the comment
// editable —, Save redefining it (code.definePackage with redefine and the base it read); a record
// changed since opens the compare view, Keep mine, Take theirs (Put mine back) and Merge as for a
// class; the manager's refusals (an unknown requirement, a cycle) show with their texts. Disabled
// for (unpackaged) and, under a project, a package of the kernel, its reason the entry's title
// (menuReason).
//
// The lists refresh on code.changed events — another tab's change; this tab's own class and package
// changes refresh what they changed themselves —, refreshPlan deciding what; an editor with unsaved
// text is never overwritten, only marked "changed elsewhere". Operations (docs/understand/architecture/web-protocol.md):
//   code.packages     {}                                      → [{ name, classes }]
//   code.classes      { package }                             → [{ name, superclass, superclassPackage, kind, category, retired, version, identityHash? }]
//   code.class        { name, identityHash? }                 → { definition, comment, retired, version, ... }
//   code.protocols    { class, side, identityHash? }          → [{ name, selectors }]
//   code.source       { class, side, selector, identityHash? } → { source, category, primitive, pragmas, epoch, generated }
//   code.save         { class, side, source, category, epoch? } → { selector, category, epoch, warnings }
//                     errors compileFailed { line, column, text }, stale { epoch }, refused { reason, properties }
//   code.removeMethod { class, side, selector }               → { epoch }
//   code.classify     { definition, package?, class?, renamed? } → { kind, properties, newVersionPossible, subclasses, text,
//                                                                 reason, objects, changes }
//   code.defineClass  { package, definition, comment, newVersion?, methods?, renamed? } → { name, kind, version, epoch, change,
//                                                                 package, variables?, objects?, changes?, report? }
//                     a refused header change carries its classification
//   code.removeClass  { name }                                → { epoch }
//   code.package      { name }                                → { name, requires, comment, temporaries, classVariables, classes, kernel, kernelText?, state }
//   code.definePackage { name, requires, comment }            → { name, epoch }
//                     { name, redefine: true, base, requires, comment } → { name, epoch, change }; errors stale { requires, comment, state, removed? }
//   code.removePackage { name }                               → { name, epoch }
//                     under manytalk serve --sources-dir every change's reply adds written, the Tonel
//                     files rewritten, and a file not written — or to delete by hand — is a warning
//                     (ADR-021 D.6; WS-E8.4): the status line names the files, the warnings list the rest
//   code.export       { name } | { package }                  → { tonel, files: [{ path, tonel }] }
//   code.implementors { selector, from?, limit? }             → { selector, kind, note, total, from, limit,
//   code.senders      { selector, from?, limit? }                 methods: [{ class, side, selector, package, protocol }] }
//   code.references   { name, from?, limit? }                 → { name, total, from, limit, methods, retired?, retiredTotal?, retiredText? }
//   code.findClass    { pattern, limit? }                     → { pattern, total, limit, classes: [{ name, package, match }] }
//   code.removeProtocol { class, side, protocol, selectors? } → { protocol, removed, epoch }; errors stale { selectors }, refused
//   code.subscribe, code.unsubscribe → true; the event code.changed { kind, class, side, selector, epoch }
// Request errors are shown in the pane; the lists reload when the connection (re)connects.
//
// The selection — package, class (a retired version by its identity hash), side, protocol and
// method — is kept in the tab's sessionStorage (`manytalk.browser`) whenever it changes and
// restored when the page loads, so a reload comes back to the method it showed (the administrator's
// decision D42, slice WS-E9.0); what no longer exists is left out as the lists reload. The classes'
// Flat/Hierarchy choice is kept with it (hierarchy), the empty protocols beside it
// (`manytalk.browser.protocols`).
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live
// in style.css under .mt-browser-* and .mt-list*. No method of this class carries a DOM method
// name (append, remove, focus, click, ...): a method named append would shadow Element.append,
// which #build relies on, and the element would render nothing (see mt-transcript.js).

import { client, selectView } from './app.js';
import { changeLog, changedBy, diffElement, lineDiff, originLabel, workspaceNumbers, writerOf } from './mt-changes.js';

/** Whether a file code.diskChanges listed is one the poll could not read (slice WS-K45b): its target is the whole file. */
function unreadFile(file) {
  return (file.targets ?? []).some((target) => target.kind === 'file');
}

/**
 * What becomes of the instance variables by now (code.classify's changes), where a save of a class was refused
 * because more would go than it says, or another method has to be corrected; null for any other refusal.
 */
function changesOfRefusal(error) {
  const classification = error?.details?.classification;
  return classification?.kind === 'layoutChanging' ? classification.changes ?? null : null;
}

/** " — wrote a, b" for a reply's written files (manytalk serve --sources-dir), or nothing. */
function writtenNote(result) {
  const written = result && Array.isArray(result.written) ? result.written : [];
  return written.length === 0 ? '' : ` — wrote ${written.join(', ')}`;
}

/** What the kind of a class's change says about the class, for a status line. */
function changeWord(kind) {
  return { classVersioned: 'got a new version', classDeclared: 'was defined', classDefined: 'was defined' }[kind] ?? 'was changed';
}

const LISTS = ['packages', 'classes', 'protocols', 'selectors'];
const SIDES = ['instance', 'class'];
const UNCLASSIFIED = 'as yet unclassified';
const UNPACKAGED = '(unpackaged)';
const METHOD_KINDS = ['methodAdded', 'methodChanged', 'methodRemoved'];
const CLASS_KINDS = ['classDeclared', 'classDefined', 'classChanged', 'classRemoved', 'classVersioned', 'packageDefined', 'packageChanged', 'packageRemoved'];
const PACKAGE_KINDS = ['packageDefined', 'packageChanged', 'packageRemoved'];
// A file on disk that differs from the image (ADR-035 K.8; slice WS-MV5): the stream's records of
// the writer disk, which change nothing in the image.
const DISK_KINDS = ['methodOnDisk', 'classOnDisk', 'packageOnDisk'];
const DISK_DELAY_MS = 300;
const NEW_METHOD_TEMPLATE = 'selector\n\t"comment"\n\t^ self';
const NEW_CLASS_NAME = 'MyClass';
const CLASS_COMMENT_HINT = 'What the class is for, what it holds, who uses it';
// An Implementors, Senders or Class references list's page and its largest request (ToolSession
// methodListLimit and methodListLimitMaximum).
const REFERENCES_PAGE = 100;
const REFERENCES_LIMIT = 1000;
// Find class's list (ToolSession findClassLimit) and the pause after a key before it asks.
const FIND_LIMIT = 50;
const FIND_DELAY_MS = 120;

// The pane menus (slice WS-E10.1): each list's ▾ button and its entries, [label, action] or null for
// a separator; menuEnabled says which apply to a selection.
const MENU_BUTTONS = { packages: 'Package ▾', classes: 'Class ▾', protocols: 'Protocol ▾', selectors: 'Method ▾' };
const MENU_ENTRIES = {
  packages: [['Find class…', 'findClass'], null,
    ['New package…', 'newPackage'], ['Edit package…', 'editPackage'], ['Remove package…', 'removePackage'], null,
    ['Export as Tonel', 'exportPackage']],
  classes: [['Class references', 'classReferences'], null, ['New class…', 'newClass'], ['Remove class…', 'removeClass'], null,
    ['Export as Tonel', 'exportClass']],
  protocols: [['New protocol…', 'newProtocol'], ['Remove protocol…', 'removeProtocol']],
  selectors: [['Implementors', 'implementors'], ['Senders', 'senders'], null, ['New method…', 'newMethod'], ['Remove method…', 'removeMethod']],
};
const MENU_TITLES = {
  packages: 'The packages\' menu: Find class, New package, Edit package, Remove package, Export as Tonel',
  classes: 'The classes\' menu: Class references, New class, Remove class, Export as Tonel',
  protocols: 'The protocols\' menu: New protocol, Remove protocol',
  selectors: 'The selected method\'s menu: its implementors and its senders, New method, Remove method',
};

const SELECTION_KEY = 'manytalk.browser';
const PROTOCOLS_KEY = 'manytalk.browser.protocols';
const UNSAVED_KEY = 'manytalk.browser.unsaved';
const UNDO_KEY = 'manytalk.browser.undo';
// Edit package…'s unsaved requirements and comment, kept for the tab (the review of slice WS-K45, 5).
const UNSAVED_PACKAGE_KEY = 'manytalk.browser.unsavedPackage';
const VIEW_NAME = 'browser';
const MARKS_INTERVAL_MS = 5000;
const NOTICE_BURST = 16;
const NO_SELECTION = { package: null, klass: null, side: 'instance', protocol: null, selector: null, classHash: null };

/**
 * The selection this tab's browser kept (slice WS-E9.0), or none: { package, klass, side,
 * protocol, selector, classHash }, every unknown or mistyped key left at its default.
 */
export function rememberedSelection() {
  let kept = null;
  try {
    kept = JSON.parse(sessionStorage.getItem(SELECTION_KEY) || 'null');
  } catch {
    kept = null;
  }
  const selection = { ...NO_SELECTION };
  if (kept && typeof kept === 'object') {
    for (const key of ['package', 'klass', 'protocol', 'selector']) {
      if (typeof kept[key] === 'string') {
        selection[key] = kept[key];
      }
    }
    if (kept.side === 'class') {
      selection.side = 'class';
    }
    if (Number.isInteger(kept.classHash)) {
      selection.classHash = kept.classHash;
    }
  }
  return selection;
}

/** Whether this tab's browser showed the classes as a hierarchy (slice WS-E10.1), kept with the selection. */
export function rememberedHierarchy() {
  try {
    const kept = JSON.parse(sessionStorage.getItem(SELECTION_KEY) || 'null');
    return kept !== null && typeof kept === 'object' && kept.hierarchy === true;
  } catch {
    return false;
  }
}

/** Keeps the selection — and the classes' Flat/Hierarchy choice — in the tab's sessionStorage, so that a reload restores it. */
function rememberSelection(selection, hierarchy = false) {
  try {
    sessionStorage.setItem(SELECTION_KEY, JSON.stringify({ ...selection, hierarchy }));
  } catch {
    // Storage unavailable: the selection lives for this page only.
  }
}

/** The empty protocols this tab keeps (slice WS-E10.1): a Map from protocolKey to protocol names. */
function rememberedEmptyProtocols() {
  const kept = new Map();
  try {
    const stored = JSON.parse(sessionStorage.getItem(PROTOCOLS_KEY) || 'null');
    if (stored !== null && typeof stored === 'object') {
      for (const [key, names] of Object.entries(stored)) {
        if (Array.isArray(names) && names.every((name) => typeof name === 'string')) {
          kept.set(key, [...names]);
        }
      }
    }
  } catch {
    // Nothing kept, or storage unavailable.
  }
  return kept;
}

/** Keeps the empty protocols in the tab's sessionStorage. */
function rememberEmptyProtocols(protocols) {
  try {
    sessionStorage.setItem(PROTOCOLS_KEY, JSON.stringify(Object.fromEntries(protocols)));
  } catch {
    // Storage unavailable: they live for this page only.
  }
}

/** The key of one side of a class among the empty protocols. */
function protocolKey(klass, side) {
  return `${klass} ${side}`;
}

/** A protocol field's or a method's category as the save names it: null for none or as yet unclassified. */
function protocolOf(text) {
  const name = typeof text === 'string' ? text.trim() : '';
  return name === '' || name === UNCLASSIFIED ? null : name;
}

/** The selector a method's source declares — unary, binary or keyword —, or null when its pattern does not read. */
export function selectorOfSource(source) {
  const text = String(source ?? '').replace(/^\s+/, '');
  const binary = /^([-+*\/\\~<>=@%|&?!,±·×÷]+)\s*[\p{L}_]/u.exec(text);
  if (binary) {
    return binary[1];
  }
  const keyword = /^(?:[\p{L}_][\p{L}0-9_]*:\s*[\p{L}_][\p{L}0-9_]*\s*)+/u.exec(text);
  if (keyword) {
    return [...keyword[0].matchAll(/([\p{L}_][\p{L}0-9_]*:)/gu)].map((match) => match[1]).join('');
  }
  const unary = /^[\p{L}_][\p{L}0-9_]*/u.exec(text);
  return unary ? unary[0] : null;
}

/** The class name a Tonel class header declares (#name : #Foo), or null. */
function classNameOfHeader(header) {
  const match = /#name\s*:\s*#?'?([A-Za-z_][A-Za-z0-9_]*)/.exec(String(header ?? ''));
  return match ? match[1] : null;
}

/** A class's header and comment as one text, for the compare view. */
function classText(definition, comment) {
  return `${definition ?? ''}\n\n"${String(comment ?? '').replace(/"/g, '""')}"`;
}

/** 'Foo >> bar', 'Foo class >> bar': an editor's method in words. */
function methodName(editing) {
  return `${editing.klass}${editing.side === 'class' ? ' class' : ''} >> ${editing.selector ?? '(new method)'}`;
}

/**
 * What the compare view says (ADR-035 K.3), given the conflict's subject, its mode — 'open' (the
 * choice to make), 'merge' (yours edited against theirs), 'kept' (yours saved over theirs, theirs
 * left in view) —, who made theirs and when, and whether the base or theirs is absent (a New pane's
 * target made meanwhile; a method removed): { heading, note, titles: { base, theirs, yours },
 * buttons }, buttons among 'keep', 'theirs', 'merge', 'close'. Pure: mirrored by
 * tools/browser_check.py.
 */
export function compareView(subject, mode, who, baseAbsent = false, theirsAbsent = false) {
  const titles = {
    base: baseAbsent ? 'Base: none — your pane was a new one' : 'Base: what you started from',
    theirs: theirsAbsent ? `Theirs: removed by ${who}` : `Theirs: by ${who}`,
    yours: 'Yours: your unsaved text',
  };
  if (mode === 'merge') {
    return { heading: `Merging ${subject} with the version by ${who}`, note: 'Edit yours in the editor below against theirs: Save saves it over theirs.', titles, buttons: ['close'] };
  }
  if (mode === 'kept') {
    return { heading: `Saved yours over the version of ${subject} by ${who}`, note: 'Theirs, which yours replaced, stays in view here until you close it.', titles, buttons: ['close'] };
  }
  const heading = theirsAbsent
    ? `${subject} was removed by ${who} while you edited it`
    : baseAbsent ? `${subject} exists in the image (${who}), and your pane is a new one` : `${subject} changed by ${who} while you edited it`;
  return {
    heading,
    note: 'Nothing is overwritten unseen: Keep mine saves yours over theirs, Take theirs shows theirs (yours kept for Put mine back), Merge edits yours against theirs.',
    titles,
    buttons: ['keep', 'theirs', 'merge', 'close'],
  };
}

/**
 * Who among the MCP workspaces depends on a list's item (changes.marks' answer `marks`; ADR-035
 * K.3): the owners' words, sorted and each once — a package's from the registrations naming it or
 * a class of it, a class's from those naming the class and the whole-package registrations of its
 * package, a selector's from the method's registration and the whole-class and whole-package
 * registrations that cover it (since slice WS-MV3b, WS-MV2's review: a coarse registration names
 * its own owners, wholeClasses and wholePackages from a name to them, never every owner of the
 * class or package); a protocol and a retired class none. `context` is { package, klass, side,
 * value, name, retired } of the list and the item. Pure: mirrored by tools/browser_check.py.
 */
export function markOf(marks, list, context) {
  if (marks === null || typeof marks !== 'object') {
    return [];
  }
  const table = (key) => (marks[key] && typeof marks[key] === 'object' && !Array.isArray(marks[key]) ? marks[key] : {});
  const of = (key, name) => (Array.isArray(table(key)[name]) ? table(key)[name] : []);
  let owners = [];
  if (list === 'packages') {
    owners = of('packages', context.value);
  } else if (list === 'classes') {
    if (context.retired === 'true') {
      return [];
    }
    owners = [...of('classes', context.name ?? context.value), ...of('wholePackages', context.package)];
  } else if (list === 'selectors') {
    owners = [
      ...of('methods', `${context.klass} ${context.side} ${context.value}`),
      ...of('wholeClasses', context.klass),
      ...of('wholePackages', context.package),
    ];
  }
  return [...new Set(owners)].sort();
}

function storedObject(key) {
  try {
    const kept = JSON.parse(sessionStorage.getItem(key) || 'null');
    return kept && typeof kept === 'object' ? kept : null;
  } catch {
    return null;
  }
}

function storeObject(key, value) {
  try {
    if (value === null) {
      sessionStorage.removeItem(key);
    } else {
      sessionStorage.setItem(key, JSON.stringify(value));
    }
  } catch {
    // Storage unavailable: the text lives for this page only.
  }
}

/** The unsaved text the tab keeps for its editor across a reload (manytalk.browser.unsaved), or null. */
function rememberedUnsaved() {
  return storedObject(UNSAVED_KEY);
}

function rememberUnsaved(entry) {
  storeObject(UNSAVED_KEY, entry);
}

function forgetUnsaved() {
  storeObject(UNSAVED_KEY, null);
}

function forgetUnsavedPackage() {
  storeObject(UNSAVED_PACKAGE_KEY, null);
}

/** The text Take theirs set aside (manytalk.browser.undo), or null. */
function rememberedUndo() {
  return storedObject(UNDO_KEY);
}

function rememberUndo(entry) {
  storeObject(UNDO_KEY, entry);
}

function forgetUndo() {
  storeObject(UNDO_KEY, null);
}

/**
 * What a code.changed event asks the browser to refresh, given its selection (ADR-021 C.7): the
 * lists ('protocols' of the shown class and side for a method change there; 'tree' — the packages,
 * the selected package's classes and the shown class's protocols, keeping the pane — for a class or
 * package change; null otherwise) and the source pane ('reload' when the shown method changed under
 * an unmodified editor, 'mark' when the editor holds unsaved text, 'removed' when the shown method
 * was removed; for the shown class, 'class' when it changed or got a new version under an
 * unmodified pane, 'classMark' when the pane holds unsaved text, 'classRemoved' when it was
 * removed; null otherwise). A method change this tab made itself (`own`) refreshes the lists only,
 * a class or package change it made nothing — the operation that made it refreshes. A retired
 * version shown (selection.classHash) takes no event: an event names a class by its name, which
 * finds the class bound to it. Pure: the browser check tests it on synthetic events
 * (tools/tests/test_browser_check.py).
 */
export function refreshPlan(selection, data, own = false, dirty = false) {
  const kind = String(data.kind ?? '');
  const retired = (selection.classHash ?? null) !== null;
  if (METHOD_KINDS.includes(kind)) {
    if (retired || data.class !== selection.klass || data.side !== selection.side) {
      return { lists: null, source: null };
    }
    const shown = selection.selector !== null && selection.selector === data.selector;
    if (!shown || own) {
      return { lists: 'protocols', source: null };
    }
    if (kind === 'methodRemoved') {
      return { lists: 'protocols', source: 'removed' };
    }
    return { lists: 'protocols', source: dirty ? 'mark' : 'reload' };
  }
  if (CLASS_KINDS.includes(kind)) {
    if (own) {
      return { lists: null, source: null };
    }
    const shown = !PACKAGE_KINDS.includes(kind) && !retired && selection.klass !== null && data.class === selection.klass;
    if (!shown) {
      return { lists: 'tree', source: null };
    }
    if (kind === 'classRemoved') {
      return { lists: 'tree', source: 'classRemoved' };
    }
    return { lists: 'tree', source: dirty ? 'classMark' : 'class' };
  }
  return { lists: null, source: null };
}

/**
 * The text of the marker under the textarea for a compileFailed error (ADR-021 D.1, D.4): the
 * position and message, the offending line as written, and a caret under its column (the line's
 * own tabs copied, so the caret aligns at any tab size). Without a usable position, the message
 * alone. Pure: tested without a browser.
 */
export function compileErrorMarker(source, line, column, text) {
  const lines = String(source ?? '').split('\n');
  if (!Number.isInteger(line) || line < 1 || line > lines.length) {
    return `compile error: ${text}`;
  }
  const shown = lines[line - 1];
  const where = Number.isInteger(column) && column >= 1 ? Math.min(column, shown.length + 1) : 1;
  const caret = `${shown.slice(0, where - 1).replace(/[^\t]/g, ' ')}^`;
  return `line ${line}, column ${where}: ${text}\n${shown}\n${caret}`;
}

/**
 * What the class pane shows for a classification (code.classify's answer; ADR-021 C.4, C.5, D.1)
 * and what Save does with it: { kind, apply, offer, properties, label } — apply for an ordinary
 * change (the comment, edited apart from the header, counts as one: C.4's comment row) and for other
 * instance variables, which the objects that exist get too (layoutChanging; §28.3, D274), which Save
 * sends as the header change in place, after a question where there is one; neither, and no sentence, where
 * the question is first whether a new variable is an old one (open); offer for a descriptor-changing change a new version may
 * apply (Create new version); neither for no change, a descriptor-changing change without a new
 * version — the subclasses named (D37 question 12) — or a refused one; label the sentence the pane
 * shows, with the classification's reason where it has one: what to write instead. Pure: mirrored and tested by tools/tests/test_browser_check.py for every kind.
 */
export function classificationView(classification, commentChanged = false) {
  const kind = String(classification?.kind ?? '');
  const properties = Array.isArray(classification?.properties) ? classification.properties.map(String) : [];
  const subclasses = Array.isArray(classification?.subclasses) ? classification.subclasses.map(String) : [];
  const possible = classification?.newVersionPossible === true;
  const text = String(classification?.text ?? '');
  const reason = typeof classification?.reason === 'string' ? classification.reason : null;
  const changes = classification?.changes ?? null;
  if (changes?.open === true) {
    return { kind: 'open', apply: false, offer: false, properties, label: '' };
  }
  if (kind === 'layoutChanging') {
    return { kind, apply: true, offer: false, properties,
      label: (changes?.added ?? []).length > 0 ? 'A new variable holds nil in every object that existed, until something is stored there.' : '' };
  }
  if (kind === 'noChange' || kind === 'ordinary') {
    const changed = commentChanged && !properties.includes('comment') ? [...properties, 'comment'] : properties;
    if (changed.length === 0) {
      return { kind: 'noChange', apply: false, offer: false, properties: changed,
        label: 'No change: the header reads as the class is.' };
    }
    return { kind: 'ordinary', apply: true, offer: false, properties: changed,
      label: `An ordinary change (${changed.join(', ')}): applied in place.` };
  }
  if (kind === 'descriptorChanging') {
    const head = reason === null
      ? `The existing class can't take this change (${properties.join(', ')})`
      : `The existing class can't take this change: ${reason}`;
    if (possible) {
      return { kind, apply: false, offer: true, properties,
        label: `${head}. Create new version makes a new class of this name with this header; the old one is retired, and its objects keep it.` };
    }
    if (reason !== null) {
      // The image's sentence says the reason, and after it why there is no new version, if that helps.
      return { kind, apply: false, offer: false, properties, label: `${text.slice(0, 1).toUpperCase()}${text.slice(1)}.` };
    }
    const why = subclasses.length > 0
      ? `a new version of a class with subclasses is refused — ${subclasses.join(', ')} would stay under the retired class`
      : (text.includes('; ') ? text.slice(text.lastIndexOf('; ') + 2) : text);
    return { kind, apply: false, offer: false, properties, label: `${head}, and there is no new version: ${why}.` };
  }
  if (kind === 'refused') {
    return { kind, apply: false, offer: false, properties, label: `Refused (${properties.join(', ')}): ${text}` };
  }
  return { kind, apply: false, offer: false, properties, label: `Not classified (${kind || 'no kind'}): ${text}` };
}

/** `limit`; `limit` and `owner`; `a`, `b` and `c`: names as they follow each other in a sentence, each in backticks. */
function namesText(names) {
  const quoted = names.map((name) => `\`${name}\``);
  const last = quoted.length - 1;
  return last > 0 ? `${quoted.slice(0, last).join(', ')} and ${quoted[last]}` : quoted.join('');
}

/** `1 object`, `12,408 objects`. */
function countText(count, what = 'object') {
  return `${count.toLocaleString('en-US')} ${what}${count === 1 ? '' : 's'}`;
}

/**
 * What goes with the variables `removed` ([{ name, objects }], code.classify's changes), as the question
 * says it: "412 objects have a value in `limit`. Remove it, and the values are gone."; null where no
 * object has a value other than nil in any of them. Pure: mirrored by tools/browser_check.py.
 */
export function lossText(removed) {
  const held = removed.filter((each) => each.objects !== 0);
  if (held.length === 0) {
    return null;
  }
  const parts = held.map(({ name, objects }) => (Number.isInteger(objects)
    ? `${countText(objects)} ${objects === 1 ? 'has' : 'have'} a value in \`${name}\``
    : `objects may have a value in \`${name}\``));
  const text = parts.length > 1 ? `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}` : parts[0];
  const value = held.length === 1 && held[0].objects === 1 ? 'value is' : 'values are';
  return `${text.slice(0, 1).toUpperCase()}${text.slice(1)}. Remove ${held.length === 1 ? 'it' : 'them'}, and the ${value} gone.`;
}

/**
 * Which methods have to come along corrected, and what to do: `users` of code.classify's changes, those
 * without a why use a variable that goes, the others can't take a new name by themselves. Pure: mirrored
 * by tools/browser_check.py.
 */
export function usersText(users) {
  const methods = new Set(users.map(nameOfUser));
  const gone = users.filter((each) => !each.why);
  const stuck = users.filter((each) => each.why);
  const parts = [];
  if (gone.length > 0) {
    const count = new Set(gone.map(nameOfUser)).size;
    parts.push(`${countText(count, 'method')} ${count === 1 ? 'uses' : 'use'} ${namesText([...new Set(gone.map((each) => each.variable))])}.`);
  }
  if (stuck.length > 0) {
    parts.push(`${countText(stuck.length, 'method')} can't take the new name without you.`);
  }
  parts.push(methods.size === 1 ? 'Correct it here, and it is saved together with the class.' : 'Correct them here, and they are saved together with the class.');
  return parts.join(' ');
}

/** `Account >> fee`, `Account class >> fee`: a method as code.classify's changes name it. */
function nameOfUser({ class: klass, side, selector }) {
  return `${klass}${side === 'class' ? ' class' : ''} >> ${selector}`;
}

/** `text`, in which names stand in backticks, as the nodes of a paragraph: each name as code. */
function withNames(text) {
  return text.split('`').map((part, index) => {
    if (index % 2 === 0) {
      return document.createTextNode(part);
    }
    const code = document.createElement('code');
    code.textContent = part;
    return code;
  });
}

/** `text` without the backticks around its names, for the status line. */
function plainNames(text) {
  return String(text).replace(/`/g, '');
}

/** A Tonel string literal: the text in single quotes, a quote doubled. */
function tonelString(text) {
  return `'${String(text).replace(/'/g, "''")}'`;
}

/**
 * The header New class… opens for the selected package (ADR-021 D.1): an identity class named
 * MyClass under IdentityObject (one of the roots of Object, F.7), no instance variables yet, the
 * package's name as its category. Pure: tested without a browser.
 */
export function newClassTemplate(packageName) {
  return [
    'Class {',
    `\t#name : #${NEW_CLASS_NAME},`,
    '\t#superclass : #IdentityObject,',
    '\t#instVars : [ ],',
    `\t#category : ${tonelString(packageName)}`,
    '}',
  ].join('\n');
}

/**
 * The detail the classes list shows beside a class's name (code.classes' entry): its kind when it
 * is no identity class, its version when it is not the first, and the mark retired with its
 * version for a retired one (ADR-021 C.5: listed with a retired mark and its version). Pure.
 */
export function classDetail(entry) {
  const parts = [];
  if (entry.kind && entry.kind !== 'identity') {
    parts.push(String(entry.kind));
  }
  const version = Number.isInteger(entry.version) ? entry.version : 1;
  if (entry.retired === true) {
    parts.push(`v${version} retired`);
  } else if (version > 1) {
    parts.push(`v${version}`);
  }
  return parts.join(' · ');
}

/** The value a classes list item carries: the name for the class bound to it, name@hash for a retired version. */
export function classKey(name, classHash = null) {
  return classHash === null || classHash === undefined ? String(name) : `${name}@${classHash}`;
}

/**
 * Where the divider between the class definition and the comment puts the boundary (slice WS-K9;
 * the WAI-ARIA window splitter): the definition `wanted` pixels high, clamped so that each pane
 * keeps its minimum height (`min`) within the two panes' `total`, the comment the rest, and
 * `split`, the definition's per cent of the height the two grow into beyond their bases (`base`:
 * padding and border) — the class pane's --mt-browser-split, which puts the boundary exactly there
 * and keeps the proportion when the window's height changes; null when nothing is laid out. Pure:
 * mirrored and tested by tools/tests/test_browser_check.py.
 */
export function dividerSplit(wanted, total, header, comment) {
  const high = Math.max(header.min, total - comment.min);
  const height = Math.min(Math.max(wanted, header.min), high);
  const growable = total - header.base - comment.base;
  const split = growable > 0 ? Math.min(100, Math.max(0, (100 * (height - header.base)) / growable)) : null;
  return { header: height, comment: total - height, split };
}

/**
 * One method of an Implementors or Senders list (code.implementors, code.senders; ADR-022 J row 7,
 * slice WS-E9.1): its label `Class >> selector` (`Class class >> selector` on the class side) and
 * its detail `package · protocol` — what the browser navigates by. Pure: mirrored and tested by
 * tools/tests/test_browser_check.py.
 */
export function referenceLabel(row) {
  const side = row.side === 'class' ? ' class' : '';
  return {
    label: `${row.class}${side} >> ${row.selector}`,
    detail: [row.package, row.protocol].filter((part) => typeof part === 'string' && part !== '').join(' · '),
  };
}

/**
 * The heading of an Implementors or Senders list: what it lists, the selector, and how many of
 * the answer's total methods it shows (`shown`). Pure: mirrored and tested by
 * tools/tests/test_browser_check.py.
 */
export function referencesHeading(operation, answer, shown) {
  const total = Number.isInteger(answer.total) ? answer.total : shown;
  const count = shown >= total ? `${total} method${total === 1 ? '' : 's'}` : `${shown} of ${total} methods`;
  if (operation === 'code.references') {
    return `References to ${answer.name}  ·  ${count}`;
  }
  const what = operation === 'code.senders' ? 'Senders' : 'Implementors';
  return `${what} of #${answer.selector}  ·  ${count}`;
}

/**
 * Whether a pane menu's entry (its action, MENU_ENTRIES) applies to the selection (slice WS-E10.1):
 * `state` is { package, klass, classHash, protocol, selector, readOnly, kernelPackage } — readOnly the
 * method editor showing a derived method or a retired version's, kernelPackage whether the selected
 * package is the kernel's under a project (code.packages' kernel; slice WS-K45), whose record Edit
 * package… does not change (ADR-035 B.5). Find class and New package always; what reads a
 * class or a method (Export as Tonel, Class references, Implementors, Senders) the class bound to its
 * name, or a selector, for which the reading menus serve a retired version's method too; what changes
 * a class (New and Remove protocol, New method, Remove class) the class bound to its name — never a
 * retired version —, and what changes a package a package of the registry, never (unpackaged). An
 * entry that does not apply is shown disabled. Pure: mirrored and tested by
 * tools/tests/test_browser_check.py.
 */
export function menuEnabled(action, state) {
  const realPackage = state.package !== null && state.package !== UNPACKAGED;
  const boundClass = state.klass !== null && (state.classHash ?? null) === null;
  switch (action) {
    case 'findClass':
    case 'newPackage':
      return true;
    case 'removePackage':
    case 'newClass':
      return realPackage;
    case 'editPackage':
      return realPackage && state.kernelPackage !== true;
    case 'exportPackage':
      return state.package !== null;
    case 'classReferences':
    case 'removeClass':
    case 'exportClass':
    case 'newProtocol':
    case 'newMethod':
      return boundClass;
    case 'removeProtocol':
      return boundClass && state.protocol !== null;
    case 'implementors':
    case 'senders':
      return state.selector !== null;
    case 'removeMethod':
      return boundClass && state.selector !== null && state.readOnly !== true;
    default:
      return false;
  }
}

/**
 * Why a pane menu's entry is disabled for the selection, the entry's title, or null when it applies
 * or says nothing more than its being disabled (slice WS-K45): Edit package… for no package,
 * (unpackaged) and a package of the kernel under a project. Pure: mirrored and tested by
 * tools/tests/test_browser_check.py.
 */
export function menuReason(action, state) {
  if (action !== 'editPackage' || menuEnabled(action, state)) {
    return null;
  }
  if (state.package === null) {
    return 'Select a package to edit its requirements and comment';
  }
  if (state.package === UNPACKAGED) {
    return `${UNPACKAGED} holds the classes declared at run time: it has no record to edit`;
  }
  return `${state.package} is a package of the kernel: under a project its record is the release's and is never changed`;
}

/**
 * A package's record as one text, for the compare view (slice WS-K45): its requirements on the first
 * line, its comment after a blank line. Pure: mirrored by tools/browser_check.py.
 */
export function packageText(requires, comment) {
  return `requires ${(requires ?? []).join(' ') || '(none)'}\n\n${comment ?? ''}`;
}

/** The requirements a package pane's field names, in order: names separated by spaces or commas. */
function requiresOf(text) {
  return String(text ?? '').split(/[\s,]+/).filter(Boolean);
}

/**
 * The classes pane's hierarchy (slice WS-E10.1): code.classes' entries (sorted by name) as rows
 * { entry, name, depth, foreign, package } — each class indented under its superclass when the
 * package has that class bound to its name, and the classes whose superclass is of another package
 * under a row of that superclass (foreign, entry null, package its superclassPackage), not
 * selectable, which places them; the superclasses in name order, a class without one first at depth
 * 0, the subclasses in name order. A retired version is listed under its superclass and takes no
 * subclass: the classes name their superclass by name, which finds the class bound to it. Pure:
 * mirrored and tested by tools/tests/test_browser_check.py.
 */
export function classTree(entries) {
  const bound = new Set(entries.filter((entry) => entry.retired !== true).map((entry) => entry.name));
  const children = new Map();
  const foreign = new Map();
  for (const entry of entries) {
    const parent = typeof entry.superclass === 'string' ? entry.superclass : null;
    if (parent !== null && parent !== entry.name && bound.has(parent)) {
      children.set(parent, [...(children.get(parent) ?? []), entry]);
    } else {
      const key = parent ?? '';
      const group = foreign.get(key) ?? { package: entry.superclassPackage ?? null, entries: [] };
      group.entries.push(entry);
      foreign.set(key, group);
    }
  }
  const rows = [];
  const seen = new Set();
  const visit = (entry, depth) => {
    rows.push({ entry, name: entry.name, depth, foreign: false, package: null });
    if (entry.retired === true || seen.has(entry.name)) {
      return;
    }
    seen.add(entry.name);
    for (const child of children.get(entry.name) ?? []) {
      visit(child, depth + 1);
    }
  };
  for (const key of [...foreign.keys()].sort()) {
    const group = foreign.get(key);
    if (key !== '') {
      rows.push({ entry: null, name: key, depth: 0, foreign: true, package: group.package });
    }
    for (const entry of group.entries) {
      visit(entry, key === '' ? 0 : 1);
    }
  }
  return rows;
}

/**
 * The protocols list of one side of a class with the empty protocols this tab keeps (slice
 * WS-E10.1; ADR-005: a protocol exists through its methods' categories, and Tonel stores none
 * empty): code.protocols' entries as they come, each name of `empty` not among them inserted where
 * its name sorts (code-point order, as the image sorts), as { name, selectors: [], empty: true }.
 * Pure: mirrored and tested by tools/tests/test_browser_check.py.
 */
export function mergeEmptyProtocols(protocols, empty) {
  const merged = [...protocols];
  const names = new Set(protocols.map((entry) => entry.name));
  for (const name of [...empty].sort()) {
    if (names.has(name)) {
      continue;
    }
    const at = merged.findIndex((entry) => entry.name > name);
    merged.splice(at === -1 ? merged.length : at, 0, { name, selectors: [], empty: true });
    names.add(name);
  }
  return merged;
}

/** The offset of (line, column) in `source`, for selecting a compile error in a textarea. */
function offsetOf(source, line, column) {
  const lines = String(source ?? '').split('\n');
  let offset = 0;
  for (let i = 0; i < Math.min(line - 1, lines.length); i += 1) {
    offset += lines[i].length + 1;
  }
  const inLine = Math.max(0, Math.min((column ?? 1) - 1, (lines[line - 1] ?? '').length));
  return offset + inLine;
}

/** The arguments that address a class: its name, and the identity hash of a retired version. */
function classArgs(name, classHash, extra = {}) {
  return classHash === null || classHash === undefined ? { ...extra, name } : { ...extra, name, identityHash: classHash };
}

/** The arguments that address one side of a class (code.protocols, code.source). */
function sideArgs(klass, side, classHash, extra = {}) {
  const args = { ...extra, class: klass, side };
  if (classHash !== null && classHash !== undefined) {
    args.identityHash = classHash;
  }
  return args;
}

class MtBrowser extends HTMLElement {
  #lists = {};
  #sideButtons = [];
  #heading = null;
  #text = null;
  #editor = null;
  #editBar = null;
  #saveButton = null;
  #revertButton = null;
  #editNote = null;
  #protocolInput = null;
  #classPane = null;
  #headerEditor = null;
  #commentEditor = null;
  #packageCount = 0;
  // Whether the pane shows the line on where to begin.
  #starting = false;
  #divider = null;
  #dividerDrag = null;
  #dividerRestore = null;
  #classBar = null;
  #newVersionButton = null;
  #classificationBox = null;
  // The question before a save, under the pane's buttons: its box, and while one is open { settle, saving }.
  #questionBox = null;
  /** Where a question about the class pane's class is asked (#ask), and the one that is open, if any; the same for a class that is loaded from disk. */
  #classPlace = null;
  #loadPlace = null;
  /** What was written into the questions' methods and isn't saved yet: a class's name to { method: { source, base } }. */
  #corrections = new Map();
  #classFailure = null;
  #classNotes = null;
  #packagePane = null;
  #packageName = null;
  #packageRequires = null;
  #packageComment = null;
  #packageDefine = null;
  // Edit package…'s form (slice WS-K45): { name, base: { requires, comment, state } } while the
  // package pane edits a package's record, null while it defines a new one.
  #packageForm = null;
  // The packages code.packages marks the kernel's (under a project; slice WS-K45).
  #kernelPackages = new Set();
  #marker = null;
  #warnings = null;
  #exportPane = null;
  #exportFiles = null;
  #exportText = null;
  #menus = {};
  #openMenuName = null;
  #menuOpener = null;
  #closeMenuOnPointer = null;
  #viewButtons = [];
  #hierarchy = rememberedHierarchy();
  #classEntries = [];
  #protocolEntries = [];
  #emptyProtocols = rememberedEmptyProtocols();
  #dialog = null;
  #dialogTitle = null;
  #dialogHint = null;
  #dialogInput = null;
  #dialogList = null;
  #dialogStatus = null;
  #dialogAccept = null;
  #dialogMode = null;
  #dialogRows = [];
  #dialogActive = -1;
  #dialogGeneration = 0;
  #dialogTimer = null;
  #dialogSearch = null;
  #referencesPane = null;
  #referencesHeading = null;
  #referencesNote = null;
  #referencesList = null;
  #referencesMore = null;
  #references = null;
  #referencesGeneration = 0;
  #referencesRefreshing = false;
  #referencesStale = false;
  #status = null;
  #unsubscribe = [];
  #generation = 0;
  #treeGeneration = 0;
  #selection = rememberedSelection();
  #classInfo = null;
  #editing = null;
  #classEditing = null;
  #classification = null;
  #packageEditing = false;
  #exporting = null;
  #watched = null;
  #watchFailed = false;
  #comparePane = null;
  #compareHeading = null;
  #compareNote = null;
  #compareColumns = null;
  #compareButtons = {};
  #conflict = null;
  #undoButtons = [];
  #followBanner = null;
  #followText = null;
  #following = null;
  #marks = null;
  #marksTimer = 0;
  #marksPending = false;
  #unsavedTimer = 0;
  #resyncing = false;
  #resyncAgain = null;
  #followPending = null;
  #newPaneRestored = false;
  #followRunning = false;
  #referencesWanted = null;
  #notices = [];
  #diskBar = null;
  #diskText = null;
  #diskFiles = [];
  #diskTimer = null;
  #diskGeneration = 0;
  #loadDialog = null;
  #loadList = null;
  #loadStatus = null;
  #loadApply = null;
  #loadFiles = [];
  #noticesRunning = false;
  #gapsHeard = 0;

  connectedCallback() {
    if (this.#text === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          this.#onConnected();
        } else {
          this.#stopMarks();
        }
      }),
      client.events.on('changes.changed', (data) => {
        if (data && data.view === VIEW_NAME) {
          this.#takeNotice(data);
        }
      }),
      client.events.on('changes.gap', (data) => {
        if (data && data.view === VIEW_NAME) {
          this.#onGap(data);
        }
      }),
      changeLog.events.on('change', (data) => this.#onStreamChange(data)),
      workspaceNumbers.events.on('known', () => this.#applyMarks()),
      // The project's floor changed (ADR-035 K.7; slice WS-MV10): what the writer before changed is
      // listed in the bar of Load from disk…, read again.
      client.events.on('session.floor', () => this.#scheduleDisk()),
      client.events.on('client.worked', () => {
        if (this.#starting) {
          this.#showStart();
        }
      }),
      // A file changed on disk (ADR-035 K.8; slice WS-MV5): the bar of Load from disk… is read again.
      changeLog.events.on('change', (data) => {
        if (data && DISK_KINDS.includes(String(data.kind ?? ''))) {
          this.#scheduleDisk();
        }
      }),
      // The stream missed changes, or the image is another run (the review of slice WS-MV2, m2, m3):
      // this tab's own evaluations reach no view, so the lists and the open editor are read again.
      changeLog.events.on('reset', (info) => {
        if (info && info.reason !== 'load' && client.isConnected) {
          this.#resync(info.reason === 'life' ? 'the image is another run' : 'the stream of changes had a gap');
        }
      }),
    );
    document.addEventListener('mt-view', this.#onView);
    if (client.isConnected) {
      this.#onConnected();
    } else {
      this.#showText('Connecting to the image…', '');
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    document.removeEventListener('mt-view', this.#onView);
    this.#stopMarks();
  }

  /** The current selection: package, klass (class name), side, protocol, selector, classHash (a retired version's identity hash, else null). */
  get selection() {
    return { ...this.#selection };
  }

  /** What the method editor holds: { klass, side, selector (null for a new method), epoch, source, category, readOnly, note }, or null. */
  get editing() {
    return this.#editing === null ? null : { ...this.#editing };
  }

  /** Whether the method editor holds unsaved text: its source or its protocol differs from what it loaded (ADR-035 K.3: the protocol field counts). */
  get isDirty() {
    return this.#editing !== null && !this.#editing.readOnly
      && (this.#editor.value !== this.#editing.source || protocolOf(this.#protocolInput.value) !== protocolOf(this.#editing.category));
  }

  /** What the class pane edits: { mode ('edit' or 'new'), klass, package, definition, comment }, or null. */
  get classEditing() {
    return this.#classEditing === null ? null : { ...this.#classEditing };
  }

  /** Whether the class pane's header or comment differs from what it loaded. */
  get isClassDirty() {
    return this.#classEditing !== null
      && (this.#headerEditor.value !== this.#classEditing.definition || this.#commentEditor.value !== this.#classEditing.comment);
  }

  /** The class pane's last classification as classificationView answered it, or null. */
  get classification() {
    return this.#classification === null ? null : { ...this.#classification };
  }

  /** Whether a question waits for its answer before the class is saved. */
  get isAsking() {
    return this.#classPlace.question !== null;
  }

  /** Whether the classes pane shows the hierarchy (true) or the flat list (slice WS-E10.1). */
  get hierarchy() {
    return this.#hierarchy;
  }

  /** The empty protocols this tab keeps for the selected class and side (slice WS-E10.1). */
  get emptyProtocols() {
    const { klass, side, classHash } = this.#selection;
    return klass === null || classHash !== null ? [] : [...(this.#emptyProtocols.get(protocolKey(klass, side)) ?? [])];
  }

  /** The open pane menu: { pane, entries: [{ label, action, enabled }] }, or null (slice WS-E10.1). */
  get openMenu() {
    if (this.#openMenuName === null) {
      return null;
    }
    const items = [...this.#menus[this.#openMenuName].menu.querySelectorAll('[role="menuitem"]')];
    return { pane: this.#openMenuName, entries: items.map((item) => ({
      label: item.textContent, action: item.dataset.action, enabled: item.getAttribute('aria-disabled') !== 'true' })) };
  }

  /**
   * What differs on disk as the bar shows it, and the Load from disk… dialog (ADR-035 K.8; slice
   * WS-MV5): { shown, text, files: [{ path, hash, targets: [{ key, state }] }], dialog: { open,
   * files: [{ path, targets: [{ key, state, keep }] }], status } }. For the browser check.
   */
  get disk() {
    const files = this.#diskFiles.map((file) => ({ path: file.path, hash: file.hash,
      targets: (file.targets ?? []).map((target) => ({ key: target.key, state: target.state })) }));
    const open = this.#loadDialog !== null && this.#loadDialog.open;
    const keeps = open ? [...this.#loadList.querySelectorAll('input[type="checkbox"]')] : [];
    return {
      shown: this.#diskBar !== null && !this.#diskBar.hidden,
      text: this.#diskText === null ? '' : this.#diskText.textContent,
      files,
      dialog: { open, status: this.#loadStatus === null ? '' : this.#loadStatus.textContent,
        files: this.#loadFiles.map((file) => ({ path: file.path, targets: (file.targets ?? []).map((target) => ({
          key: target.key, state: target.state,
          keep: keeps.some((box) => box.dataset.path === file.path && box.dataset.key === target.key && box.checked) })) })) },
    };
  }

  /** The bar of Load from disk… read again soon (several records of one poll come together). */
  #scheduleDisk() {
    clearTimeout(this.#diskTimer);
    this.#diskTimer = setTimeout(() => this.#refreshDisk(), DISK_DELAY_MS);
  }

  /**
   * The bar of Load from disk… (ADR-035 K.8): code.diskChanges — the files of the sources root that
   * changed on disk since the image read or wrote them, a hand edit, a checkout, Claude Code's own
   * Edit, another process — named with their targets, or the bar hidden when none differs or the
   * server grants no sources root.
   */
  async #refreshDisk() {
    const generation = ++this.#diskGeneration;
    let files = [];
    try {
      const answer = await client.request('code.diskChanges', {});
      files = Array.isArray(answer?.files) ? answer.files : [];
    } catch {
      files = [];
    }
    if (generation !== this.#diskGeneration) {
      return;
    }
    this.#diskFiles = files;
    if (files.length === 0) {
      this.#diskBar.hidden = true;
      this.#diskText.textContent = '';
      return;
    }
    const named = files.map((file) => `${file.path} (${(file.targets ?? []).map((target) => target.key).join(', ')})`);
    this.#diskText.textContent = `Changed on disk since the image read or wrote ${files.length === 1 ? 'it' : 'them'}: ${named.join('; ')}. Saves of these classes are refused until the files are taken in.`;
    this.#diskBar.hidden = false;
  }

  /**
   * Load from disk… (ADR-035 K.8; slice WS-MV5): the dialog that shows what changed on disk — each
   * file's targets with the difference from the image's version to the disk's, a target changed in
   * both with Keep the image's version, which is then written over the file — and takes the disk's
   * versions into the image (code.loadFromDisk), writing nothing; a file that changed again since
   * the dialog read it is taken in by none, and says so.
   */
  async loadFromDisk() {
    this.#closeMenu(false);
    this.#loadStatus.textContent = 'Reading the files…';
    this.#loadList.replaceChildren();
    this.#loadFiles = [];
    this.#loadApply.disabled = true;
    if (!this.#loadDialog.open) {
      this.#loadDialog.showModal();
    }
    let files = [];
    try {
      const answer = await client.request('code.diskChanges', {});
      files = Array.isArray(answer?.files) ? answer.files : [];
    } catch (error) {
      this.#loadStatus.textContent = `${error.tag ?? 'error'}: ${error.text ?? error}`;
      return;
    }
    this.#loadFiles = files;
    if (files.length === 0) {
      this.#loadStatus.textContent = 'Nothing differs on disk: the files are what the image read or wrote.';
      // The bar named files that differ no more (the review of slice WS-K45, 6): it goes too.
      this.#refreshDisk();
      return;
    }
    for (const file of files) {
      const item = document.createElement('li');
      item.className = 'mt-browser-load-file';
      const path = document.createElement('h4');
      path.className = 'mt-browser-load-path';
      path.textContent = file.path;
      item.append(path);
      for (const target of file.targets ?? []) {
        const row = document.createElement('div');
        row.className = 'mt-browser-load-target';
        const label = document.createElement('p');
        label.className = 'mt-browser-load-key';
        const what = target.state === 'both' ? 'changed on disk and in the image' : 'changed on disk';
        // A file the poll could not read (kind file; the review of slice WS-K45b, 1): nothing takes it in.
        label.textContent = target.kind === 'file'
          ? target.problem
            ? `no build takes this file: ${target.problem} — mend that, and load again; until then the rest of the file waits too, and nothing of it is loaded`
            : `${target.key}: does not read as Tonel (or is too large for a poll) — fix the file, or restart from the files; it is not loaded`
          : `${target.key}: ${what}${target.disk === null ? ' — removed on disk' : ''}`;
        row.append(label);
        if (target.state === 'both') {
          const keep = document.createElement('label');
          keep.className = 'mt-browser-load-keep';
          const box = document.createElement('input');
          box.type = 'checkbox';
          box.dataset.path = file.path;
          box.dataset.key = target.key;
          keep.append(box, document.createTextNode(' Keep the image\'s version (written over the file)'));
          row.append(keep);
        }
        if (target.kind !== 'file') {
          row.append(diffElement(lineDiff(target.image, target.disk), 'mt-diff mt-browser-load-diff'));
        }
        item.append(row);
      }
      this.#loadList.append(item);
    }
    const loadable = files.filter((file) => !unreadFile(file));
    this.#loadStatus.textContent = loadable.length === 0
      ? 'Nothing here can be loaded: fix the files, or restart from the files.'
      : 'The image takes the files\' versions above; nothing is written but what you keep.';
    this.#loadApply.disabled = loadable.length === 0;
  }

  /**
   * Load from disk's Load: code.loadFromDisk of the files as the dialog read them, then the lists and the bar read
   * again. Where a class header in a file would take values from objects, or has a new variable in the place of an old
   * one, nothing is taken in before the person has answered for each such file (#askLoad; §28.3, D274). A file
   * whose question is cancelled is left out, and stays listed; the others are loaded.
   */
  async #applyLoad() {
    const keeps = [...this.#loadList.querySelectorAll('input[type="checkbox"]')];
    let files = this.#loadFiles.filter((file) => !unreadFile(file)).map((file) => ({ path: file.path, hash: file.hash ?? null,
      keep: keeps.filter((box) => box.dataset.path === file.path && box.checked).map((box) => box.dataset.key) }));
    const said = { renamed: {}, removed: {} };
    const left = [];
    let result = null;
    while (result === null) {
      if (files.length === 0) {
        this.#loadApply.disabled = this.#loadFiles.every(unreadFile);
        this.#loadStatus.textContent = left.length === 0 ? '' : `Nothing was loaded: ${left.join(', ')} ${left.length === 1 ? 'stays' : 'stay'} as the image has ${left.length === 1 ? 'it' : 'them'}.`;
        return;
      }
      this.#loadApply.disabled = true;
      this.#loadStatus.textContent = 'Taking the files in…';
      try {
        result = await client.request('code.loadFromDisk', { files, ...said });
      } catch (error) {
        const questions = error.details?.questions ?? [];
        if (questions.length === 0 || questions.some(({ changes }) => changes === null)) {
          this.#loadStatus.textContent = `${error.tag ?? 'error'}: ${error.message || error}`;
          this.#loadApply.disabled = false;
          return;
        }
        for (const { path, class: klass, changes } of questions) {
          const answer = await this.#askLoad(path, klass, changes);
          if (!this.#loadDialog.open) {
            this.#setStatus('Nothing was loaded from disk.', 'idle');
            return;
          }
          if (answer === null) {
            left.push(path);
            files = files.filter((file) => file.path !== path);
            delete said.renamed[klass];
            delete said.removed[klass];
          } else {
            Object.assign(said.renamed, answer.renamed === null ? {} : { [klass]: answer.renamed });
            Object.assign(said.removed, answer.removed === null ? {} : { [klass]: answer.removed });
          }
        }
      }
    }
    const states = [
      ...(result.files ?? []).map((file) => `${file.path}: ${file.state === 'adopted' ? 'taken in' : file.state === 'changedAgain' ? 'changed again — read it again' : file.state}`),
      ...left.map((path) => `${path}: not loaded`),
      ...(result.reports ?? []).map((each) => `${each.class}: ${plainNames(each.text)}`),
    ];
    const refused = (result?.refused ?? []).map((each) => `${each.target}: ${plainNames(each.text)}`);
    this.#loadStatus.textContent = [...states, ...refused].join('; ');
    if (refused.length === 0 && (result?.files ?? []).every((file) => file.state === 'adopted' || file.state === 'inSync' || file.state === 'returned')) {
      this.#loadDialog.close();
    }
    this.#refreshDisk();
    await this.refresh();
    this.#setStatus(`Loaded from disk: ${[...states, ...refused].join('; ')}${writtenNote(result)}`, refused.length === 0 ? 'idle' : 'error');
    this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
  }

  /**
   * Asks about the header of the class `klass` in the file `path`, in the dialog, what Save asks about one that is
   * written here: whether a new variable is an old one under another name, or whether values may go. Answers what
   * code.loadFromDisk is told, { renamed, { old: new } or null; removed, { name: objects } or null }, or null
   * when the person leaves the file out.
   */
  async #askLoad(path, klass, changes) {
    const numbers = (gone) => Object.fromEntries(gone.map(({ name, objects }) => [name, objects ?? 0]));
    const about = `\`${path}\` changes the variables of \`${klass}\`.`;
    if (changes.open) {
      const names = await this.#askNames(changes, this.#loadPlace, [about]);
      return names === null ? null
        : { renamed: names.renamed, removed: names.told ? numbers(changes.removed.filter(({ name }) => !(name in names.renamed))) : null };
    }
    const agreed = await this.#ask((settle) => ({
      text: [about, lossText(changes.removed)],
      danger: true,
      buttons: [this.#button('Remove', 'Load the file, and take the values away', () => settle(true))],
    }), this.#loadPlace);
    return agreed === true ? { renamed: null, removed: numbers(changes.removed) } : null;
  }

  /** The bar of Load from disk… and its dialog (ADR-035 K.8), built once. */
  #buildDisk() {
    this.#diskBar = document.createElement('div');
    this.#diskBar.className = 'mt-toolbar mt-browser-disk';
    this.#diskBar.setAttribute('role', 'status');
    this.#diskBar.hidden = true;
    this.#diskText = document.createElement('span');
    this.#diskText.className = 'mt-browser-disk-text';
    this.#diskBar.append(this.#diskText, this.#button('Load from disk…', 'Show what changed on disk and take it into the image', () => this.loadFromDisk()));
    const dialog = document.createElement('dialog');
    dialog.className = 'mt-browser-dialog mt-browser-load';
    dialog.setAttribute('aria-labelledby', 'browser-load-title');
    const title = document.createElement('h3');
    title.className = 'mt-browser-dialog-title';
    title.id = 'browser-load-title';
    title.textContent = 'Load from disk';
    const hint = document.createElement('p');
    hint.className = 'mt-browser-dialog-hint';
    hint.textContent = 'What changed in the files since the image read or wrote them, each with its difference from the image\'s version to the disk\'s. Load takes the disk\'s versions into the image; a target changed in both keeps the image\'s version when you tick it.';
    this.#loadList = document.createElement('ul');
    this.#loadList.className = 'mt-browser-load-list';
    this.#loadStatus = document.createElement('p');
    this.#loadStatus.className = 'mt-browser-dialog-status';
    this.#loadStatus.setAttribute('role', 'status');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-browser-dialog-bar';
    this.#loadApply = this.#button('Load', 'Take the files\' versions into the image', () => this.#applyLoad());
    bar.append(this.#loadApply, this.#button('Cancel', 'Close without a change (Escape)', () => this.#loadDialog.close()));
    const box = document.createElement('div');
    box.className = 'mt-browser-question';
    box.setAttribute('role', 'group');
    box.setAttribute('aria-labelledby', 'browser-load-question');
    box.hidden = true;
    dialog.append(title, hint, this.#loadList, box, this.#loadStatus, bar);
    this.#loadDialog = dialog;
    this.#loadPlace = {
      box, pane: dialog, question: null, save: 'Load', along: 'too, in its file as well', cancelTitle: 'Leave this file out: it stays listed, and the image stays as it is',
      opened: () => {
        this.#loadStatus.textContent = 'Nothing is loaded yet.';
      },
      cancelled: () => {},
    };
    dialog.addEventListener('close', () => this.#closeQuestion(null, this.#loadPlace));
  }

  /** The dialog of Find class… or New protocol…: { mode, open, value, rows, active, status }, or null when it is closed. */
  get dialog() {
    if (this.#dialog === null || !this.#dialog.open) {
      return null;
    }
    return { mode: this.#dialogMode, open: true, value: this.#dialogInput.value, rows: this.#dialogRows.map((row) => ({ ...row })),
      active: this.#dialogActive, status: this.#dialogStatus.textContent };
  }

  /** Reloads the package list and re-applies the current selection as far as it still exists. */
  async refresh() {
    const generation = ++this.#generation;
    const previous = { ...this.#selection };
    this.#setStatus('Loading packages', 'busy');
    try {
      const packages = await client.request('code.packages');
      if (generation !== this.#generation) {
        return;
      }
      const names = packages.map((entry) => entry.name);
      this.#fillPackages(packages, previous.package);
      this.#setStatus('', 'idle');
      if (previous.package !== null && names.includes(previous.package)) {
        await this.selectPackage(previous.package, previous);
        if (!this.#newPaneRestored && generation === this.#generation) {
          this.#newPaneRestored = true;
          this.#restoreUnsavedNewPane();
        }
      } else {
        this.#selection = { package: null, klass: null, side: previous.side, protocol: null, selector: null, classHash: null };
        this.#fillList('classes', [], null);
        this.#fillList('protocols', [], null);
        this.#fillList('selectors', [], null);
        this.#packageCount = names.length;
        this.#showStart();
      }
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /**
   * The pane before anything is selected: what to do here, and until somebody has worked in a tool of
   * this page a line on where to begin (`client.hasWorked`).
   */
  #showStart() {
    const here = `${this.#packageCount} packages. Select a package to browse its classes, or define one with New package….`;
    const begin = 'New here? Press Workspace at the top, type  3 + 4  and press Print it.';
    this.#showText(client.hasWorked ? here : `${here}\n\n${begin}`, 'Browser');
    this.#starting = !client.hasWorked;
  }

  /** Selects a package and loads its classes; `restore` re-applies a deeper selection. */
  async selectPackage(name, restore = null) {
    this.#selection = { package: name, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
    this.#classInfo = null;
    this.#protocolEntries = [];
    this.#markSelected('packages', name);
    this.#fillList('classes', [], null);
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#updateTools();
    this.#setStatus(`Loading classes of ${name}`, 'busy');
    try {
      const classes = await client.request('code.classes', { package: name });
      if (this.#selection.package !== name) {
        return;
      }
      this.#fillClasses(classes);
      this.#setStatus('', 'idle');
      const key = restore ? classKey(restore.klass, restore.classHash ?? null) : null;
      const wanted = restore && classes.find((entry) => this.#keyOf(entry) === key);
      if (wanted) {
        await this.selectClass(wanted.name, restore, wanted.retired ? wanted.identityHash : null);
      } else if (classes.length === 0) {
        this.#showText(`No class in ${name} yet: New class… defines one.`, name);
      } else {
        this.#showText(`${classes.length} classes in ${name}. Select a class to see its definition.`, name);
      }
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /** Selects a class — the one bound to the name, or the retired version `classHash` names — and shows it with the protocols of the side. */
  async selectClass(name, restore = null, classHash = null) {
    this.#selection = { ...this.#selection, klass: name, protocol: null, selector: null, classHash };
    this.#protocolEntries = [];
    this.#markSelected('classes', classKey(name, classHash));
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#updateTools();
    this.#setStatus(`Loading ${name}`, 'busy');
    try {
      const [info, protocols] = await Promise.all([
        client.request('code.class', classArgs(name, classHash)),
        client.request('code.protocols', sideArgs(name, this.#selection.side, classHash)),
      ]);
      if (this.#selection.klass !== name || this.#selection.classHash !== classHash) {
        return;
      }
      this.#classInfo = info;
      this.#showClass(info);
      const shown = this.#fillProtocols(protocols);
      this.#setStatus('', 'idle');
      if (restore && shown.some((entry) => entry.name === restore.protocol)) {
        this.selectProtocol(restore.protocol);
        const protocol = shown.find((entry) => entry.name === restore.protocol);
        if (restore.selector && protocol.selectors.includes(restore.selector)) {
          await this.selectSelector(restore.selector);
        }
      }
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /** Switches between the instance and the class side of the selected class. */
  async selectSide(side) {
    if (!SIDES.includes(side) || side === this.#selection.side) {
      return;
    }
    this.#selection = { ...this.#selection, side, protocol: null, selector: null };
    this.#protocolEntries = [];
    for (const button of this.#sideButtons) {
      button.setAttribute('aria-pressed', String(button.dataset.side === side));
    }
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#updateTools();
    const { klass: name, classHash } = this.#selection;
    if (name === null) {
      return;
    }
    this.#setStatus(`Loading ${name} ${side} side`, 'busy');
    try {
      const protocols = await client.request('code.protocols', sideArgs(name, side, classHash));
      if (this.#selection.klass !== name || this.#selection.side !== side) {
        return;
      }
      this.#fillProtocols(protocols);
      this.#returnToClass();
      this.#setStatus('', 'idle');
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Selects a protocol: lists its selectors (already loaded with the protocols). */
  selectProtocol(name) {
    const item = this.#lists.protocols.querySelector(`[data-value="${cssEscape(name)}"]`);
    if (!item) {
      return;
    }
    this.#selection = { ...this.#selection, protocol: name, selector: null };
    this.#markSelected('protocols', name);
    const selectors = JSON.parse(item.dataset.selectors);
    this.#fillList('selectors', selectors.map((selector) => ({ value: selector, label: selector })), null);
    this.#returnToClass();
    this.#updateTools();
  }

  /** Selects a selector and shows the method source in the editor (read-only for a derived method or a retired version's). */
  async selectSelector(selector) {
    const { klass, side, classHash } = this.#selection;
    if (klass === null) {
      return;
    }
    this.#selection = { ...this.#selection, selector };
    this.#markSelected('selectors', selector);
    this.#updateTools();
    this.#setStatus(`Loading ${klass}${side === 'class' ? ' class' : ''}>>${selector}`, 'busy');
    try {
      const method = await client.request('code.source', sideArgs(klass, side, classHash, { selector }));
      if (this.#selection.klass !== klass || this.#selection.side !== side || this.#selection.selector !== selector) {
        return;
      }
      this.#showMethod(klass, side, selector, method);
      this.#setStatus('', 'idle');
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /** Opens the editor on a method template for the selected class, side and protocol. */
  newMethod() {
    const { klass, side, protocol, classHash } = this.#selection;
    if (klass === null || classHash !== null) {
      return;
    }
    this.#selection = { ...this.#selection, selector: null };
    this.#markSelected('selectors', null);
    this.#updateTools();
    this.#editing = {
      klass, side, selector: null, epoch: null, source: NEW_METHOD_TEMPLATE, category: protocol ?? null, readOnly: false, note: null,
    };
    this.#heading.textContent = `${klass}${side === 'class' ? ' class' : ''} >> (new method)`;
    this.#showEditor(NEW_METHOD_TEMPLATE, protocol ?? UNCLASSIFIED);
    this.#editor.setSelectionRange(0, 'selector'.length);
    this.#editor.focus();
    this.#setStatus('Type the method and press Save (Ctrl/Cmd-S).', 'idle');
  }

  /**
   * Saves the editor's text as a method of the class and side it was opened on (code.save), on the
   * editor's base (ADR-035 K.3): the epoch the method was read at, or — a New method pane's — absent,
   * so that a save is refused stale when the method changed, or was made, since; a stale refusal
   * opens the compare view rather than letting a second save overwrite unseen. Answers whether it saved.
   */
  async save() {
    const editing = this.#editing;
    if (editing === null || editing.readOnly) {
      return false;
    }
    const source = this.#editor.value;
    const category = this.#protocolInput.value.trim();
    const args = { class: editing.klass, side: editing.side, source, category: category || null };
    if (editing.selector === null) {
      args.absent = true;
    } else if (Number.isInteger(editing.epoch)) {
      args.epoch = editing.epoch;
    }
    this.#clearMarker();
    this.#setStatus('Saving', 'busy');
    try {
      const result = await client.request('code.save', args);
      const selector = String(result.selector);
      forgetUnsaved();
      if (this.#conflict !== null && this.#conflict.mode === 'merge') {
        this.closeCompare();
      }
      const warnings = Array.isArray(result.warnings) ? result.warnings : [];
      this.#setWarnings(warnings);
      this.#setStatus(`Saved ${editing.klass}${editing.side === 'class' ? ' class' : ''} >> ${selector}${writtenNote(result)}`, 'result');
      await this.#reloadMethod(editing.klass, editing.side, selector, result.category ?? UNCLASSIFIED);
      // Showing the method again has cleared them, and a file that was not written stands among them.
      this.#setWarnings(warnings);
      return true;
    } catch (error) {
      await this.#showSaveError(error, source);
      return false;
    }
  }

  /** Reloads the shown method's source (or the template of a new method), dropping the edits. */
  async revert() {
    const editing = this.#editing;
    if (editing === null) {
      return;
    }
    this.#clearMarker();
    this.#setWarnings([]);
    this.closeCompare();
    forgetUnsaved();
    if (editing.selector === null) {
      this.#editor.value = NEW_METHOD_TEMPLATE;
      this.#setStatus('Reverted to the template.', 'idle');
      return;
    }
    await this.selectSelector(editing.selector);
    this.#setStatus(`Reverted ${editing.klass} >> ${editing.selector} to the image's source.`, 'idle');
  }

  /** Removes the selected method after a confirmation (code.removeMethod). */
  async removeMethod() {
    const { klass, side, selector, protocol, classHash } = this.#selection;
    if (klass === null || selector === null || classHash !== null || this.#editing?.readOnly) {
      return;
    }
    const name = `${klass}${side === 'class' ? ' class' : ''} >> ${selector}`;
    if (!window.confirm(`Remove ${name} from the image?`)) {
      return;
    }
    this.#setStatus(`Removing ${name}`, 'busy');
    try {
      const result = await client.request('code.removeMethod', { class: klass, side, selector });
      this.#setStatus(`Removed ${name}${writtenNote(result)}`, 'result');
      this.#selection = { ...this.#selection, selector: null };
      await this.#reloadProtocols(protocol, null);
      // After the pane is drawn anew, which clears them.
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Opens the class pane on New class…'s header template for the selected package (code.defineClass on Save). */
  newClass() {
    const pkg = this.#selection.package;
    if (pkg === null || pkg === UNPACKAGED) {
      return;
    }
    this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
    this.#markSelected('classes', null);
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#classInfo = null;
    const template = newClassTemplate(pkg);
    this.#heading.textContent = `${pkg}  ·  (new class)`;
    delete this.#heading.dataset.changed;
    this.#editing = null;
    this.#classEditing = { mode: 'new', klass: null, package: pkg, definition: template, comment: '' };
    this.#showClassEditor(template, '', '');
    const start = template.indexOf(NEW_CLASS_NAME);
    this.#headerEditor.setSelectionRange(start, start + NEW_CLASS_NAME.length);
    this.#headerEditor.focus();
    this.#updateTools();
    this.#setStatus(`Write the class's header and comment, then Save (Ctrl/Cmd-S). The class goes into the package ${pkg}.`, 'idle');
  }

  /**
   * Saves the class pane (Ctrl/Cmd-S there): a new class is defined (code.defineClass); an existing
   * class's header is classified first (code.classify), an ordinary change applied in place, other
   * instance variables given to the class and to the objects that exist (the status line says what
   * happened to how many), a descriptor-changing one offered as a new version or refused with its reason
   * (classificationView). Before values go, or a method has to be corrected, or where a new variable may
   * be an old one under another name, a question is asked (§28.3, D274); the answer is whether the class
   * was saved, once it is answered.
   */
  async saveClass() {
    const editing = this.#classEditing;
    if (editing === null) {
      return false;
    }
    const definition = this.#headerEditor.value;
    const comment = this.#commentEditor.value;
    this.#clearMarker();
    this.#closeQuestion();
    this.#setWarnings([]);
    this.#showClassification(null);
    if (editing.mode === 'new') {
      return this.#defineClass(editing, definition, comment, false);
    }
    const commentChanged = comment !== editing.comment;
    if (definition === editing.definition && !commentChanged) {
      this.#setStatus(`Nothing to save: the header and the comment of ${editing.klass} are as loaded.`, 'idle');
      return false;
    }
    this.#setStatus(`Classifying the header of ${editing.klass}`, 'busy');
    const classify = async (renamed) => {
      const args = { definition, package: editing.package, class: editing.klass };
      try {
        const answer = await client.request('code.classify', renamed === null ? args : { ...args, renamed });
        return this.#classEditing === editing ? answer : null;
      } catch (error) {
        await this.#showClassError(error, definition);
        return null;
      }
    };
    let names = { renamed: null, told: false };
    let classification = await classify(null);
    if (classification?.changes?.open === true) {
      names = await this.#askNames(classification.changes);
      if (names === null || this.#classEditing !== editing) {
        return false;
      }
      classification = await classify(names.renamed);
    }
    if (classification === null) {
      return false;
    }
    const view = this.renderClassification(classification, commentChanged);
    if (!view.apply) {
      this.#setStatus(classificationStatus(view), view.kind === 'noChange' ? 'idle' : view.offer ? 'changed' : 'error');
      return false;
    }
    return this.#saveTold(editing, definition, comment, view, names, classification.changes);
  }

  /**
   * Saves the class pane's header, once the person knows what goes with it: how many objects have a value in
   * a variable that goes, and which methods have to be corrected. The save says what they were told, and is
   * refused where more goes by then, or another method uses the variable: then it is asked again with what is
   * so now. Answers whether the class was saved.
   */
  async #saveTold(editing, definition, comment, view, names, changes) {
    let { removed = [], users = [] } = changes ?? {};
    let told = names.told;
    let more = false;
    for (;;) {
      const loss = told ? null : lossText(removed);
      const numbers = Object.fromEntries(removed.map(({ name, objects }) => [name, objects ?? 0]));
      const save = (methods) => this.#defineClass(editing, definition, comment, false, view, { renamed: names.renamed, removed: numbers, methods });
      const asks = loss !== null || users.length > 0;
      const saved = asks
        ? await this.#askRemoval({ klass: editing.klass, loss, more, users, removes: removed.length > 0 }, save)
        : await save([]);
      if (saved === true) {
        this.#corrections.delete(editing.klass);
        if (asks) {
          this.#headerEditor.focus({ preventScroll: true });
        }
        return true;
      }
      const now = this.#classEditing === editing ? changesOfRefusal(this.#classFailure) : null;
      if (saved === null || now === null) {
        return false;
      }
      more = removed.some(({ name, objects }) => now.removed.some((each) => each.name === name && each.objects > (objects ?? 0)));
      told = told && !more;
      removed = now.removed;
      const known = new Set(users.map(nameOfUser));
      users = [...users, ...now.users.filter((each) => !known.has(nameOfUser(each)))];
    }
  }

  /**
   * Asks whether a new variable is an old one under another name, where the header leaves one out and
   * has another: { renamed: { old: new }, told }, or null when the person cancels. One of each is a question
   * with Yes and No; several are one question with a choice for each that is missing, which also says what
   * would be gone (told), and has none made beforehand: a pairing by position would be taken for a proposal.
   * It is asked in `place`, beneath the sentences `about`.
   */
  #askNames(changes, place = this.#classPlace, about = []) {
    const removed = changes.removed;
    const added = changes.added;
    const users = [...new Set((changes.users ?? []).map(nameOfUser))];
    const count = countText(users.length, 'method');
    if (removed.length === 1 && added.length === 1) {
      const [old, name] = [removed[0].name, added[0]];
      const note = `${count} ${users.length === 1 ? `uses \`${old}\` and gets` : `use \`${old}\` and get`} the new name ${place.along}: ${users.join(', ')}.`;
      return this.#ask((settle) => ({
        text: [...about, `Is \`${name}\` the new name of \`${old}\`?`, ...(users.length === 0 ? [] : [note])],
        buttons: [
          this.#button('Yes, its values stay', `Call ${old} ${name} from now on, in every object and in every method`, () => settle({ renamed: { [old]: name }, told: false })),
          this.#button(`No, remove ${old} and add ${name}`, `${name} is another variable and holds nil`, () => settle({ renamed: {}, told: false })),
        ],
      }), place);
    }
    const open = '?';
    const choices = removed.map(({ name, objects }) => {
      const row = document.createElement('tr');
      const head = document.createElement('th');
      head.scope = 'row';
      head.append(...withNames(`\`${name}\``));
      const select = document.createElement('select');
      select.className = 'mt-browser-question-choice';
      select.setAttribute('aria-label', `What becomes of ${name}`);
      select.add(new Option('choose…', open));
      for (const each of added) {
        select.add(new Option(`is called ${each} now`, each));
      }
      select.add(new Option('is removed', ''));
      const note = document.createElement('td');
      const cell = document.createElement('td');
      cell.append(select);
      row.append(head, cell, note);
      return { name, objects, select, note, row };
    });
    const fresh = document.createElement('p');
    const save = this.#button(place.save, `${place.save} the class so`, () => settled({
      renamed: Object.fromEntries(choices.filter(({ select }) => select.value !== '').map(({ name, select }) => [name, select.value])), told: true,
    }));
    let settled = null;
    const show = () => {
      for (const { name, objects, select, note } of choices) {
        const text = select.value === open ? '' : select.value !== '' ? 'its values stay' : lossText([{ name, objects }]) ?? 'no object has a value in it';
        note.replaceChildren(...withNames(text));
      }
      const left = added.filter((name) => !choices.some(({ select }) => select.value === name));
      save.disabled = choices.some(({ select }) => select.value === open);
      fresh.hidden = left.length === 0 || save.disabled;
      fresh.replaceChildren(...withNames(`${namesText(left)} ${left.length === 1 ? 'is new and holds' : 'are new and hold'} nil.`));
    };
    for (const { select } of choices) {
      select.addEventListener('change', () => {
        // A name has one variable: of the one that had it until now it is open again.
        for (const other of choices) {
          if (other.select !== select && select.value !== '' && other.select.value === select.value) {
            other.select.value = open;
          }
        }
        show();
      });
    }
    show();
    const table = document.createElement('table');
    table.className = 'mt-browser-question-names';
    const body = document.createElement('tbody');
    body.append(...choices.map(({ row }) => row));
    table.append(body);
    const note = `${count} ${users.length === 1 ? 'uses' : 'use'} what is missing, and get${users.length === 1 ? 's' : ''} the new name of each variable that has one: ${users.join(', ')}.`;
    return this.#ask((settle) => {
      settled = settle;
      return {
        text: [...about, `${namesText(removed.map(({ name }) => name))} ${removed.length === 1 ? 'is' : 'are'} missing in the header, and ${namesText(added)} ${added.length === 1 ? 'is' : 'are'} new. What becomes of ${removed.length === 1 ? 'it' : 'each'}?`],
        content: [table, fresh, ...(users.length === 0 ? [] : [this.#questionText(note)])],
        buttons: [save],
      };
    }, place);
  }

  /**
   * Asks before a save that takes values away, or that needs methods corrected: `loss`, the sentence about
   * the values, or null, with `more` where there are more than it was asked about before, and `users`, the
   * methods to correct, each with its source to edit here. What is written there is kept for the class
   * `klass` until it is saved or the page is closed (#corrections). `save` is sent with the methods, each with
   * the source that the person saw as its base: one that somebody else saved meanwhile is replaced by none,
   * and theirs is shown beneath. The question stays open while the save is refused for a method, or nobody
   * answers. Answers true when the class was saved, false when it has to be asked anew or another question is
   * open, null when the person cancels.
   */
  async #askRemoval({ klass, loss, more = false, users, removes }, save) {
    const methods = [...new Map(users.map((each) => [nameOfUser(each), each])).values()];
    const kept = this.#corrections.get(klass) ?? new Map();
    let again = false;
    const editors = [];
    for (const each of methods) {
      let found = {};
      try {
        found = await client.request('code.source', { class: each.class, side: each.side, selector: each.selector });
      } catch {
        // Gone meanwhile, or without a source here: written anew.
      }
      const name = nameOfUser(each);
      const before = kept.get(name);
      again ||= before !== undefined;
      const label = document.createElement('label');
      label.append(...withNames(`\`${name}\`${each.why ? ` ${each.why}` : ''}`));
      const editor = document.createElement('textarea');
      editor.className = 'mt-browser-question-source';
      editor.spellcheck = false;
      const fit = () => {
        editor.rows = Math.min(10, editor.value.split('\n').length);
      };
      label.append(editor);
      const entry = { ...each, editor, label, block: document.createElement('div'), category: found.category ?? null, base: null };
      // `source`, what the method is now, is the base of what is written from here on; where it differs from
      // the one that a text of theirs was written over, it is shown beneath.
      entry.take = (source, over) => {
        entry.base = source;
        entry.theirs?.remove();
        if (over !== undefined && over !== source) {
          entry.theirs = this.#theirMethod(name, source, () => {
            editor.value = source;
            keep();
            entry.theirs.remove();
            editor.focus();
          });
          entry.block.append(entry.theirs);
        }
      };
      const keep = () => {
        fit();
        kept.set(name, { source: editor.value, base: entry.base });
        this.#corrections.set(klass, kept);
      };
      const source = typeof found.source === 'string' ? found.source : null;
      editor.value = before?.source ?? source ?? '';
      editor.addEventListener('input', keep);
      entry.block.append(label);
      entry.take(source, before?.base);
      fit();
      editors.push(entry);
    }
    const problem = this.#questionText('');
    problem.className = 'mt-browser-question-problem';
    problem.setAttribute('role', 'alert');
    problem.hidden = true;

    return this.#ask((settle, question) => ({
      text: [
        ...(loss === null ? [] : [more ? `There are more values by now. ${loss}` : loss]),
        ...(methods.length === 0 ? [] : [usersText(users)]),
        ...(again ? ['What you wrote here before is still here.'] : []),
      ],
      content: editors.map(({ block }) => block),
      problem,
      danger: loss !== null,
      kept: () => kept.size > 0,
      buttons: [this.#button(removes ? 'Remove' : 'Save', removes ? 'Save the class without it' : 'Save the class with these methods', async () => {
        question.saving = true;
        this.#questionBox.inert = true;
        const saved = await save(editors.map(({ class: owner, side, editor, category, base }) => ({ class: owner, side, source: editor.value, category, base })));
        this.#questionBox.inert = false;
        question.saving = false;
        const failure = this.#classFailure;
        if (saved || this.#classPlace.question !== question || changesOfRefusal(failure) !== null || failure?.details?.definition !== undefined) {
          settle(saved);
          return;
        }
        problem.replaceChildren(...withNames(failure?.message ?? 'The class was not saved.'));
        problem.hidden = false;
        for (const now of failure?.details?.methods ?? []) {
          const entry = editors.find((each) => nameOfUser(each) === nameOfUser(now));
          entry?.take(now.source, entry.base);
          entry?.block.scrollIntoView({ block: 'nearest' });
        }
        question.button.focus({ preventScroll: true });
      })],
    }));
  }

  /** What somebody else has saved as the method `name` meanwhile, or that it is gone, beneath the person's own text. */
  #theirMethod(name, source, take) {
    const box = document.createElement('div');
    box.className = 'mt-browser-question-theirs';
    if (source === null) {
      box.append(this.#questionText(`Somebody has removed \`${name}\` meanwhile. Saved here, yours is there again.`));
      return box;
    }
    const text = document.createElement('pre');
    text.textContent = source;
    box.append(this.#questionText(`Somebody else has saved \`${name}\` meanwhile. Theirs is now:`), text,
      this.#button('Take theirs', `Put their ${name} into the field`, take));
    return box;
  }

  /**
   * Opens the question box of `place` (the class pane's, #classPlace) with what `build` answers for the function
   * that settles it: { text, paragraphs in which names stand in backticks; content, nodes; problem, one that is
   * always in sight; buttons; danger; kept, whether something that was written there is kept }, and a Cancel. Answers what the question was settled
   * with, null for Cancel, Escape, an edit of the header and another class shown meanwhile.
   */
  #ask(build, place = this.#classPlace) {
    this.#closeQuestion(null, place);
    return new Promise((resolve) => {
      const question = { saving: false, settle: resolve, kept: () => false, button: null };
      place.question = question;
      const settle = (answer) => {
        if (place.question === question) {
          this.#closeQuestion(answer, place);
        } else {
          resolve(answer);
        }
      };
      const { text, content = [], problem = null, buttons, danger = false, kept } = build(settle, question);
      question.kept = kept ?? question.kept;
      question.button = buttons[0];
      const paragraphs = text.map((each) => this.#questionText(each));
      paragraphs[0].id = place.box.getAttribute('aria-labelledby');
      const bar = document.createElement('div');
      bar.className = 'mt-browser-question-buttons';
      const cancel = this.#button('Cancel', place.cancelTitle, () => {
        settle(null);
        place.cancelled(question);
      });
      if (danger) {
        buttons[0].classList.add('mt-button-danger');
      }
      bar.append(...buttons, cancel);
      const body = document.createElement('div');
      body.className = 'mt-browser-question-body';
      body.append(...paragraphs, ...content);
      place.box.replaceChildren(body, ...(problem === null ? [] : [problem]), bar);
      place.box.onkeydown = (event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          cancel.click();
        } else if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 's') {
          event.preventDefault();
          event.stopPropagation();
          // What takes values away is pressed, and not saved in passing.
          if (danger) {
            buttons[0].focus();
          } else {
            buttons[0].click();
          }
        }
      };
      place.box.hidden = false;
      place.pane.dataset.asking = '';
      place.opened();
      // Where something would be gone, Enter takes nothing away.
      (danger ? cancel : place.box.querySelector('textarea, select') ?? buttons[0]).focus({ preventScroll: true });
    });
  }

  #questionText(text) {
    const paragraph = document.createElement('p');
    paragraph.append(...withNames(text));
    return paragraph;
  }

  /** Closes the question of `place`, if one is open, with `answer`. One whose save is under way settles itself. */
  #closeQuestion(answer = null, place = this.#classPlace) {
    const { question } = place;
    if (question === null) {
      return;
    }
    place.question = null;
    place.box.hidden = true;
    delete place.pane.dataset.asking;
    place.box.replaceChildren();
    if (!question.saving) {
      question.settle(answer);
    }
  }

  /** What the status line says after a question about the class: that the corrected methods are kept, if any was. */
  #keptNote(question) {
    return question.kept() ? ' Your corrected methods are kept for the next Save.' : '';
  }

  /** Create new version: the class pane's header defined as a new version of the class (code.defineClass newVersion: true; ADR-021 C.5). */
  async createNewVersion() {
    const editing = this.#classEditing;
    if (editing === null || editing.mode !== 'edit') {
      return;
    }
    this.#clearMarker();
    this.#closeQuestion();
    await this.#defineClass(editing, this.#headerEditor.value, this.#commentEditor.value, true);
  }

  /** Reloads the class pane from the image (or the template of a new class), dropping the edits. */
  async revertClass() {
    const editing = this.#classEditing;
    if (editing === null) {
      return;
    }
    this.#clearMarker();
    this.#closeQuestion();
    this.#setWarnings([]);
    this.#showClassification(null);
    this.closeCompare();
    forgetUnsaved();
    if (editing.mode === 'new') {
      this.#headerEditor.value = editing.definition;
      this.#commentEditor.value = editing.comment;
      this.#setStatus('Reverted to the template.', 'idle');
      return;
    }
    try {
      const info = await client.request('code.class', classArgs(editing.klass, null));
      if (this.#classEditing !== editing) {
        return;
      }
      this.#classInfo = info;
      this.#showClass(info);
      this.#setStatus(`Reverted ${editing.klass} to the image's header and comment.`, 'idle');
    } catch (error) {
      this.#showError(error);
    }
  }

  /**
   * Shows `classification` (code.classify's answer) in the class pane as classificationView renders
   * it — the sentence, the deciding properties, Create new version when a new version is possible —
   * and answers the view; without a classification, hides it. No request: the browser check renders
   * synthetic classifications through it.
   */
  renderClassification(classification, commentChanged = false) {
    if (classification === null) {
      this.#showClassification(null);
      return null;
    }
    const view = classificationView(classification, commentChanged);
    this.#showClassification(view);
    return view;
  }

  /** Removes the selected class after a confirmation (code.removeClass); it stays listed, retired. */
  async removeSelectedClass() {
    const { klass, classHash } = this.#selection;
    if (klass === null || classHash !== null) {
      return;
    }
    if (!window.confirm(`Remove the class ${klass} from the image? Its name is unbound; its instances and the code that names it keep it, and it stays listed, retired.`)) {
      return;
    }
    this.#setStatus(`Removing ${klass}`, 'busy');
    try {
      const result = await client.request('code.removeClass', { name: klass });
      this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
      this.#classEditing = null;
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed ${klass}: it stays listed as retired while anything holds it${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not removed', error), 'error', tagOf(error));
    }
  }

  /** Opens the package pane: New package…'s name, requirements and comment (code.definePackage on Define). */
  newPackage() {
    this.#editing = null;
    this.#classEditing = null;
    this.closeCompare();
    this.#packageEditing = true;
    this.#packageForm = null;
    this.#heading.textContent = '(new package)';
    delete this.#heading.dataset.changed;
    this.#hidePanes();
    this.#text.dataset.kind = 'package';
    this.#showPackageMode();
    this.#packageName.value = '';
    this.#packageRequires.value = 'Kernel-Objects';
    this.#packageComment.value = '';
    this.#packagePane.hidden = false;
    this.#packageName.focus();
    this.#setStatus('Name the package, the packages it requires and its comment, then Define.', 'idle');
  }

  /** Defines the package the package pane describes (code.definePackage) and selects it. */
  async definePackage() {
    if (!this.#packageEditing) {
      return;
    }
    if (this.#packageForm !== null) {
      await this.savePackage();
      return;
    }
    const name = this.#packageName.value.trim();
    const requires = requiresOf(this.#packageRequires.value);
    const comment = this.#packageComment.value;
    if (!name) {
      this.#setStatus('A package needs a name.', 'error');
      this.#packageName.focus();
      return;
    }
    this.#setStatus(`Defining ${name}`, 'busy');
    try {
      const result = await client.request('code.definePackage', { name, requires, comment: comment.trim() ? comment : null });
      if (this.#conflict !== null && this.#conflict.kind === 'package') {
        this.closeCompare();
      }
      forgetUnsavedPackage();
      this.#packageEditing = false;
      this.#selection = { package: result.name, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Defined package ${result.name}${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not defined', error), 'error', tagOf(error));
    }
  }

  /** Closes the package pane. */
  cancelPackage() {
    const edited = this.#packageForm;
    forgetUnsavedPackage();
    this.#packageEditing = false;
    this.#packageForm = null;
    this.closeCompare();
    this.#packagePane.hidden = true;
    this.#showText(edited === null ? 'No package defined.' : `${edited.name} left as it is.`, this.#selection.package ?? 'Browser');
    this.#updateTools();
  }

  /**
   * Edit package… (slice WS-K45): the package pane on the selected package's record as the image
   * holds it (code.package) — the name fixed, the requirements and the comment editable —, the
   * record kept as the form's base; Save redefines the package on that base (savePackage). A package
   * of the kernel under a project is not offered (menuReason says why).
   */
  async editPackage() {
    const name = this.#selection.package;
    if (!menuEnabled('editPackage', { ...this.#selection, kernelPackage: this.#kernelPackages.has(name) })) {
      return;
    }
    this.#setStatus(`Reading ${name}`, 'busy');
    let record;
    try {
      record = await client.request('code.package', { name });
    } catch (error) {
      this.#setStatus(refusalText('Not opened', error), 'error', tagOf(error));
      return;
    }
    if (this.#selection.package !== name) {
      return;
    }
    if (record.kernel === true) {
      this.#kernelPackages.add(name);
      this.#setStatus(record.kernelText ?? menuReason('editPackage', { ...this.#selection, kernelPackage: true }), 'error');
      return;
    }
    this.#editing = null;
    this.#classEditing = null;
    this.closeCompare();
    this.#hidePanes();
    this.#packageEditing = true;
    this.#fillPackageForm(name, record);
    this.#text.dataset.kind = 'package';
    this.#packagePane.hidden = false;
    this.#packageComment.focus();
    this.#updateUndo();
    if (!this.#restoreUnsavedPackage(name)) {
      this.#setStatus(`Edit ${name}'s requirements and comment, then Save.`, 'idle');
    }
  }

  /**
   * The unsaved requirements and comment kept for `name` (the review of slice WS-K45, 5: a changed
   * form left — another item chosen, the page reloaded — is not lost), back in the pane over the base
   * they were typed on, so that a record changed since is compared at Save. Answers whether any came back.
   */
  #restoreUnsavedPackage(name) {
    const kept = storedObject(UNSAVED_PACKAGE_KEY);
    if (kept === null || kept.name !== name || kept.base === null || typeof kept.base !== 'object') {
      return false;
    }
    this.#packageForm = { name, base: { requires: Array.isArray(kept.base.requires) ? kept.base.requires : [],
      comment: typeof kept.base.comment === 'string' ? kept.base.comment : '', state: typeof kept.base.state === 'string' ? kept.base.state : null } };
    this.#packageRequires.value = String(kept.requires ?? '');
    this.#packageComment.value = String(kept.comment ?? '');
    this.#setStatus(`Your unsaved requirements and comment of ${name} are back; Save compares them if the package changed since.`, 'changed');
    return true;
  }

  /** Keeps the package form's unsaved text for the tab (or forgets it when there is none), at each keystroke. */
  #noteUnsavedPackage() {
    if (this.isPackageDirty) {
      const { name, base } = this.#packageForm;
      storeObject(UNSAVED_PACKAGE_KEY, { name, base, requires: this.#packageRequires.value, comment: this.#packageComment.value });
    } else if (this.#packageEditing && this.#packageForm !== null) {
      forgetUnsavedPackage();
    }
    if (this.#conflict !== null && this.#conflict.kind === 'package') {
      this.#showCompare();
    }
  }

  /** The package pane in edit mode on `record` (code.package's answer, or a stale refusal's theirs) as its base. */
  #fillPackageForm(name, record) {
    const requires = Array.isArray(record.requires) ? record.requires : [];
    const comment = typeof record.comment === 'string' ? record.comment : '';
    this.#packageForm = { name, base: { requires, comment, state: typeof record.state === 'string' ? record.state : null } };
    this.#heading.textContent = `${name}  ·  package`;
    delete this.#heading.dataset.changed;
    this.#showPackageMode();
    this.#packageName.value = name;
    this.#packageRequires.value = requires.join(' ');
    this.#packageComment.value = comment;
  }

  /** The package pane's name field and first button as its mode has them: Define for a new package, Save for Edit package…. */
  #showPackageMode() {
    const editing = this.#packageForm !== null;
    this.#packagePane.dataset.mode = editing ? 'edit' : 'new';
    this.#packageName.readOnly = editing;
    this.#packageDefine.textContent = editing ? 'Save' : 'Define';
    this.#packageDefine.title = editing
      ? 'Save the package\'s requirements and comment in the image (code.definePackage, redefine)'
      : 'Define the package in the image (code.definePackage)';
  }

  /** Whether the package pane's requirements or comment differ from the record Edit package… read. */
  get isPackageDirty() {
    const form = this.#packageForm;
    if (!this.#packageEditing || form === null) {
      return false;
    }
    return requiresOf(this.#packageRequires.value).join(' ') !== form.base.requires.join(' ') || this.#packageComment.value !== form.base.comment;
  }

  /**
   * Save of Edit package… (slice WS-K45): code.definePackage with redefine, the requirements and the
   * comment of the pane and the base it read. A record changed since is refused stale and compared
   * (#openPackageConflict); the manager's refusals — an unknown requirement, a cycle — and a
   * package.st changed on disk (conflict) show with their texts. Answers whether it saved.
   */
  async savePackage() {
    const form = this.#packageForm;
    if (!this.#packageEditing || form === null) {
      return false;
    }
    const requires = requiresOf(this.#packageRequires.value);
    const comment = this.#packageComment.value;
    this.#setStatus(`Saving ${form.name}`, 'busy');
    let result;
    try {
      result = await client.request('code.definePackage', { name: form.name, redefine: true, base: form.base, requires, comment: comment.trim() ? comment : null });
    } catch (error) {
      if (error && error.tag === 'stale') {
        const details = error.details ?? {};
        // Removed since the form read it (the review of slice WS-K45, 3): the pane keeps your text and
        // the compare view shows theirs absent — Keep mine defines the package anew —, as a class
        // pane's stale save of a removed class does.
        this.#heading.dataset.changed = 'elsewhere';
        this.#setStatus(`Not saved: ${error.message}`, 'error', 'stale');
        await this.#openPackageConflict(details.removed === true ? null : Array.isArray(details.requires) ? details : undefined);
        return false;
      }
      this.#setStatus(refusalText('Not saved', error), 'error', tagOf(error));
      return false;
    }
    if (this.#packageForm !== form) {
      return true;
    }
    const kept = this.#conflict !== null && this.#conflict.kind === 'package' ? this.#conflict : null;
    forgetUnsavedPackage();
    this.#packageForm = { name: form.name, base: { requires, comment: comment.trim() ? comment : '', state: null } };
    if (kept !== null && kept.mode === 'merge') {
      this.closeCompare();
    }
    await this.#reloadPackageBase(form.name);
    this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
    this.#setStatus(result.change === 'noChange'
      ? `${form.name} is as you saved it: no change`
      : `Saved package ${form.name} (requires ${requires.join(' ') || 'nothing'})${writtenNote(result)}`, 'result');
    this.#updateTools();
    return true;
  }

  /** The form's base read again after its save (code.package), so that the next Save names the record it made. */
  async #reloadPackageBase(name) {
    try {
      const record = await client.request('code.package', { name });
      if (this.#packageForm !== null && this.#packageForm.name === name) {
        this.#packageForm = { name, base: { requires: Array.isArray(record.requires) ? record.requires : [], comment: record.comment ?? '', state: record.state ?? null } };
      }
    } catch {
      // The record is read again at the next Edit package…; a stale save then compares.
    }
  }

  /**
   * The package form's conflict (slice WS-K45; ADR-035 K.3): its save was refused stale — another
   * writer changed the record since the form read it, or removed the package. Theirs is the
   * refusal's record (`theirs`), read again (code.package) when the refusal came from the manager's
   * turn without it, null for a package that is gone; the compare view shows the base, theirs and
   * yours.
   */
  async #openPackageConflict(theirs) {
    const form = this.#packageForm;
    if (form === null) {
      return;
    }
    let record = theirs;
    if (record === undefined) {
      try {
        record = await client.request('code.package', { name: form.name });
      } catch (error) {
        if (!error || error.tag !== 'notFound') {
          this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
          return;
        }
        record = null;
      }
    }
    if (this.#packageForm !== form) {
      return;
    }
    const latest = changeLog.latestOf(form.name, null, null);
    this.#conflict = {
      kind: 'package', mode: 'open', klass: null, name: form.name,
      who: latest ? changedBy(latest, this.#ownSession) : 'another writer',
      base: packageText(form.base.requires, form.base.comment),
      theirs: record === null ? null : packageText(record.requires, record.comment ?? ''),
      theirsRecord: record === null ? null : { requires: Array.isArray(record.requires) ? record.requires : [], comment: record.comment ?? '', state: record.state ?? null },
    };
    this.#showCompare();
  }

  /** Removes the selected package after a confirmation (code.removePackage); one with classes is refused. */
  async removeSelectedPackage() {
    const pkg = this.#selection.package;
    if (pkg === null || pkg === UNPACKAGED) {
      return;
    }
    if (!window.confirm(`Remove the package ${pkg} from the image's registry? A package with classes is refused: remove them first.`)) {
      return;
    }
    this.#setStatus(`Removing ${pkg}`, 'busy');
    try {
      const result = await client.request('code.removePackage', { name: pkg });
      this.#selection = { package: null, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
      this.#classEditing = null;
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed package ${pkg}${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not removed', error), 'error', tagOf(error));
    }
  }

  /** Shows the Tonel export of the selected package ('package') or class ('class') (code.export). */
  async exportSelected(what) {
    const { package: pkg, klass, classHash } = this.#selection;
    if (what === 'class' && classHash !== null) {
      return;
    }
    const args = what === 'package' ? { package: pkg } : { name: klass };
    const subject = what === 'package' ? pkg : klass;
    if (!subject) {
      return;
    }
    this.#setStatus(`Exporting ${subject}`, 'busy');
    try {
      const result = await client.request('code.export', args);
      const files = Array.isArray(result.files) ? result.files : [{ path: subject, tonel: result.tonel }];
      this.#exporting = { subject, files, all: typeof result.tonel === 'string' ? result.tonel : files.map((f) => f.tonel).join('\n') };
      this.#showExport();
      this.#setStatus(files.length === 1
        ? `The text of the file ${files[0].path}. Copy takes it to the clipboard.`
        : `The texts of ${files.length} files. Copy takes the one shown to the clipboard.`, 'result');
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Closes the export pane and shows the selected class or method again. */
  closeExport() {
    this.#exporting = null;
    this.#exportPane.hidden = true;
    if (this.#editing !== null) {
      this.#editor.hidden = false;
      this.#editBar.hidden = false;
    } else if (this.#classEditing !== null) {
      this.#classPane.hidden = false;
    } else {
      this.#text.hidden = false;
    }
  }

  /** Copies the shown export file (or everything with `all`) to the clipboard. */
  async copyExport(all = false) {
    if (this.#exporting === null) {
      return;
    }
    const text = all ? this.#exporting.all : this.#exportText.value;
    try {
      await navigator.clipboard.writeText(text);
      this.#setStatus(all ? 'Copied every file.' : 'Copied.', 'result');
    } catch {
      this.#exportText.focus();
      this.#exportText.select();
      this.#setStatus('Select-all and copy from the pane: the clipboard is not available here.', 'error');
    }
  }

  /** Evaluates the editor's selection (or current line) as the workspace does; the result in the status line. */
  async doIt() {
    const selection = this.#editorSelection();
    if (!selection.text.trim()) {
      return;
    }
    const result = await this.#evaluate(selection.text);
    if (result) {
      this.#setStatus(result.printString, 'result');
    }
  }

  /** Evaluates the editor's selection and inserts the result after it, selected. */
  async printIt() {
    const selection = this.#editorSelection();
    if (!selection.text.trim()) {
      return;
    }
    const result = await this.#evaluate(selection.text);
    if (!result) {
      return;
    }
    const insertion = ` ${result.printString}`;
    const value = this.#editor.value;
    this.#editor.value = value.slice(0, selection.end) + insertion + value.slice(selection.end);
    this.#editor.setSelectionRange(selection.end, selection.end + insertion.length);
    this.#editor.focus();
  }

  /**
   * Inspect it (Ctrl/Cmd-I in the editor, ADR-021 D.4): evaluates the selection and opens a result
   * with state in the Inspector — the `mt-inspect` event with its handle, then the Inspector view,
   * as the workspace's Inspect it does; a result without state stays in the status line.
   */
  async inspectIt() {
    const selection = this.#editorSelection();
    if (!selection.text.trim()) {
      return;
    }
    const result = await this.#evaluate(selection.text);
    if (!result) {
      return;
    }
    if (!Number.isInteger(result.object)) {
      this.#setStatus(`${result.printString} — no state to inspect`, 'result');
      return;
    }
    this.#setStatus(`${result.printString} — opened in the Inspector`, 'result');
    document.dispatchEvent(new CustomEvent('mt-inspect', {
      detail: { ref: result.object, printString: result.printString, className: result.className },
    }));
    selectView('inspector');
  }

  /**
   * The open Implementors, Senders or Class references list: { operation, selector, name, kind, note, total, rows, retired,
   * retiredTotal, selected }, or null — retired the Class references rows of the methods still bound to a removed class of
   * the name (slice WS-K43), listed after rows and marked.
   */
  get references() {
    const shown = this.#references;
    return shown === null ? null : {
      operation: shown.operation, selector: shown.selector, name: shown.name, kind: shown.answer.kind ?? null, note: shown.answer.note ?? null,
      total: shown.answer.total, rows: shown.rows.map((row) => ({ ...row })), retired: shown.retired.map((row) => ({ ...row })),
      retiredTotal: shown.answer.retiredTotal ?? 0, selected: shown.selected,
    };
  }

  /**
   * The method menu's Implementors (`code.implementors`) or Senders (`code.senders`) of the
   * selected method's selector (ADR-022 J row 7, slice WS-E9.1), or the class menu's Class
   * references (`code.references`) of the selected class (slice WS-E10.1) — the class's whichever
   * side is shown: the first page of the answer in the list above the source pane, which stays
   * open while its methods are browsed; a selector the compiler inlines or sends by sendSpecial
   * gets the answer's note.
   */
  async openReferences(operation) {
    const classReferences = operation === 'code.references';
    const subject = classReferences ? this.#selection.klass : this.#selection.selector;
    if (subject === null || (classReferences && this.#selection.classHash !== null)) {
      return;
    }
    const args = classReferences ? { name: subject } : { selector: subject };
    const what = { 'code.senders': `the senders of #${subject}`, 'code.references': `the references to ${subject}` }[operation]
      ?? `the implementors of #${subject}`;
    this.#setStatus(`Looking for ${what}`, 'busy');
    // The list is registered before it is read (ADR-035 K.2), so that a change between the two reaches it.
    this.#referencesWanted = { operation, name: classReferences ? subject : null, selector: classReferences ? null : subject };
    this.#syncWatch();
    const generation = ++this.#referencesGeneration;
    try {
      const answer = await client.request(operation, args);
      if (generation !== this.#referencesGeneration) {
        return;
      }
      this.#references = {
        operation, args, selector: classReferences ? null : subject, name: classReferences ? subject : null,
        answer, rows: [...answer.methods], retired: [...(answer.retired ?? [])], selected: null,
      };
      this.#showReferences();
      this.#setStatus(referencesHeading(operation, answer, answer.methods.length), 'idle');
    } catch (error) {
      this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
    }
  }

  /**
   * The list's next page (`from` the first method not shown yet), appended. Class references pages its retired rows by the same
   * `from` and `limit` (slice WS-K43): the next page is the one after the longer of the two lists shown.
   */
  async moreReferences() {
    const shown = this.#references;
    if (shown === null || this.#referencesLeft(shown) <= 0) {
      return;
    }
    const generation = ++this.#referencesGeneration;
    try {
      const answer = await client.request(shown.operation, { ...shown.args, from: Math.max(shown.rows.length, shown.retired.length) + 1 });
      if (generation !== this.#referencesGeneration || this.#references !== shown) {
        return;
      }
      shown.rows.push(...answer.methods);
      shown.retired.push(...(answer.retired ?? []));
      shown.answer = answer;
      this.#showReferences();
    } catch (error) {
      this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
    }
  }

  /** Closes the Implementors, Senders or Class references list. */
  closeReferences() {
    this.#referencesGeneration += 1;
    this.#references = null;
    this.#referencesWanted = null;
    this.#referencesPane.hidden = true;
    this.#syncWatch();
  }

  /**
   * Browses the list's method at `index` — a retired row's after the rows, a method of a bound class that still holds a removed
   * class's binding —: its package, class, side, protocol and selector selected in the four lists, its source shown.
   */
  async openReference(index) {
    const shown = this.#references;
    const row = shown ? [...shown.rows, ...shown.retired][index] : undefined;
    if (!row) {
      return;
    }
    shown.selected = index;
    this.#markReference(index);
    if (row.package === null || row.protocol === null) {
      this.#setStatus(`${referenceLabel(row).label} is no longer in the image: reopen the list.`, 'error');
      return;
    }
    const side = row.side === 'class' ? 'class' : 'instance';
    this.#selection = { ...this.#selection, side };
    for (const button of this.#sideButtons) {
      button.setAttribute('aria-pressed', String(button.dataset.side === side));
    }
    await this.selectPackage(row.package, { package: row.package, klass: row.class, side, protocol: row.protocol, selector: row.selector, classHash: null });
  }

  /**
   * Find class… (slice WS-E10.1): the dialog in the page that matches class names as one types
   * (code.findClass: case-insensitive, by prefix, by capitals — OC for OrderedCollection — and by
   * substring), each listed with its package; choosing one browses it (browseClass).
   */
  findClass() {
    this.#openDialog('find');
  }

  /** Selects the class `name` of the package `pkg` — the package first, then the class —, keeping the side; the classes list gets the focus. */
  async browseClass(name, pkg) {
    const side = this.#selection.side;
    await this.selectPackage(pkg, { package: pkg, klass: name, side, protocol: null, selector: null, classHash: null });
    if (this.#selection.klass === name) {
      this.#lists.classes.focus();
    }
  }

  /** New protocol… (slice WS-E10.1): the dialog that asks for the name of an empty protocol of the selected class and side (addProtocol). */
  newProtocol() {
    const { klass, classHash } = this.#selection;
    if (klass === null || classHash !== null) {
      return;
    }
    this.#openDialog('protocol');
  }

  /**
   * Adds the empty protocol `name` to the selected class and side and selects it: the tab keeps it
   * (sessionStorage) until a method is saved into it — a protocol exists through its methods'
   * categories (ADR-005) and Tonel stores no empty protocol —, and New method… opens a template in
   * it. A name the side already has selects that protocol. Answers whether a protocol is selected.
   */
  addProtocol(name) {
    const { klass, side, classHash } = this.#selection;
    const wanted = String(name ?? '').trim();
    if (klass === null || classHash !== null) {
      return false;
    }
    if (!wanted) {
      this.#setStatus('A protocol needs a name.', 'error');
      return false;
    }
    const exists = [...this.#lists.protocols.children].some((item) => item.dataset.value === wanted);
    if (!exists) {
      const key = protocolKey(klass, side);
      this.#keepEmptyProtocols(key, [...(this.#emptyProtocols.get(key) ?? []), wanted]);
      this.#fillProtocols(this.#protocolEntries);
    }
    this.selectProtocol(wanted);
    const where = `${klass}${side === 'class' ? ' class' : ''}`;
    this.#setStatus(exists
      ? `${where} has the protocol ${wanted} already: selected.`
      : `New protocol ${wanted} of ${where}: this tab keeps it until a method is saved into it — New method… opens one there.`, 'idle');
    return true;
  }

  /**
   * Remove protocol… (slice WS-E10.1): an empty protocol this tab keeps goes at once; a protocol with
   * methods goes after a confirmation naming how many, its methods removed from the image with it
   * (code.removeProtocol, each through code.removeMethod's path; every check before the first
   * removal, so that a refusal — a stale count, the generated method of a class header, a retired
   * version — leaves every method in place and reaches the status line).
   */
  async removeSelectedProtocol() {
    const { klass, side, protocol, classHash } = this.#selection;
    if (klass === null || protocol === null || classHash !== null) {
      return;
    }
    const item = this.#lists.protocols.querySelector(`[data-value="${cssEscape(protocol)}"]`);
    if (!item) {
      return;
    }
    const where = `${klass}${side === 'class' ? ' class' : ''}`;
    if (item.dataset.empty === 'true') {
      const key = protocolKey(klass, side);
      this.#keepEmptyProtocols(key, (this.#emptyProtocols.get(key) ?? []).filter((name) => name !== protocol));
      this.#selection = { ...this.#selection, protocol: null, selector: null };
      this.#fillProtocols(this.#protocolEntries);
      this.#fillList('selectors', [], null);
      this.#returnToClass();
      this.#updateTools();
      this.#setStatus(`Removed the empty protocol ${protocol} of ${where}.`, 'result');
      return;
    }
    const selectors = JSON.parse(item.dataset.selectors);
    const count = `${selectors.length} method${selectors.length === 1 ? '' : 's'}`;
    if (!window.confirm(`Remove the protocol ${protocol} of ${where} and its ${count} from the image?`)) {
      return;
    }
    this.#setStatus(`Removing the protocol ${protocol} of ${where}`, 'busy');
    try {
      const result = await client.request('code.removeProtocol', { class: klass, side, protocol, selectors });
      const removed = Array.isArray(result.removed) ? result.removed : [];
      for (const selector of removed) {
      }
      this.#selection = { ...this.#selection, protocol: null, selector: null };
      await this.#reloadProtocols(null, null);
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed the protocol ${protocol} of ${where} and its ${removed.length} method${removed.length === 1 ? '' : 's'}${writtenNote(result)}`, 'result');
    } catch (error) {
      const details = error && error.details ? error.details : {};
      if (error && error.tag === 'stale' && Array.isArray(details.selectors)) {
        await this.#reloadProtocols(protocol, null);
        this.#setStatus(`Not removed: the protocol ${protocol} holds ${details.selectors.length} method${details.selectors.length === 1 ? '' : 's'} now — another change came between; Remove protocol… asks again.`, 'error', 'stale');
        return;
      }
      if (Array.isArray(details.removed) && details.removed.length > 0) {
        await this.#reloadProtocols(protocol, null);
      }
      this.#setStatus(refusalText('Not removed', error), 'error', tagOf(error));
    }
  }

  // -------------------------------------------------------------------------------------------

  /**
   * The connection (re)opened: the view registers again what it shows, from scratch — a new
   * session holds none of its registrations, and a notice the closed socket took is lost —, and
   * reloads it (refresh) or, with a pane open, resyncs it: the lists, and every open editor checked
   * against the image (ADR-035 K.3: what a gap asks for).
   */
  #onConnected() {
    this.#watched = null;
    this.#scheduleDisk();
    if (this.#editing !== null || this.#classEditing !== null) {
      this.#resync('the connection to the image opened again');
    } else {
      this.refresh();
    }
    this.#scheduleMarks();
  }

  /**
   * What the view registers (changes.watch; ADR-035 K.2): the list of packages; the selected
   * package's classes; the shown class's definition, comment and the protocols of the side; the
   * shown method; the open Implementors, Senders or Class references list. A retired version shown
   * registers nothing of its own, its name finding another class. Pure on the state.
   */
  #watchItems() {
    const items = [{ kind: 'packages' }];
    const { package: pkg, klass, side, selector, classHash } = this.#selection;
    if (pkg !== null && pkg !== UNPACKAGED) {
      items.push({ kind: 'classes', package: pkg });
    }
    if (klass !== null && classHash === null) {
      items.push({ kind: 'definition', class: klass }, { kind: 'comment', class: klass }, { kind: 'protocols', class: klass, side });
      if (selector !== null) {
        items.push({ kind: 'method', class: klass, side, selector });
      }
    }
    const editing = this.#editing;
    if (editing !== null && editing.selector !== null && (editing.klass !== klass || editing.side !== side || editing.selector !== selector)) {
      items.push({ kind: 'method', class: editing.klass, side: editing.side, selector: editing.selector });
    }
    const references = this.#referencesWanted ?? this.#references;
    if (references !== null) {
      if (references.operation === 'code.references') {
        items.push({ kind: 'references', class: references.name });
      } else {
        items.push({ kind: references.operation === 'code.senders' ? 'senders' : 'implementors', selector: references.selector });
      }
    }
    return items;
  }

  /** Registers what the view shows when it changed since the last registration (or always, `force`): sent before the reads that follow, so that nothing changed between them is missed. */
  #syncWatch(force = false) {
    if (!client.isConnected || this.#watchFailed) {
      return;
    }
    const items = this.#watchItems();
    const key = JSON.stringify(items);
    if (!force && key === this.#watched) {
      return;
    }
    this.#watched = key;
    client.request('changes.watch', { view: VIEW_NAME, items }).catch((error) => {
      if (error && error.tag === 'unknownOperation') {
        this.#watchFailed = true;
        this.#setStatus('This image is older than the page: changes made elsewhere don\'t show up here by themselves.', 'error');
      } else if (error && error.tag !== 'disconnected') {
        this.#watched = null;
      }
    });
  }

  /** How many changes.gap events this view heard (the browser check reads it). */
  get gapsHeard() {
    return this.#gapsHeard;
  }

  /**
   * Takes a notice: applied one after the other, in order (onChanged); a burst of more than
   * NOTICE_BURST waiting is applied as one resync instead, whose reads answer for all of them.
   */
  async #takeNotice(data) {
    this.#notices.push(data);
    if (this.#noticesRunning) {
      return;
    }
    this.#noticesRunning = true;
    try {
      while (this.#notices.length > 0) {
        if (this.#notices.length > NOTICE_BURST) {
          const count = this.#notices.length;
          this.#notices = [];
          await this.#resync(`${count} changes came at once`);
          continue;
        }
        await this.#onChanged(this.#notices.shift());
      }
    } finally {
      this.#noticesRunning = false;
    }
  }

  /** changes.gap for this view: notices were missed (its queue ran full) or the registry dropped some of its registrations — it registers again and resyncs. */
  async #onGap(data) {
    this.#gapsHeard += 1;
    this.#notices = [];
    this.#watched = null;
    const what = Number.isInteger(data.dropped) && data.dropped > 0
      ? `the registry dropped ${data.dropped} of this view's registrations`
      : `${data.lost ?? 'some'} change${data.lost === 1 ? '' : 's'} went by unheard`;
    await this.#resync(what);
  }

  /**
   * Reloads what the view shows after a gap or a reconnection (ADR-035 K.3): it registers again,
   * the lists are read again keeping the pane (refreshTree), the open editor is checked against the
   * image — an unmodified one reloaded, one with unsaved text compared side by side when the image
   * moved on (checkOpenEditor) — and an open Implementors, Senders or references list asked again.
   */
  async #resync(reason) {
    if (this.#resyncing) {
      this.#resyncAgain = reason;
      return;
    }
    this.#resyncing = true;
    try {
      let why = reason;
      while (why !== null) {
        this.#resyncAgain = null;
        this.#syncWatch(true);
        await this.#refreshTree();
        const changed = await this.#checkOpenEditor();
        if (this.#references !== null) {
          await this.#refreshReferences();
        }
        if (!changed && this.#conflict === null) {
          this.#setStatus(`Reloaded what the browser shows: ${why}.`, 'changed');
        }
        why = this.#resyncAgain;
      }
    } finally {
      this.#resyncing = false;
    }
  }

  /**
   * Checks the open method editor or class pane against the image: theirs re-read, an unmodified
   * editor reloaded when it differs, one with unsaved text opening the compare view. Answers whether
   * the image had moved on.
   */
  async #checkOpenEditor() {
    const editing = this.#editing;
    if (editing !== null && !editing.readOnly && editing.selector !== null) {
      let method = null;
      try {
        method = await client.request('code.source', { class: editing.klass, side: editing.side, selector: editing.selector });
      } catch (error) {
        if (!error || error.tag !== 'notFound') {
          return false;
        }
      }
      if (this.#editing !== editing) {
        return false;
      }
      if (method !== null && method.retired === true) {
        method = null;
      }
      if (method !== null && method.source === editing.source && protocolOf(method.category) === protocolOf(editing.category)) {
        // The image holds the base still: its epoch is taken afresh, since a restarted image counts
        // its epochs from 0 again (the review of slice WS-MV2, m3; the stream's life tells it).
        this.#editing = { ...editing, epoch: Number.isInteger(method.epoch) ? method.epoch : editing.epoch };
        return false;
      }
      const latest = changeLog.latestOf(editing.klass, editing.side, editing.selector);
      if (this.isDirty) {
        await this.#openMethodConflict(latest, method);
      } else if (method === null) {
        this.#setStatus(`${methodName(editing)} was removed${latest ? ` by ${changedBy(latest, this.#ownSession)}` : ' meanwhile'}.`, 'changed');
        this.#selection = { ...this.#selection, selector: null };
        await this.#reloadProtocols(this.#selection.protocol, null);
      } else {
        this.#showMethod(editing.klass, editing.side, editing.selector, method);
        this.#setStatus(`${methodName(editing)} changed${latest ? ` — changed by ${changedBy(latest, this.#ownSession)}` : ' meanwhile'}: reloaded.`, 'changed');
        this.#heading.dataset.changed = 'elsewhere';
      }
      return true;
    }
    const classEditing = this.#classEditing;
    if (classEditing !== null && classEditing.mode === 'edit') {
      let info;
      try {
        info = await client.request('code.class', classArgs(classEditing.klass, null));
      } catch {
        return false;
      }
      if (this.#classEditing !== classEditing) {
        return false;
      }
      if (info.retired === true) {
        const latest = changeLog.latestOf(classEditing.klass, null, null);
        if (this.isClassDirty) {
          this.#openClassConflict(latest, null);
        } else {
          this.#onShownClassRemoved({ class: classEditing.klass, epoch: latest?.epoch ?? '?' });
        }
        return true;
      }
      if (info.definition === classEditing.definition && (info.comment ?? '') === classEditing.comment) {
        this.#classEditing = { ...classEditing, state: info.state ?? classEditing.state ?? null };
        return false;
      }
      const latest = changeLog.latestOf(classEditing.klass, null, null);
      if (this.isClassDirty) {
        this.#openClassConflict(latest, info);
      } else {
        this.#classInfo = info;
        this.#showClass(info);
        this.#setStatus(`${classEditing.klass} changed${latest ? ` — changed by ${changedBy(latest, this.#ownSession)}` : ' meanwhile'}: reloaded.`, 'changed');
        this.#heading.dataset.changed = 'elsewhere';
      }
      return true;
    }
    return false;
  }

  /**
   * Another writer's change of the package Edit package… shows (the review of slice WS-K45, 4; as a
   * class pane's): under unsaved text the compare view opens — theirs read again, absent for a
   * package removed —; an unmodified pane is read again, or closed with a sentence when the package
   * was removed. Any other package's change leaves the pane alone.
   */
  async #afterPackageChange(data, who) {
    const form = this.#packageForm;
    if (!this.#packageEditing || form === null || this.#packagePane.hidden || data.class !== form.name) {
      return;
    }
    if (this.isPackageDirty) {
      this.#setStatus(`The package ${form.name} ${data.kind === 'packageRemoved' ? 'was removed' : 'changed'} by ${who} while you edited it: compare the two above.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
      await this.#openPackageConflict(data.kind === 'packageRemoved' ? null : undefined);
      return;
    }
    if (data.kind === 'packageRemoved') {
      this.#packageEditing = false;
      this.#packageForm = null;
      this.#packagePane.hidden = true;
      this.#showText(`${form.name} was removed by ${who}.`, 'Browser');
      this.#setStatus(`${form.name} was removed by ${who}.`, 'changed');
      return;
    }
    try {
      const record = await client.request('code.package', { name: form.name });
      if (this.#packageForm !== form || this.isPackageDirty) {
        return;
      }
      this.#fillPackageForm(form.name, record);
      this.#sayReloaded(data, `${form.name} changed — changed by ${who}: reloaded.`);
      this.#heading.dataset.changed = 'elsewhere';
    } catch (error) {
      this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
    }
  }

  /** This tab's session number, for "this tab" in the origins' words. */
  get #ownSession() {
    return client.session?.number ?? null;
  }

  /**
   * Applies a notice of this view (refreshPlan; ADR-035 K.3): the lists, and the source pane when it
   * shows what changed — reloaded under an unmodified editor and named with who changed it, compared
   * side by side under unsaved text (never overwritten). This tab's own evaluations come from the
   * stream (onStreamChange) and are applied as any other writer's.
   */
  async #onChanged(data) {
    // A change this tab made through the browser reaches no view of it (the registry re-bases the
    // view's registrations instead): the operation that made it refreshes what it changed.
    const own = false;
    const who = changedBy(data, this.#ownSession);
    const plan = refreshPlan(this.#selection, data, own, this.isDirty || this.isClassDirty);
    const { protocol, selector } = this.#selection;
    if (plan.source === 'mark') {
      this.#setStatus(`${data.class} >> ${data.selector} changed by ${who} while you edited it: compare the two above.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    } else if (plan.source === 'removed') {
      this.#setStatus(`${data.class} >> ${data.selector} was removed by ${who}${this.isDirty ? ' while you edited it: compare above — Keep mine adds yours again' : ''}.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    }
    if (plan.lists === 'protocols') {
      // An own change's lists are reloaded while save() or removeMethod() still runs: the editor
      // is theirs to show or hide.
      const keepSelector = plan.source === 'removed' && !this.isDirty ? null : selector;
      await this.#reloadProtocols(protocol, keepSelector, own || plan.source === 'reload' || plan.source === 'mark' || (plan.source === 'removed' && this.isDirty));
    } else if (plan.lists === 'tree') {
      await this.#refreshTree();
    }
    if (plan.source === 'mark' || (plan.source === 'removed' && this.isDirty)) {
      await this.#openMethodConflict(data);
    } else if (plan.source === 'classMark' || plan.source === 'class' || plan.source === 'classRemoved') {
      await this.#afterClassChange(data, who);
    } else if (PACKAGE_KINDS.includes(String(data.kind ?? ''))) {
      await this.#afterPackageChange(data, who);
    } else if (plan.source === 'reload' && this.#selection.selector === data.selector) {
      await this.selectSelector(data.selector);
      this.#sayReloaded(data, `${data.class} >> ${data.selector} changed by ${who}: reloaded.`);
      this.#heading.dataset.changed = 'elsewhere';
    }
    if (this.#references !== null && (METHOD_KINDS.includes(String(data.kind ?? '')) || CLASS_KINDS.includes(String(data.kind ?? '')))) {
      await this.#refreshReferences();
    }
    this.#scheduleMarks(true);
  }

  /**
   * A change of the shown class (refreshPlan's class, classMark, classRemoved): a new version, a
   * removal or a definition under the name replaces every method of the class (the notifier's
   * replacesMethods:), so an open method editor of the class is checked as its method's own change
   * would be — with unsaved text, compared side by side (theirs read again, absent for a class
   * removed); unmodified, read again, its epoch taken afresh — and the class pane with unsaved text
   * compared; an unmodified pane reloaded, a removed class shown removed (the review of slice WS-MV2,
   * M1).
   */
  async #afterClassChange(data, who) {
    const editing = this.#editing;
    const removed = data.kind === 'classRemoved';
    if (editing !== null && editing.klass === data.class && !editing.readOnly && editing.selector !== null && this.#selection.classHash === null) {
      if (this.isDirty) {
        this.#setStatus(`${data.class} ${removed ? 'was removed' : changeWord(data.kind)} by ${who} while you edited ${methodName(editing)}: compare the two above.`, 'changed');
        this.#heading.dataset.changed = 'elsewhere';
        await this.#openMethodConflict(data);
        return;
      }
      if (removed) {
        this.#onShownClassRemoved(data);
        return;
      }
      const changed = await this.#checkOpenEditor();
      if (!changed) {
        this.#setStatus(`${data.class} ${changeWord(data.kind)} by ${who}; ${methodName(editing)} reads as before.`, 'changed');
      }
      return;
    }
    const classEditing = this.#classEditing;
    if (classEditing !== null && classEditing.klass === data.class && this.isClassDirty) {
      this.#setStatus(`${data.class} ${removed ? 'was removed' : changeWord(data.kind)} by ${who} while you edited it: compare the two above.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
      await this.#openClassConflict(data);
      return;
    }
    if (removed) {
      this.#onShownClassRemoved(data);
      return;
    }
    if (this.#selection.klass === data.class && this.#selection.classHash === null) {
      await this.#reloadClassInfo();
      this.#sayReloaded(data, `${data.class} ${changeWord(data.kind)} by ${who}: reloaded.`);
      this.#heading.dataset.changed = 'elsewhere';
    }
  }

  /**
   * Says that what is shown was read again after another writer's change. Load from disk… has said of its files what
   * became of them and of the objects, which stays to be read.
   */
  #sayReloaded(data, text) {
    if (data.origin !== 'disk' || !this.#status.textContent.startsWith('Loaded from disk')) {
      this.#setStatus(text, 'changed');
    }
  }

  /**
   * Asks for the open Implementors or Senders list again after a method or class change — this
   * tab's or another's —, as many methods as it shows (a page at least), keeping the method
   * selected in it while it is still listed: the list stays the index's answer. The changes that
   * arrive while a request is out are answered by one more request after it, not one each (a class
   * definition or a package removal brings several).
   */
  async #refreshReferences() {
    if (this.#referencesRefreshing) {
      this.#referencesStale = true;
      return;
    }
    this.#referencesRefreshing = true;
    try {
      do {
        this.#referencesStale = false;
        const shown = this.#references;
        if (shown === null) {
          return;
        }
        const generation = ++this.#referencesGeneration;
        const args = { ...shown.args };
        const listed = Math.max(shown.rows.length, shown.retired.length);
        if (listed > REFERENCES_PAGE) {
          args.limit = Math.min(listed, REFERENCES_LIMIT);
        }
        let answer;
        try {
          answer = await client.request(shown.operation, args);
        } catch {
          return; // The list stays as it was; reopening it from the method menu asks again.
        }
        if (generation === this.#referencesGeneration && this.#references === shown) {
          const all = [...shown.rows, ...shown.retired];
          const selected = shown.selected === null || !all[shown.selected] ? null : referenceLabel(all[shown.selected]).label;
          shown.answer = answer;
          shown.rows = [...answer.methods];
          shown.retired = [...(answer.retired ?? [])];
          const index = selected === null ? -1 : [...shown.rows, ...shown.retired].findIndex((row) => referenceLabel(row).label === selected);
          shown.selected = index === -1 ? null : index;
          this.#showReferences();
        }
      } while (this.#referencesStale);
    } finally {
      this.#referencesRefreshing = false;
    }
  }

  /**
   * Shows the open Implementors or Senders list: its heading, the note on a special or inlined selector, its methods, More while
   * some are not shown. Class references shows after its methods those still bound to a removed class of the name, marked
   * retired, with the answer's retiredText as the note (slice WS-K43): saving one again with its source rebinds it.
   */
  #showReferences() {
    const { operation, answer, rows, retired, selected } = this.#references;
    const note = typeof answer.note === 'string' ? answer.note : (typeof answer.retiredText === 'string' ? answer.retiredText : null);
    this.#referencesHeading.textContent = referencesHeading(operation, answer, rows.length);
    this.#referencesNote.textContent = note ?? '';
    this.#referencesNote.hidden = note === null;
    this.#referencesList.replaceChildren(...[...rows, ...retired].map((row, index) => {
      const isRetired = index >= rows.length;
      const { label, detail: plain } = referenceLabel(row);
      const detail = isRetired ? [plain, `bound to a removed ${row.retiredVersion?.name ?? 'class'}`].filter((part) => part).join(' · ') : plain;
      const li = document.createElement('li');
      li.className = 'mt-list-item';
      li.setAttribute('role', 'option');
      li.setAttribute('aria-selected', String(index === selected));
      li.tabIndex = -1;
      li.dataset.index = String(index);
      li.dataset.value = label;
      if (isRetired) {
        li.dataset.retired = 'true';
      }
      const name = document.createElement('span');
      name.className = 'mt-list-label';
      name.textContent = label;
      li.append(name);
      if (detail) {
        const part = document.createElement('span');
        part.className = 'mt-list-detail';
        part.textContent = detail;
        li.append(part);
      }
      return li;
    }));
    this.#referencesList.dataset.count = String(rows.length);
    this.#referencesList.dataset.retired = String(retired.length);
    const left = this.#referencesLeft(this.#references);
    this.#referencesMore.hidden = left <= 0;
    this.#referencesMore.title = `The next ${Math.min(left, REFERENCES_PAGE)} of the ${left} methods not listed yet`;
    this.#referencesPane.dataset.operation = operation;
    this.#referencesPane.hidden = false;
  }

  /** How many methods of the open list are not shown yet: of Class references the larger of its two lists' rests (slice WS-K43). */
  #referencesLeft(shown) {
    const retiredLeft = (shown.answer.retiredTotal ?? 0) - shown.retired.length;
    return Math.max(shown.answer.total - shown.rows.length, retiredLeft);
  }

  /** Marks the list's method at `index` selected. */
  #markReference(index) {
    for (const item of this.#referencesList.children) {
      const selected = item.dataset.index === String(index);
      item.setAttribute('aria-selected', String(selected));
      if (selected) {
        item.scrollIntoView({ block: 'nearest' });
      }
    }
  }

  /** The list's keys, as the browser's lists have them: Up, Down, Home and End browse the method they reach, Enter the one selected. */
  #onReferencesKeyDown(event) {
    const shown = this.#references;
    const count = shown === null ? 0 : shown.rows.length + shown.retired.length;
    if (count === 0) {
      return;
    }
    const current = shown.selected ?? -1;
    let next = current;
    if (event.key === 'ArrowDown') {
      next = Math.min(count - 1, current + 1);
    } else if (event.key === 'ArrowUp') {
      next = Math.max(0, current - 1);
    } else if (event.key === 'Home') {
      next = 0;
    } else if (event.key === 'End') {
      next = count - 1;
    } else if (event.key === 'Enter') {
      next = Math.max(0, current);
    } else {
      return;
    }
    event.preventDefault();
    if (next !== current || event.key === 'Enter') {
      this.openReference(next);
    }
  }

  /**
   * Opens the pane menu of `pane` (slice WS-E10.1; the WAI-ARIA menu button, as the method menu of
   * slice WS-E9.1 was) under its ▾ button, or at (x, y) in the pane's column for a context menu, its
   * entries enabled as menuEnabled says, and puts the focus on its first entry (its last with
   * `last`). A pointer down elsewhere, Escape and Tab close it; one menu is open at a time.
   */
  #openMenu(pane, opener, x = null, y = null, last = false) {
    this.#closeMenu(false);
    const { menu, button } = this.#menus[pane];
    this.#refreshMenu(pane);
    const area = menu.parentElement.getBoundingClientRect();
    if (x === null) {
      const anchor = button.getBoundingClientRect();
      x = anchor.left - area.left;
      y = anchor.bottom - area.top + 2;
    }
    menu.hidden = false;
    const width = menu.offsetWidth;
    menu.style.setProperty('--mt-browser-menu-x', `${Math.max(0, Math.min(x, area.width - width - 4))}px`);
    menu.style.setProperty('--mt-browser-menu-y', `${Math.max(0, y)}px`);
    button.setAttribute('aria-expanded', 'true');
    this.#openMenuName = pane;
    this.#menuOpener = opener;
    this.#closeMenuOnPointer = (event) => {
      if (!menu.contains(event.target) && !button.contains(event.target)) {
        this.#closeMenu(false);
      }
    };
    document.addEventListener('pointerdown', this.#closeMenuOnPointer, true);
    const items = [...menu.querySelectorAll('[role="menuitem"]')];
    items[last ? items.length - 1 : 0].focus();
  }

  /** Opens the pane's menu at its selected item (or the top of its list): Shift+F10, the context-menu key. */
  #openMenuAtSelection(pane) {
    const list = this.#lists[pane];
    const area = this.#menus[pane].menu.parentElement.getBoundingClientRect();
    const selected = list.querySelector('.mt-list-item[aria-selected="true"]');
    const box = (selected ?? list).getBoundingClientRect();
    this.#openMenu(pane, list, box.left + 16 - area.left, (selected ? box.bottom : box.top + 8) - area.top);
  }

  /** Closes the open pane menu; `refocus` puts the focus back where the menu was opened from. */
  #closeMenu(refocus) {
    const pane = this.#openMenuName;
    if (pane === null) {
      return;
    }
    const { menu, button } = this.#menus[pane];
    menu.hidden = true;
    button.setAttribute('aria-expanded', 'false');
    document.removeEventListener('pointerdown', this.#closeMenuOnPointer, true);
    this.#closeMenuOnPointer = null;
    this.#openMenuName = null;
    if (refocus && this.#menuOpener) {
      this.#menuOpener.focus();
    }
    this.#menuOpener = null;
  }

  /** The pane's entries enabled or disabled (aria-disabled) for the selection, as menuEnabled says. */
  #refreshMenu(pane) {
    const state = { ...this.#selection, readOnly: this.#editing !== null && this.#editing.readOnly,
      kernelPackage: this.#kernelPackages.has(this.#selection.package) };
    for (const item of this.#menus[pane].menu.querySelectorAll('[role="menuitem"]')) {
      item.setAttribute('aria-disabled', String(!menuEnabled(item.dataset.action, state)));
      // Since slice WS-K45 a disabled entry may say why (menuReason): its title.
      const reason = menuReason(item.dataset.action, state);
      if (reason === null) {
        item.removeAttribute('title');
      } else {
        item.title = reason;
      }
    }
  }

  /**
   * A menu's keys: Up and Down move between its entries (a disabled one is reached and not chosen),
   * Home and End to either end, a letter to the next entry it begins, Enter and Space choose, Escape
   * closes, Tab closes and moves on.
   */
  #onMenuKeyDown(pane, event) {
    const items = [...this.#menus[pane].menu.querySelectorAll('[role="menuitem"]')];
    const current = items.indexOf(document.activeElement);
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      items[(current + step + items.length) % items.length].focus();
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      items[event.key === 'Home' ? 0 : items.length - 1].focus();
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      if (current >= 0) {
        this.#chooseMenuEntry(items[current]);
      }
    } else if (event.key === 'Escape') {
      event.preventDefault();
      this.#closeMenu(true);
    } else if (event.key === 'Tab') {
      this.#closeMenu(false);
    } else if (event.key.length === 1 && /\S/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const letter = event.key.toLowerCase();
      const order = [...items.slice(current + 1), ...items.slice(0, current + 1)];
      const next = order.find((item) => item.textContent.toLowerCase().startsWith(letter));
      if (next) {
        event.preventDefault();
        next.focus();
      }
    }
  }

  /**
   * A list's context menu: the right button on an item selects it (a greyed superclass of another
   * package is not selected) and opens the pane's menu at the pointer; on the list itself — Shift+F10
   * or the context-menu key where the browser makes a contextmenu event of them, or the right button
   * below the items — at the selected item.
   */
  #onListContextMenu(pane, event) {
    const list = this.#lists[pane];
    const area = this.#menus[pane].menu.parentElement.getBoundingClientRect();
    event.preventDefault();
    const item = event.target.closest('.mt-list-item');
    const pointer = event.clientX !== 0 || event.clientY !== 0;
    if (item && list.contains(item)) {
      if (item.getAttribute('aria-selected') !== 'true' && item.getAttribute('aria-disabled') !== 'true') {
        this.#activate(pane, item);
      }
      const box = item.getBoundingClientRect();
      this.#openMenu(pane, list, (pointer ? event.clientX : box.left + 16) - area.left, (pointer ? event.clientY : box.bottom) - area.top);
      return;
    }
    if (pointer) {
      this.#openMenu(pane, list, event.clientX - area.left, event.clientY - area.top);
    } else {
      this.#openMenuAtSelection(pane);
    }
  }

  /** A menu entry chosen: a disabled one does nothing; otherwise the menu closes, the focus goes back where it was opened from, and the entry's action runs. */
  #chooseMenuEntry(item) {
    if (item.getAttribute('aria-disabled') === 'true') {
      return;
    }
    this.#closeMenu(true);
    this.#runMenuAction(item.dataset.action);
  }

  /** What a pane menu's entry does (MENU_ENTRIES). */
  #runMenuAction(action) {
    switch (action) {
      case 'findClass': return this.findClass();
      case 'newPackage': return this.newPackage();
      case 'editPackage': return this.editPackage();
      case 'removePackage': return this.removeSelectedPackage();
      case 'exportPackage': return this.exportSelected('package');
      case 'classReferences': return this.openReferences('code.references');
      case 'newClass': return this.newClass();
      case 'removeClass': return this.removeSelectedClass();
      case 'exportClass': return this.exportSelected('class');
      case 'newProtocol': return this.newProtocol();
      case 'removeProtocol': return this.removeSelectedProtocol();
      case 'implementors': return this.openReferences('code.implementors');
      case 'senders': return this.openReferences('code.senders');
      case 'newMethod': return this.newMethod();
      case 'removeMethod': return this.removeMethod();
      default: return undefined;
    }
  }

  /** The shown class was removed in another tab: a pane with unsaved text keeps it — Save then defines the class anew —, any other pane is cleared. */
  #onShownClassRemoved(data) {
    this.#setStatus(`${data.class} was removed elsewhere: it stays listed as retired while anything holds it.`, 'changed');
    if (this.isClassDirty) {
      this.#classEditing = { ...this.#classEditing, mode: 'new', klass: null };
      this.#heading.dataset.changed = 'elsewhere';
      this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
      return;
    }
    if (this.isDirty) {
      this.#heading.dataset.changed = 'elsewhere';
      return;
    }
    this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
    this.#classEditing = null;
    this.#editing = null;
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#showText(`${data.class} was removed elsewhere.`, this.#selection.package ?? 'Browser');
    this.#setStatus(`${data.class} was removed elsewhere: it stays listed as retired while anything holds it.`, 'changed');
  }

  /**
   * Refreshes the lists after another tab's class or package change, keeping the pane: the
   * packages, the selected package's classes and the selected class's protocols, each keeping the
   * selection that still exists; a package that went away clears what was below it.
   */
  async #refreshTree() {
    const generation = ++this.#treeGeneration;
    try {
      const packages = await client.request('code.packages');
      if (generation !== this.#treeGeneration) {
        return;
      }
      this.#fillPackages(packages, this.#selection.package);
      const pkg = this.#selection.package;
      if (pkg === null) {
        return;
      }
      if (!packages.some((entry) => entry.name === pkg)) {
        this.#selection = { package: null, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
        this.#fillList('classes', [], null);
        this.#fillList('protocols', [], null);
        this.#fillList('selectors', [], null);
        if (!this.isDirty && !this.isClassDirty && !this.isPackageDirty) {
          this.#editing = null;
          this.#classEditing = null;
          this.#showText(`${pkg} was removed elsewhere.`, 'Browser');
        }
        return;
      }
      const classes = await client.request('code.classes', { package: pkg });
      if (generation !== this.#treeGeneration || this.#selection.package !== pkg) {
        return;
      }
      this.#fillClasses(classes);
      const { klass, classHash } = this.#selection;
      if (klass !== null && classes.some((entry) => this.#keyOf(entry) === classKey(klass, classHash))) {
        await this.#reloadProtocols(this.#selection.protocol, this.#selection.selector, true);
      }
    } catch (error) {
      this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
    } finally {
      this.#updateTools();
    }
  }

  /** Re-reads the shown class (code.class) after another tab changed it, and shows it unless a method, an export or the package pane is shown. */
  async #reloadClassInfo() {
    const { klass, classHash } = this.#selection;
    try {
      const info = await client.request('code.class', classArgs(klass, classHash));
      if (this.#selection.klass !== klass || this.#selection.classHash !== classHash) {
        return;
      }
      this.#classInfo = info;
      if (this.#editing === null && this.#exporting === null && !this.#packageEditing) {
        this.#showClass(info);
      }
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Reloads the protocols of the selected class and side, keeping the protocol and selector that still exist. */
  async #reloadProtocols(protocol, selector, keepEditor = false) {
    const { klass, side, classHash } = this.#selection;
    if (klass === null) {
      return;
    }
    try {
      const protocols = await client.request('code.protocols', sideArgs(klass, side, classHash));
      if (this.#selection.klass !== klass || this.#selection.side !== side) {
        return;
      }
      // What was selected while the protocols were requested wins over what the caller saw
      // before: a save's own reload may have selected the saved method meanwhile, and its own
      // code.changed event must not clear that selection (a selector no longer listed is dropped
      // below all the same). Found by the --edit leg once the save compiled in the image (slice
      // WS-B6.3), where the event reaches the page right after the save's reply.
      if (this.#selection.protocol !== null && this.#selection.protocol !== protocol) {
        protocol = this.#selection.protocol;
        selector = this.#selection.selector;
      } else if (selector === null) {
        selector = this.#selection.selector;
      }
      const shown = this.#fillProtocols(protocols);
      const found = shown.find((entry) => entry.name === protocol);
      if (found) {
        this.#selection = { ...this.#selection, protocol, selector: null };
        this.#markSelected('protocols', protocol);
        this.#fillList('selectors', found.selectors.map((each) => ({ value: each, label: each })), null);
        if (selector !== null && found.selectors.includes(selector)) {
          this.#selection = { ...this.#selection, selector };
          this.#markSelected('selectors', selector);
        } else if (!keepEditor && !this.isDirty) {
          // An editor with unsaved text — a New method pane's too — is never closed under the user.
          this.#returnToClass();
        }
      } else {
        this.#selection = { ...this.#selection, protocol: null, selector: null };
        this.#fillList('selectors', [], null);
        if (!keepEditor && !this.isDirty) {
          this.#returnToClass();
        }
      }
      this.#updateTools();
    } catch (error) {
      this.#showError(error);
    }
  }

  /** After a save: the protocols reloaded, the saved method's protocol and selector selected, its source re-read. */
  async #reloadMethod(klass, side, selector, category) {
    if (this.#selection.klass !== klass || this.#selection.side !== side) {
      return;
    }
    const protocols = await client.request('code.protocols', { class: klass, side });
    if (this.#selection.klass !== klass || this.#selection.side !== side) {
      return;
    }
    const shown = this.#fillProtocols(protocols);
    const protocol = shown.find((entry) => entry.selectors.includes(selector))?.name ?? category;
    if (shown.some((entry) => entry.name === protocol)) {
      this.selectProtocol(protocol);
    }
    const status = { text: this.#status.textContent, kind: this.#status.dataset.kind };
    await this.selectSelector(selector);
    this.#setStatus(status.text, status.kind);
  }

  /**
   * code.defineClass of the class pane's header: a new class, a header change in place, or with `newVersion` a new version;
   * the tree refreshed and the class selected. `answers` are what was asked before: { renamed, the variables that only get
   * another name, or null; removed, those that go, each with the number of objects that the person was told; methods, those
   * that come along }.
   */
  async #defineClass(editing, definition, comment, newVersion, view = null, { renamed = null, removed = {}, methods = [] } = {}) {
    // A comment that was never written is none, not an empty one.
    const blank = comment.trim() === '' && String(editing.comment ?? '').trim() === '';
    const args = { package: editing.package, definition, comment: blank ? null : comment };
    if (renamed !== null) {
      args.renamed = renamed;
    }
    if (Object.keys(removed).length > 0) {
      args.removed = removed;
    }
    if (methods.length > 0) {
      args.methods = methods;
    }
    this.#classFailure = null;
    if (newVersion) {
      args.newVersion = true;
    }
    // The pane's base (ADR-035 K.3): a New class pane's is the class's absence, an open class's the
    // header and the comment it loaded, so that neither save overwrites another writer's class.
    if (editing.mode === 'new') {
      args.absent = true;
    } else {
      args.base = { definition: editing.definition, comment: editing.comment };
      if (typeof editing.state === 'string') {
        args.base.state = editing.state;
      }
    }
    this.#setStatus(newVersion ? `Creating a new version of ${editing.klass}` : editing.mode === 'new' ? 'Defining the class' : `Saving ${editing.klass}`, 'busy');
    let result;
    try {
      result = await client.request('code.defineClass', args);
    } catch (error) {
      this.#classFailure = error;
      if (changesOfRefusal(error) !== null || Array.isArray(error.details?.methods)) {
        // The question says what is so now.
        this.#setStatus('Not saved yet: something has changed meanwhile.', 'changed');
      } else {
        await this.#showClassError(error, definition);
      }
      return false;
    }
    forgetUnsaved();
    if (this.#conflict !== null && this.#conflict.mode === 'merge') {
      this.closeCompare();
    }
    const status = defineStatus(result, view);
    const warnings = Array.isArray(result.warnings) ? result.warnings : [];
    this.#selection = { package: result.package ?? editing.package, klass: result.name, side: this.#selection.side, protocol: null, selector: null, classHash: null };
    await this.refresh();
    if (view) {
      this.#showClassification(view);
    }
    this.#setWarnings(warnings);
    this.#setStatus(status, 'result');
    return true;
  }

  async #showSaveError(error, source) {
    const details = error && error.details ? error.details : {};
    const tag = error && error.tag ? error.tag : 'error';
    if (tag === 'compileFailed') {
      this.#markCompileError(this.#editor, source, details, error.message);
      return;
    }
    if (tag === 'stale') {
      // The second save that overwrote unseen is retired (ADR-035 K.3): a stale save opens the
      // compare view, whose Keep mine saves on theirs as the new base.
      this.#heading.dataset.changed = 'elsewhere';
      this.#setStatus(`Not saved: ${error.message}`, 'error', 'stale');
      await this.#openMethodConflict(null);
      return;
    }
    if (tag === 'refused' || tag === 'readOnly') {
      this.#setStatus(refusalText('Not saved', error), 'error', tagOf(error));
      return;
    }
    this.#setStatus(`Not saved: ${error.message || error}`, 'error', tag);
    this.#setWarnings(Array.isArray(error.warnings) ? error.warnings : []);
  }

  /** A class change's error: the header's compile error marked at its line, a stale save compared side by side, a refusal with its classification shown, any other in the status line. */
  async #showClassError(error, definition) {
    const details = error && error.details ? error.details : {};
    const tag = error && error.tag ? error.tag : 'error';
    if (tag === 'stale') {
      this.#heading.dataset.changed = 'elsewhere';
      this.#setStatus(`Not saved: ${error.message}`, 'error', 'stale');
      const theirs = details.removed === true ? null
        : typeof details.definition === 'string' ? { definition: details.definition, comment: details.comment ?? '', state: details.state ?? null, package: this.#classEditing?.package } : undefined;
      await this.#openClassConflict(null, theirs);
      return;
    }
    if (tag === 'compileFailed') {
      this.#markCompileError(this.#headerEditor, definition, details, error.message);
      return;
    }
    if (tag === 'refused' && details.classification) {
      const view = this.renderClassification(details.classification, false);
      this.#setStatus(classificationStatus(view), view.offer ? 'changed' : 'error');
      return;
    }
    this.#setStatus(refusalText('Not saved', error), 'error', tagOf(error));
  }

  /** The compile error's marker under the pane and its position selected in `textarea`. */
  #markCompileError(textarea, source, details, message) {
    this.#marker.textContent = compileErrorMarker(source, details.line, details.column, message);
    this.#marker.hidden = false;
    this.#setStatus(`Not saved: ${message}`, 'error', 'compileFailed');
    if (Number.isInteger(details.line)) {
      const offset = offsetOf(source, details.line, details.column);
      textarea.focus();
      textarea.setSelectionRange(offset, Math.min(offset + 1, source.length));
    }
  }

  async #evaluate(source) {
    this.#setStatus('Evaluating', 'busy');
    try {
      const result = await client.request('eval.evaluate', { source });
      this.#setStatus('', 'idle');
      this.#setWarnings(result && Array.isArray(result.warnings) ? result.warnings : []);
      return result && typeof result.printString === 'string' ? result : { printString: String(result) };
    } catch (error) {
      this.#setStatus(error.message || String(error), 'error');
      this.#setWarnings(Array.isArray(error.warnings) ? error.warnings : []);
      return null;
    }
  }

  /** The editor's selected text, or its current line when nothing is selected. */
  #editorSelection() {
    const { value, selectionStart, selectionEnd } = this.#editor;
    if (selectionStart !== selectionEnd) {
      return { text: value.slice(selectionStart, selectionEnd), start: selectionStart, end: selectionEnd };
    }
    const start = value.lastIndexOf('\n', selectionStart - 1) + 1;
    const nextBreak = value.indexOf('\n', selectionStart);
    const end = nextBreak === -1 ? value.length : nextBreak;
    return { text: value.slice(start, end), start, end };
  }

  /** The list key of a code.classes entry. */
  // ---- conflicts: the compare view (ADR-035 K.3) ------------------------------------------------

  /**
   * The open method editor's conflict: its method changed — or was made, for a New method pane — by
   * another writer under unsaved text, or its save was refused stale. Theirs is read again (code.source;
   * `theirsMethod` when the caller has it, null for a method that is gone) and the compare view shows
   * the base the editor started from, theirs and yours side by side, with who changed it and when
   * (`data`, the notice or the log's latest record of the method). Nothing is overwritten: Keep mine,
   * Take theirs or Merge decides.
   */
  async #openMethodConflict(data = null, theirsMethod = undefined) {
    const editing = this.#editing;
    if (editing === null || editing.readOnly) {
      return;
    }
    const selector = editing.selector ?? selectorOfSource(this.#editor.value);
    if (selector === null) {
      return;
    }
    let theirs = theirsMethod;
    if (theirs === undefined) {
      try {
        theirs = await client.request('code.source', { class: editing.klass, side: editing.side, selector });
      } catch (error) {
        if (!error || error.tag !== 'notFound') {
          this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
          return;
        }
        theirs = null;
      }
    }
    if (theirs !== null && theirs.retired === true) {
      theirs = null; // the name finds a retired version only: the class was removed
    }
    if (this.#editing !== editing) {
      return;
    }
    const latest = data ?? changeLog.latestOf(editing.klass, editing.side, selector);
    if (theirs !== null && theirs.source === this.#editor.value && protocolOf(theirs.category) === protocolOf(this.#protocolInput.value)) {
      // Theirs is yours already: nothing to compare, theirs becomes the base.
      this.#editing = { ...editing, selector, epoch: Number.isInteger(theirs.epoch) ? theirs.epoch : null, source: theirs.source, category: theirs.category ?? null };
      this.#setStatus(`${methodName(this.#editing)} was changed by ${latest ? changedBy(latest, this.#ownSession) : 'another writer'} to your text: nothing to save.`, 'changed');
      forgetUnsaved();
      return;
    }
    this.#conflict = {
      kind: 'method', mode: 'open', klass: editing.klass, side: editing.side, selector,
      who: latest ? changedBy(latest, this.#ownSession) : 'another writer',
      base: editing.selector === null ? null : editing.source,
      baseCategory: editing.category,
      theirs: theirs === null ? null : (typeof theirs.source === 'string' ? theirs.source : ''),
      theirsCategory: theirs === null ? null : (theirs.category ?? null),
      theirsEpoch: theirs === null ? null : (Number.isInteger(theirs.epoch) ? theirs.epoch : null),
    };
    this.#heading.dataset.changed = 'elsewhere';
    this.#showCompare();
  }

  /** The class pane's conflict: the class changed under its unsaved text, or its save was refused stale; theirs read again (code.class, or `theirsInfo`). */
  async #openClassConflict(data = null, theirsInfo = undefined) {
    const editing = this.#classEditing;
    if (editing === null) {
      return;
    }
    const name = editing.mode === 'new' ? classNameOfHeader(this.#headerEditor.value) : editing.klass;
    if (name === null) {
      return;
    }
    let theirs = theirsInfo;
    if (theirs === undefined) {
      try {
        theirs = await client.request('code.class', classArgs(name, null));
      } catch (error) {
        if (!error || error.tag !== 'notFound') {
          this.#setStatus(`${error.message || error}`, 'error', tagOf(error));
          return;
        }
        theirs = null;
      }
    }
    if (theirs !== null && theirs.retired === true) {
      theirs = null; // the name finds a retired version only: the class was removed
    }
    if (this.#classEditing !== editing) {
      return;
    }
    const latest = data ?? changeLog.latestOf(name, null, null);
    this.#conflict = {
      kind: 'class', mode: 'open', klass: name,
      who: latest ? changedBy(latest, this.#ownSession) : 'another writer',
      base: editing.mode === 'new' ? null : classText(editing.definition, editing.comment),
      baseDefinition: editing.mode === 'new' ? null : editing.definition,
      baseComment: editing.mode === 'new' ? null : editing.comment,
      theirs: theirs === null ? null : classText(theirs.definition, theirs.comment ?? ''),
      theirsDefinition: theirs === null ? null : theirs.definition,
      theirsComment: theirs === null ? null : (theirs.comment ?? ''),
      theirsState: theirs === null ? null : (theirs.state ?? null),
      theirsPackage: theirs === null ? null : theirs.package,
    };
    this.#heading.dataset.changed = 'elsewhere';
    this.#showCompare();
  }

  /** What the compare view shows of yours now: the editor's text, or the class pane's two halves. */
  #yoursText() {
    const conflict = this.#conflict;
    if (conflict === null) {
      return '';
    }
    if (conflict.kind === 'package') {
      return packageText(requiresOf(this.#packageRequires.value), this.#packageComment.value);
    }
    return conflict.kind === 'method' ? this.#editor.value : classText(this.#headerEditor.value, this.#commentEditor.value);
  }

  /** Renders the conflict (compareView's sentences) above the editor: base, theirs and yours, theirs and yours as differences to the base. */
  #showCompare() {
    const conflict = this.#conflict;
    if (conflict === null) {
      this.#comparePane.hidden = true;
      return;
    }
    const subject = conflict.kind === 'method' ? `${conflict.klass}${conflict.side === 'class' ? ' class' : ''} >> ${conflict.selector}`
      : conflict.kind === 'package' ? `the package ${conflict.name}` : conflict.klass;
    const view = compareView(subject, conflict.mode, conflict.who, conflict.base === null, conflict.theirs === null);
    this.#compareHeading.textContent = view.heading;
    this.#compareNote.textContent = view.note;
    for (const [name, button] of Object.entries(this.#compareButtons)) {
      button.hidden = !view.buttons.includes(name);
    }
    const protocols = conflict.kind === 'method'
      ? { base: conflict.base === null ? null : protocolOf(conflict.baseCategory), theirs: conflict.theirs === null ? null : protocolOf(conflict.theirsCategory), yours: protocolOf(this.#protocolInput.value) }
      : null;
    const column = (name, title, element) => {
      const section = document.createElement('section');
      section.className = 'mt-browser-compare-column';
      section.dataset.column = name;
      const head = document.createElement('h4');
      head.className = 'mt-browser-compare-title';
      head.textContent = title;
      section.append(head);
      if (protocols !== null && !(name !== 'yours' && conflict[name] === null)) {
        // The protocol is part of the method's text here: a category moved is a change too.
        const protocol = document.createElement('p');
        protocol.className = 'mt-browser-compare-protocol';
        protocol.dataset.changed = String(name !== 'base' && conflict.base !== null && protocols[name] !== protocols.base);
        protocol.textContent = `Protocol: ${protocols[name] ?? UNCLASSIFIED}`;
        section.append(protocol);
      }
      section.append(element);
      return section;
    };
    const plain = (text) => {
      const pre = document.createElement('pre');
      pre.className = 'mt-diff';
      pre.tabIndex = 0;
      pre.textContent = text ?? '';
      return pre;
    };
    const yours = this.#yoursText();
    this.#compareColumns.replaceChildren(
      column('base', view.titles.base, conflict.base === null ? plain('(absent: a new one)') : plain(conflict.base)),
      column('theirs', view.titles.theirs, conflict.theirs === null ? plain('(absent: removed, or not there)') : diffElement(lineDiff(conflict.base, conflict.theirs))),
      column('yours', view.titles.yours, diffElement(lineDiff(conflict.base, yours))),
    );
    this.#comparePane.dataset.mode = conflict.mode;
    this.#comparePane.hidden = false;
  }

  /** Closes the compare view. */
  closeCompare() {
    this.#conflict = null;
    this.#comparePane.hidden = true;
  }

  /** The open conflict, as plain data: { kind, mode, klass, side, selector, who, base, theirs, yours }, or null. */
  get conflict() {
    const conflict = this.#conflict;
    if (conflict === null) {
      return null;
    }
    return { kind: conflict.kind, mode: conflict.mode, klass: conflict.klass, name: conflict.name ?? null, side: conflict.side ?? null, selector: conflict.selector ?? null,
      who: conflict.who, base: conflict.base, theirs: conflict.theirs, yours: this.#yoursText(),
      protocols: conflict.kind === 'method'
        ? [...this.#compareColumns.querySelectorAll('.mt-browser-compare-protocol')].map((each) => each.textContent)
        : [] };
  }

  /**
   * Keep mine: yours saved over theirs on theirs as the base — the epoch theirs was read at, or
   * absent when theirs is gone —, the replaced text left in view (the compare view's 'kept' mode); a
   * change in the meantime is refused stale again and compared again.
   */
  async keepMine() {
    const conflict = this.#conflict;
    if (conflict === null || conflict.mode !== 'open') {
      return;
    }
    if (conflict.kind === 'method') {
      this.#editing = { ...this.#editing, epoch: conflict.theirsEpoch, source: conflict.theirs ?? this.#editing.source,
        selector: conflict.theirs === null ? null : conflict.selector };
      const saved = await this.save();
      if (saved && this.#conflict === conflict) {
        this.#conflict = { ...conflict, mode: 'kept' };
        this.#showCompare();
      }
      return;
    }
    if (conflict.kind === 'package') {
      if (conflict.theirsRecord === null) {
        // Theirs is the package's removal: yours defines it anew, as New package… would (the
        // review of slice WS-K45, 3).
        this.#packageForm = null;
        this.#showPackageMode();
        await this.definePackage();
        return;
      }
      // Yours saved on theirs as the base (slice WS-K45).
      this.#packageForm = { name: conflict.name, base: conflict.theirsRecord };
      const saved = await this.savePackage();
      if (saved && this.#conflict === conflict) {
        this.#conflict = { ...conflict, mode: 'kept' };
        this.#showCompare();
      }
      return;
    }
    const editing = this.#classEditing;
    this.#classEditing = conflict.theirs === null
      ? { ...editing, mode: 'new', klass: null }
      : { ...editing, mode: 'edit', klass: conflict.klass, definition: conflict.theirsDefinition, comment: conflict.theirsComment, state: conflict.theirsState };
    const saved = await this.saveClass();
    if (saved && this.#conflict === conflict) {
      this.#conflict = { ...conflict, mode: 'kept' };
      this.#showCompare();
    }
  }

  /** Take theirs: the editor shows theirs; yours is kept in the tab's storage, and Put mine back restores it (an undo). */
  async takeTheirs() {
    const conflict = this.#conflict;
    if (conflict === null || conflict.mode !== 'open') {
      return;
    }
    if (conflict.kind === 'method') {
      rememberUndo({ kind: 'method', klass: conflict.klass, side: conflict.side, selector: conflict.selector,
        text: this.#editor.value, category: this.#protocolInput.value });
      forgetUnsaved();
      this.closeCompare();
      if (conflict.theirs === null) {
        this.#selection = { ...this.#selection, selector: null };
        await this.#reloadProtocols(this.#selection.protocol, null);
      } else {
        this.#selection = { ...this.#selection, selector: conflict.selector };
        await this.#reloadMethod(conflict.klass, conflict.side, conflict.selector, conflict.theirsCategory ?? UNCLASSIFIED);
      }
      this.#setStatus(`Took theirs (${conflict.who}); Put mine back restores your text.`, 'result');
      this.#updateUndo();
      return;
    }
    if (conflict.kind === 'package') {
      // The form shows theirs, its base now; yours is kept for Put mine back (slice WS-K45).
      rememberUndo({ kind: 'package', name: conflict.name, requires: this.#packageRequires.value, comment: this.#packageComment.value });
      this.closeCompare();
      forgetUnsavedPackage();
      if (conflict.theirsRecord === null) {
        // Theirs is the package's removal: the pane closes, the package gone from the lists.
        this.#packageEditing = false;
        this.#packageForm = null;
        this.#packagePane.hidden = true;
        this.#showText(`${conflict.name} was removed (${conflict.who}).`, 'Browser');
        await this.refresh();
        this.#setStatus(`Took theirs (${conflict.who}): the package is gone; New package… defines it again.`, 'result');
        return;
      }
      this.#fillPackageForm(conflict.name, conflict.theirsRecord);
      this.#setStatus(`Took theirs (${conflict.who}); Put mine back restores your requirements and comment.`, 'result');
      this.#updateUndo();
      return;
    }
    rememberUndo({ kind: 'class', klass: conflict.klass, definition: this.#headerEditor.value, comment: this.#commentEditor.value });
    forgetUnsaved();
    this.closeCompare();
    if (conflict.theirs === null) {
      // Theirs is the class's removal: the pane closes, the class listed as removed.
      this.#classEditing = null;
      this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
      this.#fillList('protocols', [], null);
      this.#fillList('selectors', [], null);
      this.#showText(`${conflict.klass} was removed (${conflict.who}).`, this.#selection.package ?? 'Browser');
      await this.#refreshTree();
    } else {
      const info = await client.request('code.class', classArgs(conflict.klass, null));
      this.#selection = { ...this.#selection, package: info.package ?? this.#selection.package, klass: conflict.klass, classHash: null };
      this.#classInfo = info;
      this.#showClass(info);
    }
    this.#setStatus(`Took theirs (${conflict.who}); Put mine back restores your text.`, 'result');
    this.#updateUndo();
  }

  /** Merge: theirs becomes the editor's base, the editor keeps yours to merge by hand, the compare view stays beside it; Save saves the merge over theirs. */
  merge() {
    const conflict = this.#conflict;
    if (conflict === null || conflict.mode !== 'open') {
      return;
    }
    if (conflict.kind === 'method') {
      this.#editing = { ...this.#editing, epoch: conflict.theirsEpoch, source: conflict.theirs ?? this.#editing.source,
        category: conflict.theirs === null ? this.#editing.category : conflict.theirsCategory,
        selector: conflict.theirs === null ? null : conflict.selector };
    } else if (conflict.kind === 'package') {
      // Over a removed package the pane becomes New package…'s, yours in it: Define defines it anew.
      this.#packageForm = conflict.theirsRecord === null ? null : { name: conflict.name, base: conflict.theirsRecord };
      this.#showPackageMode();
    } else {
      this.#classEditing = conflict.theirs === null
        ? { ...this.#classEditing, mode: 'new', klass: null }
        : { ...this.#classEditing, mode: 'edit', klass: conflict.klass, definition: conflict.theirsDefinition, comment: conflict.theirsComment, state: conflict.theirsState };
    }
    this.#conflict = { ...conflict, mode: 'merge' };
    this.#showCompare();
    this.#setStatus('Merging: edit your text against theirs; Save saves it over theirs.', 'changed');
    (conflict.kind === 'method' ? this.#editor : conflict.kind === 'package' ? this.#packageComment : this.#headerEditor).focus();
  }

  /** Put mine back: the text Take theirs set aside, back in the editor as unsaved text over the image's version. */
  putMineBack() {
    const undo = rememberedUndo();
    if (undo === null) {
      return;
    }
    if (undo.kind === 'method' && this.#editing !== null && this.#editing.klass === undo.klass && this.#editing.side === undo.side
      && (this.#editing.selector === undo.selector || this.#editing.selector === null)) {
      this.#editor.value = undo.text;
      this.#protocolInput.value = undo.category ?? UNCLASSIFIED;
    } else if (undo.kind === 'class' && this.#classEditing !== null && this.#classEditing.klass === undo.klass) {
      this.#headerEditor.value = undo.definition;
      this.#commentEditor.value = undo.comment;
    } else if (undo.kind === 'package' && this.#packageEditing && this.#packageForm !== null && this.#packageForm.name === undo.name) {
      this.#packageRequires.value = undo.requires;
      this.#packageComment.value = undo.comment;
    } else {
      return;
    }
    forgetUndo();
    this.#updateUndo();
    this.#noteUnsaved();
    this.#setStatus('Your text is back, unsaved, over the image\'s version.', 'changed');
  }

  /** Shows Put mine back where an undo of Take theirs applies to the shown editor. */
  #updateUndo() {
    const undo = rememberedUndo();
    const applies = undo !== null && (undo.kind === 'method'
      ? this.#editing !== null && this.#editing.klass === undo.klass && this.#editing.side === undo.side && this.#editing.selector === undo.selector
      : undo.kind === 'package'
        ? this.#packageEditing && this.#packageForm !== null && this.#packageForm.name === undo.name
        : this.#classEditing !== null && this.#classEditing.klass === undo.klass);
    for (const button of this.#undoButtons) {
      button.hidden = !applies;
    }
  }

  // ---- unsaved text across a reload (ADR-035 K.3, as the workspace's, D42) ----------------------

  /** Keeps the shown editor's unsaved text in the tab's storage (or forgets it when there is none), a moment after the typing. */
  #noteUnsaved() {
    // Kept at once — a timer of a tab in the background fires late, and a reload would come first —;
    // the compare view's yours is drawn again a moment after the typing.
    if (this.isDirty && this.#editing.selector !== null) {
      const { klass, side, selector, source, epoch, category } = this.#editing;
      rememberUnsaved({ kind: 'method', klass, side, selector, base: { source, epoch, category }, text: this.#editor.value, category: this.#protocolInput.value });
    } else if (this.isDirty && this.#editing.selector === null) {
      // A New method pane's text, kept as well (the review of slice WS-MV2).
      const { klass, side } = this.#editing;
      rememberUnsaved({ kind: 'newMethod', klass, side, text: this.#editor.value, category: this.#protocolInput.value });
    } else if (this.isClassDirty && this.#classEditing.mode === 'edit') {
      const { klass, definition, comment } = this.#classEditing;
      rememberUnsaved({ kind: 'class', klass, base: { definition, comment }, definition: this.#headerEditor.value, comment: this.#commentEditor.value });
    } else if (this.isClassDirty && this.#classEditing.mode === 'new') {
      rememberUnsaved({ kind: 'newClass', package: this.#classEditing.package, definition: this.#headerEditor.value, comment: this.#commentEditor.value });
    } else if (this.#editing !== null || this.#classEditing !== null) {
      forgetUnsaved();
    }
    if (this.#conflict !== null) {
      clearTimeout(this.#unsavedTimer);
      this.#unsavedTimer = setTimeout(() => {
        if (this.#conflict !== null) {
          this.#showCompare();
        }
      }, 250);
    }
  }

  /** After a method was shown: the unsaved text kept for it, back in the editor over its base — compared side by side when the image moved on since. */
  #restoreUnsavedMethod(method) {
    const kept = rememberedUnsaved();
    const editing = this.#editing;
    if (kept === null || kept.kind !== 'method' || editing === null || editing.readOnly
      || kept.klass !== editing.klass || kept.side !== editing.side || kept.selector !== editing.selector) {
      return;
    }
    // The base's epoch is taken afresh when the image still holds the base (a restarted image
    // counts its epochs from 0 again; the review of slice WS-MV2, m3).
    const same = kept.base.source === method.source;
    this.#editing = { ...editing, source: kept.base.source, epoch: same ? (Number.isInteger(method.epoch) ? method.epoch : null) : kept.base.epoch, category: kept.base.category };
    this.#editor.value = kept.text;
    this.#protocolInput.value = kept.category;
    if (!same) {
      this.#openMethodConflict(null, method);
    } else {
      this.#setStatus(`Your unsaved text of ${methodName(editing)} is back from before the reload.`, 'changed');
    }
  }

  /**
   * After the page's first load restored the selection: a New method or New class pane's unsaved
   * text, opened again over the class and side or the package it was typed for (the review of slice
   * WS-MV2: a New pane's text survives a reload too; its base, absent, is checked when it is saved).
   */
  #restoreUnsavedNewPane() {
    const kept = rememberedUnsaved();
    if (kept === null || this.#editing !== null && this.isDirty || this.#classEditing !== null && this.isClassDirty) {
      return;
    }
    const { package: pkg, klass, side, selector, classHash } = this.#selection;
    if (kept.kind === 'newMethod' && klass === kept.klass && side === kept.side && selector === null && classHash === null) {
      this.newMethod();
      this.#editor.value = kept.text;
      this.#protocolInput.value = kept.category;
      this.#setStatus('Your new method\'s unsaved text is back from before the reload.', 'changed');
    } else if (kept.kind === 'newClass' && pkg === kept.package && klass === null) {
      this.newClass();
      this.#headerEditor.value = kept.definition;
      this.#commentEditor.value = kept.comment;
      this.#setStatus('Your new class\'s unsaved header and comment are back from before the reload.', 'changed');
    }
  }

  /** After a class was shown: its unsaved header and comment, back over their base, compared when the image moved on. */
  #restoreUnsavedClass(info) {
    const kept = rememberedUnsaved();
    const editing = this.#classEditing;
    if (kept === null || kept.kind !== 'class' || editing === null || editing.mode !== 'edit' || kept.klass !== editing.klass) {
      return;
    }
    this.#classEditing = { ...editing, definition: kept.base.definition, comment: kept.base.comment };
    this.#headerEditor.value = kept.definition;
    this.#commentEditor.value = kept.comment;
    if (kept.base.definition !== info.definition || kept.base.comment !== (info.comment ?? '')) {
      this.#openClassConflict(null, info);
    } else {
      this.#setStatus(`Your unsaved header and comment of ${editing.klass} are back from before the reload.`, 'changed');
    }
  }

  // ---- Follow (ADR-035 K.3) -------------------------------------------------------------------

  /** The writer the browser follows ('workspace w2'), or null. */
  get following() {
    return this.#following;
  }

  /** Follows `writer` — each method it saves is opened here as it saves it, while the browser holds no unsaved text —, or stops with null. */
  follow(writer) {
    this.#following = typeof writer === 'string' && writer !== '' ? writer : null;
    this.#followText.textContent = this.#following === null ? '' : `Following ${originLabel(this.#following, this.#ownSession)}: each method it saves opens here as it saves it.`;
    this.#followBanner.hidden = this.#following === null;
    document.dispatchEvent(new CustomEvent('mt-follow', { detail: this.#following }));
  }

  /**
   * A change of the stream (changeLog): one of this tab's own evaluations — which reaches none of
   * its views, the registry counting it the tab's own (WS-MV1) — applied as a notice, so that the
   * browser follows what the workspace's evaluation changed; and what Follow opens.
   */
  async #onStreamChange(data) {
    const own = this.#ownSession;
    if (own !== null && typeof data.origin === 'string' && data.origin === `evaluation in browser session ${own}`) {
      this.#takeNotice({ ...data, view: VIEW_NAME });
    }
    if (this.#following === null || writerOf(data.origin) !== this.#following) {
      return;
    }
    if (data.kind !== 'methodAdded' && data.kind !== 'methodChanged') {
      return;
    }
    // One at a time, the latest save waiting (the review of slice WS-MV2, m4): a burst of saves
    // opens the last of them, not one browse each side by side.
    this.#followPending = data;
    if (this.#followRunning) {
      return;
    }
    this.#followRunning = true;
    try {
      while (this.#followPending !== null) {
        const next = this.#followPending;
        this.#followPending = null;
        const still = () => this.#following !== null && writerOf(next.origin) === this.#following && !this.isDirty && !this.isClassDirty;
        if (!still()) {
          if (this.#following !== null && (this.isDirty || this.isClassDirty)) {
            this.#setStatus(`${originLabel(next.origin, this.#ownSession)} saved ${next.class} >> ${next.selector}; not opened, the editor holds your unsaved text.`, 'changed');
          }
          continue;
        }
        await this.browseChange(next, still);
        if (this.#selection.selector === next.selector && still()) {
          this.#setStatus(`Following: ${next.class}${next.side === 'class' ? ' class' : ''} >> ${next.selector} saved by ${changedBy(next, this.#ownSession)}.`, 'changed');
        }
      }
    } finally {
      this.#followRunning = false;
    }
  }

  /**
   * Opens what a change of the stream names: its method (package, class, side, protocol and
   * selector selected) or its class. `proceed`, asked again after each read, may stop it before it
   * moves the selection — Follow's, when the user began to type meanwhile.
   */
  async browseChange(change, proceed = () => true) {
    const klass = change.class;
    if (typeof klass !== 'string' || klass === '') {
      return;
    }
    let info;
    try {
      info = await client.request('code.class', { name: klass });
    } catch (error) {
      this.#setStatus(`${klass}: ${error.message || error}`, 'error');
      return;
    }
    if (!proceed()) {
      return;
    }
    const side = change.side === 'class' ? 'class' : 'instance';
    let protocol = null;
    let selector = null;
    if (typeof change.selector === 'string' && change.kind !== 'methodRemoved') {
      try {
        const method = await client.request('code.source', { class: klass, side, selector: change.selector });
        protocol = method.category ?? UNCLASSIFIED;
        selector = change.selector;
      } catch {
        // gone again: the class is browsed
      }
      if (!proceed()) {
        return;
      }
    }
    this.#selection = { ...this.#selection, side };
    for (const button of this.#sideButtons) {
      button.setAttribute('aria-pressed', String(button.dataset.side === side));
    }
    await this.selectPackage(info.package ?? UNPACKAGED, { package: info.package, klass, side, protocol, selector, classHash: null });
  }

  // ---- marks: what Claude depends on (ADR-035 K.3) ---------------------------------------------

  /** What the last changes.marks answered: { workspaces, packages, classes, methods, wholeClasses, wholePackages }, or null. */
  get marks() {
    return this.#marks === null ? null : JSON.parse(JSON.stringify(this.#marks));
  }

  #onView = (event) => {
    if (event.detail === 'browser') {
      this.#scheduleMarks(true);
    } else {
      this.#stopMarks();
    }
  };

  /** Reads the marks now (`soon`: once the lists settled) and every MARKS_INTERVAL_MS while the Browser is shown. */
  #scheduleMarks(soon = false) {
    if (soon) {
      if (!this.#marksPending) {
        this.#marksPending = true;
        setTimeout(() => {
          this.#marksPending = false;
          this.#refreshMarks();
        }, 150);
      }
    }
    if (this.#marksTimer === 0 && client.isConnected) {
      this.#refreshMarks();
      this.#marksTimer = setInterval(() => {
        if (!client.isConnected || this.closest('.mt-view')?.hidden) {
          this.#stopMarks();
          return;
        }
        this.#refreshMarks();
      }, MARKS_INTERVAL_MS);
    }
  }

  #stopMarks() {
    if (this.#marksTimer !== 0) {
      clearInterval(this.#marksTimer);
      this.#marksTimer = 0;
    }
  }

  async #refreshMarks() {
    if (!client.isConnected) {
      return;
    }
    try {
      this.#marks = await client.request('changes.marks');
    } catch (error) {
      if (error && error.tag === 'unknownOperation') {
        this.#stopMarks();
      }
      return;
    }
    this.#applyMarks();
  }

  /** Marks the listed packages, classes and selectors a workspace depends on (markOf), with who in the item's title. */
  #applyMarks() {
    workspaceNumbers.learn(this.#marks?.workspaces ?? []);
    const { package: pkg, klass, side } = this.#selection;
    for (const name of LISTS) {
      for (const item of this.#lists[name].children) {
        const owners = markOf(this.#marks, name, { package: pkg, klass, side, value: item.dataset.value, name: item.dataset.name ?? null, retired: item.dataset.retired ?? null });
        if (owners.length === 0) {
          delete item.dataset.watched;
          if (item.dataset.watchedTitle !== undefined) {
            item.title = item.dataset.plainTitle ?? '';
            delete item.dataset.watchedTitle;
          }
        } else {
          const words = owners.map((owner) => originLabel(owner, this.#ownSession)).join('; ');
          item.dataset.watched = 'true';
          if (item.dataset.plainTitle === undefined) {
            item.dataset.plainTitle = item.title ?? '';
          }
          item.dataset.watchedTitle = words;
          item.title = `${item.dataset.plainTitle ? `${item.dataset.plainTitle} — ` : ''}${words} depend${owners.length === 1 ? 's' : ''} on this: an edit reaches ${owners.length === 1 ? 'it' : 'them'}`;
        }
      }
    }
  }

  #keyOf(entry) {
    return classKey(entry.name, entry.retired ? entry.identityHash : null);
  }

  #fillPackages(packages, selected) {
    this.#kernelPackages = new Set(packages.filter((entry) => entry.kernel === true).map((entry) => entry.name));
    this.#fillList('packages', packages.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.classes),
    })), selected);
  }

  /** Fills the classes list from code.classes' entries: flat, or as the hierarchy (classTree) with a superclass of another package greyed. */
  #fillClasses(classes) {
    this.#classEntries = classes;
    const item = (entry, depth = 0) => ({
      value: this.#keyOf(entry),
      label: entry.name,
      detail: classDetail(entry),
      depth,
      title: entry.retired
        ? `${entry.name} version ${entry.version ?? 1}, retired: its name no longer finds it — a new version or a removal unbound it`
        : entry.superclass ? `${entry.name} inherits from ${entry.superclass}` : entry.name,
      data: entry.retired
        ? { name: entry.name, retired: 'true', version: String(entry.version ?? 1), classHash: String(entry.identityHash) }
        : { name: entry.name, retired: 'false', version: String(entry.version ?? 1) },
    });
    const items = !this.#hierarchy ? classes.map((entry) => item(entry)) : classTree(classes).map((row) => (row.foreign
      ? {
        value: `superclass:${row.name}`, label: row.name, detail: row.package ?? '', depth: 0, disabled: true,
        title: `${row.name}${row.package ? ` (${row.package})` : ''}: a superclass of another package, shown to place its subclasses — browse it in its own package`,
        data: { foreign: 'true' },
      }
      : item(row.entry, row.depth)));
    this.#fillList('classes', items, classKey(this.#selection.klass, this.#selection.classHash));
    this.#lists.classes.dataset.view = this.#hierarchy ? 'hierarchy' : 'flat';
  }

  /** Shows the classes flat (false) or as the hierarchy (true), keeping the selection; the choice is kept for a reload. */
  showHierarchy(hierarchy) {
    this.#hierarchy = hierarchy === true;
    for (const button of this.#viewButtons) {
      button.setAttribute('aria-pressed', String((button.dataset.view === 'hierarchy') === this.#hierarchy));
    }
    this.#fillClasses(this.#classEntries);
    this.#markSelected('classes', this.#selection.klass === null ? null : classKey(this.#selection.klass, this.#selection.classHash));
    this.#updateTools();
  }

  /**
   * Fills the protocols list from code.protocols' answer for the selected class and side, with the
   * empty protocols this tab keeps for them (mergeEmptyProtocols) — those a method was saved into
   * since are real now and dropped from what the tab keeps —; answers the list shown.
   */
  #fillProtocols(protocols) {
    this.#protocolEntries = protocols;
    const { klass, side, classHash } = this.#selection;
    let shown = protocols;
    if (klass !== null && classHash === null) {
      const key = protocolKey(klass, side);
      const kept = this.#emptyProtocols.get(key) ?? [];
      const still = kept.filter((name) => !protocols.some((entry) => entry.name === name));
      if (still.length !== kept.length) {
        this.#keepEmptyProtocols(key, still);
      }
      shown = mergeEmptyProtocols(protocols, still);
    }
    this.#fillList('protocols', shown.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.selectors.length),
      title: entry.empty ? `${entry.name}: an empty protocol this tab keeps until a method is saved into it (a protocol exists through its methods' categories)` : undefined,
      data: entry.empty ? { selectors: '[]', empty: 'true' } : { selectors: JSON.stringify(entry.selectors) },
    })), this.#selection.protocol);
    return shown;
  }

  /** Sets the empty protocols kept for one side of a class (none: the key goes) and keeps them in sessionStorage. */
  #keepEmptyProtocols(key, names) {
    if (names.length === 0) {
      this.#emptyProtocols.delete(key);
    } else {
      this.#emptyProtocols.set(key, [...names]);
    }
    rememberEmptyProtocols(this.#emptyProtocols);
  }

  /** The class shown again after a protocol or side change — unless the class pane already shows it, whose unsaved text stays. */
  #returnToClass() {
    if (this.#classInfo === null) {
      return;
    }
    if (this.#editing === null && this.#exporting === null && !this.#packageEditing && this.#classEditing !== null
        && this.#classEditing.mode === 'edit' && this.#classEditing.klass === this.#classInfo.name && !this.#classPane.hidden) {
      this.#heading.textContent = classHeading(this.#classInfo, this.#selection.side);
      return;
    }
    this.#showClass(this.#classInfo);
  }

  #showClass(info) {
    this.#heading.textContent = classHeading(info, this.#selection.side);
    delete this.#heading.dataset.changed;
    this.#editing = null;
    this.#packageEditing = false;
    const notes = classNotes(info);
    if (info.retired) {
      this.#classEditing = null;
      const lines = [
        `${info.name} version ${info.version ?? 1} is retired: its name no longer finds it — a new version took the name, or the class was removed. Its instances and the code that names it keep it; it is shown read-only.`,
        '',
        info.definition,
      ];
      if (info.comment) {
        lines.push('', `"${info.comment.replace(/"/g, '""')}"`);
      }
      if (notes) {
        lines.push('', notes);
      }
      this.#showPre(lines.join('\n'), 'class');
      return;
    }
    this.#classEditing = { mode: 'edit', klass: info.name, package: info.package, definition: info.definition, comment: info.comment ?? '', state: info.state ?? null };
    this.#showClassEditor(info.definition, info.comment ?? '', notes);
    this.#restoreUnsavedClass(info);
    this.#updateUndo();
  }

  #showMethod(klass, side, selector, method) {
    const head = `${klass}${side === 'class' ? ' class' : ''} >> ${selector}`;
    const parts = [method.category ?? UNCLASSIFIED];
    if (method.primitive) {
      parts.push(`primitive ${method.primitive}`);
    }
    for (const pragma of method.pragmas ?? []) {
      parts.push(formatPragma(pragma));
    }
    const retired = this.#selection.classHash !== null;
    if (method.generated === true) {
      parts.push('derived');
    } else if (retired) {
      parts.push('retired version');
    }
    this.#heading.textContent = `${head}  ·  ${parts.join('  ·  ')}`;
    delete this.#heading.dataset.changed;
    const source = typeof method.source === 'string' ? method.source : '';
    const note = method.generated === true
      ? 'Derived: generated from the class header\'s class-side declarations — edit the header instead.'
      : retired ? 'A method of a retired version: read-only.' : null;
    this.#editing = {
      klass, side, selector,
      epoch: Number.isInteger(method.epoch) ? method.epoch : null,
      source,
      category: method.category ?? null,
      readOnly: note !== null,
      note,
    };
    this.#showEditor(source, method.category ?? UNCLASSIFIED);
    if (typeof method.source !== 'string') {
      this.#setStatus('This image was built without sources (manytalk build --no-sources): nothing to edit.', 'error');
      return;
    }
    this.#restoreUnsavedMethod(method);
    this.#updateUndo();
  }

  /** Hides every view of the source pane. The start pane ends with it: what comes instead is somebody's work. */
  #hidePanes() {
    this.#starting = false;
    if (this.isPackageDirty && !this.#packagePane.hidden) {
      // Left with unsaved text (the review of slice WS-K45, 5): kept, and said so.
      this.#noteUnsavedPackage();
      this.#setStatus(`Your unsaved edit of ${this.#packageForm.name} is kept: Edit package… on it brings it back.`, 'changed');
    }
    this.#text.hidden = true;
    this.#editor.hidden = true;
    this.#editBar.hidden = true;
    this.#classPane.hidden = true;
    this.#closeQuestion();
    this.#packagePane.hidden = true;
    this.#exportPane.hidden = true;
    this.#exporting = null;
    this.#clearMarker();
    this.#setWarnings([]);
  }

  /** Shows the read-only pane with `text` (kind: info, class, error); hides the other views. */
  #showPre(text, kind) {
    this.#hidePanes();
    this.#packageEditing = false;
    this.#text.textContent = text;
    this.#text.dataset.kind = kind;
    this.#text.hidden = false;
  }

  /** Shows the method editor with `source` and the protocol field with `category` (read-only with its note for a derived method or a retired version's). */
  #showEditor(source, category) {
    this.#hidePanes();
    this.#packageEditing = false;
    this.#classEditing = null;
    this.#text.dataset.kind = 'method';
    const readOnly = this.#editing !== null && this.#editing.readOnly;
    this.#editor.value = source;
    this.#editor.readOnly = readOnly;
    this.#editor.hidden = false;
    this.#editBar.hidden = false;
    this.#saveButton.hidden = readOnly;
    this.#revertButton.hidden = readOnly;
    this.#protocolInput.disabled = readOnly;
    this.#protocolInput.value = category;
    this.#editNote.textContent = readOnly ? this.#editing.note : '';
    this.#editNote.hidden = !readOnly;
  }

  /** Shows the class pane: the header and the comment, editable, with the class's notes (its value fields, its schema). */
  #showClassEditor(definition, comment, notes) {
    this.#hidePanes();
    this.#packageEditing = false;
    this.#text.dataset.kind = 'class';
    this.#headerEditor.value = definition;
    this.#commentEditor.value = comment;
    this.#headerEditor.scrollTop = 0;
    this.#commentEditor.scrollTop = 0;
    this.#classNotes.textContent = notes;
    this.#classNotes.hidden = !notes;
    this.#closeQuestion();
    this.#showClassification(null);
    this.#classPane.hidden = false;
  }

  /** The class pane's classification (a classificationView), or none: its sentence, and Create new version when it offers one. */
  #showClassification(view) {
    this.#classification = view;
    if (view === null || view.label === '') {
      this.#classificationBox.textContent = '';
      this.#classificationBox.hidden = true;
      delete this.#classificationBox.dataset.kind;
      this.#newVersionButton.hidden = true;
      return;
    }
    this.#classificationBox.textContent = view.label;
    this.#classificationBox.dataset.kind = view.kind;
    this.#classificationBox.hidden = false;
    this.#newVersionButton.hidden = !view.offer;
  }

  #showExport() {
    const { subject, files } = this.#exporting;
    this.#heading.textContent = `Tonel of ${subject}  ·  ${files.length} file${files.length === 1 ? '' : 's'}`;
    delete this.#heading.dataset.changed;
    const exporting = this.#exporting;
    this.#hidePanes();
    this.#exporting = exporting;
    this.#exportFiles.replaceChildren(...files.map((file, index) => {
      const option = document.createElement('option');
      option.value = String(index);
      option.textContent = file.path;
      return option;
    }));
    this.#exportFiles.hidden = files.length < 2;
    this.#exportFiles.value = '0';
    this.#exportText.value = files[0]?.tonel ?? '';
    this.#exportPane.dataset.files = String(files.length);
    this.#exportPane.hidden = false;
  }

  #showText(text, heading) {
    this.#heading.textContent = heading;
    delete this.#heading.dataset.changed;
    this.#editing = null;
    this.#classEditing = null;
    this.#showPre(text, 'info');
  }

  #showError(error) {
    const message = error && error.message ? error.message : String(error);
    this.#setStatus(message, 'error', tagOf(error));
    this.#heading.textContent = 'Request failed';
    delete this.#heading.dataset.changed;
    this.#editing = null;
    this.#classEditing = null;
    this.#showPre(message, 'error');
  }

  #clearMarker() {
    this.#marker.textContent = '';
    this.#marker.hidden = true;
  }

  #setWarnings(warnings) {
    this.#warnings.replaceChildren(...warnings.map((text) => {
      const item = document.createElement('li');
      item.textContent = `warning: ${text}`;
      return item;
    }));
    this.#warnings.hidden = warnings.length === 0;
  }

  /** The status line: a sentence for people; an error's tag, for a program that reads the page, stays off it (`data-tag`). */
  #setStatus(text, kind, tag = '') {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
    this.#status.dataset.tag = tag;
  }

  /** Keeps the selection (and the classes' view) for a reload, and every menu's entries enabled as the selection allows (menuEnabled). */
  #updateTools() {
    rememberSelection(this.#selection, this.#hierarchy);
    for (const pane of Object.keys(this.#menus)) {
      if (this.#menus[pane].menu !== null) {
        this.#refreshMenu(pane);
      }
    }
    // The view registers what it shows now, before the reads the selection asks for (ADR-035 K.2).
    this.#syncWatch();
    const conflict = this.#conflict;
    if (conflict !== null && conflict.mode !== 'kept') {
      const { klass, side, selector } = this.#selection;
      const away = conflict.kind === 'method'
        ? klass !== conflict.klass || side !== conflict.side || (selector !== null && selector !== conflict.selector)
        : klass !== null && klass !== conflict.klass;
      if (away && this.#editing?.klass !== conflict.klass && this.#classEditing?.klass !== conflict.klass) {
        this.closeCompare();
      }
    }
    if (this.#undoButtons.length > 0) {
      this.#updateUndo();
    }
  }

  /**
   * Replaces the items of a list; each item is { value, label, detail?, title?, data?, depth?,
   * disabled? } — depth indents it (the classes' hierarchy), disabled shows it greyed and not
   * selectable (a superclass of another package there).
   */
  #fillList(name, items, selected) {
    const list = this.#lists[name];
    list.replaceChildren();
    for (const item of items) {
      const li = document.createElement('li');
      li.className = 'mt-list-item';
      li.setAttribute('role', 'option');
      li.dataset.value = item.value;
      li.setAttribute('aria-selected', String(item.value === selected && item.disabled !== true));
      li.tabIndex = -1;
      if (item.title) {
        li.title = item.title;
      }
      if (item.disabled === true) {
        li.setAttribute('aria-disabled', 'true');
      }
      if (Number.isInteger(item.depth) && item.depth > 0) {
        li.dataset.depth = String(item.depth);
        li.style.setProperty('--mt-browser-depth', String(item.depth));
      }
      for (const [key, value] of Object.entries(item.data ?? {})) {
        li.dataset[key] = value;
      }
      const label = document.createElement('span');
      label.className = 'mt-list-label';
      label.textContent = item.label;
      li.append(label);
      if (item.detail) {
        const detail = document.createElement('span');
        detail.className = 'mt-list-detail';
        detail.textContent = item.detail;
        li.append(detail);
      }
      list.append(li);
    }
    list.dataset.count = String(items.length);
    if (this.#marks !== null) {
      this.#applyMarks();
    }
  }

  #markSelected(name, value) {
    for (const item of this.#lists[name].children) {
      const selected = value !== null && item.dataset.value === value;
      item.setAttribute('aria-selected', String(selected));
      if (selected) {
        item.scrollIntoView({ block: 'nearest' });
      }
    }
  }

  #activate(name, item) {
    if (item.getAttribute('aria-disabled') === 'true') {
      return;
    }
    const value = item.dataset.value;
    if (name === 'packages') {
      this.selectPackage(value);
    } else if (name === 'classes') {
      const retired = item.dataset.retired === 'true';
      this.selectClass(item.dataset.name ?? value, null, retired ? Number(item.dataset.classHash) : null);
    } else if (name === 'protocols') {
      this.selectProtocol(value);
    } else if (name === 'selectors') {
      this.selectSelector(value);
    }
  }

  #onListKeyDown(name, event) {
    if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
      event.preventDefault();
      this.#openMenuAtSelection(name);
      return;
    }
    const list = this.#lists[name];
    const items = [...list.children].filter((item) => item.getAttribute('aria-disabled') !== 'true');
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
    } else {
      return;
    }
    event.preventDefault();
    if (next !== current) {
      this.#activate(name, items[next]);
    }
  }

  /** Tab inserts a tab into `textarea`; answers whether the key was Tab. */
  #insertTab(textarea, event) {
    if (event.key !== 'Tab' || event.ctrlKey || event.metaKey || event.altKey || textarea.readOnly) {
      return false;
    }
    event.preventDefault();
    const { value, selectionStart, selectionEnd } = textarea;
    textarea.value = `${value.slice(0, selectionStart)}\t${value.slice(selectionEnd)}`;
    textarea.setSelectionRange(selectionStart + 1, selectionStart + 1);
    return true;
  }

  /** The editor's keys (ADR-021 D.4): Tab inserts a tab, Ctrl/Cmd-S saves, Ctrl/Cmd-D, -P and -I as the workspace. */
  #onEditorKeyDown(event) {
    if (this.#insertTab(this.#editor, event)) {
      return;
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
      return;
    }
    const key = event.key.toLowerCase();
    if (key === 's') {
      event.preventDefault();
      this.save();
    } else if (key === 'd') {
      event.preventDefault();
      this.doIt();
    } else if (key === 'p') {
      event.preventDefault();
      this.printIt();
    } else if (key === 'i') {
      event.preventDefault();
      this.inspectIt();
    }
  }

  /** The class pane's keys: Tab inserts a tab in the header, Ctrl/Cmd-S saves the class. */
  #onClassKeyDown(textarea, event) {
    if (textarea === this.#headerEditor && this.#insertTab(textarea, event)) {
      return;
    }
    if ((event.metaKey || event.ctrlKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 's') {
      event.preventDefault();
      this.saveClass();
    }
  }

  /** The class pane's two text areas as laid out — each one's height, minimum and base (padding and border) — with their total; null while they are not laid out (the pane or its view hidden). */
  #dividerPanes() {
    const measure = (textarea) => {
      const style = getComputedStyle(textarea);
      const px = (value) => parseFloat(value) || 0;
      return {
        height: textarea.getBoundingClientRect().height,
        min: px(style.minHeight),
        base: px(style.paddingTop) + px(style.paddingBottom) + px(style.borderTopWidth) + px(style.borderBottomWidth),
      };
    };
    const header = measure(this.#headerEditor);
    const comment = measure(this.#commentEditor);
    return header.height > 0 && comment.height > 0 ? { header, comment, total: header.height + comment.height } : null;
  }

  /** Moves the divider so that the class definition is `wanted` pixels high, as far as the panes' minimums allow, their total kept (`panes` as #dividerPanes measured them). */
  #moveDivider(wanted, panes) {
    const { split } = dividerSplit(wanted, panes.total, panes.header, panes.comment);
    if (split !== null) {
      this.#setSplit(split);
    }
  }

  /** Sets the class pane's --mt-browser-split and --mt-browser-rest (the comment's 100 − split), which last while the page lives, and the divider's ARIA values. */
  #setSplit(split) {
    this.#classPane.style.setProperty('--mt-browser-split', split.toFixed(3));
    this.#classPane.style.setProperty('--mt-browser-rest', (100 - split).toFixed(3));
    this.#updateDivider();
  }

  /** The divider's ARIA values (the window splitter): the class definition's per cent of the two panes' height, now and at either pane's minimum. */
  #updateDivider() {
    const panes = this.#dividerPanes();
    if (panes === null) {
      return;
    }
    const percent = (height) => String(Math.round((100 * height) / panes.total));
    const low = panes.header.min;
    const high = Math.max(low, panes.total - panes.comment.min);
    this.#divider.setAttribute('aria-valuenow', percent(Math.min(Math.max(panes.header.height, low), high)));
    this.#divider.setAttribute('aria-valuemin', percent(low));
    this.#divider.setAttribute('aria-valuemax', percent(high));
  }

  #onDividerPointerDown(event) {
    if (event.button !== 0 || !event.isPrimary) {
      return;
    }
    const panes = this.#dividerPanes();
    if (panes === null) {
      return;
    }
    this.#dividerDrag = { pointerId: event.pointerId, startY: event.clientY, panes };
    this.#divider.setPointerCapture(event.pointerId);
    this.#divider.dataset.dragging = 'true';
  }

  #onDividerPointerMove(event) {
    const drag = this.#dividerDrag;
    if (drag !== null && event.pointerId === drag.pointerId) {
      this.#moveDivider(drag.panes.header.height + event.clientY - drag.startY, drag.panes);
    }
  }

  #endDividerDrag(event) {
    if (this.#dividerDrag !== null && event.pointerId === this.#dividerDrag.pointerId) {
      this.#dividerDrag = null;
      delete this.#divider.dataset.dragging;
    }
  }

  /** The divider's keys (the WAI-ARIA window splitter): Up and Down move it by a line of the class definition, Home and End to either pane's minimum, Enter to the definition's minimum and, pressed again there, back. */
  #onDividerKeyDown(event) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
      return;
    }
    const panes = this.#dividerPanes();
    if (panes === null) {
      return;
    }
    const height = panes.header.height;
    const line = parseFloat(getComputedStyle(this.#headerEditor).lineHeight) || 20;
    let wanted;
    if (event.key === 'ArrowUp') {
      wanted = height - line;
    } else if (event.key === 'ArrowDown') {
      wanted = height + line;
    } else if (event.key === 'Home') {
      wanted = panes.header.min;
    } else if (event.key === 'End') {
      wanted = panes.total - panes.comment.min;
    } else if (event.key === 'Enter' && height > panes.header.min + 0.5) {
      this.#dividerRestore = dividerSplit(height, panes.total, panes.header, panes.comment).split;
      wanted = panes.header.min;
    } else if (event.key === 'Enter' && this.#dividerRestore !== null) {
      event.preventDefault();
      this.#setSplit(this.#dividerRestore);
      this.#dividerRestore = null;
      return;
    } else {
      return;
    }
    event.preventDefault();
    this.#moveDivider(wanted, panes);
  }

  #build() {
    this.classList.add('mt-tool', 'mt-browser');
    const lists = document.createElement('div');
    lists.className = 'mt-browser-lists';
    const titles = { packages: 'Packages', classes: 'Classes', protocols: 'Protocols', selectors: 'Selectors' };
    for (const name of LISTS) {
      const column = document.createElement('div');
      column.className = 'mt-browser-column';
      column.dataset.list = name;
      const head = document.createElement('div');
      head.className = 'mt-browser-column-head';
      const title = document.createElement('h3');
      title.className = 'mt-browser-column-title';
      title.id = `browser-${name}-title`;
      title.textContent = titles[name];
      head.append(title);
      if (name === 'protocols') {
        head.append(this.#buildSideSwitch());
      } else if (name === 'classes') {
        head.append(this.#buildViewSwitch());
      }
      head.append(this.#buildColumnTools(name));
      const list = document.createElement('ul');
      list.className = 'mt-list';
      list.setAttribute('role', 'listbox');
      list.setAttribute('aria-labelledby', title.id);
      list.tabIndex = 0;
      list.dataset.list = name;
      list.addEventListener('click', (event) => {
        const item = event.target.closest('.mt-list-item');
        if (item && list.contains(item)) {
          this.#activate(name, item);
        }
      });
      list.addEventListener('keydown', (event) => this.#onListKeyDown(name, event));
      this.#lists[name] = list;
      const menu = this.#buildMenu(name);
      this.#menus[name].menu = menu;
      column.append(head, list, menu);
      list.addEventListener('contextmenu', (event) => this.#onListContextMenu(name, event));
      lists.append(column);
    }

    const source = document.createElement('div');
    source.className = 'mt-browser-source';
    this.#heading = document.createElement('div');
    this.#heading.className = 'mt-browser-heading';
    this.#text = document.createElement('pre');
    this.#text.className = 'mt-browser-text';
    this.#text.tabIndex = 0;
    this.#text.setAttribute('aria-label', 'Source');
    this.#text.dataset.kind = 'info';

    this.#editor = this.#textarea('mt-browser-editor', 'Method source', 14);
    this.#editor.addEventListener('keydown', (event) => this.#onEditorKeyDown(event));
    this.#editor.addEventListener('input', () => this.#noteUnsaved());

    this.#editBar = document.createElement('div');
    this.#editBar.className = 'mt-toolbar mt-browser-editbar';
    this.#editBar.hidden = true;
    const protocolLabel = document.createElement('label');
    protocolLabel.className = 'mt-browser-protocol';
    protocolLabel.textContent = 'Protocol ';
    this.#protocolInput = document.createElement('input');
    this.#protocolInput.type = 'text';
    this.#protocolInput.spellcheck = false;
    this.#protocolInput.setAttribute('aria-label', 'Protocol of the method');
    protocolLabel.append(this.#protocolInput);
    this.#saveButton = this.#button('Save', 'Compile and install the method (Ctrl/Cmd-S)', () => this.save());
    this.#revertButton = this.#button('Revert', 'Reload the source from the image, dropping the edits', () => this.revert());
    this.#protocolInput.addEventListener('input', () => this.#noteUnsaved());
    this.#editNote = document.createElement('span');
    this.#editNote.className = 'mt-browser-editnote';
    this.#editNote.hidden = true;
    const methodUndo = this.#button('Put mine back', 'Put back the text Take theirs set aside, unsaved, over the image\'s version', () => this.putMineBack());
    methodUndo.hidden = true;
    this.#undoButtons.push(methodUndo);
    this.#editBar.append(this.#saveButton, this.#revertButton, methodUndo, this.#editNote, protocolLabel);

    this.#classPane = this.#buildClassPane();
    this.#packagePane = this.#buildPackagePane();

    this.#marker = document.createElement('pre');
    this.#marker.className = 'mt-browser-marker';
    this.#marker.setAttribute('role', 'alert');
    this.#marker.hidden = true;

    this.#warnings = document.createElement('ul');
    this.#warnings.className = 'mt-workspace-warnings mt-browser-warnings';
    this.#warnings.setAttribute('aria-label', 'Compiler warnings');
    this.#warnings.hidden = true;

    this.#exportPane = document.createElement('div');
    this.#exportPane.className = 'mt-browser-export';
    this.#exportPane.hidden = true;
    const exportBar = document.createElement('div');
    exportBar.className = 'mt-toolbar';
    this.#exportFiles = document.createElement('select');
    this.#exportFiles.className = 'mt-browser-export-files';
    this.#exportFiles.setAttribute('aria-label', 'Exported file');
    this.#exportFiles.addEventListener('change', () => {
      const file = this.#exporting?.files[Number(this.#exportFiles.value)];
      this.#exportText.value = file ? file.tonel : '';
    });
    exportBar.append(
      this.#exportFiles,
      this.#button('Copy', 'Copy the shown file to the clipboard', () => this.copyExport(false)),
      this.#button('Copy all', 'Copy every file to the clipboard', () => this.copyExport(true)),
      this.#button('Close', 'Back to the class or method', () => this.closeExport()),
    );
    this.#exportText = this.#textarea('mt-browser-export-text', 'Tonel text', 14);
    this.#exportText.readOnly = true;
    this.#exportText.hidden = false;
    this.#exportPane.append(exportBar, this.#exportText);

    this.#referencesPane = this.#buildReferencesPane();
    this.#comparePane = this.#buildComparePane();
    this.#followBanner = document.createElement('div');
    this.#followBanner.className = 'mt-toolbar mt-browser-follow';
    this.#followBanner.setAttribute('role', 'status');
    this.#followBanner.hidden = true;
    this.#followText = document.createElement('span');
    this.#followText.className = 'mt-browser-follow-text';
    this.#followBanner.append(this.#followText, this.#button('Stop following', 'Stop opening the methods the workspace saves', () => this.follow(null)));

    source.append(this.#followBanner, this.#referencesPane, this.#heading, this.#comparePane, this.#text, this.#editor, this.#editBar, this.#classPane,
      this.#packagePane, this.#marker, this.#warnings, this.#exportPane);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-browser-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.#dialog = this.#buildDialog();
    this.#buildDisk();
    this.append(lists, source, this.#diskBar, this.#status, this.#dialog, this.#loadDialog);
    this.#updateTools();
  }

  /**
   * The browser's dialog (slice WS-E10.1), a modal <dialog> in the page — never a browser prompt —
   * in one of two modes: 'find', Find class's search field over a list of the classes found, and
   * 'protocol', New protocol's name field with the hint that the protocol stays empty in this tab
   * until a method is saved into it. Escape and a click outside it close it, giving the focus back.
   */
  #buildDialog() {
    const dialog = document.createElement('dialog');
    dialog.className = 'mt-browser-dialog';
    dialog.setAttribute('aria-labelledby', 'browser-dialog-title');
    dialog.setAttribute('aria-describedby', 'browser-dialog-hint');
    this.#dialogTitle = document.createElement('h3');
    this.#dialogTitle.className = 'mt-browser-dialog-title';
    this.#dialogTitle.id = 'browser-dialog-title';
    this.#dialogHint = document.createElement('p');
    this.#dialogHint.className = 'mt-browser-dialog-hint';
    this.#dialogHint.id = 'browser-dialog-hint';
    this.#dialogInput = document.createElement('input');
    this.#dialogInput.type = 'text';
    this.#dialogInput.className = 'mt-browser-dialog-input';
    this.#dialogInput.spellcheck = false;
    this.#dialogInput.autocomplete = 'off';
    this.#dialogInput.addEventListener('input', () => this.#onDialogInput());
    this.#dialogInput.addEventListener('keydown', (event) => this.#onDialogKeyDown(event));
    this.#dialogList = document.createElement('ul');
    this.#dialogList.className = 'mt-list mt-browser-dialog-list';
    this.#dialogList.id = 'browser-dialog-list';
    this.#dialogList.setAttribute('role', 'listbox');
    this.#dialogList.setAttribute('aria-label', 'Classes found');
    this.#dialogList.addEventListener('click', (event) => {
      const item = event.target.closest('.mt-list-item');
      if (item && this.#dialogList.contains(item)) {
        this.#chooseDialogRow(Number(item.dataset.index));
      }
    });
    this.#dialogStatus = document.createElement('p');
    this.#dialogStatus.className = 'mt-browser-dialog-status';
    this.#dialogStatus.setAttribute('role', 'status');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-browser-dialog-bar';
    this.#dialogAccept = this.#button('Browse', 'Browse the class chosen', () => this.#acceptDialog());
    bar.append(this.#dialogAccept, this.#button('Cancel', 'Close without a change (Escape)', () => this.#closeDialog()));
    dialog.append(this.#dialogTitle, this.#dialogHint, this.#dialogInput, this.#dialogList, this.#dialogStatus, bar);
    dialog.addEventListener('close', () => {
      this.#dialogGeneration += 1;
      clearTimeout(this.#dialogTimer);
      this.#dialogTimer = null;
      this.#dialogSearch = null;
      this.#dialogMode = null;
    });
    // a click on the backdrop — outside the dialog's box — closes it
    dialog.addEventListener('click', (event) => {
      if (event.target !== dialog) {
        return;
      }
      const box = dialog.getBoundingClientRect();
      if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) {
        this.#closeDialog();
      }
    });
    return dialog;
  }

  /** Opens the dialog in `mode` ('find' or 'protocol') with an empty field, the focus in it. */
  #openDialog(mode) {
    this.#closeMenu(false);
    if (this.#dialog.open) {
      this.#dialog.close();
    }
    this.#dialogMode = mode;
    this.#dialogRows = [];
    this.#dialogActive = -1;
    this.#dialogInput.value = '';
    const find = mode === 'find';
    const { klass, side } = this.#selection;
    this.#dialogTitle.textContent = find ? 'Find class' : `New protocol of ${klass}${side === 'class' ? ' class' : ''}`;
    this.#dialogHint.textContent = find
      ? 'Type part of a class name: its beginning, its capitals (OC for OrderedCollection) or any part of it, in any case. Up and Down choose, Enter browses the class in its package.'
      : 'A protocol exists through its methods\' categories, and Tonel stores no empty protocol: this tab keeps the new protocol, empty, until a method is saved into it.';
    this.#dialogInput.placeholder = find ? 'OrderedCollection, OC, collection…' : 'accessing';
    this.#dialogInput.setAttribute('aria-label', find ? 'Class name or part of it' : 'Name of the protocol');
    if (find) {
      this.#dialogInput.setAttribute('role', 'combobox');
      this.#dialogInput.setAttribute('aria-autocomplete', 'list');
      this.#dialogInput.setAttribute('aria-controls', this.#dialogList.id);
      this.#dialogInput.setAttribute('aria-expanded', 'false');
    } else {
      for (const name of ['role', 'aria-autocomplete', 'aria-controls', 'aria-expanded', 'aria-activedescendant']) {
        this.#dialogInput.removeAttribute(name);
      }
    }
    this.#dialogList.hidden = !find;
    this.#dialogList.replaceChildren();
    this.#dialogAccept.textContent = find ? 'Browse' : 'Add';
    this.#dialogAccept.title = find ? 'Browse the class chosen (Enter)' : 'Add the empty protocol (Enter)';
    this.#dialogStatus.textContent = find ? 'No class yet: type part of its name.' : '';
    this.#dialog.dataset.mode = mode;
    this.#dialog.showModal();
    this.#dialogInput.focus();
  }

  /** Closes the dialog; the focus goes back where it was. */
  #closeDialog() {
    if (this.#dialog.open) {
      this.#dialog.close();
    }
  }

  /** Find class's field changed: the search runs once typing pauses (FIND_DELAY_MS). */
  #onDialogInput() {
    if (this.#dialogMode !== 'find') {
      return;
    }
    clearTimeout(this.#dialogTimer);
    this.#dialogTimer = setTimeout(() => {
      this.#dialogTimer = null;
      this.#dialogSearch = this.#searchClasses();
    }, FIND_DELAY_MS);
  }

  /** Asks code.findClass for the field's pattern and lists the classes found, the first chosen; a later search's answer wins. */
  async #searchClasses() {
    const pattern = this.#dialogInput.value;
    const generation = ++this.#dialogGeneration;
    if (!pattern.trim()) {
      this.#dialogRows = [];
      this.#dialogActive = -1;
      this.#renderDialogRows();
      this.#dialogStatus.textContent = 'No class yet: type part of its name.';
      return;
    }
    this.#dialogStatus.textContent = `Looking for ${pattern.trim()}…`;
    try {
      const answer = await client.request('code.findClass', { pattern, limit: FIND_LIMIT });
      if (generation !== this.#dialogGeneration || this.#dialogMode !== 'find') {
        return;
      }
      this.#dialogRows = answer.classes.map((row) => ({ name: row.name, package: row.package, match: row.match }));
      this.#dialogActive = this.#dialogRows.length > 0 ? 0 : -1;
      this.#renderDialogRows();
      const shown = this.#dialogRows.length;
      this.#dialogStatus.textContent = answer.total === 0 ? `No class matches ${answer.pattern}.`
        : shown < answer.total ? `${shown} of ${answer.total} classes — type more to narrow them.`
          : `${answer.total} class${answer.total === 1 ? '' : 'es'}.`;
    } catch (error) {
      if (generation === this.#dialogGeneration) {
        this.#dialogStatus.textContent = `${error.message || error}`;
      }
    }
  }

  /** Lists the classes found, the chosen one selected and named by the field's aria-activedescendant. */
  #renderDialogRows() {
    this.#dialogList.replaceChildren(...this.#dialogRows.map((row, index) => {
      const li = document.createElement('li');
      li.className = 'mt-list-item';
      li.id = `browser-dialog-option-${index}`;
      li.setAttribute('role', 'option');
      li.setAttribute('aria-selected', String(index === this.#dialogActive));
      li.dataset.index = String(index);
      li.dataset.value = row.name;
      const name = document.createElement('span');
      name.className = 'mt-list-label';
      name.textContent = row.name;
      const where = document.createElement('span');
      where.className = 'mt-list-detail';
      where.textContent = row.package;
      li.append(name, where);
      return li;
    }));
    this.#dialogList.dataset.count = String(this.#dialogRows.length);
    this.#dialogInput.setAttribute('aria-expanded', String(this.#dialogRows.length > 0));
    if (this.#dialogActive >= 0) {
      this.#dialogInput.setAttribute('aria-activedescendant', `browser-dialog-option-${this.#dialogActive}`);
      this.#dialogList.children[this.#dialogActive].scrollIntoView({ block: 'nearest' });
    } else {
      this.#dialogInput.removeAttribute('aria-activedescendant');
    }
  }

  /** The field's keys: Up and Down choose among the classes found, Enter browses the chosen one (or adds the protocol). */
  #onDialogKeyDown(event) {
    if (this.#dialogMode === 'find' && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      event.preventDefault();
      if (this.#dialogRows.length > 0) {
        const step = event.key === 'ArrowDown' ? 1 : -1;
        this.#dialogActive = Math.min(this.#dialogRows.length - 1, Math.max(0, this.#dialogActive + step));
        this.#renderDialogRows();
      }
    } else if (event.key === 'Enter') {
      event.preventDefault();
      this.#acceptDialog();
    }
  }

  /** Browse (Find class: the chosen class, once a pending search has answered) or Add (New protocol). */
  async #acceptDialog() {
    if (this.#dialogMode === 'protocol') {
      if (this.addProtocol(this.#dialogInput.value)) {
        this.#closeDialog();
        this.#lists.protocols.focus();
      } else {
        this.#dialogStatus.textContent = 'A protocol needs a name.';
      }
      return;
    }
    if (this.#dialogTimer !== null) {
      clearTimeout(this.#dialogTimer);
      this.#dialogTimer = null;
      this.#dialogSearch = this.#searchClasses();
    }
    if (this.#dialogSearch !== null) {
      await this.#dialogSearch;
    }
    if (this.#dialogMode === 'find' && this.#dialogActive >= 0) {
      this.#chooseDialogRow(this.#dialogActive);
    }
  }

  /** A class of Find class's list chosen: the dialog closes and the browser shows the class in its package, keeping the side. */
  #chooseDialogRow(index) {
    const row = this.#dialogRows[index];
    if (!row) {
      return;
    }
    this.#closeDialog();
    this.browseClass(row.name, row.package);
  }

  /** The class pane (slice WS-E8.2): the header and the comment, a tool bar with Save, Revert and Create new version, the classification and the class's notes. */
  #buildClassPane() {
    const pane = document.createElement('div');
    pane.className = 'mt-browser-classpane';
    pane.hidden = true;
    this.#headerEditor = this.#textarea('mt-browser-header', 'Class definition (Tonel header)', 9);
    this.#headerEditor.id = 'browser-class-definition';
    this.#headerEditor.hidden = false;
    this.#commentEditor = this.#textarea('mt-browser-comment', 'Class comment', 4);
    this.#commentEditor.placeholder = CLASS_COMMENT_HINT;
    this.#commentEditor.hidden = false;
    for (const textarea of [this.#headerEditor, this.#commentEditor]) {
      textarea.addEventListener('keydown', (event) => this.#onClassKeyDown(textarea, event));
      textarea.addEventListener('input', () => {
        this.#noteUnsaved();
        const { question } = this.#classPlace;
        if (question !== null) {
          // It was about the header as it was.
          this.#closeQuestion();
          this.#setStatus(`The header has changed: Save asks again.${this.#keptNote(question)}`, 'idle');
        }
      });
    }
    this.#divider = this.#buildDivider();
    this.#classBar = document.createElement('div');
    this.#classBar.className = 'mt-toolbar mt-browser-classbar';
    this.#newVersionButton = this.#button('Create new version', 'Define a new class under the name with this header: the old one is retired, its instances keep it', () => this.createNewVersion());
    this.#newVersionButton.hidden = true;
    const classUndo = this.#button('Put mine back', 'Put back the header and comment Take theirs set aside, unsaved, over the image\'s version', () => this.putMineBack());
    classUndo.hidden = true;
    this.#undoButtons.push(classUndo);
    this.#classBar.append(
      this.#button('Save', 'Save the header and the comment, and ask before values of objects would be gone (Ctrl/Cmd-S)', () => this.saveClass()),
      this.#button('Revert', 'Reload the header and the comment from the image, dropping the edits', () => this.revertClass()),
      this.#newVersionButton,
      classUndo,
    );
    this.#classificationBox = document.createElement('div');
    this.#classificationBox.className = 'mt-browser-classification';
    this.#classificationBox.setAttribute('role', 'status');
    this.#classificationBox.hidden = true;
    this.#questionBox = document.createElement('div');
    this.#questionBox.className = 'mt-browser-question';
    this.#questionBox.setAttribute('role', 'alertdialog');
    this.#questionBox.setAttribute('aria-modal', 'false');
    this.#questionBox.setAttribute('aria-labelledby', 'browser-class-question');
    this.#questionBox.hidden = true;
    this.#classPlace = {
      box: this.#questionBox, pane, question: null, save: 'Save', along: 'in the same save', cancelTitle: 'Change nothing and go on with the header',
      opened: () => this.#setStatus('Not saved yet: answer the question under the header.', 'changed'),
      cancelled: (question) => {
        this.#setStatus(`Not saved: the header is as you wrote it.${this.#keptNote(question)}`, 'idle');
        this.#headerEditor.focus();
      },
    };
    this.#classNotes = document.createElement('pre');
    this.#classNotes.className = 'mt-browser-notes';
    this.#classNotes.hidden = true;
    pane.append(this.#headerEditor, this.#divider, this.#commentEditor, this.#classBar, this.#questionBox, this.#classificationBox, this.#classNotes);
    return pane;
  }

  /**
   * The compare view (ADR-035 K.3): who changed what the editor holds and when, Keep mine, Take
   * theirs, Merge and Close, and three columns — the base the editor started from, theirs and yours,
   * the latter two as differences to the base.
   */
  #buildComparePane() {
    const pane = document.createElement('div');
    pane.className = 'mt-browser-compare';
    pane.setAttribute('role', 'region');
    pane.setAttribute('aria-label', 'Conflict: the base, theirs and yours side by side');
    pane.hidden = true;
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-browser-compare-bar';
    this.#compareHeading = document.createElement('span');
    this.#compareHeading.className = 'mt-browser-compare-heading';
    this.#compareHeading.setAttribute('role', 'alert');
    this.#compareButtons = {
      keep: this.#button('Keep mine', 'Save yours over theirs, theirs as the base: their text stays in view here', () => this.keepMine()),
      theirs: this.#button('Take theirs', 'Show theirs in the editor; yours is kept in this tab, and Put mine back restores it', () => this.takeTheirs()),
      merge: this.#button('Merge', 'Edit yours against theirs, theirs as the base; Save saves the merge over theirs', () => this.merge()),
      close: this.#button('Close', 'Close the compare view', () => this.closeCompare()),
    };
    bar.append(this.#compareHeading, ...Object.values(this.#compareButtons));
    this.#compareNote = document.createElement('p');
    this.#compareNote.className = 'mt-browser-compare-note';
    this.#compareColumns = document.createElement('div');
    this.#compareColumns.className = 'mt-browser-compare-columns';
    pane.append(bar, this.#compareNote, this.#compareColumns);
    return pane;
  }

  /**
   * The divider between the class definition and the comment (slice WS-K9; the WAI-ARIA window
   * splitter): the Comment label row as a focusable horizontal separator that controls the
   * definition. The pointer drags it under pointer capture, and pressing it leaves the focus where
   * it was; with the focus, Up and Down move it by a line of the definition, Home and End to either
   * pane's minimum, and Enter to the definition's minimum and back. Its ARIA values are the
   * definition's per cent of the two panes' height, kept current by a ResizeObserver.
   */
  #buildDivider() {
    const divider = document.createElement('div');
    divider.className = 'mt-browser-pane-label mt-browser-divider';
    divider.textContent = 'Comment';
    divider.tabIndex = 0;
    divider.title = 'Drag to share the height between the class definition and the comment; once it has the focus, Up and Down move it';
    divider.setAttribute('role', 'separator');
    divider.setAttribute('aria-orientation', 'horizontal');
    divider.setAttribute('aria-controls', this.#headerEditor.id);
    divider.setAttribute('aria-label', 'Divider between the class definition and the comment');
    divider.setAttribute('aria-valuemin', '0');
    divider.setAttribute('aria-valuemax', '100');
    divider.setAttribute('aria-valuenow', '67');
    divider.addEventListener('pointerdown', (event) => this.#onDividerPointerDown(event));
    divider.addEventListener('pointermove', (event) => this.#onDividerPointerMove(event));
    for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
      divider.addEventListener(type, (event) => this.#endDividerDrag(event));
    }
    // no focus change and no text selection from pressing it
    divider.addEventListener('mousedown', (event) => event.preventDefault());
    divider.addEventListener('keydown', (event) => this.#onDividerKeyDown(event));
    // the ARIA values follow every change of the definition's height: the pane shown, the window
    // resized, the classification shown under the tool bar
    new ResizeObserver(() => this.#updateDivider()).observe(this.#headerEditor);
    return divider;
  }

  /** The package pane of New package… (slice WS-E8.2) and, since slice WS-K45, Edit package…: name, requirements, comment, Define (Save) and Cancel, and Put mine back after Take theirs. */
  #buildPackagePane() {
    const pane = document.createElement('div');
    pane.className = 'mt-browser-packagepane';
    pane.hidden = true;
    const field = (label, control) => {
      const wrapper = document.createElement('label');
      wrapper.className = 'mt-browser-field';
      const text = document.createElement('span');
      text.textContent = label;
      wrapper.append(text, control);
      return wrapper;
    };
    this.#packageName = document.createElement('input');
    this.#packageName.className = 'mt-browser-package-name';
    this.#packageName.type = 'text';
    this.#packageName.spellcheck = false;
    this.#packageName.placeholder = 'My-Package';
    this.#packageRequires = document.createElement('input');
    this.#packageRequires.className = 'mt-browser-package-requires';
    this.#packageRequires.type = 'text';
    this.#packageRequires.spellcheck = false;
    this.#packageRequires.placeholder = 'Kernel-Objects Kernel-Collections';
    this.#packageComment = this.#textarea('mt-browser-package-comment', 'Package comment', 3);
    this.#packageComment.hidden = false;
    for (const field of [this.#packageRequires, this.#packageComment]) {
      field.addEventListener('input', () => this.#noteUnsavedPackage());
    }
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    // Define for New package…, Save for Edit package… (slice WS-K45; #showPackageMode).
    this.#packageDefine = this.#button('Define', 'Define the package in the image (code.definePackage)', () => this.definePackage());
    const packageUndo = this.#button('Put mine back', 'Put back the requirements and comment Take theirs set aside, unsaved, over the image\'s record', () => this.putMineBack());
    packageUndo.hidden = true;
    this.#undoButtons.push(packageUndo);
    bar.append(
      this.#packageDefine,
      this.#button('Cancel', 'Close the pane without changing the image', () => this.cancelPackage()),
      packageUndo,
    );
    pane.append(field('Name', this.#packageName), field('Requires', this.#packageRequires), field('Comment', this.#packageComment), bar);
    return pane;
  }

  /**
   * The tool bar of a list's column (slice WS-E10.1): its menu's ▾ button — Package ▾, Class ▾,
   * Protocol ▾, Method ▾ —, the WAI-ARIA menu button: a click, Enter or Space opens the menu or
   * closes it, Down opens it on its first entry and Up on its last. Until slice WS-E10.1 the tool bars
   * held the buttons the menus hold now (New package…, Remove…, Export as Tonel; New class…, Remove…,
   * Export as Tonel; New method…, Remove method…).
   */
  #buildColumnTools(name) {
    const tools = document.createElement('div');
    tools.className = 'mt-column-tools';
    const button = this.#button(MENU_BUTTONS[name], MENU_TITLES[name], () => {
      if (this.#openMenuName === name) {
        this.#closeMenu(true);
      } else {
        this.#openMenu(name, button);
      }
    }, true);
    button.classList.add('mt-browser-menu-button');
    button.dataset.menu = name;
    button.setAttribute('aria-haspopup', 'menu');
    button.setAttribute('aria-expanded', 'false');
    button.setAttribute('aria-controls', `browser-${name}-menu`);
    button.addEventListener('keydown', (event) => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        this.#openMenu(name, button, null, null, event.key === 'ArrowUp');
      }
    });
    this.#menus[name] = { button, menu: null };
    tools.append(button);
    return tools;
  }

  /**
   * A list's menu (slice WS-E10.1; the method menu of slice WS-E9.1 generalised): its entries as
   * MENU_ENTRIES lists them, separators between their groups, opened from its ▾ button or as the
   * list's context menu, placed in the column through two properties.
   */
  #buildMenu(name) {
    const menu = document.createElement('ul');
    menu.className = 'mt-browser-menu';
    menu.id = `browser-${name}-menu`;
    menu.dataset.menu = name;
    menu.setAttribute('role', 'menu');
    menu.setAttribute('aria-label', MENU_BUTTONS[name].replace(' ▾', ''));
    menu.hidden = true;
    for (const entry of MENU_ENTRIES[name]) {
      const item = document.createElement('li');
      if (entry === null) {
        item.className = 'mt-browser-menu-separator';
        item.setAttribute('role', 'separator');
      } else {
        const [label, action] = entry;
        item.className = 'mt-browser-menu-item';
        item.setAttribute('role', 'menuitem');
        item.tabIndex = -1;
        item.textContent = label;
        item.dataset.action = action;
        item.addEventListener('click', () => this.#chooseMenuEntry(item));
      }
      menu.append(item);
    }
    menu.addEventListener('keydown', (event) => this.#onMenuKeyDown(name, event));
    return menu;
  }

  /**
   * The Implementors or Senders list above the source pane (slice WS-E9.1): a heading with what it
   * lists and how many, More while methods are not shown, Close, the note of a special or inlined
   * selector, and the methods as a list box that browses the one chosen; it stays open while its
   * methods are browsed.
   */
  #buildReferencesPane() {
    const pane = document.createElement('div');
    pane.className = 'mt-browser-references';
    pane.hidden = true;
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar mt-browser-references-bar';
    this.#referencesHeading = document.createElement('h3');
    this.#referencesHeading.className = 'mt-browser-references-heading';
    this.#referencesHeading.id = 'browser-references-heading';
    this.#referencesMore = this.#button('More', 'The next methods of the list', () => this.moreReferences(), true);
    bar.append(this.#referencesHeading, this.#referencesMore, this.#button('Close', 'Close the list', () => this.closeReferences(), true));
    this.#referencesNote = document.createElement('p');
    this.#referencesNote.className = 'mt-browser-references-note';
    this.#referencesNote.hidden = true;
    this.#referencesList = document.createElement('ul');
    this.#referencesList.className = 'mt-list mt-browser-references-list';
    this.#referencesList.setAttribute('role', 'listbox');
    this.#referencesList.setAttribute('aria-labelledby', this.#referencesHeading.id);
    this.#referencesList.tabIndex = 0;
    this.#referencesList.addEventListener('click', (event) => {
      const item = event.target.closest('.mt-list-item');
      if (item && this.#referencesList.contains(item)) {
        this.openReference(Number(item.dataset.index));
      }
    });
    this.#referencesList.addEventListener('keydown', (event) => this.#onReferencesKeyDown(event));
    pane.append(bar, this.#referencesNote, this.#referencesList);
    return pane;
  }

  /** The classes pane's view switch (slice WS-E10.1): Flat or Hierarchy, as the side switch is made. */
  #buildViewSwitch() {
    const group = document.createElement('div');
    group.className = 'mt-view-switch';
    group.setAttribute('role', 'group');
    group.setAttribute('aria-label', 'Classes shown');
    for (const [view, label, title] of [['flat', 'Flat', 'The package\'s classes by name'],
      ['hierarchy', 'Hierarchy', 'The package\'s classes under their superclasses; one of another package greyed']]) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'mt-view-button';
      button.dataset.view = view;
      button.textContent = label;
      button.title = title;
      button.setAttribute('aria-pressed', String((view === 'hierarchy') === this.#hierarchy));
      button.addEventListener('click', () => this.showHierarchy(view === 'hierarchy'));
      this.#viewButtons.push(button);
      group.append(button);
    }
    return group;
  }

  #buildSideSwitch() {
    const group = document.createElement('div');
    group.className = 'mt-side-switch';
    group.setAttribute('role', 'group');
    group.setAttribute('aria-label', 'Side');
    for (const side of SIDES) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'mt-side-button';
      button.dataset.side = side;
      button.textContent = side === 'instance' ? 'Instance' : 'Class';
      button.title = side === 'instance' ? 'Instance-side methods' : 'Class-side methods (the metaclass)';
      button.setAttribute('aria-pressed', String(side === this.#selection.side));
      button.addEventListener('click', () => this.selectSide(side));
      this.#sideButtons.push(button);
      group.append(button);
    }
    return group;
  }

  #textarea(className, label, rows) {
    const textarea = document.createElement('textarea');
    textarea.className = className;
    textarea.spellcheck = false;
    textarea.rows = rows;
    textarea.setAttribute('aria-label', label);
    textarea.hidden = true;
    return textarea;
  }

  #button(label, title, onClick, small = false) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = small ? 'mt-button mt-button-small' : 'mt-button';
    button.textContent = label;
    button.title = title;
    button.addEventListener('click', onClick);
    return button;
  }
}

/** The heading of a class: its name (and side), its package, kind, value domain, version and retirement. */
function classHeading(info, side) {
  const parts = [info.package, info.kind];
  if (info.kind === 'value' && info.domain) {
    parts.push(`domain ${info.domain}`);
  }
  parts.push(`version ${info.version ?? 1}`);
  if (info.retired) {
    parts.push('retired');
  }
  return `${info.name}${side === 'class' ? ' class' : ''}  ·  ${parts.filter(Boolean).join('  ·  ')}`;
}

/** What the class pane notes under the header: a value class's fields and equality key, an exception's escape schema. */
function classNotes(info) {
  const lines = [];
  if (info.escapeSchema) {
    const schema = info.escapeSchema;
    const fields = Object.entries(schema.fields ?? {}).map(([field, kind]) => `${field}: ${kind}`).join(', ');
    lines.push(`Escape schema #${schema.tag} (${schema.delivery ?? 'unspecified'} delivery, version ${schema.version ?? '?'})`
      + (fields ? `: ${fields}` : ''));
  }
  if (Array.isArray(info.fields)) {
    lines.push(`Value fields: ${info.fields.join(', ') || '(none)'}; equality key: ${(info.equalityKey ?? []).join(', ') || '(none)'}`);
  }
  return lines.join('\n');
}

/** The status line of a class change: defined, changed in place, versioned or unchanged, with the classification's sentence and the files written. */
export function defineStatus(result, view) {
  const written = writtenNote(result);
  if (typeof result.report === 'string') {
    // The image's sentence about the instance variables: what happened, to how many objects.
    return `Saved ${result.name}: ${plainNames(result.report)}${written}`;
  }
  if (result.change === 'classDefined') {
    return `Defined ${result.name} in ${result.package}${written}`;
  }
  if (result.change === 'classVersioned') {
    return `Created version ${result.version} of ${result.name}: the old version is retired, its objects keep it${written}`;
  }
  if (result.change === 'classChanged') {
    return `Saved ${result.name}: ${view ? view.label : 'an ordinary change, applied in place.'}${written}`;
  }
  return `Nothing changed in ${result.name}: the image already had this header and comment.`;
}

/** The status line of a classification Save did not apply; its sentence is the class pane's. */
function classificationStatus(view) {
  const properties = view.properties.join(', ');
  if (view.kind === 'noChange') {
    return view.label;
  }
  if (view.kind === 'descriptorChanging' && view.label.startsWith("The existing class can't take this change: ")) {
    return "Not saved: the existing class can't take this change. What to do is above.";
  }
  if (view.kind === 'descriptorChanging') {
    return view.offer
      ? `Not saved: the existing class can't take this change (${properties}). Create new version makes a new class with it.`
      : `Not saved: the existing class can't take this change (${properties}), and there is no new version. The reason is above.`;
  }
  return `Not saved (${properties}). The reason is above.`;
}

/** A refusal's status line: what did not happen, the error's text and the properties it concerns. */
function refusalText(prefix, error) {
  if (error && error.tag === 'readOnly') {
    // The image's words are for an agent too, which may attach to the writer's server.
    return `${prefix}: this page is read-only. The bar at the top says who is writing the project.`;
  }
  const details = error && error.details ? error.details : {};
  const properties = Array.isArray(details.properties) && details.properties.length ? ` (${details.properties.join(', ')})` : '';
  return `${prefix}: ${error && error.message ? error.message : String(error)}${properties}`;
}

/** What kind of refusal `error` is, for the status line's `data-tag`: its reason, else its tag. */
function tagOf(error) {
  return String(error?.details?.reason ?? error?.tag ?? '');
}

/** `<conforms: 'F-34.3-047'>` from { selector, arguments }; keyword parts interleave the arguments. */
function formatPragma(pragma) {
  const selector = String(pragma.selector ?? '');
  const args = Array.isArray(pragma.arguments) ? pragma.arguments : [];
  if (!selector.endsWith(':') || args.length === 0) {
    return `<${selector}${args.length ? ` ${args.join(' ')}` : ''}>`;
  }
  const parts = selector.split(':').filter(Boolean);
  const words = parts.map((part, i) => `${part}: ${args[i] ?? ''}`);
  return `<${words.join(' ')}>`;
}

function cssEscape(text) {
  return typeof CSS !== 'undefined' && CSS.escape ? CSS.escape(text) : text.replace(/["\\]/g, '\\$&');
}

customElements.define('mt-browser', MtBrowser);
