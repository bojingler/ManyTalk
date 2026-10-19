// <mt-workspace>: a textarea whose selection (or current line) is evaluated by the image.
// "Do it" (Ctrl/Cmd-D) shows the result's printString in the status line; "Print it"
// (Ctrl/Cmd-P) inserts it after the selection, selected, as Smalltalk workspaces do.
// Request: eval.evaluate { "source": "..." } → { "printString": "...", "className": "..." }.
// Both the result and an evaluationFailed error may carry "warnings": the compiler's
// boundary-capture warnings (a block sent to future, fork:, parallelCollect: ... that captures a
// var cell without a snapshot or a process-owned self), shown below the status line.

import { client } from './app.js';

class MtWorkspace extends HTMLElement {
  #textarea = null;
  #status = null;
  #warnings = null;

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

  async #evaluate(source) {
    this.#setStatus('Evaluating', 'busy');
    this.#setWarnings([]);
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
    }
  }

  #build() {
    this.classList.add('mt-tool');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    bar.append(
      this.#button('Do it', 'Evaluate the selection or the current line (Ctrl/Cmd-D)', () => this.doIt()),
      this.#button('Print it', 'Evaluate and insert the result (Ctrl/Cmd-P)', () => this.printIt()),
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

    this.append(bar, this.#textarea, this.#status, this.#warnings);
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
