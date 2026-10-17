// <mt-browser>: a view-only system browser over the image's logical reflection (§28.1):
// four lists (packages, classes, protocols with an instance/class side switch, selectors) and a
// read-only source pane that shows the class definition and comment while no selector is
// selected and the method source (with its category, primitive and pragmas) once one is.
// Everything is loaded lazily through the code.* operations (docs/web-tools.md):
//   code.packages  {}                         → [{ name, classes }]
//   code.classes   { package }                → [{ name, superclass, kind, category }]
//   code.class     { name }                   → { definition, comment, ... }
//   code.protocols { class, side }            → [{ name, selectors }]
//   code.source    { class, side, selector }  → { source, category, primitive, pragmas }
// Request errors are shown in the source pane; the lists reload when the connection
// (re)connects. Editing is not offered: nothing here compiles or installs code (milestone M7).
//
// Light DOM only (the strict Content-Security-Policy forbids inline styles): the classes live
// in style.css under .mt-browser-* and .mt-list*. No method of this class carries a DOM method
// name (append, remove, focus, click, ...): a method named append would shadow Element.append,
// which #build relies on, and the element would render nothing (see mt-transcript.js).

import { client } from './app.js';

const LISTS = ['packages', 'classes', 'protocols', 'selectors'];
const SIDES = ['instance', 'class'];

class MtBrowser extends HTMLElement {
  #lists = {};
  #sideButtons = [];
  #heading = null;
  #text = null;
  #status = null;
  #unsubscribe = [];
  #generation = 0;
  #selection = { package: null, klass: null, side: 'instance', protocol: null, selector: null };
  #classInfo = null;

  connectedCallback() {
    if (this.#text === null) {
      this.#build();
    }
    this.#unsubscribe.push(
      client.events.on('client.state', (state) => {
        if (state === 'connected') {
          this.refresh();
        }
      }),
    );
    if (client.isConnected) {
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
  }

  /** Selects a package and loads its classes; `restore` re-applies a deeper selection. */
  async selectPackage(name, restore = null) {
    this.#selection = { package: name, klass: null, side: this.#selection.side, protocol: null, selector: null };
    this.#classInfo = null;
    this.#markSelected('packages', name);
    this.#fillList('classes', [], null);
    this.#fillList('protocols', [], null);
    this.#fillList('selectors', [], null);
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
  }

  /** Selects a selector and shows the method source. */
  async selectSelector(selector) {
    const { klass, side } = this.#selection;
    if (klass === null) {
      return;
    }
    this.#selection = { ...this.#selection, selector };
    this.#markSelected('selectors', selector);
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

  // -------------------------------------------------------------------------------------------

  #fillProtocols(protocols) {
    this.#fillList('protocols', protocols.map((entry) => ({
      value: entry.name,
      label: entry.name,
      detail: String(entry.selectors.length),
      data: { selectors: JSON.stringify(entry.selectors) },
    })), null);
  }

  #showClass(info) {
    const side = this.#selection.side === 'class' ? ' class' : '';
    const parts = [info.package, info.kind];
    if (info.kind === 'value' && info.domain) {
      parts.push(`domain ${info.domain}`);
    }
    this.#heading.textContent = `${info.name}${side}  ·  ${parts.filter(Boolean).join('  ·  ')}`;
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
    this.#text.textContent = lines.join('\n');
    this.#text.dataset.kind = 'class';
  }

  #showMethod(klass, side, selector, method) {
    const head = `${klass}${side === 'class' ? ' class' : ''} >> ${selector}`;
    const parts = [method.category ?? 'as yet unclassified'];
    if (method.primitive) {
      parts.push(`primitive ${method.primitive}`);
    }
    for (const pragma of method.pragmas ?? []) {
      parts.push(formatPragma(pragma));
    }
    this.#heading.textContent = `${head}  ·  ${parts.join('  ·  ')}`;
    this.#text.textContent = typeof method.source === 'string'
      ? method.source
      : '(this image was built without sources: manytalk build --no-sources)';
    this.#text.dataset.kind = 'method';
  }

  #showText(text, heading) {
    this.#heading.textContent = heading;
    this.#text.textContent = text;
    this.#text.dataset.kind = 'info';
  }

  #showError(error) {
    const message = error && error.message ? error.message : String(error);
    const tag = error && error.tag ? ` [${error.tag}]` : '';
    this.#setStatus(`${message}${tag}`, 'error');
    this.#heading.textContent = 'Request failed';
    this.#text.textContent = `${message}${tag}`;
    this.#text.dataset.kind = 'error';
  }

  #setStatus(text, kind) {
    this.#status.textContent = text;
    this.#status.dataset.kind = kind;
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
      const selected = item.dataset.value === value;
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
    source.append(this.#heading, this.#text);

    this.#status = document.createElement('div');
    this.#status.className = 'mt-browser-status';
    this.#status.setAttribute('role', 'status');
    this.#status.dataset.kind = 'idle';

    this.append(lists, source, this.#status);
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
