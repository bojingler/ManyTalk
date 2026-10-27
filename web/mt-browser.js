// <mt-browser>: the system browser over the image's logical reflection (§28.1) and, since M7, its
// editing half for methods (ADR-021 D.1, D.4; §28.3): four lists (packages, classes, protocols
// with an instance/class side switch, selectors) and a source pane that shows the class
// definition and comment while no selector is selected and the method source once one is — in a
// <textarea> (monospace, Tab inserts a tab, Ctrl/Cmd-S saves, Ctrl/Cmd-D and Ctrl/Cmd-P evaluate
// as the workspace does) with Save, Revert and a Protocol field, the compile error marked at its
// line under the textarea, the warnings listed as the workspace lists them. The selectors' tool
// bar has New method… and Remove method…, the packages' and the classes' Export as Tonel (the
// text in a read-only pane with a Copy button). The lists refresh on code.changed events, also
// for another tab's save (refreshPlan decides what). Class-header editing, the classifier and the
// class and package operations are slice E8.2's. Operations (docs/web-tools.md):
//   code.packages     {}                                      → [{ name, classes }]
//   code.classes      { package }                             → [{ name, superclass, kind, category }]
//   code.class        { name }                                → { definition, comment, ... }
//   code.protocols    { class, side }                         → [{ name, selectors }]
//   code.source       { class, side, selector }               → { source, category, primitive, pragmas, epoch }
//   code.save         { class, side, source, category, epoch? } → { selector, category, epoch, warnings }
//                     errors compileFailed { line, column, text }, stale { epoch }, refused { reason, properties }
//   code.removeMethod { class, side, selector }               → { epoch }
//                     under manytalk serve --sources-dir both replies add written, the Tonel files
//                     rewritten, and a file not written is a warning (ADR-021 D.6; WS-E8.4): the
//                     status line names the files, the warnings list the failures
//   code.export       { name } | { package }                  → { tonel, files: [{ path, tonel }] }
//   code.subscribe, code.unsubscribe → true; the event code.changed { kind, class, side, selector, epoch }
// Request errors are shown in the pane; the lists reload when the connection (re)connects.
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live
// in style.css under .mt-browser-* and .mt-list*. No method of this class carries a DOM method
// name (append, remove, focus, click, ...): a method named append would shadow Element.append,
// which #build relies on, and the element would render nothing (see mt-transcript.js).

import { client } from './app.js';

/** " — wrote a, b" for a reply's written files (manytalk serve --sources-dir), or nothing. */
function writtenNote(result) {
  const written = result && Array.isArray(result.written) ? result.written : [];
  return written.length === 0 ? '' : ` — wrote ${written.join(', ')}`;
}

const LISTS = ['packages', 'classes', 'protocols', 'selectors'];
const SIDES = ['instance', 'class'];
const UNCLASSIFIED = 'as yet unclassified';
const METHOD_KINDS = ['methodAdded', 'methodChanged', 'methodRemoved'];
const CLASS_KINDS = ['classDeclared', 'classDefined', 'classRemoved', 'classVersioned', 'packageDefined', 'packageRemoved'];
const NEW_METHOD_TEMPLATE = 'selector\n\t"comment"\n\t^ self';

/**
 * What a code.changed event asks the browser to refresh, given its selection (ADR-021 C.7): the
 * lists ('protocols' of the shown class and side for a method change there, 'packages' — the whole
 * tree — for a class or package change, null otherwise) and the source pane ('reload' when the
 * shown method changed under an unmodified editor, 'mark' when the editor holds unsaved text,
 * 'removed' when the shown method was removed, 'class' when the shown class's header changed,
 * null otherwise). A change this tab made itself (`own`) refreshes the lists only. Pure: the
 * browser check tests it on synthetic events (tools/tests/test_browser_check.py).
 */
export function refreshPlan(selection, data, own = false, dirty = false) {
  const kind = String(data.kind ?? '');
  if (METHOD_KINDS.includes(kind)) {
    if (data.class !== selection.klass || data.side !== selection.side) {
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
    return { lists: 'packages', source: null };
  }
  if (kind === 'classChanged') {
    return { lists: null, source: data.class === selection.klass ? 'class' : null };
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

/** The offset of (line, column) in `source`, for selecting the compile error in the textarea. */
function offsetOf(source, line, column) {
  const lines = String(source ?? '').split('\n');
  let offset = 0;
  for (let i = 0; i < Math.min(line - 1, lines.length); i += 1) {
    offset += lines[i].length + 1;
  }
  const inLine = Math.max(0, Math.min((column ?? 1) - 1, (lines[line - 1] ?? '').length));
  return offset + inLine;
}

class MtBrowser extends HTMLElement {
  #lists = {};
  #tools = {};
  #sideButtons = [];
  #heading = null;
  #text = null;
  #editor = null;
  #editBar = null;
  #protocolInput = null;
  #marker = null;
  #warnings = null;
  #exportPane = null;
  #exportFiles = null;
  #exportText = null;
  #status = null;
  #unsubscribe = [];
  #generation = 0;
  #selection = { package: null, klass: null, side: 'instance', protocol: null, selector: null };
  #classInfo = null;
  #editing = null;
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

  /** The current selection: package, klass (class name), side, protocol, selector. */
  get selection() {
    return { ...this.#selection };
  }

  /** What the editor holds: { klass, side, selector (null for a new method), epoch, source, category }, or null. */
  get editing() {
    return this.#editing === null ? null : { ...this.#editing };
  }

  /** Whether the editor's text differs from the source it loaded. */
  get isDirty() {
    return this.#editing !== null && this.#editor.value !== this.#editing.source;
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
      this.#fillList('packages', packages.map((entry) => ({
        value: entry.name,
        label: entry.name,
        detail: String(entry.classes),
      })), previous.package);
      this.#setStatus('', 'idle');
      if (previous.package !== null && names.includes(previous.package)) {
        await this.selectPackage(previous.package, previous);
      } else {
        this.#selection = { package: null, klass: null, side: previous.side, protocol: null, selector: null };
        this.#fillList('classes', [], null);
        this.#fillList('protocols', [], null);
        this.#fillList('selectors', [], null);
        this.#showText(`${names.length} packages. Select a package to browse its classes.`, 'Browser');
      }
    } catch (error) {
      this.#showError(error);
    }
    this.#updateTools();
  }

  /** Selects a package and loads its classes; `restore` re-applies a deeper selection. */
  async selectPackage(name, restore = null) {
    this.#selection = { package: name, klass: null, side: this.#selection.side, protocol: null, selector: null };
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
      this.#fillList('classes', classes.map((entry) => ({
        value: entry.name,
        label: entry.name,
        detail: entry.kind === 'identity' ? '' : entry.kind,
        title: entry.superclass ? `${entry.name} inherits from ${entry.superclass}` : entry.name,
      })), null);
      this.#setStatus('', 'idle');
      const wanted = restore && classes.some((entry) => entry.name === restore.klass) ? restore.klass : null;
      if (wanted !== null) {
        await this.selectClass(wanted, restore);
      } else {
        this.#showText(`${classes.length} classes in ${name}. Select a class to see its definition.`, name);
      }
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Selects a class: shows its definition and comment and loads the protocols of the side. */
  async selectClass(name, restore = null) {
    this.#selection = { ...this.#selection, klass: name, protocol: null, selector: null };
    this.#markSelected('classes', name);
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
    this.#updateTools();
    this.#setStatus(`Loading ${name}`, 'busy');
    try {
      const [info, protocols] = await Promise.all([
        client.request('code.class', { name }),
        client.request('code.protocols', { class: name, side: this.#selection.side }),
      ]);
      if (this.#selection.klass !== name) {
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
    const name = this.#selection.klass;
    if (name === null) {
      return;
    }
    this.#setStatus(`Loading ${name} ${side} side`, 'busy');
    try {
      const protocols = await client.request('code.protocols', { class: name, side });
      if (this.#selection.klass !== name || this.#selection.side !== side) {
        return;
      }
      this.#fillProtocols(protocols);
      if (this.#classInfo) {
        this.#showClass(this.#classInfo);
      }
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
    if (this.#classInfo) {
      this.#showClass(this.#classInfo);
    }
    this.#updateTools();
  }

  /** Selects a selector and shows the method source in the editor. */
  async selectSelector(selector) {
    const { klass, side } = this.#selection;
    if (klass === null) {
      return;
    }
    this.#selection = { ...this.#selection, selector };
    this.#markSelected('selectors', selector);
    this.#updateTools();
    this.#setStatus(`Loading ${klass}${side === 'class' ? ' class' : ''}>>${selector}`, 'busy');
    try {
      const method = await client.request('code.source', { class: klass, side, selector });
      if (this.#selection.klass !== klass || this.#selection.side !== side || this.#selection.selector !== selector) {
        return;
      }
      this.#showMethod(klass, side, selector, method);
      this.#setStatus('', 'idle');
    } catch (error) {
      this.#showError(error);
    }
  }

  /** Opens the editor on a method template for the selected class, side and protocol. */
  newMethod() {
    const { klass, side, protocol } = this.#selection;
    if (klass === null) {
      return;
    }
    this.#selection = { ...this.#selection, selector: null };
    this.#markSelected('selectors', null);
    this.#updateTools();
    this.#editing = {
      klass, side, selector: null, epoch: null, source: NEW_METHOD_TEMPLATE, category: protocol ?? null,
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
    if (editing === null) {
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
    const { klass, side, selector, protocol } = this.#selection;
    if (klass === null || selector === null) {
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

  /** Shows the Tonel export of the selected package ('package') or class ('class') (code.export). */
  async exportSelected(what) {
    const { package: pkg, klass } = this.#selection;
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
    const plan = refreshPlan(this.#selection, data, own, this.isDirty);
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
    }
    if (plan.lists === 'protocols') {
      // An own change's lists are reloaded while save() or removeMethod() still runs: the editor
      // is theirs to show or hide.
      const keepSelector = plan.source === 'removed' ? null : selector;
      await this.#reloadProtocols(protocol, keepSelector, own || plan.source === 'reload' || plan.source === 'mark');
    } else if (plan.lists === 'packages') {
      await this.refresh();
    }
    if (plan.source === 'reload' && this.#selection.selector === data.selector) {
      await this.selectSelector(data.selector);
      this.#setStatus(`${data.class} >> ${data.selector} changed elsewhere (epoch ${data.epoch}): reloaded.`, 'changed');
      this.#heading.dataset.changed = 'elsewhere';
    } else if (plan.source === 'class' && this.#selection.klass === data.class) {
      try {
        this.#classInfo = await client.request('code.class', { name: data.class });
        if (this.#editing === null && this.#exporting === null) {
          this.#showClass(this.#classInfo);
        }
      } catch (error) {
        this.#showError(error);
      }
    }
  }

  /** Reloads the protocols of the selected class and side, keeping the protocol and selector that still exist. */
  async #reloadProtocols(protocol, selector, keepEditor = false) {
    const { klass, side } = this.#selection;
    if (klass === null) {
      return;
    }
    try {
      const protocols = await client.request('code.protocols', { class: klass, side });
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
        } else if (!keepEditor && this.#classInfo) {
          this.#showClass(this.#classInfo);
        }
      } else {
        this.#selection = { ...this.#selection, protocol: null, selector: null };
        this.#fillList('selectors', [], null);
        if (!keepEditor && this.#classInfo) {
          this.#showClass(this.#classInfo);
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

  #showSaveError(error, source) {
    const details = error && error.details ? error.details : {};
    const tag = error && error.tag ? error.tag : 'error';
    if (tag === 'compileFailed') {
      const marker = compileErrorMarker(source, details.line, details.column, error.message);
      this.#marker.textContent = marker;
      this.#marker.hidden = false;
      this.#setStatus(`Not saved: ${error.message} [compileFailed]`, 'error');
      if (Number.isInteger(details.line)) {
        const offset = offsetOf(source, details.line, details.column);
        this.#editor.focus();
        this.#editor.setSelectionRange(offset, Math.min(offset + 1, source.length));
      }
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
      const properties = Array.isArray(details.properties) && details.properties.length ? ` (${details.properties.join(', ')})` : '';
      this.#setStatus(`Refused before effect: ${error.message}${properties} [${details.reason ?? 'refused'}]`, 'error');
      return;
    }
    this.#setStatus(`Not saved: ${error.message || error} [${tag}]`, 'error');
    this.#setWarnings(Array.isArray(error.warnings) ? error.warnings : []);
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

  #fillProtocols(protocols) {
    this.#fillList('protocols', protocols.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.selectors.length),
      data: { selectors: JSON.stringify(entry.selectors) },
    })), this.#selection.protocol);
  }

  #showClass(info) {
    const side = this.#selection.side === 'class' ? ' class' : '';
    const parts = [info.package, info.kind];
    if (info.kind === 'value' && info.domain) {
      parts.push(`domain ${info.domain}`);
    }
    this.#heading.textContent = `${info.name}${side}  ·  ${parts.filter(Boolean).join('  ·  ')}`;
    delete this.#heading.dataset.changed;
    const lines = [info.definition];
    if (info.comment) {
      lines.push('', `"${info.comment.replace(/"/g, '""')}"`);
    }
    if (info.escapeSchema) {
      const schema = info.escapeSchema;
      const fields = Object.entries(schema.fields ?? {}).map(([field, kind]) => `${field}: ${kind}`).join(', ');
      lines.push('', `Escape schema #${schema.tag} (${schema.delivery ?? 'unspecified'} delivery, version ${schema.version ?? '?'})`
        + (fields ? `: ${fields}` : ''));
    }
    if (Array.isArray(info.fields)) {
      lines.push('', `Value fields: ${info.fields.join(', ') || '(none)'}; equality key: ${(info.equalityKey ?? []).join(', ') || '(none)'}`);
    }
    this.#editing = null;
    this.#showPre(lines.join('\n'), 'class');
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
    this.#heading.textContent = `${head}  ·  ${parts.join('  ·  ')}`;
    delete this.#heading.dataset.changed;
    const source = typeof method.source === 'string' ? method.source : '';
    this.#editing = {
      klass, side, selector,
      epoch: Number.isInteger(method.epoch) ? method.epoch : null,
      source,
      category: method.category ?? null,
    };
    this.#showEditor(source, method.category ?? UNCLASSIFIED);
    if (typeof method.source !== 'string') {
      this.#setStatus('This image was built without sources (manytalk build --no-sources): nothing to edit.', 'error');
    }
  }

  /** Shows the read-only pane with `text` (kind: info, class, error); hides the editor and the export. */
  #showPre(text, kind) {
    this.#text.textContent = text;
    this.#text.dataset.kind = kind;
    this.#text.hidden = false;
    this.#editor.hidden = true;
    this.#editBar.hidden = true;
    this.#exportPane.hidden = true;
    this.#exporting = null;
    this.#clearMarker();
    this.#setWarnings([]);
  }

  /** Shows the editor with `source` and the protocol field with `category`; hides the pane and the export. */
  #showEditor(source, category) {
    this.#text.hidden = true;
    this.#text.dataset.kind = 'method';
    this.#exportPane.hidden = true;
    this.#exporting = null;
    this.#editor.value = source;
    this.#editor.hidden = false;
    this.#editBar.hidden = false;
    this.#protocolInput.value = category;
    this.#clearMarker();
    this.#setWarnings([]);
  }

  #showExport() {
    const { subject, files } = this.#exporting;
    this.#heading.textContent = `Tonel of ${subject}  ·  ${files.length} file${files.length === 1 ? '' : 's'}`;
    delete this.#heading.dataset.changed;
    this.#text.hidden = true;
    this.#editor.hidden = true;
    this.#editBar.hidden = true;
    this.#clearMarker();
    this.#setWarnings([]);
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
    this.#showPre(text, 'info');
  }

  #showError(error) {
    const message = error && error.message ? error.message : String(error);
    const tag = error && error.tag ? ` [${error.tag}]` : '';
    this.#setStatus(`${message}${tag}`, 'error');
    this.#heading.textContent = 'Request failed';
    delete this.#heading.dataset.changed;
    this.#editing = null;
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
    const { package: pkg, klass, selector } = this.#selection;
    this.#tools.exportPackage.disabled = pkg === null;
    this.#tools.exportClass.disabled = klass === null;
    this.#tools.newMethod.disabled = klass === null;
    this.#tools.removeMethod.disabled = klass === null || selector === null;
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

  #activate(name, value) {
    if (name === 'packages') {
      this.selectPackage(value);
    } else if (name === 'classes') {
      this.selectClass(value);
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
      this.#activate(name, items[next].dataset.value);
    }
  }

  /** The editor's keys (ADR-021 D.4): Tab inserts a tab, Ctrl/Cmd-S saves, Ctrl/Cmd-D and -P as the workspace. */
  #onEditorKeyDown(event) {
    if (event.key === 'Tab' && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      const { value, selectionStart, selectionEnd } = this.#editor;
      this.#editor.value = `${value.slice(0, selectionStart)}\t${value.slice(selectionEnd)}`;
      this.#editor.setSelectionRange(selectionStart + 1, selectionStart + 1);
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
    }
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
          this.#activate(name, item.dataset.value);
        }
      });
      list.addEventListener('keydown', (event) => this.#onListKeyDown(name, event));
      this.#lists[name] = list;
      column.append(head, list);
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

    this.#editor = document.createElement('textarea');
    this.#editor.className = 'mt-browser-editor';
    this.#editor.spellcheck = false;
    this.#editor.rows = 14;
    this.#editor.setAttribute('aria-label', 'Method source');
    this.#editor.hidden = true;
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
    this.#editBar.append(
      this.#button('Save', 'Compile and install the method (Ctrl/Cmd-S)', () => this.save()),
      this.#button('Revert', 'Reload the source from the image, dropping the edits', () => this.revert()),
      protocolLabel,
    );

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
    this.#exportText = document.createElement('textarea');
    this.#exportText.className = 'mt-browser-export-text';
    this.#exportText.readOnly = true;
    this.#exportText.spellcheck = false;
    this.#exportText.rows = 14;
    this.#exportText.setAttribute('aria-label', 'Tonel text');
    this.#exportPane.append(exportBar, this.#exportText);

    source.append(this.#heading, this.#text, this.#editor, this.#editBar, this.#marker, this.#warnings, this.#exportPane);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-browser-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(lists, source, this.#status);
    this.#updateTools();
  }

  /** The tool bar of a list's column: Export as Tonel for packages and classes, New and Remove method for selectors. */
  #buildColumnTools(name) {
    if (name === 'protocols') {
      return null;
    }
    const tools = document.createElement('div');
    tools.className = 'mt-column-tools';
    if (name === 'packages') {
      this.#tools.exportPackage = this.#button('Export as Tonel', 'The Tonel files of the selected package, to paste into corpus/', () => this.exportSelected('package'), true);
      tools.append(this.#tools.exportPackage);
    } else if (name === 'classes') {
      this.#tools.exportClass = this.#button('Export as Tonel', 'The Tonel file of the selected class, to paste into corpus/', () => this.exportSelected('class'), true);
      tools.append(this.#tools.exportClass);
    } else if (name === 'selectors') {
      this.#tools.newMethod = this.#button('New method…', 'Open the editor on a method template for the selected class, side and protocol', () => this.newMethod(), true);
      this.#tools.removeMethod = this.#button('Remove method…', 'Remove the selected method from the image, after a confirmation', () => this.removeMethod(), true);
      tools.append(this.#tools.newMethod, this.#tools.removeMethod);
    }
    return tools;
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
