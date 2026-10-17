# web

Development copy of the browser tools: plain HTML, CSS and ES modules, no build step, no external
resources (ADR-008). The image serves these bytes from `corpus/Web-Assets/WebAssets`, which
`python3 web/embed.py` generates from this directory (see `EMBED.md`); `manytalk serve
--assets-dir web/` serves them from disk instead, on every request, so edits show on reload
without a rebuild (`docs/web-tools.md`). Run `python3 web/embed.py` before committing a change
here; `--check` tells whether the generated class is current.

| File | Purpose |
|---|---|
| `index.html` | The page: strict `Content-Security-Policy` meta, status, token form, `<mt-workspace>` and `<mt-transcript>` |
| `app.js` | `MtClient` (WebSocket to `/ws?token=…`, request/reply correlation by `id`, reconnect with backoff, event bus for server push), token handling (from the page URL's `?token=`, the tab's `sessionStorage` or the token form) and page glue |
| `mt-transcript.js` | `<mt-transcript>`: shows `transcript.output` events, auto-scrolls, clears |
| `mt-workspace.js` | `<mt-workspace>`: textarea with Do it (Ctrl/Cmd-D) and Print it (Ctrl/Cmd-P) over `eval.evaluate` |
| `style.css` | System font stack, light and dark through `prefers-color-scheme` |
| `embed.py` | Generates `corpus/Web-Assets/WebAssets.class.st` (`--check` verifies it is current) |
| `EMBED.md` | How the assets are embedded now and by `mt-boot` later |

The protocol the page speaks is documented in `corpus/Web-Tools/ToolSession.class.st` and in
`docs/web-tools.md`, which also says how to add a tool.
