// <mt-workspace>: a textarea whose selection (or current line) is evaluated by the image.
// "Do it" (Ctrl/Cmd-D) shows the result's printString in the status line; "Print it"
// (Ctrl/Cmd-P) inserts it after the selection, selected, as Smalltalk workspaces do; "Inspect it"
// (Ctrl/Cmd-I; ADR-021 D.3, D.4) opens the result in the Inspector view.
// Request: eval.evaluate { "source": "...", "purpose": "do" | "print" | "inspect" } →
// { "printString": "...", "className": "...", "object": n }, object the handle of a result with
// state among the session's inspected objects (none for a SmallInteger, a Character, nil, true or
// false); the purpose is the page's own, which the server hands back with an outcome that arrives
// after a reload. Inspect it dispatches an `mt-inspect` event on the document with { ref,
// printString, className }, which <mt-inspector> opens, and selects the Inspector view. Both the
// result and an evaluationFailed error may carry "warnings": the compiler's boundary-capture
// warnings (a block sent to future, fork:, parallelCollect: ... that captures a var cell without a
// snapshot or a process-owned self), shown below the status line.
// The error-report viewer (ADR-021 D.5; slice WS-E8.4): an evaluationFailed error carries
// "stack", the logical stack at the signal — [{ className, selector, isBlock }], innermost first —,
// listed under the status line as ClassName>>selector, a block's frame as [] in ClassName>>selector;
// class and selector only, no values.
// Durable sessions (the owner's decision D42, slice WS-E9.0): while an evaluation of the tab's
// session runs (client.evaluating) the workspace does not react — its buttons are disabled, the
// editor is read-only, the pointer over it is the busy cursor (data-busy, style.css) — and every
// other tool answers; it is cancelled from the Processes view (Cancel… on the evaluation's row,
// server.cancelEvaluation), after which the status line says so (evaluationCancelled) — and, when
// it has not ended within the session's grace, in a cleanup perhaps, which process still runs
// (stillRunning); a later evaluation is refused evaluatorBusy until it ends (slice WS-LIM). The
// text and its selection are kept in the tab's sessionStorage (`manytalk.workspace`) and restored
// on load; after a reload during an evaluation the workspace stays busy and shows the outcome when
// it arrives (the client's eval.completed event), opening an Inspect it's result in the Inspector.

import { client, selectView } from './app.js';

const TEXT_KEY = 'manytalk.workspace';

/** The workspace's text and selection kept for this tab, or null. */
function rememberedText() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(TEXT_KEY) || 'null');
    return saved && typeof saved.text === 'string' ? saved : null;
  } catch {
    return null;
  }
}

/** The status line's sentence for an evaluation's MtError. */
export function evaluationProblem(error) {
  const tag = error && error.tag;
  if (tag === 'evaluationCancelled') {
    // Slice WS-LIM: asked to stop, but still running, perhaps in a cleanup (ensure:), which
    // nothing cuts off: the image's text names the process and says what to do meanwhile.
    if (error.details && Array.isArray(error.details.stillRunning)) {
      const text = String(error.message || 'the evaluation was asked to stop but still runs');
      return text.charAt(0).toUpperCase() + text.slice(1);
    }
    return 'The evaluation was cancelled (Cancel… in a Processes view). The session and its other objects go on.';
  }
  if (tag === 'sessionEnded') {
    return 'The evaluation ended with its session: this tab is connected to a new session now.';
  }
  if (tag === 'takenOver') {
    return 'This session continues in another tab, which shows the evaluation\'s outcome.';
  }
  if (tag === 'evaluating') {
    return 'An evaluation of this session runs: wait for its answer, or cancel it in the Processes view.';
  }
  if (tag === 'disconnected' || tag === 'unauthorized') {
    return `The evaluation's answer did not reach this page: ${error.message || 'the connection to the image closed'}.`;
  }
  return error ? error.message || String(error) : 'the evaluation failed';
}

class MtWorkspace extends HTMLElement {
  #textarea = null;
  #status = null;
  #warnings = null;
  #stack = null;
  #buttons = [];
  #unsubscribe = [];

  connectedCallback() {
    if (this.#textarea === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.evaluating', (on) => this.#setBusy(on)),
      client.events.on('eval.completed', () => this.#showResumed(client.takeOutcome())),
      client.events.on('session.attached', (session) => this.#onAttached(session)),
    );
    this.#setBusy(client.evaluating);
    // The modules load beside the WebSocket: the session may have attached before this element.
    if (client.session !== null) {
      this.#onAttached(client.session);
    }
    this.#showResumed(client.takeOutcome());
    window.addEventListener('pagehide', this.#remember);
  }

  #onAttached(session) {
    if (session && session.resumed && session.evaluating) {
      this.#setStatus('Evaluating: the evaluation started before this page connected runs on; its answer shows here.', 'busy');
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    window.removeEventListener('pagehide', this.#remember);
  }

  /** Whether the workspace is busy: an evaluation of its session runs. */
  get busy() {
    return this.dataset.busy === 'true';
  }

  /** The selected text, or the current line when nothing is selected. */
  selection() {
    const { value, selectionStart, selectionEnd } = this.#textarea;
    if (selectionStart !== selectionEnd) {
      return { text: value.slice(selectionStart, selectionEnd), start: selectionStart, end: selectionEnd };
    }
    const start = value.lastIndexOf('\n', selectionStart - 1) + 1;
    const nextBreak = value.indexOf('\n', selectionStart);
    const end = nextBreak === -1 ? value.length : nextBreak;
    return { text: value.slice(start, end), start, end };
  }

  async doIt() {
    const selection = this.selection();
    if (!selection.text.trim() || this.busy) {
      return;
    }
    const result = await this.#evaluate(selection.text, 'do');
    if (result) {
      this.#setStatus(result.printString, 'result');
    }
  }

  async printIt() {
    const selection = this.selection();
    if (!selection.text.trim() || this.busy) {
      return;
    }
    const result = await this.#evaluate(selection.text, 'print');
    if (!result) {
      return;
    }
    const insertion = ` ${result.printString}`;
    const textarea = this.#textarea;
    const value = textarea.value;
    textarea.value = value.slice(0, selection.end) + insertion + value.slice(selection.end);
    textarea.setSelectionRange(selection.end, selection.end + insertion.length);
    textarea.focus();
    this.#remember();
  }

  /**
   * Inspect it: evaluates the selection and opens the result in the Inspector — the `mt-inspect`
   * event with the result's handle, then the Inspector view; a result without state (an
   * immediate) has no handle and stays in the status line.
   */
  async inspectIt() {
    const selection = this.selection();
    if (!selection.text.trim() || this.busy) {
      return;
    }
    const result = await this.#evaluate(selection.text, 'inspect');
    if (result) {
      this.#openInInspector(result);
    }
  }

  #openInInspector(result) {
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

  async #evaluate(source, purpose) {
    this.#setStatus('Evaluating', 'busy');
    this.#setWarnings([]);
    this.#setStack([]);
    try {
      const result = await client.request('eval.evaluate', { source, purpose });
      this.#setStatus('', 'idle');
      this.#setWarnings(result && Array.isArray(result.warnings) ? result.warnings : []);
      return result && typeof result.printString === 'string' ? result : { printString: String(result) };
    } catch (error) {
      this.#showProblem(error);
      return null;
    }
  }

  #showProblem(error) {
    this.#setStatus(evaluationProblem(error), 'error');
    this.#setWarnings(Array.isArray(error && error.warnings) ? error.warnings : []);
    this.#setStack(error && error.details && Array.isArray(error.details.stack) ? error.details.stack : []);
  }

  /** The outcome of an evaluation an earlier page of this tab started (eval.completed after a reload). */
  #showResumed(data) {
    if (data === null) {
      return;
    }
    if (data.error) {
      const error = data.error;
      this.#showProblem({ tag: error.tag, message: error.text, warnings: error.warnings, details: error });
      return;
    }
    const result = data.result && typeof data.result.printString === 'string' ? data.result : { printString: String(data.result) };
    this.#setWarnings(Array.isArray(result.warnings) ? result.warnings : []);
    this.#setStack([]);
    if (data.purpose === 'inspect') {
      this.#openInInspector(result);
      return;
    }
    this.#setStatus(`${result.printString} — the answer of the evaluation started before this page connected`, 'result');
  }

  #setBusy(on) {
    if (this.#textarea === null) {
      return;
    }
    this.dataset.busy = String(on === true);
    this.setAttribute('aria-busy', String(on === true));
    this.#textarea.readOnly = on === true;
    for (const button of this.#buttons) {
      button.disabled = on === true;
    }
    if (on === true && this.#status.dataset.kind !== 'busy') {
      this.#setStatus('Evaluating', 'busy');
    }
  }

  /** The frames of the last failed evaluation's logical stack, as the list shows them. */
  get stack() {
    return [...this.#stack.children].map((item) => item.textContent);
  }

  #setStack(frames) {
    this.#stack.replaceChildren(...frames.map((frame) => {
      const item = document.createElement('li');
      const where = `${frame.className ?? '?'}>>${frame.selector ?? '?'}`;
      item.textContent = frame.isBlock === true ? `[] in ${where}` : where;
      item.dataset.block = String(frame.isBlock === true);
      return item;
    }));
    this.#stack.hidden = frames.length === 0;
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

  /** Keeps the text and its selection in the tab's sessionStorage. */
  #remember = () => {
    if (this.#textarea === null) {
      return;
    }
    try {
      const { value, selectionStart, selectionEnd } = this.#textarea;
      sessionStorage.setItem(TEXT_KEY, JSON.stringify({ text: value, start: selectionStart, end: selectionEnd }));
    } catch {
      // Storage unavailable: the text lives for this page only.
    }
  };

  #onKeyDown(event) {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
      return;
    }
    const key = event.key.toLowerCase();
    if (key === 'd') {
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

  #build() {
    this.classList.add('mt-tool');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    this.#buttons = [
      this.#button('Do it', 'Evaluate the selection or the current line (Ctrl/Cmd-D)', () => this.doIt()),
      this.#button('Print it', 'Evaluate and insert the result (Ctrl/Cmd-P)', () => this.printIt()),
      this.#button('Inspect it', 'Evaluate and open the result in the Inspector (Ctrl/Cmd-I)', () => this.inspectIt()),
    ];
    bar.append(...this.#buttons);

    this.#textarea = document.createElement('textarea');
    this.#textarea.className = 'mt-workspace-text';
    this.#textarea.rows = 12;
    this.#textarea.spellcheck = false;
    this.#textarea.placeholder = 'Smalltalk expressions, for example:  3 + 4';
    this.#textarea.setAttribute('aria-label', 'Workspace text');
    this.#textarea.addEventListener('keydown', (event) => this.#onKeyDown(event));
    this.#textarea.addEventListener('input', this.#remember);
    const saved = rememberedText();
    if (saved !== null) {
      this.#textarea.value = saved.text;
      const start = Number.isInteger(saved.start) ? Math.min(saved.start, saved.text.length) : saved.text.length;
      const end = Number.isInteger(saved.end) ? Math.min(Math.max(saved.end, start), saved.text.length) : start;
      this.#textarea.setSelectionRange(start, end);
    }

    this.#status = document.createElement('div');
    this.#status.className = 'mt-workspace-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.#warnings = document.createElement('ul');
    this.#warnings.className = 'mt-workspace-warnings';
    this.#warnings.setAttribute('aria-label', 'Compiler warnings');
    this.#warnings.hidden = true;

    this.#stack = document.createElement('ol');
    this.#stack.className = 'mt-workspace-stack';
    this.#stack.setAttribute('aria-label', 'Logical stack of the failed evaluation, innermost first');
    this.#stack.title = 'The logical stack at the signal (§31): the class of each activation\'s receiver and its method\'s selector, innermost first — no values';
    this.#stack.hidden = true;

    this.append(bar, this.#textarea, this.#status, this.#stack, this.#warnings);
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
}

customElements.define('mt-workspace', MtWorkspace);
