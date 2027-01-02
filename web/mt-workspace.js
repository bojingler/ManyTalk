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
// class and selector only, no values. Where the frame has "source", { line, text, from, to }, the line of
// its method's source stands below it, the expression marked that it evaluates (§28.1).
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
// An evaluation that waits at its error (the administrator's decisions D243 and D267; ADR-035's notes
// on it): with the box "Wait at errors", off by default and kept with the text, an evaluation asks with
// waitAtError. At an error that leaves a choice the workspace then shows the error as ever and under it
// what there is to choose: the restarts on offer, a value where the error is resumable, the message sent
// again, giving up; and the time left. The choice goes out as eval.choose (client.choose), and Do it,
// Print it and Inspect it do with the evaluation's end what they always do, however often it has waited.
// While it waits nothing else can be evaluated in the session: whoever tries is told so and led here.
// The editor keeps a fixed height from the first wait until the next evaluation or edit, so that what
// comes and goes below it moves nothing above. And no key that was meant for something else changes the
// text or the evaluation: a wait's end puts the focus on the status line and never into the editor, whose
// selection it reduces to its end, and after a field Tab leads to the button that sends its value.

import { client, selectedView, selectView, timeLeft } from './app.js';
import { inspectedObject } from './mt-inspector.js';

const TEXT_KEY = 'manytalk.workspace';
// A line that holds comments and nothing else. A quote inside a comment is written twice, and so reads here
// as the end of one and the beginning of the next.
const COMMENT_LINE = /^\s*(?:"[^"]*"\s*)+$/;
// After a choice the panel stands still this long: the next wait, a refusal or the result mostly comes
// sooner and takes its place without a flicker.
const GOING_ON_MS = 300;
const WAIT_LEAD = 'The evaluation waits at this error. Choose how it goes on:';
const ENTRY_REFUSED = 'Not taken. Type a number, such as 42, or a text in single quotes, such as \'a text\'. Nothing is evaluated here.';
const OBJECT_REFUSED = 'Not taken. This session no longer holds that object: it keeps the 64 that it gave the page last.';
// How a wait ended that nobody chose for; what has a sentence of its own in the status line is not here.
const WAIT_ENDS = {
  time: 'Nobody chose in time, so the evaluation gave up.',
  away: 'Nobody chose while this page was away, so the evaluation gave up.',
};

/** The workspace's text, its selection and its box kept for this tab, or null. */
function rememberedText() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(TEXT_KEY) || 'null');
    return saved && typeof saved.text === 'string' ? saved : null;
  } catch {
    return null;
  }
}

/**
 * Whether a line of comments belongs to the code above it: as the answer of an example, "=> 70", or as the
 * last line of its paragraph, but not as the comment of a method, which stands indented below the header.
 */
function belongsAbove(line, previous, next) {
  return /^\s*"=>/.test(line) || (next.trim() === '' && !(/^\s/.test(line) && /^\S/.test(previous)));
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
  if (tag === 'restarted') {
    return 'The evaluation ended with its server: ManyTalk was started again.';
  }
  if (tag === 'evaluationWaiting') {
    return 'Not run: an evaluation waits at its error. Choose first how it goes on.';
  }
  if (tag === 'evaluating') {
    return 'An evaluation of this session runs: wait for its answer, or cancel it in the Processes view.';
  }
  if (tag === 'disconnected' || tag === 'unauthorized') {
    return `The evaluation's answer did not reach this page: ${error.message || 'the connection to the image closed'}.`;
  }
  return error ? error.message || String(error) : 'the evaluation failed';
}

/** A text of the image's as a sentence of its own. */
function sentence(text) {
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}${/[.!?]$/.test(text) ? '' : '.'}`;
}

class MtWorkspace extends HTMLElement {
  #textarea = null;
  #status = null;
  #warnings = null;
  #stack = null;
  #waitBox = null;
  #waitLead = null;
  #waitChoices = null;
  #waitTime = null;
  #shownWait = null;
  #rowCount = 0;
  #waitTimeNote = null;
  #goingOn = 0;
  #printAt = null;
  #returnFocus = false;
  #focusDue = false;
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
      client.events.on('client.waiting', (wait) => this.#onWaiting(wait)),
      client.events.on('client.waitTick', (wait) => this.#showTime(wait)),
      client.events.on('client.waitEnded', (reason) => this.#onWaitEnded(reason)),
      client.events.on('client.state', () => this.#onConnection()),
    );
    document.addEventListener('mt-wait', this.#leadToWait);
    this.#setBusy(client.evaluating);
    // The modules load beside the WebSocket: the session may have attached before this element.
    if (client.session !== null) {
      this.#onAttached(client.session);
    }
    if (client.waiting !== null) {
      this.#onWaiting(client.waiting);
    }
    this.#showResumed(client.takeOutcome());
    window.addEventListener('pagehide', this.#remember);
  }

  #onAttached(session) {
    if (session && session.resumed && session.evaluating && client.waiting === null) {
      this.#setStatus('Evaluating: the evaluation started before this page connected runs on; its answer shows here.', 'busy');
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
    document.removeEventListener('mt-wait', this.#leadToWait);
    window.removeEventListener('pagehide', this.#remember);
  }

  /** Whether the workspace is busy: an evaluation of its session runs. */
  get busy() {
    return this.dataset.busy === 'true';
  }

  /**
   * The selected text, or the current line when nothing is selected; with a line of comments that belongs to
   * the code above it, that code too, and null for one that doesn't: nobody has pointed at any code.
   */
  selection() {
    const { value, selectionStart, selectionEnd } = this.#textarea;
    if (selectionStart !== selectionEnd) {
      return { text: value.slice(selectionStart, selectionEnd), start: selectionStart, end: selectionEnd };
    }
    let start = value.lastIndexOf('\n', selectionStart - 1) + 1;
    const nextBreak = value.indexOf('\n', selectionStart);
    const end = nextBreak === -1 ? value.length : nextBreak;
    const line = value.slice(start, end);
    if (COMMENT_LINE.test(line)) {
      const before = value.slice(0, start).split('\n');
      before.pop();
      if (!belongsAbove(line, before.at(-1) ?? '', value.slice(end + 1).split('\n', 1)[0])) {
        return null;
      }
      while (before.length > 0 && before[before.length - 1].trim() !== '') {
        start -= before.pop().length + 1;
      }
    }
    return { text: value.slice(start, end), start, end };
  }

  /** The selection to evaluate, or null where nothing is to be: a wait, a comment and nothing else, and an empty line. */
  #toEvaluate() {
    if (this.#refusedWhileWaiting() || this.busy) {
      return null;
    }
    const selection = this.selection();
    if (selection === null) {
      this.#setStatus('Nothing was evaluated: this line is only a comment. Select what to evaluate.', 'error');
      return null;
    }
    return selection.text.trim() ? selection : null;
  }

  async doIt() {
    const selection = this.#toEvaluate();
    if (selection === null) {
      return;
    }
    const result = await this.#evaluate(selection.text, 'do');
    if (result) {
      this.#setStatus(result.printString, 'result');
      this.#focusEnd();
    }
  }

  async printIt() {
    const selection = this.#toEvaluate();
    if (selection === null) {
      return;
    }
    const result = await this.#evaluate(selection.text, 'print', selection.end);
    if (!result) {
      return;
    }
    if (this.#shownWait === null) {
      this.#insertPrint(result.printString, selection.end);
      this.#textarea.focus();
      return;
    }
    this.#printAfterWait(result.printString, selection.end);
  }

  /** Print it's result where nobody is in the editor: not selected there, and told in the status line. */
  #printAfterWait(printString, at) {
    this.#insertPrint(printString, at);
    this.#collapseSelection();
    this.#setStatus(`${printString} — printed in the text`, 'result');
    this.#focusEnd();
  }

  /** The caret at the end of what is selected: a key that comes into the editor replaces nothing. */
  #collapseSelection() {
    const end = this.#textarea.selectionEnd;
    this.#textarea.setSelectionRange(end, end);
    this.#remember();
  }

  /** Print it's result after the evaluated text, selected. */
  #insertPrint(printString, at) {
    const insertion = ` ${printString}`;
    const textarea = this.#textarea;
    const value = textarea.value;
    textarea.value = value.slice(0, at) + insertion + value.slice(at);
    textarea.setSelectionRange(at, at + insertion.length);
    this.#printAt = null;
    this.#remember();
  }

  /**
   * Inspect it: evaluates the selection and opens the result in the Inspector — the `mt-inspect`
   * event with the result's handle, then the Inspector view; a result without state (an
   * immediate) has no handle and stays in the status line.
   */
  async inspectIt() {
    const selection = this.#toEvaluate();
    if (selection === null) {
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
      this.#focusEnd();
      return;
    }
    this.#setStatus(`${result.printString} — opened in the Inspector`, 'result');
    document.dispatchEvent(new CustomEvent('mt-inspect', {
      detail: { ref: result.object, printString: result.printString, className: result.className },
    }));
    // After a wait somebody may be typing in another view by now, which must not go from under them.
    if (this.#shownWait === null || selectedView() === 'workspace') {
      selectView('inspector');
    }
    this.#focusEnd();
  }

  /** `printAt`: where Print it's result goes, which a reloaded page has to know as well. */
  async #evaluate(source, purpose, printAt = null) {
    this.#setStatus('Evaluating', 'busy');
    this.#setWarnings([]);
    this.#setStack([]);
    this.#setLead('');
    const args = { source, purpose };
    this.#printAt = null;
    if (this.#waitBox.checked) {
      args.waitAtError = true;
      this.#printAt = printAt;
      this.#remember();
    }
    this.#shownWait = null;
    this.#focusDue = false;
    try {
      const result = await client.request('eval.evaluate', args);
      this.#setStatus('', 'idle');
      this.#setWarnings(result && Array.isArray(result.warnings) ? result.warnings : []);
      return result && typeof result.printString === 'string' ? result : { printString: String(result) };
    } catch (error) {
      this.#showProblem(error);
      return null;
    } finally {
      if (this.#shownWait === null) {
        this.#keepRoom(false);
      }
    }
  }

  #showProblem(error) {
    this.#setStatus(evaluationProblem(error), 'error');
    this.#setWarnings(Array.isArray(error && error.warnings) ? error.warnings : []);
    this.#setStack(error && error.details && Array.isArray(error.details.stack) ? error.details.stack : []);
    if (error && error.details && typeof error.details.note === 'string') {
      this.#setLead(sentence(error.details.note));
    }
    this.#focusEnd();
  }

  /** The outcome of an evaluation an earlier page of this tab started (eval.completed after a reload). */
  #showResumed(data) {
    if (data === null) {
      return;
    }
    if (data.error) {
      const error = data.error;
      if (data.waitEnded) {
        this.#onWaitEnded(data.waitEnded);
      }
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
    if (data.purpose === 'print' && this.#printAt !== null) {
      this.#printAfterWait(result.printString, this.#printAt);
      return;
    }
    this.#setStatus(`${result.printString} — the answer of the evaluation started before this page connected`, 'result');
    this.#focusEnd();
  }

  #setBusy(on) {
    if (this.#textarea === null) {
      return;
    }
    const waiting = client.waiting;
    const busy = on === true && waiting?.choosing !== false;
    this.dataset.busy = String(busy);
    this.setAttribute('aria-busy', String(busy));
    this.#textarea.readOnly = on === true;
    this.#waitBox.disabled = on === true;
    for (const button of this.#buttons) {
      button.disabled = busy;
      // Pressed while the evaluation waits, it says why nothing runs (#refusedWhileWaiting).
      if (on === true && !busy) {
        button.setAttribute('aria-disabled', 'true');
      } else {
        button.removeAttribute('aria-disabled');
      }
    }
    if (busy && waiting === null && this.#status.dataset.kind !== 'busy') {
      this.#setStatus('Evaluating', 'busy');
    }
  }

  // ---- an evaluation that waits at its error ----------------------------------------------------

  /** The wait begins, a choice for it is on its way or has been refused, or, with null, it is over. */
  #onWaiting(wait) {
    clearTimeout(this.#goingOn);
    this.#setBusy(client.evaluating);
    if (wait === null) {
      const active = document.activeElement;
      // Where the keys went until now: a control that goes, one that went as the choice was made, or the
      // editor, which was closed to them.
      this.#focusDue = this.#waitChoices.contains(active) || active === this.#waitLead || active === this.#textarea
        || (this.#returnFocus && active === document.body);
      this.#returnFocus = false;
      this.#waitChoices.replaceChildren();
      this.#waitChoices.hidden = true;
      this.#setLead('');
      this.#setStack([]);
      this.#collapseSelection();
      return;
    }
    this.#waitChoices.disabled = wait.choosing || !client.isConnected;
    if (wait.choosing) {
      this.#goingOn = setTimeout(() => {
        this.#waitChoices.hidden = true;
        this.#setLead('');
        this.#setStack([]);
        this.#setStatus('Evaluating', 'busy');
        if (this.#returnFocus && document.activeElement === document.body) {
          this.#focusStatus();
        }
      }, GOING_ON_MS);
      return;
    }
    if (this.#shownWait !== wait.number || this.#waitChoices.childElementCount === 0) {
      this.#shownWait = wait.number;
      this.#waitChoices.replaceChildren(...this.#choicesOf(wait));
    }
    this.#keepRoom(true);
    this.#setStatus(wait.text, 'error');
    this.#setStack(Array.isArray(wait.stack) ? wait.stack : []);
    this.#setWarnings([]);
    this.#waitChoices.hidden = false;
    this.#setLead(WAIT_LEAD);
    this.#waitTimeNote.hidden = false;
    this.#showTime(wait);
    if (this.#returnFocus || this.#focusDue) {
      this.#returnFocus = false;
      this.#focusDue = false;
      this.#waitLead.focus();
    }
  }

  #onWaitEnded(reason) {
    this.#setLead(WAIT_ENDS[reason] ?? '');
    if (reason === 'sessionEnded' || reason === 'takenOver' || reason === 'restarted') {
      this.#setStack([]);
      this.#setStatus(evaluationProblem({ tag: reason }), 'error');
      this.#focusEnd();
    }
  }

  /** The end of an evaluation that waited is shown: the focus goes there, if the wait's end took it from its place. */
  #focusEnd() {
    const active = document.activeElement;
    if (this.#focusDue && (active === document.body || active === this.#waitLead || active === this.#textarea)) {
      this.#focusStatus();
    }
    this.#focusDue = false;
  }

  /**
   * The focus on the status line. A screen reader reads what stands there then, with the sentence of a
   * wait's end, so that the change itself is not read out as well (#setStatus lets the next one be read).
   */
  #focusStatus() {
    this.#status.tabIndex = -1;
    this.#status.focus({ preventScroll: true });
    if (document.activeElement !== this.#status) {
      return;
    }
    this.#status.setAttribute('aria-live', 'off');
    this.#waitLead.setAttribute('aria-live', 'off');
    this.#status.setAttribute('aria-labelledby', this.#waitLead.textContent === '' ? this.#status.id : `${this.#status.id} ${this.#waitLead.id}`);
    // What an input method or a dictation commits goes to the selection, which stays in the editor.
    getSelection()?.removeAllRanges();
  }

  /**
   * While the connection is closed nothing can be chosen. The image waits for the page to come back, and
   * not for long, whatever time the wait had left: the client ends it then (client.waitEnded).
   */
  #onConnection() {
    if (client.waiting === null) {
      return;
    }
    this.#waitChoices.disabled = true;
    if (this.#waitTimeNote !== null) {
      this.#waitTimeNote.hidden = true;
    }
    this.#setLead(`Not connected to the image. It waits at most ${Math.ceil(client.graceMillis / 1000)} seconds for this page to come back; then the evaluation gives up.`);
  }

  #setLead(text) {
    if (this.#waitLead.textContent !== text) {
      this.#waitLead.textContent = text;
    }
  }

  #showTime(wait) {
    if (this.#waitTime !== null && !wait.choosing) {
      this.#waitTime.textContent = timeLeft(wait);
    }
  }

  /**
   * The editor as high as it stays while something waits below it (style.css); the text that was
   * evaluated is brought back into what is left of it.
   */
  #keepRoom(on) {
    if ((this.dataset.room === 'kept') === on) {
      return;
    }
    if (!on) {
      delete this.dataset.room;
      return;
    }
    this.dataset.room = 'kept';
    const textarea = this.#textarea;
    const line = textarea.value.slice(0, textarea.selectionStart).split('\n').length - 1;
    const top = line * parseFloat(getComputedStyle(textarea).lineHeight);
    if (top < textarea.scrollTop || top + 40 > textarea.scrollTop + textarea.clientHeight) {
      textarea.scrollTop = Math.max(0, top - 20);
    }
  }

  /** Do it, Print it or Inspect it while an evaluation waits: says why it doesn't run, and leads to the choices. */
  #refusedWhileWaiting() {
    if (client.waiting?.choosing !== false) {
      return false;
    }
    this.#setLead('Not run: this evaluation still waits at its error. Choose first how it goes on:');
    this.#leadToWait();
    return true;
  }

  /** The focus on the question or, once the evaluation has ended, on what is said of its end. */
  #leadToWait = () => {
    if (this.#waitLead.textContent === '') {
      this.#focusStatus();
      return;
    }
    this.#waitLead.focus({ preventScroll: true });
    this.#waitChoices.scrollIntoView({ block: 'nearest' });
  };

  /** What there is to choose, in the order in which it is offered. */
  #choicesOf(wait) {
    const rows = [];
    const named = new Set();
    const restarts = Array.isArray(wait.restarts) ? wait.restarts : [];
    for (const restart of restarts) {
      // A name stands for the innermost restart that has it.
      if (!named.has(restart.name)) {
        named.add(restart.name);
        rows.push(this.#restartRow(restart));
      }
    }
    const beyond = (wait.restartsOmitted ?? 0) + restarts.length - named.size;
    if (beyond > 0) {
      rows.push(this.#waitNote(beyond === 1 ? 'One more restart lies further out and can\'t be chosen here.' : `${beyond} more restarts lie further out and can't be chosen here.`));
    }
    if (wait.resumable) {
      rows.push(this.#valueRow());
      const object = inspectedObject();
      if (object !== null) {
        rows.push(this.#choiceRow('object', `Go on with the Inspector's object, ${object.name}`, 'The object that is open in the Inspector takes the place of what failed', () => ({ choice: 'value', handles: [object.ref] })));
      }
    }
    if (wait.sendAgain) {
      const again = this.#choiceRow('sendAgain', 'Send again', 'Send the message once more, to the same object', () => ({ choice: 'sendAgain' }));
      again.append(this.#waitNote('once you have written the missing method in the Browser'));
      rows.push(again);
    }
    const giveUp = this.#choiceRow('giveUp', 'Give up', 'End the evaluation with this error', () => ({ choice: 'giveUp' }));
    const time = this.#waitNote('It gives up by itself in ');
    time.title = 'The image\'s limit in seconds: Smalltalk at: #EvaluationWaitSeconds put: 1800 gives every later wait half an hour';
    this.#waitTime = document.createElement('span');
    this.#waitTime.className = 'mt-workspace-wait-time';
    time.append(this.#waitTime);
    this.#waitTimeNote = time;
    giveUp.append(time);
    rows.push(giveUp);
    if (wait.borrows > 0) {
      rows.push(this.#waitNote('While it waits, what it has lent to its parallel activities stays with them: anybody else who uses it gets the error AccessSuspended.'));
    }
    if (typeof wait.note === 'string') {
      rows.push(this.#waitNote(wait.note));
    }
    return rows;
  }

  #restartRow(restart) {
    const label = typeof restart.text === 'string' && restart.text.trim() ? restart.text : String(restart.name);
    const count = Number.isInteger(restart.parameterCount) ? restart.parameterCount : 0;
    const fields = [];
    const row = this.#choiceRow('restart', label, `The restart ${restart.name}, which the program offers`, () => {
      const choice = { choice: 'restart', restart: restart.name };
      if (count > 0) {
        choice.sources = fields.map((field) => field.value);
      }
      return choice;
    });
    row.dataset.restart = restart.name;
    for (let index = 1; index <= count; index += 1) {
      fields.push(this.#field(row, count === 1 ? `Argument of “${label}”` : `Argument ${index} of “${label}”`));
    }
    return row;
  }

  #valueRow() {
    const row = this.#choiceRow('value', 'Go on with this value', 'The value takes the place of what failed', () => ({ choice: 'value', sources: [field.value] }));
    const field = this.#field(row, 'The value to go on with');
    return row;
  }

  /** A row of the choices: a form whose button, and Enter in a field, makes the choice `choiceOf` answers. */
  #choiceRow(kind, label, title, choiceOf) {
    const row = document.createElement('form');
    row.className = 'mt-workspace-choice';
    row.dataset.choice = kind;
    row.noValidate = true;
    const button = this.#button(label, title, (event) => {
      // The second click of a double click may meet the next wait's choices in the same place.
      if (event.detail > 1) {
        event.preventDefault();
      }
    });
    button.type = 'submit';
    const refusal = document.createElement('p');
    refusal.className = 'mt-workspace-choice-refusal';
    this.#rowCount += 1;
    refusal.id = `mt-workspace-refusal-${this.#rowCount}`;
    refusal.setAttribute('role', 'alert');
    // A field comes before the button (#field): Tab leads from a value to what sends it, not past it to Give up.
    row.append(button, refusal);
    row.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#choose(row, choiceOf());
    });
    return row;
  }

  #field(row, label) {
    const field = document.createElement('input');
    field.type = 'text';
    field.className = 'mt-workspace-choice-field';
    field.placeholder = '42 or \'a text\'';
    field.autocomplete = 'off';
    field.spellcheck = false;
    field.setAttribute('autocapitalize', 'off');
    field.setAttribute('aria-label', `${label}: a number, or a text in single quotes`);
    field.setAttribute('aria-describedby', row.lastChild.id);
    row.insertBefore(field, row.querySelector('button'));
    return field;
  }

  #waitNote(text) {
    const note = document.createElement('span');
    note.className = 'mt-workspace-wait-note';
    note.textContent = text;
    return note;
  }

  async #choose(row, choice) {
    this.#returnFocus = this.#waitChoices.contains(document.activeElement);
    try {
      await client.choose(choice);
    } catch (error) {
      if (!row.isConnected) {
        return;
      }
      for (const each of this.#waitChoices.querySelectorAll('input')) {
        each.removeAttribute('aria-invalid');
      }
      for (const each of this.#waitChoices.querySelectorAll('.mt-workspace-choice-refusal')) {
        each.textContent = '';
      }
      const fields = [...row.querySelectorAll('input')];
      const refusal = row.querySelector('.mt-workspace-choice-refusal');
      if (error.tag === 'badRequest' && fields.length > 0) {
        // The image's text quotes the entry that it can't read, and names handles, which nobody sees here.
        const field = fields.find((each) => error.message.startsWith(`'${each.value.replaceAll("'", "''").slice(0, 80)}`)) ?? fields[0];
        field.setAttribute('aria-invalid', 'true');
        field.focus();
        field.select();
        refusal.textContent = ENTRY_REFUSED;
      } else {
        refusal.textContent = error.tag === 'badRequest' && choice.handles ? OBJECT_REFUSED : sentence(error.message || String(error));
        row.querySelector('button').focus();
      }
      refusal.scrollIntoView({ block: 'nearest' });
    }
  }

  /** The frames of the last failed evaluation's logical stack, as the list shows them. */
  get stack() {
    return [...this.#stack.children].map((item) => item.textContent);
  }

  /** The line of the source in which an activation is, its expression marked; null where the reply has none. */
  #placeOf(source) {
    const { line, text, from, to } = source ?? {};
    if (typeof text !== 'string' || !(from >= 1 && from <= to)) return null;
    // The server counts characters, and a letter outside the basic plane is two units here.
    const letters = [...text];
    const place = document.createElement('code');
    place.className = 'mt-workspace-place';
    const mark = document.createElement('mark');
    mark.textContent = letters.slice(from - 1, to).join('');
    place.append(`${line}: ${letters.slice(0, from - 1).join('')}`, mark, letters.slice(to).join(''));
    return place;
  }

  #setStack(frames) {
    this.#stack.replaceChildren(...frames.map((frame) => {
      const item = document.createElement('li');
      const where = `${frame.className ?? '?'}>>${frame.selector ?? '?'}`;
      item.textContent = frame.isBlock === true ? `[] in ${where}` : where;
      item.dataset.block = String(frame.isBlock === true);
      const place = this.#placeOf(frame.source);
      if (place) item.append(place);
      else if (frame.sourceLeftOut === true) item.append(' (no line: its source is long)');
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
    this.#status.dataset.kind = kind;
    if (this.#status.textContent !== text) {
      this.#status.removeAttribute('aria-labelledby');
      this.#status.removeAttribute('aria-live');
      this.#waitLead.removeAttribute('aria-live');
      this.#status.textContent = text;
    }
  }

  /** Keeps the text and its selection in the tab's sessionStorage. */
  #remember = () => {
    if (this.#textarea === null) {
      return;
    }
    try {
      const { value, selectionStart, selectionEnd } = this.#textarea;
      const kept = { text: value, start: selectionStart, end: selectionEnd };
      if (this.#waitBox.checked) {
        kept.waitAtErrors = true;
      }
      if (this.#printAt !== null) {
        kept.printAt = this.#printAt;
      }
      sessionStorage.setItem(TEXT_KEY, JSON.stringify(kept));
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
    // On the whole workspace: after a wait the focus is on the status line, and the keys are the same there.
    this.addEventListener('keydown', (event) => this.#onKeyDown(event));
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    this.#buttons = [
      this.#button('Do it', 'Evaluate the selection or the current line (Ctrl/Cmd-D)', () => this.doIt()),
      this.#button('Print it', 'Evaluate and insert the result (Ctrl/Cmd-P)', () => this.printIt()),
      this.#button('Inspect it', 'Evaluate and open the result in the Inspector (Ctrl/Cmd-I)', () => this.inspectIt()),
    ];
    const waitLabel = document.createElement('label');
    waitLabel.className = 'mt-workspace-waitbox';
    waitLabel.title = 'When an evaluation meets an error that leaves a choice, it waits there until you choose how it goes on.';
    this.#waitBox = document.createElement('input');
    this.#waitBox.type = 'checkbox';
    this.#waitBox.addEventListener('change', this.#remember);
    waitLabel.append(this.#waitBox, ' Wait at errors');
    bar.append(...this.#buttons, waitLabel);

    this.#textarea = document.createElement('textarea');
    this.#textarea.className = 'mt-workspace-text';
    this.#textarea.rows = 12;
    this.#textarea.spellcheck = false;
    this.#textarea.placeholder = 'Smalltalk expressions, for example:  3 + 4';
    this.#textarea.setAttribute('aria-label', 'Workspace text');
    this.#textarea.addEventListener('input', () => {
      this.#keepRoom(false);
      this.#printAt = null;
      this.#remember();
    });
    const saved = rememberedText();
    if (saved !== null) {
      this.#waitBox.checked = saved.waitAtErrors === true;
      this.#printAt = Number.isInteger(saved.printAt) && saved.printAt <= saved.text.length ? saved.printAt : null;
      this.#textarea.value = saved.text;
      const start = Number.isInteger(saved.start) ? Math.min(saved.start, saved.text.length) : saved.text.length;
      const end = Number.isInteger(saved.end) ? Math.min(Math.max(saved.end, start), saved.text.length) : start;
      this.#textarea.setSelectionRange(start, end);
    }

    this.#status = document.createElement('div');
    this.#status.className = 'mt-workspace-status';
    this.#status.id = 'mt-workspace-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.#warnings = document.createElement('ul');
    this.#warnings.className = 'mt-workspace-warnings';
    this.#warnings.setAttribute('aria-label', 'Compiler warnings');
    this.#warnings.hidden = true;

    this.#stack = document.createElement('ol');
    this.#stack.className = 'mt-workspace-stack';
    this.#stack.setAttribute('aria-label', 'Logical stack of the failed evaluation, innermost first');
    this.#stack.title = 'The logical stack at the signal: the class of each activation\'s receiver and its method\'s selector, innermost first — no values';
    this.#stack.hidden = true;

    this.#waitLead = document.createElement('p');
    this.#waitLead.className = 'mt-workspace-wait-lead';
    this.#waitLead.id = 'mt-workspace-wait-lead';
    this.#waitLead.setAttribute('role', 'status');
    this.#waitLead.tabIndex = -1;
    this.#waitChoices = document.createElement('fieldset');
    this.#waitChoices.className = 'mt-workspace-wait';
    this.#waitChoices.setAttribute('aria-labelledby', this.#waitLead.id);
    this.#waitChoices.hidden = true;

    this.append(bar, this.#textarea, this.#status, this.#stack, this.#warnings, this.#waitLead, this.#waitChoices);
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
