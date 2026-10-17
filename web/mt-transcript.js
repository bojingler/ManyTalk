// <mt-transcript>: shows the image's Transcript output pushed as 'transcript.output' events
// ({ "text": "..." }), auto-scrolls while the view is at the bottom, and can be cleared.
// Light DOM only: the page's strict Content-Security-Policy forbids inline <style> elements,
// so styling lives in style.css under the .mt-transcript-* classes.

import { client } from './app.js';

const MAX_CHARACTERS = 200_000;

class MtTranscript extends HTMLElement {
  #output = null;
  #unsubscribe = [];

  connectedCallback() {
    if (this.#output === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('transcript.output', (data) => {
        if (data && typeof data.text === 'string') {
          this.append(data.text);
        }
      }),
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          this.#subscribe();
        }
      }),
    );
    if (client.isConnected) {
      this.#subscribe();
    }
  }

  disconnectedCallback() {
    for (const unsubscribe of this.#unsubscribe) {
      unsubscribe();
    }
    this.#unsubscribe = [];
  }

  /** Appends text, keeping the view pinned to the bottom unless the reader scrolled up. */
  append(text) {
    if (!text) {
      return;
    }
    const output = this.#output;
    const atBottom = output.scrollHeight - output.scrollTop - output.clientHeight < 8;
    let content = output.textContent + text;
    if (content.length > MAX_CHARACTERS) {
      content = content.slice(content.length - MAX_CHARACTERS);
    }
    output.textContent = content;
    if (atBottom) {
      output.scrollTop = output.scrollHeight;
    }
  }

  clear() {
    this.#output.textContent = '';
  }

  #subscribe() {
    client.request('transcript.subscribe').catch((error) => {
      this.append(`[transcript.subscribe failed: ${error.message}]\n`);
    });
  }

  #build() {
    this.classList.add('mt-tool');
    const bar = document.createElement('div');
    bar.className = 'mt-toolbar';
    const clearButton = document.createElement('button');
    clearButton.type = 'button';
    clearButton.className = 'mt-button';
    clearButton.textContent = 'Clear';
    clearButton.title = 'Clear the transcript view (the image keeps nothing)';
    clearButton.addEventListener('click', () => this.clear());
    bar.append(clearButton);

    this.#output = document.createElement('pre');
    this.#output.className = 'mt-transcript-output';
    this.#output.setAttribute('aria-live', 'polite');
    this.#output.tabIndex = 0;
    this.append(bar, this.#output);
  }
}

customElements.define('mt-transcript', MtTranscript);
