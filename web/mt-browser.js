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
// variable added — applies in place, a descriptor-changing one is never applied to the class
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
// The lists refresh on code.changed events — another tab's change; this tab's own class and package
// changes refresh what they changed themselves —, refreshPlan deciding what; an editor with unsaved
// text is never overwritten, only marked "changed elsewhere". Operations (docs/web-tools.md):
//   code.packages     {}                                      → [{ name, classes }]
//   code.classes      { package }                             → [{ name, superclass, kind, category, retired, version, identityHash? }]
//   code.class        { name, identityHash? }                 → { definition, comment, retired, version, ... }
//   code.protocols    { class, side, identityHash? }          → [{ name, selectors }]
//   code.source       { class, side, selector, identityHash? } → { source, category, primitive, pragmas, epoch, generated }
//   code.save         { class, side, source, category, epoch? } → { selector, category, epoch, warnings }
//                     errors compileFailed { line, column, text }, stale { epoch }, refused { reason, properties }
//   code.removeMethod { class, side, selector }               → { epoch }
//   code.classify     { definition, package?, class? }        → { kind, properties, newVersionPossible, subclasses, text }
//   code.defineClass  { package, definition, comment, newVersion?, methods? } → { name, kind, version, epoch, change, package }
//                     a refused header change carries its classification
//   code.removeClass  { name }                                → { epoch }
//   code.definePackage { name, requires, comment }            → { name, epoch }
//   code.removePackage { name }                               → { name, epoch }
//                     under manytalk serve --sources-dir every change's reply adds written, the Tonel
//                     files rewritten, and a file not written — or to delete by hand — is a warning
//                     (ADR-021 D.6; WS-E8.4): the status line names the files, the warnings list the rest
//   code.export       { name } | { package }                  → { tonel, files: [{ path, tonel }] }
//   code.implementors { selector, from?, limit? }             → { selector, kind, note, total, from, limit,
//   code.senders      { selector, from?, limit? }                 methods: [{ class, side, selector, package, protocol }] }
//   code.subscribe, code.unsubscribe → true; the event code.changed { kind, class, side, selector, epoch }
// Request errors are shown in the pane; the lists reload when the connection (re)connects.
//
// The selection — package, class (a retired version by its identity hash), side, protocol and
// method — is kept in the tab's sessionStorage (`manytalk.browser`) whenever it changes and
// restored when the page loads, so a reload comes back to the method it showed (the owner's
// decision D42, slice WS-E9.0); what no longer exists is left out as the lists reload.
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live
// in style.css under .mt-browser-* and .mt-list*. No method of this class carries a DOM method
// name (append, remove, focus, click, ...): a method named append would shadow Element.append,
// which #build relies on, and the element would render nothing (see mt-transcript.js).

import { client, selectView } from './app.js';

/** " — wrote a, b" for a reply's written files (manytalk serve --sources-dir), or nothing. */
function writtenNote(result) {
  const written = result && Array.isArray(result.written) ? result.written : [];
  return written.length === 0 ? '' : ` — wrote ${written.join(', ')}`;
}

const LISTS = ['packages', 'classes', 'protocols', 'selectors'];
const SIDES = ['instance', 'class'];
const UNCLASSIFIED = 'as yet unclassified';
const UNPACKAGED = '(unpackaged)';
const METHOD_KINDS = ['methodAdded', 'methodChanged', 'methodRemoved'];
const CLASS_KINDS = ['classDeclared', 'classDefined', 'classChanged', 'classRemoved', 'classVersioned', 'packageDefined', 'packageRemoved'];
const PACKAGE_KINDS = ['packageDefined', 'packageRemoved'];
const NEW_METHOD_TEMPLATE = 'selector\n\t"comment"\n\t^ self';
const NEW_CLASS_NAME = 'MyClass';
const NEW_CLASS_COMMENT = 'I am MyClass: say what I am for, what I hold and who uses me.';
// An Implementors or Senders list's page and its largest request (ToolSession methodListLimit and
// methodListLimitMaximum).
const REFERENCES_PAGE = 100;
const REFERENCES_LIMIT = 1000;
const REFERENCE_ENTRIES = [['Implementors', 'code.implementors'], ['Senders', 'code.senders']];

const SELECTION_KEY = 'manytalk.browser';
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

/** Keeps the selection in the tab's sessionStorage, so that a reload restores it. */
function rememberSelection(selection) {
  try {
    sessionStorage.setItem(SELECTION_KEY, JSON.stringify(selection));
  } catch {
    // Storage unavailable: the selection lives for this page only.
  }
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
 * change (the comment, edited apart from the header, counts as one: C.4's comment row), which Save
 * sends as the header change in place; offer for a descriptor-changing change a new version may
 * apply (Create new version); neither for no change, a descriptor-changing change without a new
 * version — the subclasses named (D37 question 12) — or a refused one; label the sentence the pane
 * shows. Pure: mirrored and tested by tools/tests/test_browser_check.py for every kind.
 */
export function classificationView(classification, commentChanged = false) {
  const kind = String(classification?.kind ?? '');
  const properties = Array.isArray(classification?.properties) ? classification.properties.map(String) : [];
  const subclasses = Array.isArray(classification?.subclasses) ? classification.subclasses.map(String) : [];
  const possible = classification?.newVersionPossible === true;
  const text = String(classification?.text ?? '');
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
    const head = `A descriptor-changing change (${properties.join(', ')}): never applied to the existing class (§28.6.1)`;
    if (possible) {
      return { kind, apply: false, offer: true, properties,
        label: `${head}. Create new version defines a new class under the name with this header (§28.6.2); the old class is retired, and its instances keep it.` };
    }
    const why = subclasses.length > 0
      ? `a new version of a class with subclasses is refused in 0.1 — ${subclasses.join(', ')} would stay under the retired class`
      : (text.includes('; ') ? text.slice(text.lastIndexOf('; ') + 2) : text);
    return { kind, apply: false, offer: false, properties, label: `${head}, and no new version: ${why}.` };
  }
  if (kind === 'refused') {
    return { kind, apply: false, offer: false, properties, label: `Refused (${properties.join(', ')}): ${text}` };
  }
  return { kind, apply: false, offer: false, properties, label: `Not classified (${kind || 'no kind'}): ${text}` };
}

/** A Tonel string literal: the text in single quotes, a quote doubled. */
function tonelString(text) {
  return `'${String(text).replace(/'/g, "''")}'`;
}

/**
 * The header New class… opens for the selected package (ADR-021 D.1): an identity class named
 * MyClass under IdentityObject (the two roots of Object, F.7), no instance variables yet, the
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
  const what = operation === 'code.senders' ? 'Senders' : 'Implementors';
  const total = Number.isInteger(answer.total) ? answer.total : shown;
  const count = shown >= total ? `${total} method${total === 1 ? '' : 's'}` : `${shown} of ${total} methods`;
  return `${what} of #${answer.selector}  ·  ${count}`;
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
  #tools = {};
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
  #divider = null;
  #dividerDrag = null;
  #dividerRestore = null;
  #classBar = null;
  #newVersionButton = null;
  #classificationBox = null;
  #classNotes = null;
  #packagePane = null;
  #packageName = null;
  #packageRequires = null;
  #packageComment = null;
  #marker = null;
  #warnings = null;
  #exportPane = null;
  #exportFiles = null;
  #exportText = null;
  #methodMenu = null;
  #methodMenuOpener = null;
  #closeMenuOnPointer = null;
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
  #ownChanges = new Set();

  connectedCallback() {
    if (this.#text === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          this.#subscribe();
          this.refresh();
        }
      }),
      client.events.on('code.changed', (data) => this.#onChanged(data ?? {})),
    );
    if (client.isConnected) {
      this.#subscribe();
      this.refresh();
    } else {
      this.#showText('Connecting to the image…', '');
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
  }

  /** The current selection: package, klass (class name), side, protocol, selector, classHash (a retired version's identity hash, else null). */
  get selection() {
    return { ...this.#selection };
  }

  /** What the method editor holds: { klass, side, selector (null for a new method), epoch, source, category, readOnly, note }, or null. */
  get editing() {
    return this.#editing === null ? null : { ...this.#editing };
  }

  /** Whether the method editor's text differs from the source it loaded. */
  get isDirty() {
    return this.#editing !== null && !this.#editing.readOnly && this.#editor.value !== this.#editing.source;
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
      } else {
        this.#selection = { package: null, klass: null, side: previous.side, protocol: null, selector: null, classHash: null };
        this.#fillList('classes', [], null);
        this.#fillList('protocols', [], null);
        this.#fillList('selectors', [], null);
        this.#showText(`${names.length} packages. Select a package to browse its classes, or define one with New package….`, 'Browser');
      }
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /** Selects a package and loads its classes; `restore` re-applies a deeper selection. */
  async selectPackage(name, restore = null) {
    this.#selection = { package: name, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
    this.#classInfo = null;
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
      this.#fillProtocols(protocols);
      this.#setStatus('', 'idle');
      if (restore && protocols.some((entry) => entry.name === restore.protocol)) {
        this.selectProtocol(restore.protocol);
        const protocol = protocols.find((entry) => entry.name === restore.protocol);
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

  /** Saves the editor's text as a method of the class and side it was opened on (code.save). */
  async save() {
    const editing = this.#editing;
    if (editing === null || editing.readOnly) {
      return;
    }
    const source = this.#editor.value;
    const category = this.#protocolInput.value.trim();
    const args = { class: editing.klass, side: editing.side, source, category: category || null };
    if (Number.isInteger(editing.epoch)) {
      args.epoch = editing.epoch;
    }
    this.#clearMarker();
    this.#setStatus('Saving', 'busy');
    try {
      const result = await client.request('code.save', args);
      const selector = String(result.selector);
      this.#ownChanges.add(changeKey(editing.klass, editing.side, selector));
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Saved ${editing.klass}${editing.side === 'class' ? ' class' : ''} >> ${selector} (epoch ${result.epoch})${writtenNote(result)}`, 'result');
      await this.#reloadMethod(editing.klass, editing.side, selector, result.category ?? UNCLASSIFIED);
    } catch (error) {
      this.#showSaveError(error, source);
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
      this.#ownChanges.add(changeKey(klass, side, selector));
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed ${name} (epoch ${result.epoch})${writtenNote(result)}`, 'result');
      this.#selection = { ...this.#selection, selector: null };
      await this.#reloadProtocols(protocol, null);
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
    this.#classEditing = { mode: 'new', klass: null, package: pkg, definition: template, comment: NEW_CLASS_COMMENT };
    this.#showClassEditor(template, NEW_CLASS_COMMENT, '');
    const start = template.indexOf(NEW_CLASS_NAME);
    this.#headerEditor.setSelectionRange(start, start + NEW_CLASS_NAME.length);
    this.#headerEditor.focus();
    this.#updateTools();
    this.#setStatus(`Write the class's header and comment, then Save (Ctrl/Cmd-S): code.defineClass defines it in ${pkg}.`, 'idle');
  }

  /**
   * Saves the class pane (Ctrl/Cmd-S there): a new class is defined (code.defineClass); an existing
   * class's header is classified first (code.classify), an ordinary change applied in place, a
   * descriptor-changing one offered as a new version or refused with its reason (classificationView).
   */
  async saveClass() {
    const editing = this.#classEditing;
    if (editing === null) {
      return;
    }
    const definition = this.#headerEditor.value;
    const comment = this.#commentEditor.value;
    this.#clearMarker();
    this.#setWarnings([]);
    this.#showClassification(null);
    if (editing.mode === 'new') {
      await this.#defineClass(editing, definition, comment, false);
      return;
    }
    const commentChanged = comment !== editing.comment;
    if (definition === editing.definition && !commentChanged) {
      this.#setStatus(`Nothing to save: the header and the comment of ${editing.klass} are as loaded.`, 'idle');
      return;
    }
    this.#setStatus(`Classifying the header of ${editing.klass}`, 'busy');
    let classification;
    try {
      classification = await client.request('code.classify', { definition, package: editing.package, class: editing.klass });
    } catch (error) {
      this.#showClassError(error, definition);
      return;
    }
    if (this.#classEditing !== editing) {
      return;
    }
    const view = this.renderClassification(classification, commentChanged);
    if (view.apply) {
      await this.#defineClass(editing, definition, comment, false, view);
    } else {
      this.#setStatus(classificationStatus(view), view.kind === 'noChange' ? 'idle' : view.offer ? 'changed' : 'error');
    }
  }

  /** Create new version: the class pane's header defined as a new version of the class (code.defineClass newVersion: true; ADR-021 C.5). */
  async createNewVersion() {
    const editing = this.#classEditing;
    if (editing === null || editing.mode !== 'edit') {
      return;
    }
    this.#clearMarker();
    await this.#defineClass(editing, this.#headerEditor.value, this.#commentEditor.value, true);
  }

  /** Reloads the class pane from the image (or the template of a new class), dropping the edits. */
  async revertClass() {
    const editing = this.#classEditing;
    if (editing === null) {
      return;
    }
    this.#clearMarker();
    this.#setWarnings([]);
    this.#showClassification(null);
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
      this.#ownChanges.add(changeKey(klass, null, null));
      this.#selection = { ...this.#selection, klass: null, protocol: null, selector: null, classHash: null };
      this.#classEditing = null;
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed ${klass} (epoch ${result.epoch}): it stays listed as retired while anything holds it${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not removed', error), 'error');
    }
  }

  /** Opens the package pane: New package…'s name, requirements and comment (code.definePackage on Define). */
  newPackage() {
    this.#editing = null;
    this.#classEditing = null;
    this.#packageEditing = true;
    this.#heading.textContent = '(new package)';
    delete this.#heading.dataset.changed;
    this.#hidePanes();
    this.#text.dataset.kind = 'package';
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
    const name = this.#packageName.value.trim();
    const requires = this.#packageRequires.value.split(/[\s,]+/).filter(Boolean);
    const comment = this.#packageComment.value;
    if (!name) {
      this.#setStatus('A package needs a name.', 'error');
      this.#packageName.focus();
      return;
    }
    this.#setStatus(`Defining ${name}`, 'busy');
    try {
      const result = await client.request('code.definePackage', { name, requires, comment: comment.trim() ? comment : null });
      this.#ownChanges.add(changeKey(result.name, null, null));
      this.#packageEditing = false;
      this.#selection = { package: result.name, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Defined package ${result.name} (epoch ${result.epoch})${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not defined', error), 'error');
    }
  }

  /** Closes the package pane. */
  cancelPackage() {
    this.#packageEditing = false;
    this.#packagePane.hidden = true;
    this.#showText('No package defined.', this.#selection.package ?? 'Browser');
    this.#updateTools();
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
      this.#ownChanges.add(changeKey(pkg, null, null));
      this.#selection = { package: null, klass: null, side: this.#selection.side, protocol: null, selector: null, classHash: null };
      this.#classEditing = null;
      await this.refresh();
      this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
      this.#setStatus(`Removed package ${pkg} (epoch ${result.epoch})${writtenNote(result)}`, 'result');
    } catch (error) {
      this.#setStatus(refusalText('Not removed', error), 'error');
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
      this.#setStatus(`${files.length} Tonel file${files.length === 1 ? '' : 's'}: paste into corpus/ — the sources stay the truth.`, 'result');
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

  /** The open Implementors or Senders list: { operation, selector, kind, note, total, rows, selected }, or null. */
  get references() {
    const shown = this.#references;
    return shown === null ? null : {
      operation: shown.operation, selector: shown.selector, kind: shown.answer.kind ?? null, note: shown.answer.note ?? null,
      total: shown.answer.total, rows: shown.rows.map((row) => ({ ...row })), selected: shown.selected,
    };
  }

  /**
   * The method menu's Implementors (`code.implementors`) or Senders (`code.senders`) of the
   * selected method's selector (ADR-022 J row 7, slice WS-E9.1): the first page of the answer in
   * the list above the source pane, which stays open while its methods are browsed; a selector the
   * compiler inlines or sends by sendSpecial gets the answer's note.
   */
  async openReferences(operation) {
    const selector = this.#selection.selector;
    if (selector === null) {
      return;
    }
    const what = operation === 'code.senders' ? 'senders' : 'implementors';
    this.#setStatus(`Looking for the ${what} of #${selector}`, 'busy');
    const generation = ++this.#referencesGeneration;
    try {
      const answer = await client.request(operation, { selector });
      if (generation !== this.#referencesGeneration) {
        return;
      }
      this.#references = { operation, selector, answer, rows: [...answer.methods], selected: null };
      this.#showReferences();
      this.#setStatus(referencesHeading(operation, answer, answer.methods.length), 'idle');
    } catch (error) {
      this.#setStatus(`${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`, 'error');
    }
  }

  /** The list's next page (`from` the first method not shown yet), appended. */
  async moreReferences() {
    const shown = this.#references;
    if (shown === null || shown.rows.length >= shown.answer.total) {
      return;
    }
    const generation = ++this.#referencesGeneration;
    try {
      const answer = await client.request(shown.operation, { selector: shown.selector, from: shown.rows.length + 1 });
      if (generation !== this.#referencesGeneration || this.#references !== shown) {
        return;
      }
      shown.rows.push(...answer.methods);
      shown.answer = answer;
      this.#showReferences();
    } catch (error) {
      this.#setStatus(`${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`, 'error');
    }
  }

  /** Closes the Implementors or Senders list. */
  closeReferences() {
    this.#referencesGeneration += 1;
    this.#references = null;
    this.#referencesPane.hidden = true;
  }

  /** Browses the list's method at `index`: its package, class, side, protocol and selector selected in the four lists, its source shown. */
  async openReference(index) {
    const shown = this.#references;
    const row = shown?.rows[index];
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

  // -------------------------------------------------------------------------------------------

  async #subscribe() {
    try {
      await client.request('code.subscribe');
    } catch (error) {
      this.#setStatus(`code.changed events are off: ${error.message || error}`, 'error');
    }
  }

  /** Applies a code.changed event (refreshPlan): the lists, and the source pane when it shows what changed. */
  async #onChanged(data) {
    const own = this.#ownChanges.delete(changeKey(data.class, data.side, data.selector));
    if (this.#ownChanges.size > 100) {
      this.#ownChanges.clear();
    }
    const plan = refreshPlan(this.#selection, data, own, this.isDirty || this.isClassDirty);
    const { protocol, selector } = this.#selection;
    if (plan.source === 'mark') {
      this.#setStatus(`${data.class} >> ${data.selector} changed elsewhere (epoch ${data.epoch}); your edits are kept — Save is refused as stale until you Revert or save twice.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    } else if (plan.source === 'removed') {
      this.#setStatus(`${data.class} >> ${data.selector} was removed elsewhere (epoch ${data.epoch}); Save would add it again.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
      if (this.#editing !== null) {
        this.#editing = { ...this.#editing, epoch: null };
      }
    } else if (plan.source === 'classMark') {
      this.#setStatus(`${data.class} changed elsewhere (${data.kind}, epoch ${data.epoch}); your edits are kept — Revert loads the image's version.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    } else if (plan.source === 'classRemoved') {
      this.#onShownClassRemoved(data);
    }
    if (plan.lists === 'protocols') {
      // An own change's lists are reloaded while save() or removeMethod() still runs: the editor
      // is theirs to show or hide.
      const keepSelector = plan.source === 'removed' ? null : selector;
      await this.#reloadProtocols(protocol, keepSelector, own || plan.source === 'reload' || plan.source === 'mark');
    } else if (plan.lists === 'tree') {
      await this.#refreshTree();
    }
    if (plan.source === 'reload' && this.#selection.selector === data.selector) {
      await this.selectSelector(data.selector);
      this.#setStatus(`${data.class} >> ${data.selector} changed elsewhere (epoch ${data.epoch}): reloaded.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    } else if (plan.source === 'class' && this.#selection.klass === data.class && this.#selection.classHash === null) {
      await this.#reloadClassInfo();
      this.#setStatus(`${data.class} changed elsewhere (${data.kind}, epoch ${data.epoch}): reloaded.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    }
    if (this.#references !== null && (METHOD_KINDS.includes(String(data.kind ?? '')) || CLASS_KINDS.includes(String(data.kind ?? '')))) {
      await this.#refreshReferences();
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
        const args = { selector: shown.selector };
        if (shown.rows.length > REFERENCES_PAGE) {
          args.limit = Math.min(shown.rows.length, REFERENCES_LIMIT);
        }
        let answer;
        try {
          answer = await client.request(shown.operation, args);
        } catch {
          return; // The list stays as it was; reopening it from the method menu asks again.
        }
        if (generation === this.#referencesGeneration && this.#references === shown) {
          const selected = shown.selected === null ? null : referenceLabel(shown.rows[shown.selected]).label;
          shown.answer = answer;
          shown.rows = [...answer.methods];
          const index = selected === null ? -1 : shown.rows.findIndex((row) => referenceLabel(row).label === selected);
          shown.selected = index === -1 ? null : index;
          this.#showReferences();
        }
      } while (this.#referencesStale);
    } finally {
      this.#referencesRefreshing = false;
    }
  }

  /** Shows the open Implementors or Senders list: its heading, the note on a special or inlined selector, its methods, More while some are not shown. */
  #showReferences() {
    const { operation, answer, rows, selected } = this.#references;
    this.#referencesHeading.textContent = referencesHeading(operation, answer, rows.length);
    this.#referencesNote.textContent = typeof answer.note === 'string' ? answer.note : '';
    this.#referencesNote.hidden = typeof answer.note !== 'string';
    this.#referencesList.replaceChildren(...rows.map((row, index) => {
      const { label, detail } = referenceLabel(row);
      const li = document.createElement('li');
      li.className = 'mt-list-item';
      li.setAttribute('role', 'option');
      li.setAttribute('aria-selected', String(index === selected));
      li.tabIndex = -1;
      li.dataset.index = String(index);
      li.dataset.value = label;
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
    const left = answer.total - rows.length;
    this.#referencesMore.hidden = left <= 0;
    this.#referencesMore.title = `The next ${Math.min(left, REFERENCES_PAGE)} of the ${left} methods not listed yet`;
    this.#referencesPane.dataset.operation = operation;
    this.#referencesPane.hidden = false;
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
    if (shown === null || shown.rows.length === 0) {
      return;
    }
    const current = shown.selected ?? -1;
    let next = current;
    if (event.key === 'ArrowDown') {
      next = Math.min(shown.rows.length - 1, current + 1);
    } else if (event.key === 'ArrowUp') {
      next = Math.max(0, current - 1);
    } else if (event.key === 'Home') {
      next = 0;
    } else if (event.key === 'End') {
      next = shown.rows.length - 1;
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
   * Opens the method menu (Implementors, Senders; the WAI-ARIA menu button) under its button, or
   * at (x, y) in the selectors column for a selector's context menu, and puts the focus on its
   * first entry. A pointer down elsewhere, Escape and Tab close it.
   */
  #openMethodMenu(opener, x = null, y = null) {
    if (this.#selection.selector === null) {
      return;
    }
    const column = this.#methodMenu.parentElement;
    const area = column.getBoundingClientRect();
    if (x === null) {
      const anchor = this.#tools.methodMenu.getBoundingClientRect();
      x = anchor.left - area.left;
      y = anchor.bottom - area.top + 2;
    }
    this.#methodMenu.hidden = false;
    const width = this.#methodMenu.offsetWidth;
    this.#methodMenu.style.setProperty('--mt-browser-menu-x', `${Math.max(0, Math.min(x, area.width - width - 4))}px`);
    this.#methodMenu.style.setProperty('--mt-browser-menu-y', `${Math.max(0, y)}px`);
    this.#tools.methodMenu.setAttribute('aria-expanded', 'true');
    this.#methodMenuOpener = opener;
    this.#closeMenuOnPointer = (event) => {
      if (!this.#methodMenu.contains(event.target) && event.target !== this.#tools.methodMenu) {
        this.#closeMethodMenu(false);
      }
    };
    document.addEventListener('pointerdown', this.#closeMenuOnPointer, true);
    this.#methodMenu.querySelector('[role="menuitem"]').focus();
  }

  /** Closes the method menu; `refocus` puts the focus back where the menu was opened from. */
  #closeMethodMenu(refocus) {
    if (this.#methodMenu.hidden) {
      return;
    }
    this.#methodMenu.hidden = true;
    this.#tools.methodMenu.setAttribute('aria-expanded', 'false');
    document.removeEventListener('pointerdown', this.#closeMenuOnPointer, true);
    this.#closeMenuOnPointer = null;
    if (refocus && this.#methodMenuOpener) {
      this.#methodMenuOpener.focus();
    }
    this.#methodMenuOpener = null;
  }

  /** The menu's keys: Up and Down move between its entries, Home and End to either, Enter and Space choose, Escape closes, Tab closes and moves on. */
  #onMethodMenuKeyDown(event) {
    const items = [...this.#methodMenu.querySelectorAll('[role="menuitem"]')];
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
      this.#closeMethodMenu(true);
    } else if (event.key === 'Tab') {
      this.#closeMethodMenu(false);
    }
  }

  /**
   * A selector's context menu: the right button on a selector selects it and opens the method
   * menu at the pointer; Shift+F10 or the context-menu key on the list opens it at the selected
   * selector.
   */
  #onSelectorContextMenu(event) {
    const list = this.#lists.selectors;
    const area = this.#methodMenu.parentElement.getBoundingClientRect();
    const item = event.target.closest('.mt-list-item');
    if (item && list.contains(item)) {
      event.preventDefault();
      if (item.dataset.value !== this.#selection.selector) {
        this.selectSelector(item.dataset.value);
      }
      const box = item.getBoundingClientRect();
      const pointer = event.clientX !== 0 || event.clientY !== 0;
      this.#openMethodMenu(list, (pointer ? event.clientX : box.left + 16) - area.left, (pointer ? event.clientY : box.bottom) - area.top);
      return;
    }
    const selected = list.querySelector('.mt-list-item[aria-selected="true"]');
    if (event.target === list && selected) {
      event.preventDefault();
      const box = selected.getBoundingClientRect();
      this.#openMethodMenu(list, box.left + 16 - area.left, box.bottom - area.top);
    }
  }

  /** A method menu entry chosen: the menu closed, the focus back where it was opened from, the list asked for. */
  #chooseMenuEntry(item) {
    this.#closeMethodMenu(true);
    this.openReferences(item.dataset.operation);
  }

  /** The shown class was removed in another tab: a pane with unsaved text keeps it — Save then defines the class anew —, any other pane is cleared. */
  #onShownClassRemoved(data) {
    this.#setStatus(`${data.class} was removed elsewhere (epoch ${data.epoch}): it stays listed as retired while anything holds it.`, 'changed');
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
    this.#showText(`${data.class} was removed elsewhere (epoch ${data.epoch}).`, this.#selection.package ?? 'Browser');
    this.#setStatus(`${data.class} was removed elsewhere (epoch ${data.epoch}): it stays listed as retired while anything holds it.`, 'changed');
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
        if (!this.isDirty && !this.isClassDirty) {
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
      this.#setStatus(`${error.message || error}${error && error.tag ? ` [${error.tag}]` : ''}`, 'error');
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
      this.#fillProtocols(protocols);
      const found = protocols.find((entry) => entry.name === protocol);
      if (found) {
        this.#selection = { ...this.#selection, protocol, selector: null };
        this.#markSelected('protocols', protocol);
        this.#fillList('selectors', found.selectors.map((each) => ({ value: each, label: each })), null);
        if (selector !== null && found.selectors.includes(selector)) {
          this.#selection = { ...this.#selection, selector };
          this.#markSelected('selectors', selector);
        } else if (!keepEditor) {
          this.#returnToClass();
        }
      } else {
        this.#selection = { ...this.#selection, protocol: null, selector: null };
        this.#fillList('selectors', [], null);
        if (!keepEditor) {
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
    this.#fillProtocols(protocols);
    const protocol = protocols.find((entry) => entry.selectors.includes(selector))?.name ?? category;
    if (protocols.some((entry) => entry.name === protocol)) {
      this.selectProtocol(protocol);
    }
    const status = { text: this.#status.textContent, kind: this.#status.dataset.kind };
    await this.selectSelector(selector);
    this.#setStatus(status.text, status.kind);
  }

  /** code.defineClass of the class pane's header: a new class, a header change in place, or with `newVersion` a new version; the tree refreshed and the class selected. */
  async #defineClass(editing, definition, comment, newVersion, view = null) {
    const args = { package: editing.package, definition, comment };
    if (newVersion) {
      args.newVersion = true;
    }
    this.#setStatus(newVersion ? `Creating a new version of ${editing.klass}` : editing.mode === 'new' ? 'Defining the class' : `Saving ${editing.klass}`, 'busy');
    let result;
    try {
      result = await client.request('code.defineClass', args);
    } catch (error) {
      this.#showClassError(error, definition);
      return;
    }
    if (result.change !== 'noChange') {
      this.#ownChanges.add(changeKey(result.name, null, null));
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
  }

  #showSaveError(error, source) {
    const details = error && error.details ? error.details : {};
    const tag = error && error.tag ? error.tag : 'error';
    if (tag === 'compileFailed') {
      this.#markCompileError(this.#editor, source, details, error.message);
      return;
    }
    if (tag === 'stale') {
      if (this.#editing !== null && Number.isInteger(details.epoch)) {
        this.#editing = { ...this.#editing, epoch: details.epoch };
      }
      this.#heading.dataset.changed = 'elsewhere';
      this.#setStatus(`Not saved: ${error.message} [stale]`, 'error');
      return;
    }
    if (tag === 'refused') {
      this.#setStatus(refusalText('Refused before effect', error), 'error');
      return;
    }
    this.#setStatus(`Not saved: ${error.message || error} [${tag}]`, 'error');
    this.#setWarnings(Array.isArray(error.warnings) ? error.warnings : []);
  }

  /** A class change's error: the header's compile error marked at its line, a refusal with its classification shown, any other in the status line. */
  #showClassError(error, definition) {
    const details = error && error.details ? error.details : {};
    const tag = error && error.tag ? error.tag : 'error';
    if (tag === 'compileFailed') {
      this.#markCompileError(this.#headerEditor, definition, details, error.message);
      return;
    }
    if (tag === 'refused' && details.classification) {
      const view = this.renderClassification(details.classification, false);
      this.#setStatus(classificationStatus(view), view.offer ? 'changed' : 'error');
      return;
    }
    this.#setStatus(refusalText('Not saved', error), 'error');
  }

  /** The compile error's marker under the pane and its position selected in `textarea`. */
  #markCompileError(textarea, source, details, message) {
    this.#marker.textContent = compileErrorMarker(source, details.line, details.column, message);
    this.#marker.hidden = false;
    this.#setStatus(`Not saved: ${message} [compileFailed]`, 'error');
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
  #keyOf(entry) {
    return classKey(entry.name, entry.retired ? entry.identityHash : null);
  }

  #fillPackages(packages, selected) {
    this.#fillList('packages', packages.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.classes),
    })), selected);
  }

  #fillClasses(classes) {
    this.#fillList('classes', classes.map((entry) => ({
      value: this.#keyOf(entry),
      label: entry.name,
      detail: classDetail(entry),
      title: entry.retired
        ? `${entry.name} version ${entry.version ?? 1}, retired: its name no longer finds it — a new version or a removal unbound it (§28.6.6)`
        : entry.superclass ? `${entry.name} inherits from ${entry.superclass}` : entry.name,
      data: entry.retired
        ? { name: entry.name, retired: 'true', version: String(entry.version ?? 1), classHash: String(entry.identityHash) }
        : { name: entry.name, retired: 'false', version: String(entry.version ?? 1) },
    })), classKey(this.#selection.klass, this.#selection.classHash));
  }

  #fillProtocols(protocols) {
    this.#fillList('protocols', protocols.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.selectors.length),
      data: { selectors: JSON.stringify(entry.selectors) },
    })), this.#selection.protocol);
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
        `${info.name} version ${info.version ?? 1} is retired: its name no longer finds it — a new version took the name, or the class was removed (ADR-021 C.5, §28.6.6). Its instances and the code that names it keep it; it is shown read-only.`,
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
    this.#classEditing = { mode: 'edit', klass: info.name, package: info.package, definition: info.definition, comment: info.comment ?? '' };
    this.#showClassEditor(info.definition, info.comment ?? '', notes);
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
      ? 'Derived: generated from the class header\'s class-side declarations (ADR-021 F.1) — edit the header instead.'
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
    }
  }

  /** Hides every view of the source pane. */
  #hidePanes() {
    this.#text.hidden = true;
    this.#editor.hidden = true;
    this.#editBar.hidden = true;
    this.#classPane.hidden = true;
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
    this.#showClassification(null);
    this.#classPane.hidden = false;
  }

  /** The class pane's classification (a classificationView), or none: its sentence, and Create new version when it offers one. */
  #showClassification(view) {
    this.#classification = view;
    if (view === null) {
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
    const tag = error && error.tag ? ` [${error.tag}]` : '';
    this.#setStatus(`${message}${tag}`, 'error');
    this.#heading.textContent = 'Request failed';
    delete this.#heading.dataset.changed;
    this.#editing = null;
    this.#classEditing = null;
    this.#showPre(`${message}${tag}`, 'error');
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

  #setStatus(text, kind) {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
  }

  /** Enables the tool-bar buttons the selection allows. */
  #updateTools() {
    rememberSelection(this.#selection);
    const { package: pkg, klass, selector, classHash } = this.#selection;
    const realPackage = pkg !== null && pkg !== UNPACKAGED;
    const boundClass = klass !== null && classHash === null;
    this.#tools.newPackage.disabled = false;
    this.#tools.removePackage.disabled = !realPackage;
    this.#tools.exportPackage.disabled = pkg === null;
    this.#tools.newClass.disabled = !realPackage;
    this.#tools.removeClass.disabled = !boundClass;
    this.#tools.exportClass.disabled = !boundClass;
    this.#tools.newMethod.disabled = !boundClass;
    this.#tools.removeMethod.disabled = !boundClass || selector === null || (this.#editing !== null && this.#editing.readOnly);
    // The method menu reads, so it serves a retired version's or a derived method as well.
    this.#tools.methodMenu.disabled = selector === null;
    if (selector === null) {
      this.#closeMethodMenu(false);
    }
  }

  /** Replaces the items of a list; each item is { value, label, detail?, title?, data? }. */
  #fillList(name, items, selected) {
    const list = this.#lists[name];
    list.replaceChildren();
    for (const item of items) {
      const li = document.createElement('li');
      li.className = 'mt-list-item';
      li.setAttribute('role', 'option');
      li.dataset.value = item.value;
      li.setAttribute('aria-selected', String(item.value === selected));
      li.tabIndex = -1;
      if (item.title) {
        li.title = item.title;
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
    const list = this.#lists[name];
    const items = [...list.children];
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
      }
      const tools = this.#buildColumnTools(name);
      if (tools) {
        head.append(tools);
      }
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
      column.append(head, list);
      if (name === 'selectors') {
        this.#methodMenu = this.#buildMethodMenu();
        column.append(this.#methodMenu);
        list.addEventListener('contextmenu', (event) => this.#onSelectorContextMenu(event));
      }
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
    this.#editNote = document.createElement('span');
    this.#editNote.className = 'mt-browser-editnote';
    this.#editNote.hidden = true;
    this.#editBar.append(this.#saveButton, this.#revertButton, this.#editNote, protocolLabel);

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

    source.append(this.#referencesPane, this.#heading, this.#text, this.#editor, this.#editBar, this.#classPane, this.#packagePane,
      this.#marker, this.#warnings, this.#exportPane);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-browser-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(lists, source, this.#status);
    this.#updateTools();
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
    this.#commentEditor.hidden = false;
    for (const textarea of [this.#headerEditor, this.#commentEditor]) {
      textarea.addEventListener('keydown', (event) => this.#onClassKeyDown(textarea, event));
    }
    this.#divider = this.#buildDivider();
    this.#classBar = document.createElement('div');
    this.#classBar.className = 'mt-toolbar mt-browser-classbar';
    this.#newVersionButton = this.#button('Create new version', 'Define a new class under the name with this header (§28.6.2): the old one is retired, its instances keep it', () => this.createNewVersion());
    this.#newVersionButton.hidden = true;
    this.#classBar.append(
      this.#button('Save', 'Classify the header and apply an ordinary change in place (Ctrl/Cmd-S)', () => this.saveClass()),
      this.#button('Revert', 'Reload the header and the comment from the image, dropping the edits', () => this.revertClass()),
      this.#newVersionButton,
    );
    this.#classificationBox = document.createElement('div');
    this.#classificationBox.className = 'mt-browser-classification';
    this.#classificationBox.setAttribute('role', 'status');
    this.#classificationBox.hidden = true;
    this.#classNotes = document.createElement('pre');
    this.#classNotes.className = 'mt-browser-notes';
    this.#classNotes.hidden = true;
    pane.append(this.#headerEditor, this.#divider, this.#commentEditor, this.#classBar, this.#classificationBox, this.#classNotes);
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

  /** The package pane of New package… (slice WS-E8.2): name, requirements, comment, Define and Cancel. */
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
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    bar.append(
      this.#button('Define', 'Define the package in the image (code.definePackage)', () => this.definePackage()),
      this.#button('Cancel', 'Close without defining a package', () => this.cancelPackage()),
    );
    pane.append(field('Name', this.#packageName), field('Requires', this.#packageRequires), field('Comment', this.#packageComment), bar);
    return pane;
  }

  /** The tool bar of a list's column: New package…, Remove… and Export as Tonel for packages; New class…, Remove… and Export as Tonel for classes; New and Remove method for selectors. */
  #buildColumnTools(name) {
    if (name === 'protocols') {
      return null;
    }
    const tools = document.createElement('div');
    tools.className = 'mt-column-tools';
    if (name === 'packages') {
      this.#tools.newPackage = this.#button('New package…', 'Define a package in the image: its name, the packages it requires, its comment', () => this.newPackage(), true);
      this.#tools.removePackage = this.#button('Remove…', 'Remove the selected package from the image, after a confirmation (one with classes is refused)', () => this.removeSelectedPackage(), true);
      this.#tools.exportPackage = this.#button('Export as Tonel', 'The Tonel files of the selected package, to paste into corpus/', () => this.exportSelected('package'), true);
      tools.append(this.#tools.newPackage, this.#tools.removePackage, this.#tools.exportPackage);
    } else if (name === 'classes') {
      this.#tools.newClass = this.#button('New class…', 'Open the class header template for the selected package', () => this.newClass(), true);
      this.#tools.removeClass = this.#button('Remove…', 'Remove the selected class from the image, after a confirmation: it stays listed, retired', () => this.removeSelectedClass(), true);
      this.#tools.exportClass = this.#button('Export as Tonel', 'The Tonel file of the selected class, to paste into corpus/', () => this.exportSelected('class'), true);
      tools.append(this.#tools.newClass, this.#tools.removeClass, this.#tools.exportClass);
    } else if (name === 'selectors') {
      this.#tools.newMethod = this.#button('New method…', 'Open the editor on a method template for the selected class, side and protocol', () => this.newMethod(), true);
      this.#tools.removeMethod = this.#button('Remove method…', 'Remove the selected method from the image, after a confirmation', () => this.removeMethod(), true);
      this.#tools.methodMenu = this.#button('Method ▾', 'The selected method\'s menu: its implementors and its senders', () => {
        if (this.#methodMenu.hidden) {
          this.#openMethodMenu(this.#tools.methodMenu);
        } else {
          this.#closeMethodMenu(true);
        }
      }, true);
      this.#tools.methodMenu.setAttribute('aria-haspopup', 'menu');
      this.#tools.methodMenu.setAttribute('aria-expanded', 'false');
      this.#tools.methodMenu.setAttribute('aria-controls', 'browser-method-menu');
      this.#tools.methodMenu.addEventListener('keydown', (event) => {
        if (event.key === 'ArrowDown') {
          event.preventDefault();
          this.#openMethodMenu(this.#tools.methodMenu);
        }
      });
      tools.append(this.#tools.newMethod, this.#tools.removeMethod, this.#tools.methodMenu);
    }
    return tools;
  }

  /**
   * The method menu (slice WS-E9.1; the WAI-ARIA menu button): Implementors and Senders of the
   * selected method's selector, opened from its button in the selectors' tool bar or as a
   * selector's context menu (the right button, Shift+F10 or the context-menu key on the list).
   */
  #buildMethodMenu() {
    const menu = document.createElement('ul');
    menu.className = 'mt-browser-methodmenu';
    menu.id = 'browser-method-menu';
    menu.setAttribute('role', 'menu');
    menu.setAttribute('aria-label', 'Method');
    menu.hidden = true;
    for (const [label, operation] of REFERENCE_ENTRIES) {
      const item = document.createElement('li');
      item.className = 'mt-browser-methodmenu-item';
      item.setAttribute('role', 'menuitem');
      item.tabIndex = -1;
      item.textContent = label;
      item.dataset.operation = operation;
      item.addEventListener('click', () => this.#chooseMenuEntry(item));
      menu.append(item);
    }
    menu.addEventListener('keydown', (event) => this.#onMethodMenuKeyDown(event));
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

/** The key under which a tab remembers a change it made itself, to tell its own events apart. */
function changeKey(klass, side, selector) {
  return `${klass ?? ''} ${side ?? ''} ${selector ?? ''}`;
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
function defineStatus(result, view) {
  const kind = `${result.kind ?? 'identity'}, version ${result.version ?? 1}, epoch ${result.epoch}`;
  const written = writtenNote(result);
  if (result.change === 'classDefined') {
    return `Defined ${result.name} in ${result.package} (${kind})${written}`;
  }
  if (result.change === 'classVersioned') {
    return `Created version ${result.version} of ${result.name} (${kind}): the old version is retired, its instances keep it${written}`;
  }
  if (result.change === 'classChanged') {
    return `Saved ${result.name}: ${view ? view.label : 'an ordinary change, applied in place.'} (epoch ${result.epoch})${written}`;
  }
  return `Nothing changed in ${result.name}: the image already had this header and comment.`;
}

/** The status line of a classification Save did not apply; its sentence is the class pane's. */
function classificationStatus(view) {
  const properties = view.properties.join(', ');
  if (view.kind === 'noChange') {
    return view.label;
  }
  if (view.kind === 'descriptorChanging') {
    return view.offer
      ? `Not saved: descriptor-changing (${properties}) — Create new version applies it as a new class.`
      : `Not saved: descriptor-changing (${properties}), and no new version — the reason is below.`;
  }
  return `Not saved: ${view.kind === 'refused' ? 'refused' : view.kind} (${properties}) — the reason is below.`;
}

/** A refusal's status line: the error's text, the properties it concerns and its reason or tag. */
function refusalText(prefix, error) {
  const details = error && error.details ? error.details : {};
  const properties = Array.isArray(details.properties) && details.properties.length ? ` (${details.properties.join(', ')})` : '';
  const tag = error && error.tag ? error.tag : 'error';
  return `${prefix}: ${error && error.message ? error.message : String(error)}${properties} [${details.reason ?? tag}]`;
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
