// <mt-workspace>: a textarea whose selection (or current line) is evaluated by the image.
// "Do it" (Ctrl/Cmd-D) shows the result's printString in the status line; "Print it"
// (Ctrl/Cmd-P) inserts it after the selection, selected, as Smalltalk workspaces do; "Inspect it"
// (Ctrl/Cmd-I; ADR-021 D.3, D.4) opens the result in the Inspector view.
// Request: eval.evaluate { "source": "..." } → { "printString": "...", "className": "...",
// "object": n }, object the handle of a result with state among the session's inspected objects
// (none for a SmallInteger, a Character, nil, true or false). Inspect it dispatches an `mt-inspect`
// event on the document with { ref, printString, className }, which <mt-inspector> opens, and
// selects the Inspector view. Both the result and an evaluationFailed error may carry "warnings":
// the compiler's boundary-capture warnings (a block sent to future, fork:, parallelCollect: ...
// that captures a var cell without a snapshot or a process-owned self), shown below the status line.
// The error-report viewer (ADR-021 D.5; slice WS-E8.4): an evaluationFailed error carries
// "stack", the logical stack at the signal — [{ className, selector, isBlock }], innermost first —,
// listed under the status line as ClassName>>selector, a block's frame as [] in ClassName>>selector;
// class and selector only, no values. An evaluation whose connection closes — its task cancelled
// from another tab's Processes view (server.cancelConnection), or the server stopped — ends with
// the closing, and the page reconnects.

import { client, selectView } from './app.js';

class MtWorkspace extends HTMLElement {
  #textarea = null;
  #status = null;
  #warnings = null;
  #stack = null;

  connectedCallback() {
    if (this.#textarea === null) {
      this.#build();
    }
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
    if (!selection.text.trim()) {
      return;
    }
    const result = await this.#evaluate(selection.text);
    if (result) {
      this.#setStatus(result.printString, 'result');
    }
  }

  async printIt() {
    const selection = this.selection();
    if (!selection.text.trim()) {
      return;
    }
    const result = await this.#evaluate(selection.text);
    if (!result) {
      return;
    }
    const insertion = ` ${result.printString}`;
    const textarea = this.#textarea;
    const value = textarea.value;
    textarea.value = value.slice(0, selection.end) + insertion + value.slice(selection.end);
    textarea.setSelectionRange(selection.end, selection.end + insertion.length);
    textarea.focus();
  }

  /**
   * Inspect it: evaluates the selection and opens the result in the Inspector — the `mt-inspect`
   * event with the result's handle, then the Inspector view; a result without state (an
   * immediate) has no handle and stays in the status line.
   */
  async inspectIt() {
    const selection = this.selection();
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

  async #evaluate(source) {
    this.#setStatus('Evaluating', 'busy');
    this.#setWarnings([]);
    this.#setStack([]);
    try {
      const result = await client.request('eval.evaluate', { source });
      this.#setStatus('', 'idle');
      this.#setWarnings(result && Array.isArray(result.warnings) ? result.warnings : []);
      return result && typeof result.printString === 'string' ? result : { printString: String(result) };
    } catch (error) {
      const closed = error && error.tag === 'disconnected';
      this.#setStatus(closed
        ? 'The evaluation ended: its connection closed — cancelled from another tab\'s Processes view, or the server stopped. Reconnecting.'
        : error.message || String(error), 'error');
      this.#setWarnings(Array.isArray(error.warnings) ? error.warnings : []);
      this.#setStack(error && error.details && Array.isArray(error.details.stack) ? error.details.stack : []);
      return null;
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
    bar.append(
      this.#button('Do it', 'Evaluate the selection or the current line (Ctrl/Cmd-D)', () => this.doIt()),
      this.#button('Print it', 'Evaluate and insert the result (Ctrl/Cmd-P)', () => this.printIt()),
      this.#button('Inspect it', 'Evaluate and open the result in the Inspector (Ctrl/Cmd-I)', () => this.inspectIt()),
    );

    this.#textarea = document.createElement('textarea');
    this.#textarea.className = 'mt-workspace-text';
    this.#textarea.rows = 12;
    this.#textarea.spellcheck = false;
    this.#textarea.placeholder = 'Smalltalk expressions, for example:  3 + 4';
    this.#textarea.setAttribute('aria-label', 'Workspace text');
    this.#textarea.addEventListener('keydown', (event) => this.#onKeyDown(event));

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
