# Primitives used by `Web-Server`

The primitives that `corpus/Web-Server` invokes through `<primitive: #name>` pragmas. They are
implemented in `crates/mt-net` (`mt_net::PRIMITIVES` is the authoritative table of names and
effect categories, `mt_net::Operation` the operations, `mt_net::SUSPENDING` the ones that park
the invoking process). Columns as in the kernel's primitive documentation: name, arguments,
semantics, failure, effect category (§30.1).

## Conventions

- **Handles** are `SmallInteger`s in one namespace for listeners and connections; `0` is never
  valid. A handle is valid from the primitive that answers it until `netClose` on it; any
  other use fails. Wrappers: `NetListener` (listener handles), `NetSocket` (connection handles).
- **Timeouts** are milliseconds (`SmallInteger`) or `nil` for no limit. A timeout that passes is
  a normal outcome where the table says so (a `nil` answer, or a short count), never a failure.
- **Failure**: a primitive that fails falls through to its Smalltalk method body, which signals
  `NetError` (socket primitives) or a plain `Error` (clock and entropy). The Rust side
  classifies every failure (`mt_net::NetErrorKind`: invalid handle, connection closed, refused
  remote binding, …); in M1 the kind is not passed to the image, so the Smalltalk message text
  describes the operation, not the operating-system reason.
- **Authority**: the host reads the bytes of `netWrite` and the path of `fileRead` without an
  authority context of its own, so the primitive authorizes the read first, under the calling
  process's authority (ADR-002, the note on primitives; §4.1). A byte object the process may
  not read (another principal's, through a retained alias) signals `OwnershipError` before
  anything is read, sent or submitted.
- **Suspension**: `netAccept`, `netRead` and `netWrite` block in the operating system; the
  interpreter submits them to the bounded blocking-service pool (§27.1) and parks the invoking
  logical process until the completion arrives (ADR-011 B.3), so the server's acceptor and every
  connection task wait without holding the interpreter. `clockSleepMillis` parks the process
  until a deadline on the scheduler's clock (ADR-011 B.3 and its notes "WS-K3"): the monotonic
  clock under `manytalk run`, `manytalk serve` and `--parallel`, so the sleep lasts its duration;
  under `manytalk test`'s reference executor a virtual clock, on which it ends as soon as nothing
  else can run and no service operation is pending. A submitted operation holds one pool thread for its wait,
  which is why the server waits in short slices (`HttpServer pollTimeoutMillis`) rather than
  without a timeout. Every other primitive completes in bounded time and may run inline
  (`fileRead` runs on the pool too, but a local file read is bounded).
- **Address policy** (ADR-008, SECURITY.md): `netListen` binds `127.0.0.1` only, and `mt-net`
  refuses every address other than loopback (`RemoteBindingRefused`); no switch allows one.
- **Logging**: no primitive prints or logs; error messages carry no addresses, tokens or data.

## Table

| Name | Arguments | Semantics | Failure | Effect category |
|---|---|---|---|---|
| `netListen` | `port` (0–65535; 0 = any free port) | Binds `127.0.0.1:port` and answers the listener handle. | Port in use or not permitted → `NetError`. | external effect |
| `netLocalPort` | `listener` | Answers the port the listener is bound to (needed after `netListen` with port 0). | Not an open listener → `NetError`. | external effect |
| `netAccept` | `listener`, `ms` or `nil` | Waits for a connection and answers its connection handle; answers `nil` when the timeout passes first. | Listener closed meanwhile → `NetError`. | external effect (suspends) |
| `netRead` | `connection`, `max` (1–1 048 576), `ms` or `nil` | Answers a `ByteArray` of 1 to `max` bytes as soon as any arrive; an empty `ByteArray` at end of file; `nil` when the timeout passes first. | Closed handle, reset connection, `max` out of range → `NetError`. | external effect (suspends) |
| `netWrite` | `connection`, `ByteArray`, `ms` or `nil` | Sends the bytes and answers how many were sent; fewer than the size only when the timeout passes. Bytes the process may not read signal `OwnershipError` first. | Peer gone, closed handle → `NetError`. | external effect (suspends) |
| `netShutdown` | `connection` | Closes the sending direction; the peer reads end of file. | Closed handle → `NetError`. | external effect |
| `netClose` | `handle` | Releases a listener or connection and wakes any operation blocked on it (which then fails). | Unknown handle → `NetError`. | external effect |
| `clockMonotonicMillis` | — | Milliseconds on a monotonic clock with an arbitrary origin; never decreases. | Unavailable → `Error`. | external effect |
| `clockWallMillis` | — | Milliseconds since 1970-01-01T00:00:00Z; may jump. | Unavailable → `Error`. | external effect |
| `clockSleepMillis` | `ms` | Suspends the calling process for `ms` milliseconds on the scheduler's clock (above); answers `nil`. | Unavailable → `Error`. | suspension |
| `entropyBytes` | `count` (0–65 536) | Answers a `ByteArray` of `count` operating-system random bytes (§30.4: external entropy, not the process-local generator). | No source on this platform, `count` too large → `Error`. | external effect |
| `fileRead` | `path` (a `String`) | Answers a `ByteArray` with the whole contents of the file at `path` (at most 16 MiB), as the host resolves it. The host decides which files an image may read: `manytalk serve --assets-dir <dir>` grants the files inside `<dir>` (the path is canonicalised and must stay under it), every other command refuses every read. A path the process may not read signals `OwnershipError` first. | Refused path, missing or unreadable file, directory, file too large → `Error`. | external effect |

## Who calls what

| Class | Primitives |
|---|---|
| `NetListener` | `netListen`, `netLocalPort`, `netAccept`, `netClose` |
| `NetSocket` | `netRead`, `netWrite`, `netShutdown`, `netClose` |
| `SystemClock` | `clockMonotonicMillis`, `clockWallMillis`, `clockSleepMillis` |
| `SystemEntropy` | `entropyBytes` |
| `SystemFile` | `fileRead` |

Nothing else in `Web-Server`, `Web-Assets` or `Web-Tools` touches a primitive; everything above
the five wrapper classes is ordinary Smalltalk (`Sha1`, `Base64`, `Json`, HTTP and WebSocket
framing), tested with RFC vectors against `MemorySocket` so that the suite runs without a
network.
