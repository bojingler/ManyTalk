# web

Development copy of the browser tools: plain HTML, CSS and ES modules, no build step, no external
resources (ADR-008). The image serves these bytes from `corpus/Web-Assets/WebAssets`, which
`python3 web/embed.py` generates from this directory (see `EMBED.md`); `manytalk serve
--assets-dir web/` serves them from disk instead, on every request, so edits show on reload
without a rebuild (`docs/web-tools.md`). Run `python3 web/embed.py` before committing a change
here; `--check` tells whether the generated class is current.

| File | Purpose |
|---|---|
| `index.html` | The page: strict `Content-Security-Policy` meta, the main menu (`<nav class="mt-menu" role="tablist">`: Browser, Workspace, Transcript, Processes, Regions, Inspector), status, token form, one view panel per menu item with `<mt-browser>`, `<mt-workspace>`, `<mt-transcript>`, `<mt-processes>`, `<mt-regions>` and `<mt-inspector>` |
| `app.js` | `MtClient` (WebSocket to `/ws?token=…`, request/reply correlation by `id`, reconnect with backoff, event bus for server push), token handling (from the page URL's `?token=`, the tab's `sessionStorage` or the token form) and page glue, including the main menu (`selectView`, remembered per tab in `sessionStorage`, keyboard operable as a tablist) |
| `mt-browser.js` | `<mt-browser>`: the view-only system browser — packages, classes, protocols (instance/class side), selectors and a read-only source pane over `code.packages`, `code.classes`, `code.class`, `code.protocols`, `code.source` |
| `mt-transcript.js` | `<mt-transcript>`: shows `transcript.output` events, auto-scrolls, clears |
| `mt-workspace.js` | `<mt-workspace>`: textarea with Do it (Ctrl/Cmd-D), Print it (Ctrl/Cmd-P) and Inspect it (Ctrl/Cmd-I: the result's handle opened in the Inspector) over `eval.evaluate`, listing the compiler's boundary-capture warnings below the status line |
| `mt-inspector.js` | `<mt-inspector>`: the object inspector (ADR-021 D.3) — one object at a time over `inspect.object`, `inspect.fields` (each field with state one click away, Back along the trail), `inspect.id` (Observe ID: the numeric ID on request only, §2.5) and `inspect.release` (labelled lifecycle: read under this connection's task's authority, an object it may not read shown as not readable from this session), and its owner over `diag.owner` (labelled diagnostics, §31) |
| `mt-processes.js` | `<mt-processes>`: the processes tool — this connection's task over `lifecycle.self` (labelled lifecycle), the scheduler's processes (a process that runs a transaction marked) and the admission ledger's counts over `diag.processes`, the *Provisional attempts* over `diag.attempts` (ADR-019 N, §4.16.7; rendered generically with `mt-regions.js`'s helpers; since M6 the closed-child families as a tree under their parents' attempts, a member marked head or candidate and a complete outcome provisional, ADR-020 N.2), and the Actors section over `diag.actors` and `diag.waitChains` with wait cycles highlighted, waiting shared-storage accesses among the edges (labelled diagnostics, §31, §31.1); Refresh button, an auto-refresh checkbox, and **Stop server…** over `server.stop` (ADR-017 J) |
| `mt-regions.js` | `<mt-regions>`: the region and lease inspector (ADR-018 K) — this connection's kept `OwnedRegion`s with their registrations and the ordinary grants lent from them over `lifecycle.regions` (labelled lifecycle, §4.16.7), the image's leases, structured operations and their ledger counts over `diag.grants` (labelled diagnostics, §31); records rendered generically, so fields a later runtime adds get columns of their own (the helpers are exported for `mt-processes.js`); Refresh button and an auto-refresh checkbox |
| `style.css` | System font stack, light and dark through `prefers-color-scheme` |
| `embed.py` | Generates `corpus/Web-Assets/WebAssets.class.st` (`--check` verifies it is current) |
| `EMBED.md` | How the assets are embedded now and by `mt-boot` later |

The protocol the page speaks is documented in `corpus/Web-Tools/ToolSession.class.st` and in
`docs/web-tools.md`, which also says how to add a tool.
