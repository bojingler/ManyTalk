# Web tools

The image is headless; its development tools are a web application the image itself serves
(mission statement, ADR-008). This guide covers what exists after milestone M1 — the view-only
**system browser**, the **workspace** and the **transcript** behind one main menu — how
`manytalk serve` starts them, the URL and token flow, the WebSocket protocol of `ToolSession`,
the security headers, the interim process model, how `--assets-dir` works, and how to add a
tool. `SECURITY.md` has the threat model.

## Starting the tools

```sh
target/release/manytalk serve                      # build/kernel.mtimage, port 8765
target/release/manytalk serve --port 0             # a free port
target/release/manytalk serve --assets-dir web/    # serve the page from the working copy
```

`serve` loads the image (building `build/kernel.mtimage` from `corpus/` when it is missing, as
`run` does), creates the server in the image (`WebTools serverOn:assetsDir:`), binds
`127.0.0.1` and prints exactly one line with the URL, then a hint:

```
serving http://127.0.0.1:8765/?token=3f2a9c0d6b8e4f1a7c5d2e9b0a6f4c3d
press Ctrl-C to stop
```

Open the URL in Safari or Chrome. The page shows the connection status and a main menu with
three items: **Browser** (selected when the page opens), **Workspace** and **Transcript**.
The Browser shows packages, classes, protocols and selectors of the live image with the class
definition or method source in a read-only pane; the Workspace view shows the workspace (type
`3 + 4`, press **Do it** or Ctrl/Cmd-D; **Print it** or Ctrl/Cmd-P inserts the result after
the selection) next to the transcript, which shows what the image writes to `Transcript`
(`Transcript show: 'hi'` evaluated in the workspace appears there); the Transcript view shows
the same transcript full width. Ctrl-C ends the process; the operating system closes the
listener with it, and the image file is untouched.

## The main menu

`<nav class="mt-menu" role="tablist">` in `index.html` selects one view at a time; `app.js`
implements it (`selectView`, `selectedView`). The selected item is remembered per browser tab in
`sessionStorage` (`manytalk.view`), so a reload comes back to the same view and a new tab opens
on the Browser. Keyboard: Tab reaches the selected item, Left/Right (or Up/Down), Home and End
move the selection and activate it, as a tablist does; the items are ordinary buttons, so Enter
and Space work too. There is exactly one `<mt-transcript>` element: the menu moves it into the
pane of the view that shows it (the Workspace view next to the workspace, the Transcript view
full width), so its contents survive switching views.

Standard output carries nothing but those two lines: transcript output goes to the browser, and
errors go to standard error. The token appears nowhere else (SECURITY.md).

## URL and token flow

1. The image generates the token at start: `SessionToken generate`, 16 bytes of
   operating-system entropy (`entropyBytes`, §30.4) as 32 lowercase hex digits. The CLI reads
   the server's `url` inside the server's own process and prints it once.
2. `GET /` and `GET /index.html` are served only with `?token=<token>`; without it, or with a
   wrong one, the answer is `403 Forbidden`. The static assets under `/web/` are public: the
   page references them without a token, and they are the same files as in the repository.
3. `app.js` takes the token from the page URL (the query stays in the address bar, so a reload
   works), keeps it in the tab's `sessionStorage` and opens the WebSocket to
   `ws://127.0.0.1:<port>/ws?token=<token>`. The server checks the token before anything else
   about the upgrade (`403` before `400`); after that the connection is authenticated for its
   lifetime. If the token is refused, the page shows a token field instead of connecting.
4. `SessionToken>>matches:` compares every character, so the time taken does not depend on
   where a wrong guess diverges; `printString` never shows the token.

Restarting `serve` rotates the token; an old URL then answers `403`.

## The tools

| Tool | Element | File | WebSocket operations | Classification |
|---|---|---|---|---|
| Browser (view-only) | `<mt-browser>` | `web/mt-browser.js` | `code.packages`, `code.classes`, `code.class`, `code.protocols`, `code.source` | logical reflection (§28.1), read-only: `Smalltalk allClasses`, `Behavior`/`ClassDescription` accessors, `CompiledMethod` protocol and source, value descriptors and escape schemas; nothing is compiled or installed |
| Transcript | `<mt-transcript>` | `web/mt-transcript.js` | `transcript.subscribe`, `transcript.unsubscribe`; receives `transcript.output` events | logical: program output through the public `Transcript` protocol (`addListener:`) |
| Workspace | `<mt-workspace>` | `web/mt-workspace.js` | `eval.evaluate` | logical reflection (§28.1): `Compiler evaluate:` in the server's process, with its authority and allocation domain |
| Main menu, connection status and token form | (page glue) | `web/app.js` | `session.ping` | session housekeeping, neither lifecycle nor diagnostic |

### The browser

Four lists — packages, classes, protocols (with an **Instance** / **Class** side switch) and
selectors — and a read-only source pane. Selecting a package loads its classes
(`code.classes`); selecting a class shows its Tonel-style definition and class comment
(`code.class`) and loads the protocols of the selected side (`code.protocols`, the method
categories, `as yet unclassified` for a method without one); selecting a protocol lists its
selectors; selecting a selector shows the method source with its category, primitive and
pragmas in the heading (`code.source`). Lists are keyboard operable (Tab to a list, Up/Down,
Home, End). Everything is loaded lazily on selection, a request error is shown in the pane
with its tag, and the lists reload (keeping the selection where it still exists) whenever the
connection (re)connects. Classes declared at run time (`ValueClass named:…`) belong to no
package and appear under `(unpackaged)`. The browser does not edit: no compile, no save, no
class definition change — that is the editing half planned for M7.

Known limits of this first version, observed in a real browser session on 2026-10-17: the four
lists are about ten rows tall, so long packages (`Kernel-Exceptions` has 25 classes) need
scrolling; and the binary selectors (`+`, `-`, `*`, …) are shown but carry no accessible name in
the selectors list, so screen readers and the `find` tools cannot address them by text.

Planned for milestone M7 (ADR-008): editing in `<mt-browser>` over the rest of `code.*`
(method saves through the synchronised code-modification protocol, §28.3, class-header edits
classified per §28.6.1), `<mt-inspector>`, `<mt-processes>` over `lifecycle.*` (processes,
actors, regions as the logical lifecycle APIs expose them) and `diag.*` (workers, attempts,
grants, ledger — labelled *diagnostics* in the UI, §31: diagnostics are not lifecycle APIs),
and `<mt-debugger>`. The rule for every operation: anything an application could not observe
through the logical APIs is a `diag.*` operation and is shown as such.

## Protocol

One WebSocket per browser tab, text frames carrying JSON (`corpus/Web-Server/Json`). The client
numbers its requests; the server answers each by id and pushes events without an id:

```json
{ "id": 1, "op": "transcript.subscribe", "args": {} }
{ "id": 1, "result": true }

{ "id": 2, "op": "eval.evaluate", "args": { "source": "Transcript show: 'hi'. 3 + 4" } }
{ "event": "transcript.output", "data": { "text": "hi" } }
{ "id": 2, "result": { "printString": "7", "className": "SmallInteger" } }

{ "id": 3, "op": "eval.evaluate", "args": { "source": "1 / 0" } }
{ "id": 3, "error": { "tag": "evaluationFailed", "text": "ZeroDivide" } }

{ "id": 4, "op": "session.ping", "args": {} }
{ "id": 4, "result": "pong" }
```

The browser's read operations (`code.*`, all read-only):

```json
{ "id": 5, "op": "code.packages", "args": {} }
{ "id": 5, "result": [ { "name": "Kernel-Numbers", "classes": 6 }, { "name": "Kernel-Objects", "classes": 12 } ] }

{ "id": 6, "op": "code.classes", "args": { "package": "Kernel-Numbers" } }
{ "id": 6, "result": [ { "name": "Float", "superclass": "Number", "kind": "value", "category": "Kernel-Numbers" },
                       { "name": "Integer", "superclass": "Number", "kind": "abstract", "category": "Kernel-Numbers" } ] }

{ "id": 7, "op": "code.class", "args": { "name": "Fraction" } }
{ "id": 7, "result": { "name": "Fraction", "superclass": "Number", "package": "Kernel-Numbers",
                       "category": "Kernel-Numbers", "kind": "value", "comment": "I am …",
                       "instanceVariableNames": [], "classVariableNames": [], "classInstanceVariableNames": [],
                       "fields": ["numerator", "denominator"], "equalityKey": ["numerator", "denominator"],
                       "constraints": {}, "domain": "numeric",
                       "definition": "Class {\n\t#name : #Fraction,\n\t#superclass : #Number,\n\t#kind : #value, …\n}" } }

{ "id": 8, "op": "code.protocols", "args": { "class": "Integer", "side": "instance" } }
{ "id": 8, "result": [ { "name": "arithmetic", "selectors": ["*", "+", "-", "/", "//", "\\\\", "factorial", "gcd:", "lcm:", "quo:", "rem:"] }, … ] }

{ "id": 9, "op": "code.source", "args": { "class": "Integer", "side": "instance", "selector": "+" } }
{ "id": 9, "result": { "source": "+ aNumber  \n\t<primitive: #integerArithmetic>\n\t^ aNumber adaptToInteger: self andSend: #+",
                       "category": "arithmetic", "primitive": "integerArithmetic", "pragmas": [] } }

{ "id": 10, "op": "code.class", "args": { "name": "Nope" } }
{ "id": 10, "error": { "tag": "notFound", "text": "no class named Nope" } }
```

Shapes: `code.packages` answers `[{ name, classes }]` sorted by name, with the classes declared
at run time counted under `(unpackaged)`; `code.classes { package }` answers `[{ name,
superclass, kind, category }]` sorted by name, `kind` being `identity`, `value` (a concrete value
class) or `abstract` (a value class without a descriptor); `code.class { name }` answers `{ name,
superclass, package, category, comment, kind, instanceVariableNames, classVariableNames,
classInstanceVariableNames, definition }` plus `fields`, `equalityKey`, `constraints` (field →
constraint, declared ones only) and `domain` (`numeric`, `text`, …, or `nominal`) for a value
class with a descriptor, and `escapeSchema` `{ tag, delivery, version, fields, omissions,
causalLimit }` for an exception class with one; `definition` is a Tonel-style class header
rendered for display (without `#type`, which the corpus cannot read); `code.protocols { class,
side }` (`side` is `instance` or `class`) answers `[{ name, selectors }]` sorted with sorted
selectors; `code.source { class, side, selector }` answers `{ source, category, primitive,
pragmas }` with `source` `null` in an image built with `--no-sources`, `primitive` the
`primitive:` name or `null`, and `pragmas` as `[{ selector, arguments }]` with the arguments as
printStrings.

Error tags: `badRequest` (not a JSON object, `op` not a string, `args` not an object, a missing
or mistyped argument — the `id` is echoed when there was one, `null` otherwise),
`unknownOperation`, `evaluationFailed` (the exception's `description`), `notFound` (an unknown
package, class or selector in a `code.*` request). Compile errors are `evaluationFailed` too:
`Compiler evaluate:` signals `CompilationError`, whose description names position and problem.
Binary frames are ignored; pings are answered; a close frame is answered and ends the session,
which then stops listening to the `Transcript`.

`ToolSession` (`corpus/Web-Tools/ToolSession.class.st`) is the dispatcher; `ToolSessionTest`
exercises every operation over a `RecordingConnection` without a network, and
`crates/manytalk/tests/serve.rs` exercises the same protocol over a real socket against the
built binary.

## The server

`HttpServer` (`corpus/Web-Server`) speaks HTTP/1.1 and RFC 6455:

| Request | Answer |
|---|---|
| `GET /?token=…`, `GET /index.html?token=…` | `200`, the page |
| `GET /`, `GET /index.html` without the right token | `403` |
| `GET /web/app.js`, `/web/mt-transcript.js`, `/web/mt-workspace.js`, `/web/mt-browser.js`, `/web/style.css` | `200`, the asset with its media type |
| `GET /ws?token=…` with the RFC 6455 headers | `101 Switching Protocols`, then frames |
| `GET /ws` without the right token | `403` (checked first) |
| `GET /ws?token=…` without the upgrade headers | `400` |
| `GET /favicon.ico` | `204`, no icon yet (keeps the browser console quiet) |
| any other path | `404` |
| any other method | `405` with `Allow: GET` |
| a malformed head, a body above 1 MiB, a head above 16 KiB | `400` |

Every ordinary response carries the tool-page security headers and closes the connection:

```
Content-Security-Policy: default-src 'self'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none'; frame-ancestors 'none'
Cache-Control: no-store
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Connection: close
```

The page repeats the policy in a `<meta http-equiv>` element (without `frame-ancestors`, which
only works as a header). `default-src 'self'` forbids inline scripts and styles, which is why
the custom elements build light DOM styled by `style.css` instead of shadow DOM with inline style
sheets; the explicit `connect-src` exists because some browsers do not count `ws:` under
`'self'`. No external resource, no build step, no Node toolchain.

## Process model in M1 (interim)

The interpreter runs one logical process at a time and has no scheduler yet, so the whole server
— listener, HTTP connections and WebSocket sessions — is **one cooperative logical process**
inside the image (`HttpServer run`). It polls the listener with a short timeout, keeps every
accepted connection in a table, and gives a connection its turn whenever input is waiting
(`NetSocket>>poll:`): a connection whose request head has arrived is served to completion
(one request per connection), an upgraded connection carries a `ToolSession` that is stepped
one message at a time. A connection that sends nothing for ten seconds is dropped. The CLI only
drives that process (`crates/manytalk/src/serve.rs`): no connection or session state lives in
Rust, and Rust serves no bytes beyond the socket primitives.

What follows from this:

- Several tabs work, and a reload while a tab is connected works, because connections are
  served in turn.
- Evaluations run one at a time, in the server's process. An evaluation that does not return
  blocks the server; stop it with Ctrl-C and start again.
- `Transcript` output written while no session is subscribed is dropped.
- Nothing blocks longer than a poll slice (10 ms) unless a peer stalls in the middle of a
  request or frame, which the ten-second timeout bounds.

Milestone M2 gives every connection its own `Task` (`ToolSession run`, which exists, becomes
the task body) and M3 makes the listener and the sessions actors; `Transcript` becomes an actor
whose `show:` is an asynchronous send (ADR-009, P1). Only `HttpServer run`,
`serveConnections` and the connection table change then; ADR-008 records the interim.

## Developing the page: `--assets-dir`

The page, scripts and style sheet live in `web/` and are embedded into the image as the
class-side methods of `WebAssets` (`corpus/Web-Assets/WebAssets.class.st`, generated by
`python3 web/embed.py`; `--check` verifies that the generated file is current, `web/EMBED.md`
explains the format). Rebuilding the image after every edit is slow for UI work, so

```sh
target/release/manytalk serve --assets-dir web/
```

serves the files of that directory instead: `HttpServer>>assetAt:` maps the request path to the
file name through `WebAssets fileNameFor:` (only the paths of the asset table are ever read, so
a request cannot name a file) and reads it with `SystemFile read:` on every request — edit,
reload, done. `SystemFile read:` is the `fileRead` primitive of `mt-net`, the image's only way
to the file system; the CLI host grants it the canonical `--assets-dir` directory alone and
refuses every other path and every read without the flag (`crates/manytalk/src/host.rs`). When
the page is finished, run `python3 web/embed.py`, rebuild the image and commit the regenerated
`WebAssets.class.st` together with `web/`.

## Adding a tool

1. **Operation.** Add the `op` to `ToolSession>>dispatch:args:id:` in its namespace (`eval.*`,
   `code.*`, `lifecycle.*`, `transcript.*`, or `diag.*` for anything the logical APIs do not
   expose), answering through `reply:result:` or `replyError:tag:text:`; push events with
   `pushEvent:data:`. Results must be what `Json render:` can write: `Dictionary` with string
   keys, `Array`/`OrderedCollection`, `String`, `Symbol`, `Integer`, `Float`, booleans, `nil`.
   Add a test to `ToolSessionTest` over a `RecordingConnection`.
2. **Element.** Write `web/mt-<name>.js`: `import { client } from './app.js'`, a class extending
   `HTMLElement` that builds light DOM in `connectedCallback`, calls `client.request(op, args)`
   (a promise) and subscribes with `client.events.on(eventName, handler)` and
   `client.events.on('client.state', …)` for reconnects; `customElements.define`. No inline
   styles: add classes to `web/style.css`.
3. **Page.** Add `<mt-<name>>` inside a `<section class="mt-view" data-view="<name>">` panel
   with a matching `<button role="tab" data-view="<name>">` in the main menu, and
   `<script type="module" src="/web/mt-<name>.js">` to `web/index.html`, after `app.js`.
4. **Routing.** Add a row to `ROUTES` in `web/embed.py`, run it, rebuild the image;
   `HttpServerTest` checks the embedded assets are served.
5. **Documentation.** Add the tool to the table above with its classification, and its
   operations to `ToolSession`'s class comment; cite the specification sections and conformance
   IDs the operation implements.

## Verifying

```sh
target/release/manytalk serve --port 0 &            # prints serving http://127.0.0.1:PORT/?token=TOKEN
curl -i http://127.0.0.1:PORT/                       # HTTP/1.1 403 Forbidden
curl -i "http://127.0.0.1:PORT/?token=TOKEN"         # HTTP/1.1 200 OK, text/html, the security headers
curl -i http://127.0.0.1:PORT/web/app.js             # HTTP/1.1 200 OK, text/javascript
curl -i http://127.0.0.1:PORT/ws                     # HTTP/1.1 403 Forbidden
curl -i http://127.0.0.1:PORT/nope                   # HTTP/1.1 404 Not Found
```

`cargo test -p manytalk --test serve` starts the binary with `--port 0`, performs the requests
above, the RFC 6455 handshake and the exchange of the protocol section over a plain
`TcpStream`, opens a second tab while the first is connected, checks that nothing but the URL and
the hint reached standard output, and serves a modified `style.css` from `--assets-dir`.
`manytalk test --filter Web` runs the SUnit suites of `Web-Server` and `Web-Tools` inside the
image (use the release binary; the SHA-1 and asset tests are slow under a debug interpreter).

### In a real browser

`tools/browser_check.py` drives the page in headless Google Chrome through the DevTools protocol
(standard library only, macOS path to Chrome in the script):

```sh
target/release/manytalk serve --port 8788 &
python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=…' build/first-light.png
```

It waits for the connection, records that the Browser is the selected menu item, switches to the
Workspace view with a real click on the menu item, evaluates through the workspace component and
through a real click on "Do it", reads the transcript pane, clicks the Browser menu item, selects
`Kernel-Numbers`, `Integer`, `arithmetic` and `+` through clicks on the list items and checks that
the source pane shows the class definition and then the method source, collects console errors,
exceptions and log entries, and saves a screenshot. The protocol-level tests cannot see a page that
connects but renders nothing: the transcript component once shadowed the DOM's `append` with its
own text method, so its output element was never attached, and only this check caught it.
