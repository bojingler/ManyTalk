# Primitives used by `Web-Server`

The primitives that `corpus/Web-Server` invokes through `<primitive: #name>` pragmas. They are
implemented in `crates/mt-net` (`mt_net::PRIMITIVES` is the authoritative table of names and
effect categories, `mt_net::Operation` the operations, `mt_net::SUSPENDING` the ones that park
the invoking process), but for `stdioReadLine` and `stdioWriteLine`, which the CLI's host serves
from `manytalk mcp`'s line channel (`crates/manytalk/src/channel.rs`; ADR-035 C.3, slice
WS-MC1b), and the change journal's six — `fileAppend`, `sourcesSnapshot`, `sourcesCompare`,
`sourcesWritten`, `journalRecovery`, `journalEntry` —, which the CLI's host serves from the
project's journal (`crates/manytalk/src/journal.rs`; ADR-035 J.3, J.4, J.7; slice WS-RJ1), and
the sources root's two — `sourcesDiverged`, `sourcesRebase` —, which it serves from the bases it
keeps of every granted sources root (`crates/manytalk/src/sources.rs`; ADR-035 K.7, K.8; slice
WS-MV5), all listed in the interpreter's primitive table. For TESSERA, first the data
directory's seven — `dataAppend`, `dataRead`, `dataSize`, `dataList`, `dataDelete`, `dataReplace`,
`dataTruncate` (ADR-T01 F row H5; slice tessera-hood-data) — are `mt-net`'s too
(`mt_net::data`), under the grant the CLI's host keeps. Then the trust suite's ten (ADR-T01
F row H8; slice tessera-hood-trust): the nine on a key or a secret by name — `trustKeyGenerate`,
`trustKeyPublic`, `trustKeyDestroy`, `trustKeyNames`, `trustSign`, `trustMac`, `trustMacMatches`,
`trustSecretGenerate`, `trustSecretDerive` —, which the CLI's host performs on `mt-net`'s pool
(`crates/manytalk/src/trust.rs` over `crates/mt-trust`), and `trustVerify`, a pure row of the
interpreter whose algorithms the host lends (`mt_interp::Host::trust_verify`). And the seven
of ADR-T01 F rows H7 and H8 (slice tessera-carrier): `netSecure`, `netCarrier`, `netExporter` and
`netRekey` on a connection that carries its bytes through TLS 1.3, `netReady`, one wait for many
connections, and `netPending` and `netOpened`, the places of connections that have not opened yet,
all `mt-net`'s, the carrier lent by the CLI's host from `mt-trust`; and, from slice tessera-network,
`netConnectBegin` (row H4's amendment), a connection that is begun and answered at once. Columns as in the kernel's primitive
documentation: name, arguments, semantics, failure, effect category (§30.1).

## Conventions

- **Handles** are `SmallInteger`s in one namespace for listeners and connections; `0` is never
  valid. A handle is valid from the primitive that answers it until `netClose` on it; any
  other use fails. Wrappers: `NetListener` (listener handles), `NetSocket` (connection handles).
- **Holders** (slice WS-MV3b, its review's M1): a handle is held by the caller that opened
  (`netListen`), accepted (`netAccept`), connected (`netConnect`, `netConnectBegin`) or
  claimed (`netClaim`) it — an actor's turns as the actor, every other process by itself —, and
  every primitive on it from another caller fails before effect, as `stdioReadLine` fails for any
  process but the channel's. A holder passes a handle on with `netHandOver`, whose key the
  receiving process presents to `netClaim`; the key is the capability, given to that process
  alone (`NetSocket class >> handOver:`, `claim:key:`).
- **Timeouts** are milliseconds (`SmallInteger`) or `nil` for no limit — for `netConnect` the
  operating system's own limit. A timeout that passes is a normal outcome where the table says so
  (a `nil` answer, or a short count), never a failure.
- **Failure**: a primitive that fails falls through to its Smalltalk method body, which signals
  `NetError` (socket primitives), `SystemDataError` (the data directory's),
  `SystemTrustError` (the trust suite's) or a plain `Error` (clock and entropy). The Rust side
  classifies every failure (`mt_net::NetErrorKind`: invalid handle, connection closed, refused
  remote binding, …); in M1 the kind is not passed to the image, so the Smalltalk message text
  describes the operation, not the operating-system reason.
- **Authority**: the host reads the bytes of `netWrite`, the path of `fileRead`, the path and
  contents of `fileWrite`, the paths and bytes of the `data*` primitives, the names and bytes of
  the `trust*` ones, the handles of `netReady` and the paths of `sourcesDiverged` without an authority
  context of its own, so the primitive authorizes
  the read first, under the calling process's authority (ADR-002, the note on primitives; §4.1).
  A byte object, or an Array, the process may not read (another principal's, through a retained alias)
  signals `OwnershipError` before anything is read, sent, written or submitted.
- **Suspension**: `netAccept`, `netConnect`, `netRead`, `netWrite` and
  `netReady` block in the operating system;
  the interpreter submits them to the bounded blocking-service pool (§27.1) and parks the invoking
  logical process until the completion arrives (ADR-011 B.3), so the server's acceptor and every
  connection task wait without holding the interpreter. `clockSleepMillis` parks the process until a
  deadline on the scheduler's clock (ADR-011 B.3 and its notes "WS-K3"): the monotonic clock under
  `manytalk run`, `manytalk serve` and `--parallel`, so the sleep lasts its duration; under
  `manytalk test`'s reference executor a virtual clock, on which it ends as soon as nothing else can
  run and no service operation is pending. A submitted operation holds one pool thread for its wait,
  which is why the server waits in short slices (`HttpServer pollTimeoutMillis`) rather than without
  a timeout. Every other primitive completes in bounded time and may run inline (`fileRead`,
  `fileWrite`, the `data*` primitives and the nine `trust*` ones on a key or a secret run on the
  pool too, but a local file read or write is bounded, and so is a signature: a root one takes about
  a quarter of a second).
- **The change journal's six** (`fileAppend`, `sourcesSnapshot`, `sourcesCompare`,
  `sourcesWritten`, `journalRecovery`, `journalEntry`; ADR-035 J; slice WS-RJ1) are granted by
  `manytalk mcp --project` and `manytalk serve --project --mcp` alone, and then to every process of
  the image, as `fileWrite` is: the journal is a record for recovery, not a boundary — an evaluation
  is remote code execution by design (ADR-035 D.1), and the host reads the journal back as
  untrusted data (J.3).
- **The sources root's two** (`sourcesDiverged`, `sourcesRebase`; ADR-035 K.7, K.8; slice
  WS-MV5) are granted wherever a sources root is — `manytalk serve --project` and `--sources-dir`,
  `manytalk mcp --project` —, to every process of the image, as `fileWrite` is. The bases they
  read are the ones the host compares every `fileWrite` into the root with: a file changed since
  the image read or wrote it is refused with a conflict, and in a process that serves the project
  read-only (another process holds its lock, K6 (b)) every write is refused.
- **Address policy** (ADR-008, SECURITY.md): `netListen` with a port binds `127.0.0.1`, and
  `netConnect` with a port (ADR-T01 F row H4) connects to it. `netConnect`
  reaches a port only when it is granted (TESSERA's decision T32): one of the image's own open
  listeners is bound to it, or `manytalk run --connect <port>` named it; every other command grants
  no port.
- **Addresses beyond loopback** (TESSERA's decision T70, slice tessera-network):
  `netListen`, `netConnect` and `netConnectBegin` take an **address** before the port, a `String`: a
  literal IPv4 or IPv6 one without brackets, never a name, an address for several machines or all of
  one's own, one with a zone index, or an IPv4 one mapped into IPv6. Beyond loopback the image
  listens only where `manytalk run --listen <address>:<port>` named the address with the port, and
  connects only where `--connect <address>:<port>` did; `mt-net` refuses every other address before
  anything is bound or sent (`RemoteBindingRefused`), and every other command grants none. A
  connection whose own or peer address is not loopback carries **no plain byte**: until `netSecure`
  every `netRead`, `netWrite` and `netShutdown` on it fails and closes it, the peer having received
  nothing. `netCarrier`, `netReady` and `netOpened` pass no byte and work before it. Nothing in the
  image can change this.
- **The data directory** (ADR-T01 F row H5, slice tessera-hood-data): the
  seven `data*` primitives reach one directory, the one `manytalk run --data-dir <dir>` grants —
  made when it is missing, opened when the process starts and held open — or, under `manytalk
  test`, a scratch directory of the run's own, made in the system's temporary directory (owner-only
  on Unix) when the run starts and removed with its files when it ends, which the run's tests and
  seeds share; every other command grants none, and every `data*` primitive then fails. A **data
  path** is relative to the directory: one to four names joined by `/`, each of 1 to 128 ASCII
  letters, digits, `.`, `_` and `-`, and neither `.` nor `..` — no absolute path, no way up, no
  empty name; `''` names the directory itself, which `dataList` alone takes. Anything else fails
  before any I/O (on Windows also a name whose part before its first `.` is a device name, `CON`,
  `NUL`, …). Each component is opened in the open directory before it, without following it: a
  symbolic link anywhere on the path — on Windows a junction too — fails the primitive, whether
  it leads out of the directory or not, as does a file where a directory belongs or a directory
  where the file does. The grant is the process's, to every process of the image, as `fileWrite`'s
  is.
- **The key directories** (ADR-T01 F row H8, slice tessera-hood-trust;
  TESSERA §6.5.3): two directories, one of key pairs and one of enrollment secrets, each a grant of
  its own — `manytalk run --keys-dir <dir>` and `--secrets-dir <dir>`, or, under `manytalk test`,
  scratch ones beside the run's data directory. Every other command grants neither, and the nine
  primitives on a key or a secret then fail. A **key's name** follows the rule of a data path's one
  name. No primitive answers a private key or a secret, none overwrites one, and neither directory
  may lie in the data directory or hold it. A **kind** is 1, the composite of ML-DSA-65 and Ed25519
  (RFC 10073's `id-MLDSA65-Ed25519-SHA512`: public key 1984 bytes, signature 3373), or 2, the
  root's SLH-DSA-SHA2-192s (FIPS 205: 48 and 16 224); a **directory** is 1, the key pairs, or 2, the
  secrets. A context is at most 255 bytes, a message 1 MiB, an info 4096, each looked at before a
  byte is copied.
- **Secured connections** (ADR-T01 F row H8, slice tessera-carrier; TESSERA
  §6.5.4, edition 18's R9.4): after `netSecure` every byte of a connection goes through a TLS 1.3
  carrier with one of everything (`mt_trust::carrier`), which proves nothing about who the peer is:
  that is the image's to establish, over the binding `netExporter` answers. No process waits for the
  handshake alone: it goes on with every primitive on the connection, `netReady` among them. Before
  it is over `netRead` answers nothing, `netWrite` waits, and `netExporter` and `netRekey` fail. A
  handshake that fails, a record that is not the peer's and an alert end the connection: the peer is
  sent the alert, every later primitive on it fails, `netClose` alone succeeds, and what had arrived
  and was not read is not given out any more. The peer's own word that it sends no more
  (`close_notify`) reads as the end of file; a connection that ends without it fails, once the bytes
  that came before are read. The last word is also `netShutdown`'s and `netClose`'s to the peer.
  `netWrite` counts a byte once it is sealed: when its timeout passes, the system may not have
  taken the last of those it counted, and they leave with the next primitive on the connection.
- **Pending places** (ADR-T01 F row H7; TESSERA §6.5.4): `netPending` holds a listener to
  a rule, so many places and so many milliseconds. Each connection it accepts takes a place at its
  acceptance and gives it back with `netOpened` or `netClose`; while none is free `netAccept` accepts
  none, and the next connections wait in the backlog; and at its deadline the pool closes a
  connection that has not opened, whatever the image does, so that every later primitive on it fails.
  One rule and one count hold for the process, over all its listeners held to it; another rule is
  refused while a listener is held to the first or a connection is pending. Set it before the
  listener's first `netAccept`: one that waits already is not held to it.
- **Logging**: no primitive prints or logs; error messages carry no addresses, tokens or data.

## Table

| Name | Arguments | Semantics | Failure | Effect category |
|---|---|---|---|---|
| `netListen` | `port` (0–65535; 0 = any free port); for TESSERA also `address`, `port` | Binds `127.0.0.1:port`, or `port` of the address (above; slice tessera-network), and answers the listener handle. | Port in use or not permitted, an address that is not literal, not this machine's or not granted, port 0 beyond loopback → `NetError`. | external effect |
| `netLocalPort` | `listener` or `nil` | Answers the port the listener is bound to (needed after `netListen` with port 0). For `nil` a ByteArray with ten bytes for each open listener of the process, whoever holds it, the oldest first: its port in two, then when it was bound, in milliseconds of the wall clock, in eight, the high byte first. | Not an open listener → `NetError`. | external effect |
| `netAccept` | `listener`, `ms` or `nil` | Waits for a connection and answers its connection handle; answers `nil` when the timeout passes first. | Listener closed meanwhile → `NetError`. | external effect (suspends) |
| `netConnect` | `port` (1–65535), `ms` or `nil`; or `address`, `port`, `ms` or `nil` | For TESSERA (ADR-T01 F row H4; slice tessera-hood-connect): when the port is granted (TESSERA's decision T32; slice tessera-hood-grant) — a port one of the image's own open listeners is bound to, whichever of its processes bound it, from `netListen` until `netClose`, or one `manytalk run --connect <port>` named —, connects to `127.0.0.1:port` and answers the connection handle, held by the caller and served by every primitive on a connection as an accepted one is; answers `nil` when the connection is refused — nothing listens on the port, or the attempt is reset, as macOS resets some on a listener whose backlog is full — or is not made within `ms` (attempts of at most 25 ms each, the first made even for 0) or, for `nil`, within the operating system's own limit (one blocking attempt, 75 s by default on macOS): a peer that is down is normal. With an address (above; slice tessera-network) the same to `port` of the address, where `--connect <address>:<port>` granted it. Inside a transaction the effect gate signals `TransactionEffectError` before any effect. | A port not granted — another program's listener, a port nothing listens on, an own listener's closed since — fails before any attempt, never `nil`; so do a port outside 1–65535 and a timeout that is no `SmallInteger` ≥ 0 or `nil`; no descriptor or ephemeral port left fails the attempt → `NetError`, whose text names the wrong argument, else the grant's rule. | external effect (suspends) |
| `netConnectBegin` | `address`, `port` (1–65535), `ms` or `nil` | For TESSERA (row H4's amendment; slice tessera-network): begins the connection that `netConnect` makes, under the same grant, and answers its handle at once. The handle is a connection's: `netSecure` may follow at once and answers `nil` whatever becomes of the connection, whose handshake begins when it is made; `netRead` and `netWrite` wait for it within their own time; `netClose` gives it up. `netReady` reports it when its handshake is over, or, without a carrier, when it is made; and when it was refused or not made within `ms`, which `netCarrier` answers as `2` and every other primitive as a failure. Each is made on a thread of its own, at most 64 at a time. | As `netConnect` before an attempt; 64 being made already → `NetError`. | external effect |
| `netRead` | `connection`, `max` (1–1 048 576), `ms` or `nil` | Answers a `ByteArray` of 1 to `max` bytes as soon as any arrive; an empty `ByteArray` at end of file; `nil` when the timeout passes first. | Closed handle, reset connection, `max` out of range → `NetError`. | external effect (suspends) |
| `netWrite` | `connection`, `ByteArray`, `ms` or `nil` | Sends the bytes and answers how many were sent; fewer than the size only when the timeout passes. On Windows a send that times out fails instead and shuts the connection down, since Windows does not say how many of its bytes left, and `nil` means 30 s (ADR-024 B.12). Bytes the process may not read signal `OwnershipError` first. | Peer gone, closed handle, on Windows a send timed out → `NetError`. | external effect (suspends) |
| `netShutdown` | `connection` | Closes the sending direction; the peer reads end of file. | Closed handle → `NetError`. | external effect |
| `netClose` | `handle` | Releases a listener or connection and wakes any operation blocked on it (which then fails). | Unknown handle → `NetError`. | external effect |
| `netSecure` | `connection`, `role` (`#initiator` or `#responder`, a `Symbol` or `String`) | For TESSERA (ADR-T01 F row H8; slice tessera-carrier): from now on the connection carries every byte through TLS 1.3, this side its client (`#initiator`) or its server; answers `nil` at once, the handshake begun. | A byte of the connection was read or written before, or a primitive reads or writes it now; it is secured already; another role; closed handle → `NetError`. | external effect |
| `netCarrier` | `connection` | How far the connection's carrier is, taken further by what has arrived: `nil` while the handshake runs, `1` once it is over, `0` for a connection that has none (slice tessera-carrier), `2` for one that `netConnectBegin` began and that was not made. | The handshake failed, or the carrier did later; closed handle → `NetError`. | external effect |
| `netExporter` | `connection`, `context` (a `ByteArray` of 48 bytes) | The connection's binding for the context, a `ByteArray` of 48 bytes: TLS 1.3's exporter under R9.4's label, the same at both ends and at no other connection (slice tessera-carrier). Not a secret of the carrier: it opens nothing. | The handshake is not over, the carrier failed, the connection is not secured, a context of another length, closed handle → `NetError`. | external effect |
| `netRekey` | `connection` | Changes the keys of both directions (`KeyUpdate`) and answers `nil`; the carrier does it by itself every 2^24 records. After 16 of them with nothing written in between a further one changes nothing (slice tessera-carrier). | As `netExporter`. | external effect |
| `netReady` | `handles` (an `Array` of at most 1,200 connections and listeners), `ms` or `nil` | Waits for the first of them that has something, and answers all that have: a `ByteArray` of two bytes each, the higher first, the handle's place in the `Array` from 0, in the order of the places; empty when the timeout passes, `0` only looks (ADR-T01 F row H7; slice tessera-carrier). A connection has something when a `netRead` would answer at once: bytes, its end, or its failure; a secured one also when its handshake is over and no primitive has seen it yet, but not for part of a record; one that `netConnectBegin` began as its row says. A handle that is not open has something: its end. A listener has something when a connection waits in its backlog and, under `netPending`, a place is free. One pool thread waits, whatever their number. | A handle another process holds, more than 1,200, a listener under a server's admission → `NetError`. | external effect (suspends) |
| `netPending` | `listener`, `places` (1–1 024), `ms` (1–600 000) | Holds the connections the listener accepts from now on to the rule (above) and answers `nil`; the same rule again changes nothing (ADR-T01 F row H7; slice tessera-carrier). | Another rule stands, a number out of range, a listener under a server's admission, not an open listener → `NetError`. | external effect |
| `netOpened` | `connection` | The connection has opened: it gives its pending place back, if it holds one, and has no deadline any more; answers `nil` (slice tessera-carrier). | The pool closed it at its deadline, closed handle → `NetError`. | external effect |
| `netHandOver` | `handle` | Answers a fresh key — 32 hex digits of 16 bytes of operating-system entropy, a `ByteArray` — that hands the handle over to the caller that claims it; a later key replaces an earlier one (slice WS-MV3b). | Not the caller's handle → `NetError`. | external effect |
| `netClaim` | `handle`, `ByteArray` (the key) | The caller holds the handle from now on, the key spent; the giver's use fails from then on (slice WS-MV3b). | No such key for the handle → `NetError`. | external effect |
| `netDescriptorLimit` | — | For TESSERA (ADR-T01 F row H18): how many descriptors, its files and its connections together, this process may have open at a time, a `SmallInteger`: the soft limit (`ulimit -n`), kept for the life of the process once it was read. `nil` where there is none (Windows, or `unlimited`) and where it cannot be read, as when no descriptor is free for it; the next question then reads it again. Linux reads `/proc/self/limits`, macOS asks `/bin/sh`. | — | external effect |
| `clockMonotonicMillis` | — | Milliseconds on a monotonic clock with an arbitrary origin; never decreases. It stops while the machine sleeps on macOS and Linux (Rust's `Instant`), and its origin is the process's first reading. | Unavailable → `Error`. | external effect |
| `clockContinuousMicros` | — | For TESSERA (ADR-T01 F row H13; slice tessera-hood-clock): microseconds since the machine's boot on a monotonic clock that keeps counting while the machine sleeps or hibernates, so that two readings compare across a suspension and across processes of one boot — a lease holder's timer (TESSERA's Appendix A). Never less than a reading the process answered before. macOS: `clock_gettime(CLOCK_MONOTONIC)`, whole microseconds, at the wall clock's slewed rate; Linux (64-bit): `CLOCK_BOOTTIME`; Windows: `QueryInterruptTime`, which moves at each clock tick (at most 15.625 ms). | A platform without such a clock, or its call failing → `Error`. | external effect |
| `clockWallMillis` | — | Milliseconds since 1970-01-01T00:00:00Z; may jump. | Unavailable → `Error`. | external effect |
| `clockSleepMillis` | `ms` | Suspends the calling process for `ms` milliseconds on the scheduler's clock (above); answers `nil`. | Unavailable → `Error`. | suspension |
| `entropyBytes` | `count` (0–65 536) | Answers a `ByteArray` of `count` operating-system random bytes (§30.4: external entropy, not the process-local generator). | No source on this platform, `count` too large → `Error`. | external effect |
| `fileRead` | `path` (a `String`) | Answers a `ByteArray` with the whole contents of the file at `path` (at most 16 MiB), as the host resolves it. The host decides which files an image may read: `manytalk serve --assets-dir <dir>` grants the files inside `<dir>` (the path is canonicalised and must stay under it), and since slice WS-E8.4 `--sources-dir <dir>` the existing Tonel files `fileWrite` may write there (an absolute path under that directory, the rules of `fileWrite`); every other command refuses every read. A path the process may not read signals `OwnershipError` first. | Refused path, missing or unreadable file, directory, file too large → `Error`. | external effect |
| `fileWrite` | `path` (a `String`), `contents` (a `String` or `ByteArray`) | Replaces the whole file at `path` with `contents` (a String as its UTF-8 bytes; at most 16 MiB) and answers the number of bytes written: the bytes go to a temporary file beside the target, which is synced and renamed over it, so a reader sees the old file or the new one, never half of one (slice WS-E8.4; ADR-021 D.6). The host decides which files an image may write: only `manytalk serve --sources-dir <dir>` grants any, and then exactly the Tonel files of a package directory one level under the canonical `<dir>` — `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st`, `<Package>/package.st`, a package name of ASCII letters, digits, `-` and `_`, a class name an ASCII letter then letters, digits and `_` (`mt_net::sources`) —, the path absolute under `<dir>` or relative to it, with no `.` or `..`, no deeper directory and no symbolic link out of `<dir>`; a missing package directory is created, one level deep. Every other command refuses every write. Since slice WS-MV5 (ADR-035 K.7) a write into a sources root whose bases the host keeps is the host's own: the file is compared with its base, the bytes the image last read, wrote or took in there (`sourcesDiverged`), before the write and again right before the rename, the replaced file read once more after it — a file that changed, appeared or went since is refused, never overwritten, one changed in place during the rename put back and the write refused —, and in a process that serves the project read-only every write is refused (K6 (b)); the primitive then fails, as for any refusal (the image asks `sourcesDiverged` why). Arguments the process may not read signal `OwnershipError` first; inside a transaction the effect gate signals `TransactionEffectError` before any effect (§30.1). | Refused path, no grant, a directory or a link at the path, contents too large, a conflict with the file's base, a read-only process, an I/O failure → `Error` (`SystemFile class >> write:contents:`). | external effect |
| `dataAppend` | `path` (a `String`, a data path), `bytes` (a `ByteArray` or `String`), `sync` (0 or 1) | Appends the bytes to the file at `path`, making the file and its directories when missing, and answers the file's size after it; with `sync` 1 the file is synced to its device (`sync_data`) before the answer, and a file it made has its directory entries synced too (on Unix; Windows' NTFS journals them). For TESSERA (ADR-T01 F row H5; slice tessera-hood-data). Arguments the process may not read signal `OwnershipError` first; inside a transaction the effect gate signals `TransactionEffectError` before any effect. | No data directory granted, a refused path, a link, a directory at the path or a file on its way, an I/O failure → `SystemDataError` (`SystemData class >> append:bytes:sync:`). | external effect |
| `dataRead` | `path`, `offset` (a `SmallInteger` ≥ 0), `count` (0 to 16 MiB) | Answers a fresh `ByteArray` of at most `count` bytes of the file from `offset` (0-based): shorter at the end of the file, empty from its end on. A larger file is read in parts: the bound is a call's, not the file's. | No grant, a refused path, offset or count, a missing file, a link or a directory at the path → `SystemDataError`. | external effect |
| `dataSize` | `path` | Answers the file's size, or `nil` when no file is there (nor its directory). | No grant, a refused path, a link or a directory at the path → `SystemDataError`. | external effect |
| `dataList` | `path` (`''` the data directory itself) | Answers a `ByteArray`, one line per entry of the directory ending in a line feed, a directory's name followed by `/`, sorted bytewise; empty for a missing directory. A name the path rules refuse, a link or another kind of entry is left out. `SystemData class >> list:` reads it as an `Array` of `name -> isDirectory`. | No grant, a refused path, a link or a file on it → `SystemDataError`. | external effect |
| `dataDelete` | `path` | Removes the file and answers `1`; answers `0` when no file was there, which is no error. Directories are not removed. | No grant, a refused path, a link or a directory at the path → `SystemDataError`. | external effect |
| `dataReplace` | `path`, `bytes` (a `ByteArray` or `String`) | Replaces the whole file atomically, making its directories when missing: the bytes go to a temporary file beside it, `.<name>.replacing-<pid>-<n>`, created exclusively and synced (`sync_all`), which is renamed over the file, and the directory is synced (on Unix), so that after a crash the file is the old one or the new one, whole; answers the bytes written. A temporary file a crash left is listed under its name, which the rules admit, so that the image can delete it. | No grant, a refused path, a link or a directory at the path, an I/O failure (the temporary removed) → `SystemDataError`. | external effect |
| `dataTruncate` | `path`, `size` (a `SmallInteger` ≥ 0) | Shortens the file to `size` bytes and syncs it (`sync_data`) — a torn tail found on open (TESSERA §7.3) — and answers `size`; the file's own size changes nothing. | No grant, a refused path, a missing file, a size beyond its end, a link or a directory at the path → `SystemDataError`. | external effect |
| `trustKeyGenerate` | `name` (a `String`), `kind` (1 or 2) | For TESSERA (ADR-T01 F row H8; slice tessera-hood-trust), as every `trust*` row: makes a key pair of the kind from operating-system entropy, writes it under the name, synced, for the process's user alone, and answers the public key, a `ByteArray`. | No directory of key pairs granted, a refused name or kind, a name that is taken, an I/O failure → `SystemTrustError`. | external effect |
| `trustKeyPublic` | `name` | Answers the public key of the pair, or `nil` when there is none. | No grant, a refused name, a file that is damaged or holds no key pair → `SystemTrustError`. | external effect |
| `trustKeyDestroy` | `directory` (1 or 2), `name` | Removes the name's file from the directory and answers `nil`, also when none was there. What the device keeps of a removed file is not overwritten. | That directory not granted, a refused name, an I/O failure → `SystemTrustError`. | external effect |
| `trustKeyNames` | `directory` (1 or 2) | Answers a `ByteArray`, one line per name, each ending in a line feed, sorted bytewise. | That directory not granted → `SystemTrustError`. | external effect |
| `trustSign` | `name`, `context` (a `ByteArray`), `message` (a `ByteArray`) | Answers the signature of the message with the context by the pair's own kind, a `ByteArray`; signing is hedged with fresh entropy, so two of one message differ. | No directory of key pairs granted, no such pair, a damaged file, a context or message over its bound → `SystemTrustError`. | external effect |
| `trustVerify` | `kind`, `public key`, `context`, `message`, `signature` (four `ByteArray`s) | Answers `true` when the signature is one of the message with the context under the public key — of a composite, when both halves are —, else `false`; a key or a signature of another length, or malformed, is `false`. Needs no grant, and every command has it. Unpolled: about 0.13 ms for a composite over 1 KiB in a release build, 1 ms over 1 MiB. | Anything but completed `ByteArray`s, an unknown kind, a context or message over its bound, a host without the suite → `SystemTrustError`, before any work. | pure |
| `trustMac` | `name` (of a secret), `info` (a `ByteArray` or `nil`), `message` | Answers HMAC-SHA-384 of the message, a `ByteArray` of 48 bytes, by the secret, or with an info by the secret HKDF-SHA-384 derives from it for that info (TESSERA's R9.5), which is kept nowhere. | No directory of secrets granted, no such secret, a damaged file, an info or message over its bound → `SystemTrustError`. | external effect |
| `trustMacMatches` | `name`, `info` or `nil`, `message`, `code` (a `ByteArray`) | Answers `1` when the code is what `trustMac` answers for the rest, compared in constant time, else `0`; one of another length is not. | As `trustMac`. | external effect |
| `trustSecretGenerate` | `name` | Writes 48 bytes of operating-system entropy under the new name and answers `nil`. | No directory of secrets granted, a refused name, a name that is taken → `SystemTrustError`. | external effect |
| `trustSecretDerive` | `master` (a name), `info`, `name` (the new one) | Writes the secret HKDF-SHA-384 derives from the master for the info under the new name and answers `nil`. | As `trustSecretGenerate`; no such master, an info over its bound → `SystemTrustError`. | external effect |
| `stdioReadLine` | — | Answers the next line the host read from `manytalk mcp`'s input as a `ByteArray` — its UTF-8, without its line end —, `nil` when no line waits, a `SmallInteger`, the line's length, for a line longer than 1 MiB, which the host dropped — the input goes on, and the endpoint answers it as a parse error (`-32700`) —, or an empty `ByteArray` once the input has ended: the client closed standard input, `SIGINT` or `SIGTERM` arrived, or the output's reader went away (ADR-035 C.3; slice WS-MC1b). The host's watcher thread reads the lines; blank lines are skipped. Only `manytalk mcp` grants the channel, and to the process that serves its endpoint alone: every other command, and every other process of the image — an evaluation, a browser tab's session, a test —, is refused before anything is read (`Host::admits`, the slice review's m1). | No channel granted, or not to this process → `Error` (`SystemStdio class >> readLine`). | external effect |
| `stdioWriteLine` | `message` (a `String` or `ByteArray`) | Hands the message — a String as its UTF-8 bytes — to `manytalk mcp`'s output, which writes it with a line feed and flushes, on a writer thread of its own, so that a slow reader never holds up the interpreter; answers `nil`. Standard output carries nothing else (MCP's stdio binding). A message the output's reader can no longer take is dropped, and the input ends. Only `manytalk mcp` grants the channel, to its serving process alone: another process is refused before anything is written, so that none forges a response or a request to the client. Arguments the process may not read signal `OwnershipError` first; inside a transaction the effect gate signals `TransactionEffectError` before any effect (§30.1). | No channel granted, or not to this process, a message holding a line feed or a carriage return, the output closed → `Error` (`SystemStdio class >> writeLine:`). | external effect |
| `fileAppend` | `path` (a `String`, the journal's), `line` (a `String` or `ByteArray`), `sync` (0 or 1) | Appends `line` — one line of JSON, ending in a line feed and holding no other — to the project's change journal and answers the journal's size after it; with `sync` 1 the file is synced to its device (a unit's close, the stop). Only `manytalk mcp --project` and `manytalk serve --project --mcp` grant it, and then exactly one file, `<project>/build/journal/journal.jsonl`, opened once at the start (a link put on its path later reaches nothing), owner-only, capped at 256 MiB (ADR-035 J.3, J.8; slice WS-RJ1). Arguments the process may not read signal `OwnershipError` first; inside a transaction the effect gate signals `TransactionEffectError` before any effect. | No journal granted, another path, more than one line, the cap passed → `Error` (`SystemJournal class >> append:line:sync:`). | external effect |
| `sourcesSnapshot` | `unit` (a `SmallInteger`) | Takes unit `unit`'s snapshot of the sources root (J.3): every Tonel file one level under it (`<Package>/*.st`, no link followed) read and hashed (SHA-256), each content the store lacks copied into `build/journal/store/<sha256>`, the manifest `build/journal/units/<unit>.json` (format 1: each path, hash and size) written through a temporary and a rename; answers a `ByteArray` of JSON `{ unit, manifest, files, bytes, stored }`, `manifest` the manifest's own hash. Afterwards the files are what the host expects (`sourcesCompare`). The sources writer calls it in its turn, so that it never sees half a change. | No journal granted, a manifest for the unit already there, a file over 16 MiB → `Error`. | external effect |
| `sourcesCompare` | none, or `walk` (a `SmallInteger` or `nil`) | Compares the sources root with the last snapshot and the image's writes since (J.7), by the walk over the files with that number, which `sourcesDiverged` answered in the same call, or by a new one where there is none, a later poll replaced it or the host wrote a file since: sizes and modification times first, the SHA-256 where they differ, a write in flight taken as written; answers a `ByteArray` of JSON `{ matches: true }`, or `{ matches: false, changed, added, removed, more, unit, files }` — at most 50 paths of each kind, `unit` the latest unit whose manifest the whole root now is (or `null`), and each differing file with the latest unit whose manifest holds it as it is. | No journal granted → `Error`. | external effect |
| `sourcesWritten` | `path` (a `String`, relative to the sources root) | Answers a `ByteArray`, the SHA-256 in hexadecimal of the bytes this process last wrote to the file through `fileWrite`, or `nil` (the journal's files entries, J.3). | No journal granted → `Error`. | external effect |
| `journalRecovery` | — | Answers the start's record as a `ByteArray` of JSON — the journal's path, cap and size, the next sequence number and unit, the session's id and whether it is new or continued, a recovery's report (the unit, the files restored, kept, removed, missing and found, the methods to install again, the entries offered) and a rewind's pending call —, or `nil` when no journal is granted (J.4). | — | external effect; since slice WS-MV10 reading it also tells the sources root's floor that a take-over's journal records (ADR-035 K.7: the floor opens, `sourcesDiverged` says `takingOver` no more) |
| `journalEntry` | `seq` (a `SmallInteger`) | Answers the lines of the offered entry `seq` — a code change with its files entry, an evaluation, an installed method — read again from the journal at their offsets and validated again, as a `ByteArray` of JSON `{ seq, lines }`, or `nil` for a sequence number no recovery offered (J.4 item 4). | No journal granted, the line no longer validates → `Error`. | external effect |
| `sourcesDiverged` | `paths` (`nil`, or an `Array` of at most 65,536 `String`s relative to the sources root), `texts` (0 or 1) | Answers a `ByteArray` of JSON `{ walk, readOnly, takingOver, setAside, files, more }`, `walk` the number of the walk over the files that it made for `sourcesCompare`, or `null` for `paths`: the Tonel files of the sources root whose bytes differ from their bases — what the image last read (its build), wrote or took in (`sourcesRebase`) —, every file and every base whose file is gone, or the files `paths` names; a stamp first (the size, the modification time and on POSIX the inode and the change time), the SHA-256 where it differs, a write in flight whose bytes the file holds already no difference; on a file system that ignores case a path is its base's whatever its case. Each file is `{ path, hash, baseHash }` — the SHA-256 of the file now and of its base, `null` for no file —; with `texts` 1 also `base` and `disk`, the two texts (`null` for no file), for at most 16 files and 2 MiB beyond the first file a call — the others `deferred: true`, counted in `more` —, or `unread: true` for a file that is no UTF-8 text; `readOnly` names the process that writes the project when this one serves it read-only, else `null` (ADR-035 K.8; slice WS-MV5). | No sources root granted → `Error`. | external effect; since slice WS-MV10 (ADR-035 K.7) `takingOver` is true while this process took writing over and the change journal it opened waits for the image to read its start record (`readOnly` naming the writer before until then), and `setAside` names where the take-over set aside the session the writer before left without its `stop` (`build/journal/previous/1`), or is null |
| `sourcesRebase` | `path` (a `String`, relative to the sources root), `hash` (a `String`: a SHA-256, or `absent`), `journal` (0 or 1) | The image took the file in as it holds the bytes of `hash` (`absent`: as gone): when the file holds them still they become its base — and with `journal` 1, as the image always has it, under a change journal what the rewind's detection expects (J.7) — and `1` is answered; when it changed again meanwhile nothing changes and `0` is answered (ADR-035 K.8; slice WS-MV5). | No sources root granted, a path that is no Tonel file of a package → `Error`. | external effect |

## Who calls what

| Class | Primitives |
|---|---|
| `NetListener` | `netListen`, `netLocalPort`, `netAccept`, `netClose`, `netPending` |
| `NetSocket` | `netConnect`, `netConnectBegin`, `netRead`, `netWrite`, `netShutdown`, `netClose`, `netHandOver`, `netClaim`; for TESSERA `netSecure`, `netCarrier`, `netExporter`, `netRekey`, `netReady`, `netOpened`, `netDescriptorLimit` |
| `SystemClock` | `clockMonotonicMillis`, `clockContinuousMicros`, `clockWallMillis`, `clockSleepMillis` |
| `SystemChange` (`System`, slice WS-MV1) | `clockWallMillis` (a change record's time) |
| `SystemEntropy` | `entropyBytes` |
| `SystemFile` | `fileRead`, `fileWrite` |
| `SystemStdio` | `stdioReadLine`, `stdioWriteLine` |
| `SystemJournal` | `fileAppend`, `sourcesSnapshot`, `sourcesCompare`, `sourcesWritten`, `journalRecovery`, `journalEntry` |
| `SystemSources` | `sourcesDiverged`, `sourcesRebase` |
| `SystemData` | `dataAppend`, `dataRead`, `dataSize`, `dataList`, `dataDelete`, `dataReplace`, `dataTruncate` |

Nothing else in `Web-Server`, `Web-Assets`, `Web-Tools` or `Mcp-Server` touches a primitive (their
tests compile one at run time to change code unannounced, the notifier's backstop's case);
everything above the nine wrapper classes is ordinary Smalltalk (`Sha1`, `Base64`, `Json`, HTTP
and WebSocket framing, the MCP endpoint), tested with RFC vectors against `MemorySocket` so that
the suite runs without a network.

The stream of code changes and the dependency registry (ADR-035 K.2, K.3; slice WS-MV1) add no
primitive here: `changes.subscribe`, `changes.changed` and `changes.gap` are `ToolSession`'s
ordinary Smalltalk over `SystemChangeNotifier`'s numbered records, and the changes they report are
announced by the kernel's code-modification primitives' own selectors (`corpus/PRIMITIVES.md`:
`primAddSelector:withMethod:` and kin announce since that slice, the `<primitive:>` methods
renamed `private…`). A record's time (the review of slice WS-MV1, m3) is read where the record is
built, in `System`, which loads before this package: `SystemChange class >> clockMillis` declares
`clockWallMillis` beside `SystemClock`, no new primitive, and answers `nil` where the host serves
no clock.
