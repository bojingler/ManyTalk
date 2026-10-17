# ADR-008: Web protocol and security model

Status: Proposed (defaults apply)
Date: 2026-10-17
Spec: §28.1 (logical reflection), §28.3 (code modification is a synchronisation boundary),
§28.6.1 (edit classification), §31 (diagnostics are not lifecycle APIs), §30 (external effects)

## Context

Images are headless and provide a web application for interaction (mission statement). The tools
must use the same logical reflection and diagnostics protocols as application code, and the
server is by design a remote-code-execution endpoint for whoever can reach it.

## Decision

- **Server in the corpus.** An HTTP/1.1 + WebSocket (RFC 6455) server written in ManyTalk
  (`corpus/Web-Server`) over `mt-net`'s byte primitives; one logical process per connection; the
  listener is owned by a process in stages 1–2 and becomes an actor in stage 3; sessions live in
  `SharedStorage` from stage 4. Rust serves bytes only.
- **Binding and authentication.** Bind `127.0.0.1` on a configurable port (default 8765). A
  per-launch random session token (16 bytes of entropy, hex) is printed to the console once, as
  the URL `http://127.0.0.1:PORT/#token=…`; the page moves the token from the URL fragment into
  the tab's `sessionStorage` and presents it as `?token=` on the WebSocket upgrade, which is
  checked before any other upgrade validation (403 before 400). After that the connection is
  authenticated for its lifetime. No token, no service. No TLS in the baseline (loopback only);
  binding elsewhere requires an explicit `allow_remote` flag that is off.
- **Protocol.** One WebSocket per browser tab. Requests `{ "id": n, "op": "ns.name", "args":
  {...} }`; replies `{ "id": n, "result": ... }` or `{ "id": n, "error": { "tag": ..., "text":
  ... } }`; server push `{ "event": "ns.name", "data": ... }`. Namespaces separate logical from
  diagnostic operations: `eval.*`, `code.*` (browsing and editing through the §28.3 protocol),
  `lifecycle.*` (processes, actors, regions as the logical lifecycle APIs expose them) versus
  `diag.*` (workers, attempts, grants, ledger — labelled diagnostics in the UI).
- **Assets.** Vanilla HTML, CSS and ES modules; custom elements `<mt-transcript>`,
  `<mt-workspace>`, `<mt-browser>`, `<mt-inspector>`, `<mt-processes>`, `<mt-debugger>`. No
  build step and no external CDN; a strict `Content-Security-Policy` (`default-src 'self';
  connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none'`, plus
  `frame-ancestors 'none'` in the header — the explicit `connect-src` exists because some browsers
  do not count `ws:` under `'self'`), `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`
  and `Referrer-Policy: no-referrer` on tool pages. No shadow DOM, since the CSP forbids inline
  styles.
  Assets are embedded into the image as `ByteArray` values by `mt-boot`; `manytalk serve
  --assets-dir web/` serves from disk during development.
- **Editing.** Method saves go through the ordinary synchronised code-modification protocol;
  class-header edits are classified per §28.6.1 and refused or routed to the new-version workflow.
  Edit/restart in the debugger (later) requires a `DebugAuthority` capability present only in
  development images.

## Consequences

- `SECURITY.md` documents the threat model: loopback only, token, RCE by design.
- The web server is the first real actor and shared-storage user in the corpus.
- No Node toolchain is ever required to build or run the tools.

## Status of the M1 implementation (2026-10-17)

`mt-net` provides the blocking-service pool and primitive table (`netListen:`,
`netLocalPort:`, `netAccept:timeout:`, `netRead:max:timeout:`, `netWrite:bytes:timeout:`,
`netShutdown:`, `netClose:`, `clockMonotonicMillis`, `clockWallMillis`, `clockSleepMillis:`,
`entropyBytes:`); `corpus/Web-Server` implements HTTP/1.1, RFC 6455 WebSockets, SHA-1, Base64
and JSON in ManyTalk with RFC test vectors; `corpus/Web-Tools` implements `ToolSession` with the
ops `eval.evaluate`, `transcript.subscribe`/`unsubscribe` and `session.ping`; `web/` holds
`<mt-transcript>` and `<mt-workspace>`, embedded into `corpus/Web-Assets` by `web/embed.py`.
Until M2 provides tasks, `HttpServer run` serves one connection to completion before accepting
the next, so one browser tab is the supported configuration.

## Open questions

- A file-read primitive so `manytalk serve --assets-dir web/` can serve from disk.
- Passing the network error kind into the image (for example `<primitive: #name error: code>`).
- Optional TLS or Unix-socket binding for remote development scenarios (not baseline).
