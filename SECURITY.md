# Security

## Threat model of `manytalk serve`

ManyTalk images are headless and expose their development tools through an HTTP/WebSocket
server the image itself runs (`corpus/Web-Server`, `corpus/Web-Tools`; ADR-008,
`docs/use/web-tools.md`). Those tools evaluate arbitrary Smalltalk code in the image **by design**
(`eval.evaluate`): anyone who can reach the server and present a valid session token has full
control of the image, and through it of what the command line granted to the process: the
project's or the working copy's sources, and for a program of its own one data directory, key
directories and ports. The image's code reaches no other file, program or computer (below). It
can use up the process's time and memory, and what it writes into the project runs again with
whatever the next command grants.

The baseline protections, as implemented in milestones M1 to M9:

- **Loopback only.** The server binds `127.0.0.1` on the configured port (default 8765), and `mcp`
  too: no switch, flag or parameter makes either bind another address (ADR-008). For TESSERA
  the image also connects out (`netConnect`, ADR-T01 F row H4), and only to a port it is
  granted (TESSERA's decision T32): one its own open listeners are bound to, or one
  `manytalk run --connect <port>` names when the process starts. Every other port — another local
  service's — is refused before any attempt, and every command but `run` grants none. So code
  running in the image reaches no loopback service it was not pointed at (ADR-008's amendment of
  slice tessera-hood-connect, and its grant of slice tessera-hood-grant).
- **Beyond loopback, address by address and never in the clear** (TESSERA's decision
  T70; ADR-008's amendment of slice tessera-network). `manytalk run --listen <address>:<port>` and
  `--connect <address>:<port>` grant a process one address of the machine to listen on, or one of
  another machine to connect to. Nothing else does, and no other command takes them.
  - *An address is literal.* A name, an address that stands for several machines or for all of one's
    own (`0.0.0.0`, `::`), a zone index and a mapped IPv4 address end the command before the image
    loads. What was not granted is refused before anything is bound or sent.
  - *No plain byte.* A connection that is not from loopback to loopback carries nothing before it is
    secured with TLS 1.3 (below). A read or a write before that fails and closes it. `mt-net` keeps
    this rule, so no code in the image can break it.
  - *What it opens.* Whoever reaches a granted port on the network can connect to it, and `rustls`
    and the image's opening read what they send. The bound on pending connections (below) limits what
    they hold, and who they are is proved inside the connection, by TESSERA's channels. A program that
    listens beyond loopback and does not check that serves everybody who can reach it.
  - *Your firewall* is yours: ManyTalk changes no setting. macOS and Windows may ask when a process
    first listens on a network address.
- **A per-launch session token.** 128 bits of operating-system entropy, 32 hex digits, made at
  start (since slice WS-MC3 by `manytalk serve` itself, apart from the image's body, and handed
  to the image). The tool page (`GET /`) is served only with `?token=…`, and the
  WebSocket upgrade (`GET /ws?token=…`) checks the token before anything else about the request
  (`403` before `400`); after that the connection is authenticated for its lifetime. The static
  scripts and style sheet under `/web/` are public; they are the files of the repository's
  `web/` directory and carry no secret. The comparison runs over every character so that timing
  does not reveal where a wrong guess diverges. Restarting the server rotates the token. A page that is
  still open then is refused like any other; it says so, and asks the person for the new address, for
  the server tells its token to nobody.
- **The token is shown once.** `manytalk serve` prints it to standard output in the line `serving
  http://127.0.0.1:<port>/?token=…` and nowhere else: not on standard error, not in the transcript,
  not in error messages (`mt-net` messages carry no addresses, tokens or payload bytes). The page
  keeps the token in the tab's `sessionStorage` and in the address bar (the URL is the credential:
  do not paste it anywhere you would not paste a password); the `Referrer-Policy: no-referrer`
  header and the `<meta name="referrer">` element keep it out of referrers. A server started in the
  background with its standard output redirected writes the URL, token included, into that file:
  keep such logs out of version control (`build/` and `serve*.log` are ignored) and out of anything
  you share. `manytalk serve --open` passes the URL, token included, to `/usr/bin/open`, whose
  argument is visible to local `ps` for a moment: that is the terminal's own trust domain (ADR-021
  G.4), and `--open` is off by default. On Windows `--open` runs `%SystemRoot%\System32\cmd.exe
  /d /c start "" <url>` (ADR-024 B.3): the URL is visible to your own processes while `cmd.exe`
  runs, and a browser that `start` launches keeps it in its command line for as long as it runs;
  on a machine that audits process creation with command lines (Security event 4688 with
  command-line logging, or Sysmon), the event log keeps `cmd.exe`'s command line, token included,
  for as long as it keeps its events, readable by the machine's administrators. Where such auditing
  is on, open the printed URL yourself rather than with `--open`. The same holds for `manytalk mcp
  --open` and its `--browser on`, the Claude Code plugin's `browser` option (slice WS-CC3), which
  launch the browser the same way once per server, on the browser tools of the agent's image —
  a URL of any other shape than `http://127.0.0.1:<port>/?token=<32 hex digits>` is never handed
  to the launcher, since the image's setup answers it —: leave that option off on such a
  machine. `--token-file <file>` (slice
  WS-MC3) also writes the URL, token included, to that file, for a script: created afresh,
  readable by its user alone (mode 0600 on POSIX; a directory it makes 0700), written before the
  serving line and removed at a clean stop — after a kill or a crash, by the next start (slice
  WS-K53; below) —; it replaces only an empty file or one manytalk wrote.
- **`Host` and `Origin`** (ADR-035 D.3; slice WS-MC3), a second line against DNS rebinding: every
  request — the page, the assets, `/ws` and `/mcp` — must name the server in its `Host` header,
  `127.0.0.1:<port>` or `localhost:<port>`, else `403` before its token is read: a page that DNS
  rebinding pointed at the loopback names its own host. A `/ws` upgrade, and a request to `/mcp`,
  carrying an `Origin` other than the server's own (`http://127.0.0.1:<port>` or
  `http://localhost:<port>`) is refused `403`; browsers send one on every upgrade, MCP clients none. The page
  opened at `localhost` with its token is sent on to `127.0.0.1` (`307`), where the server listens: a
  browser may ask `[::1]` first for `localhost`, and would present the token to whoever listens there
  by then.
  The token still decides; these make a rebinding page fail first.
- **A session id per tab** (M8, slice WS-E9.0; the administrator's decision D42). Every tab's
  session of the tools has an id of its own — 16 bytes of operating-system entropy as 32 hex digits,
  made as the token is and compared in constant time (`SessionToken`) — so that a reload reattaches
  to the session instead of starting a new one. The server sends it once per connection, in the
  first frame of the authenticated WebSocket (`session.attached`); the page keeps it in the tab's
  `sessionStorage` (`manytalk.session`), never in the page's text, and presents it as the `session`
  query parameter beside the token when it connects. It grants reattaching to that one session —
  its socket, its evaluation and the objects its evaluations answered —, which the token already
  grants, and nothing more: it is valid only together with the server token (an upgrade without the
  right token is `403` whatever id it presents), and an unknown id starts a new session. It lives as
  long as its session: a session whose tab is gone ends a minute after its connection closed, or
  after its running evaluation and another minute, or when the server stops or another tab ends it
  (`server.cancelConnection`); restarting the server makes every id unknown. A second tab presenting
  the id — Chrome's Duplicate tab copies `sessionStorage` — takes the session over, and the first is
  told so. The server never prints, logs or shows an id: `printString` hides it, no diagnostic
  answers it, and the browser checks never read it.
- **No credentials, tokens or image contents in logs.** The server writes no log; transcript
  output goes to the subscribed browser sessions only, never to the terminal. `manytalk mcp` (below)
  is the exception by design: its Transcript goes to standard error, which an MCP client may keep in
  its logs.
- **Browser hardening.** Every response carries `Content-Security-Policy: default-src 'self';
  connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none';
  frame-ancestors 'none'`, `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` and
  `Referrer-Policy: no-referrer`; the page uses no inline script or style, no external resource
  and no shadow DOM, so nothing but the served files runs in it.
- **No file access by default.** The image reaches the file system only through primitives that the
  CLI refuses unless the command line grants a directory: `fileRead` and `fileWrite` under `manytalk serve
  --assets-dir <dir>` (reads), `--sources-dir <dir>`, or `--project <dir>` of `serve` and `mcp` (reads and
  writes), and with a project the change journal's (both below); under `--assets-dir` it reads files inside
  that directory only (paths are canonicalised and must stay under it), and only the twelve asset
  files of the page (thirteen request paths) are ever mapped to files. For TESSERA also through
  the data directory's seven primitives, which `manytalk run --data-dir <dir>` and `manytalk test`
  grant one directory each, and through the key directories' nine, which never answer what a file
  holds (both below).
- **One data directory, on request** (ADR-T01 F row H5, slice
  tessera-hood-data). `manytalk run --data-dir <dir>` grants the image one directory to read and
  write files in (`SystemData`: append, with a sync when asked, ranged reads of at most 16 MiB a
  call, sizes, listings, deletes of files, atomic replaces and truncates), for TESSERA's file store;
  the directory is made when it is missing, opened when the process starts and held open.
  Every path the image names is relative to it — one to four plain names of ASCII letters, digits,
  `.`, `_` and `-`, never `.` or `..`, checked before any I/O —, and each is opened in the open
  directory before it, never through a link (slice tessera-hood-nofollow): a symbolic link anywhere
  on the path, a junction on Windows, is refused, so nothing outside the directory is read, written
  or deleted, also when another program swaps a directory for a link while an operation runs. A hard
  link is a file like any other and is not told apart: who may write into the directory can still
  put a file of theirs there. `manytalk test` grants every run a fresh scratch
  directory, owner-only on Unix, in the system's temporary directory, removed with its files when
  the run ends; `serve`, `mcp` and every other command grant none. The grant is the process's, to
  every process of the image, as `fileWrite`'s is: point `--data-dir` at a directory the node
  owns, never at one holding other files, which code in the image could then read, replace or
  delete.
- **Private keys in files, by name, on request** (ADR-T01 F row H8, TESSERA's
  decision T69, slice tessera-hood-trust). `manytalk run --keys-dir <dir>` grants the image a
  directory of private keys and `--secrets-dir <dir>` one of enrollment secrets; `manytalk test`
  grants every run scratch ones, removed at its end; `serve`, `mcp` and every other command grant
  neither.
  - *Where they are.* One file per key or secret in the directory given, and nowhere else: no
    primitive answers one, so none is in the image, its heap, a log, a checkpoint or a Transcript. The
    process reads a key for one operation and overwrites it in memory afterwards.
  - *Who can read them.* **They are not encrypted by ManyTalk: who reads the file has the key.**
    The directory is made `0700` and each file `0600`; an existing directory that its group or others
    may enter, or that is another user's, is refused. That leaves the user the process runs as, with
    every program they run, the administrator, and whoever holds the disk, a backup or a snapshot.
    Encrypt the disk, and keep the directories out of backups that others read. An access control
    list beside the mode is not looked at. On Windows a directory ManyTalk makes is given to its
    user, `SYSTEM` and the Administrators; the rights of an existing one are not looked at.
  - *Two directories*, so that they can stand apart: a suspected key can be changed only where its
    disclosure did not reach the enrollment secret as well; who has both can take the machine's
    identity over (TESSERA §6.5.3).
  - *What the image can do.* The grant is the process's, to every process of the image: any code in
    it can sign with a key by its name, make and destroy keys, though it cannot read or copy one. A
    key directory may not lie in the data directory or hold it, where the image could.
  - *Destroying a key* removes its file; what the device keeps of it is not overwritten.
- **Third-party cryptography** (ADR-007's amendment of 2026-12-24). The
  algorithms are those of RustCrypto and dalek and TLS is `rustls`: the program links 51 crates at most per
  platform, with exact versions, listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). The
  post-quantum ones (`ml-kem`, `ml-dsa`, `slh-dsa`) were never independently audited, by their own
  statement; machine signatures and the key exchange pair each with a classical algorithm, and both
  must hold. A fix of a crate reaches you as a release of ManyTalk.
- **Secured connections, when the image asks for them** (ADR-T01 F row H8,
  slice tessera-carrier; ADR-008's amendment). Code in the image can carry a connection of its own
  over TLS 1.3 (`NetSocket >> secureAs:`), one version, one key exchange (X25519MLKEM768), one cipher
  suite; beyond loopback it must. Neither `serve` nor `mcp` does.
  - *It does not say who the other end is.* The certificate is made at the process's start over a key
    of its own and proves nothing, and none is checked. What a connection's two ends can prove to
    each other, they prove over its binding (`exporterFor:`), which no other connection shares; until
    then whoever connected may be anyone, or stand between the two.
  - *No byte in the clear.* A connection is secured before its first byte or not at all. No read
    answers a byte before the handshake is over, or after the connection failed, and no write sends
    one. There is no resumption, no ticket and no early data.
  - *An end is told from a cut.* A connection that ends without its peer's closing word fails the
    read, once what came before is read; the peer's own end answers an empty one.
- **A bound on connections that have not opened yet** (ADR-T01 F row H7, slice
  tessera-carrier). An image can hold its listeners to a rule (`NetListener >>
  pendingPlaces:deadlineMillis:`): so many connections pending at a time, each closed by the process
  at its deadline unless the image said that it opened. Who only connects, stops in the middle of a
  handshake or sends a byte a second holds one place until then and no thread. While all places are
  taken a new peer waits, so a program that can reach the port and keeps them taken can still delay
  the others.
- **Code modification through the tools** (M7, ADR-021 C, D.8). The browser saves and removes
  methods and defines, changes, versions and removes classes and packages, each change one request
  to `PackageManager`, the image's one writer of code modification, and refused before effect when
  it does not compile, is stale or is refused by the classifier. This changes nothing about remote
  code execution: evaluating code in the workspace already grants everything these operations do,
  so the editing half adds no privilege; the Content-Security-Policy and the other headers, the
  token flow, the loopback binding and the one task per connection stay as they are, and the
  editor is a plain `<textarea>` (no inline script or style, no new kind of asset). The edits live
  in the running image and vanish with it, since no image is saved at run time, unless
  `--sources-dir <dir>` grants the one directory below (the administrator's decision D37, question
  9). Since M8 the browser's Implementors and Senders (`code.implementors`, `code.senders`; slice
  WS-E9.1) read the image's code as its other `code.*` reads do, through `PackageManager`'s
  selector index, and change nothing.
- **Level 0 grants nothing** (M8, ADR-022 A.1; M9, ADR-028). `manytalk serve --level0` runs
  restricted Level 0 in every connection's doit: an execution strategy, not an authority — a
  speculative attempt reads only immutable data and its own allocations, publishes nothing and
  performs no effect before it is accepted, and every execution's committed projection is a
  permitted reference trace (§21.4) —, so the flag grants nothing that evaluation does not already
  grant. `manytalk serve --level0=broad` changes how a doit executes, not what it may do — each
  store of a segment is checked under the process's authority at its position, a release fails on
  an authority change since, nothing is published before its release and nothing of a recovered
  segment ever (ADR-028 D.3 step 1, E.2) —, so it grants nothing that evaluation does not already
  grant either.
- **One directory the image may write, on request** (M7, ADR-021 D.6, D.8). `manytalk serve
  --sources-dir <dir>` grants the image the Tonel files of one directory — the working copy of
  `corpus/` the image was built from — so that the browser's changes rewrite them:
  `fileWrite` writes exactly `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and
  `<Package>/package.st` one level under the canonicalised directory (no `..`, no symbolic link out
  of it, no other file name), a whole file at a time through a temporary file created exclusively
  beside it, never inside a transaction, and deletes nothing. Without the flag the image cannot
  write a file. Whoever holds the session token already controls the image (remote code execution by
  design); with the flag they can also rewrite the sources in that directory, and nothing else:
  point it at a working copy under version control and read the diff before committing. Since
  slice WS-MV5 (ADR-035 K.7, K.8) the host compares every write with what the image last read,
  wrote or took in there and refuses one over a file changed since — a hand edit, a checkout,
  another process —, so the image never overwrites work it has not seen. The host writes such a
  file itself: it compares the file before writing a temporary beside it, compares it again right
  before the rename — after the temporary is written and synced —, keeps the replaced file open
  and reads it once more after the rename, putting it back when it changed in place meanwhile. What
  remains is a file another process replaces by its own rename in the moment between that last
  compare, a read of the file, and this rename: std has no rename that refuses a changed target. The
  image reads the files back to show what changed on disk and takes it in only on the user's word
  (Load from disk…, `adopt_changes` after the user's approval): a file someone changed on disk is
  code the image compiles and runs once taken in, like any other source of the directory.
- **An application project's write-back is confined to the application** (ADR-035 B.4, B.5; the
  administrator's decision D119; slice WS-AP1). `manytalk serve --project <dir>` grants the
  project's sources root alone, under the same rules as `--sources-dir`, and refuses
  `--sources-dir` beside it. The host hands the image the names of the application's packages —
  the package directories under that root — and the sources writer writes the files of those
  packages, and of packages the browser defines, never a file of the kernel's corpus. Every change
  that would alter what the kernel defines is refused before effect, with the reason `kernel`:
  saving an existing kernel method under any category, filing a method into a kernel package,
  removing a kernel method or a protocol holding one, defining, moving, changing, versioning or
  removing a class of a kernel package, removing a kernel package, a class named like a global
  the image binds, and an extension of a kernel class whose selector a kernel superclass already
  defines — an override in effect. An extension of a kernel class may add only a selector the
  class does not understand from the kernel, filed under an extension category of an application
  package, and is written to that package's extension file. This is a rule of the tools, not a
  boundary against the token's holder, who can still evaluate anything in the image (`Behavior >>
  addSelector:withMethod:` included): such a change lives in the image alone and reaches no file,
  since the writer follows the tools' changes only. The kernel's corpus is read, never written;
  `#sources` resolved through its symbolic links must lie inside the project; and an
  application's build refuses a method the kernel defines, an extension that would override one a
  kernel superclass defines, and a class or `#globals` entry naming a global the kernel binds, so
  no override and no rebinding reaches the image from the files.
- **The MCP endpoint in the image** (ADR-035 C, D.5, E, J.9; the administrator's decisions D119
  and D122; slice WS-MC1a). The corpus package `Mcp-Server` holds the handler through which an MCP
  client — Claude Code — works in the image; `manytalk mcp` carries it over standard input and
  output (slice WS-MC1b) and `manytalk serve --mcp` over HTTP at `/mcp` with a token of its own
  (slice WS-MC3, below), and whoever reaches it controls the image as a browser tab does:
  evaluation is remote code execution by design. Its **read-only profile** (`--mcp-tools read`)
  lists and answers browsing, the transcript, `image_info`, the diagnostics, `notices` and `checkpoint` (an
  end intent, which writes the change journal and no code) alone — no workspace, no evaluation, no
  code change, no collection, no cancel —; over standard input it is a
  profile, not a boundary, and over HTTP, with the MCP token of its own, a boundary for an agent
  that never sees the page's token (D.5). Neither is a sandbox for an agent with a shell or file
  access under the user's account, which could read the page's token where it lies, start its own
  server on the project with every tool, or edit the sources: the guide's section on security
  ([Developing applications with Claude Code](docs/use/claude-code/permissions.md#an-image-that-claude-can-only-read))
  gives Claude Code's allow rules for the read-only tools, by name, and deny rules for the shells
  (`Bash` and, on Windows, `PowerShell`), for writes, for reads of the token files and for the
  plugin's own server, which serves every tool. Those rules hold back what they name, no more:
  they are no sandbox, and a tool or server they do not name keeps its own rules.
  Its **workspaces** are durable tool sessions opened by handle (`w` and 16 hex digits of
  operating-system entropy): a handle is a name, not a capability — every client of one
  endpoint may name every workspace — and each workspace's evaluator holds its inspected objects
  under its own authority, which another workspace cannot read (§28.2); at most eight are open and
  one idle for an hour is closed. Results are data: a print string, a source or transcript text may
  carry text an application took from outside, and the endpoint marks nothing as an instruction.
  A method an evaluation installs, or a global it binds, reaches no file and is listed as not
  written (F.3). Every change made through the tools and the package manager, every evaluation —
  with its source and outcome — and every change record passes one seam, `ChangeJournal record:`.
  What an evaluation changes through a code-modification primitive announces nothing and is not
  itemized — `SystemDictionary >> primAt:put:` and `primRemoveKey:`, `Behavior >>
  primAddSelector:withMethod:` and `primRemoveSelector:`, `Behavior class >> primDefine:`,
  `Class >> primBind` and `primUpdate:`, `ValueClass class >> primNamed:fields:…` —: the
  evaluation is recorded, its effects through those primitives are not, and recovery lists it by
  the code-modification epoch. An evaluation can also uninstall the recorder or bind another
  workspace's origin: the journal is a record for recovery, not a boundary against the endpoint's
  client.
- **The change journal and its snapshots** (ADR-035 J.3, J.8; the administrator's decision D122;
  slice WS-RJ1). Under `manytalk mcp --project` and `serve --project --mcp` the project's
  `build/journal/` keeps, for the last five sessions, **the sources of evaluations and their print
  strings — whatever an agent typed or an evaluation printed, secrets included** —, every code
  change with the source it replaced, the test runs' selections, and copies of the sources root's
  Tonel files at each unit's close (`store/`). The directory is created owner-only (0700, its files
  0600, on POSIX; on Windows, wherever the project lies, every start checks and repairs it —
  exactly the three entries a directory under the user's profile inherits, the user, `SYSTEM` and
  the Administrators, protected from its parent's; the user the owner of it and of all it holds;
  everything in it inheriting those entries alone —, since a project elsewhere inherits its
  drive's, which lets every authenticated user modify what is made there, and a step that fails
  leaves the session without a journal; on a file system without ACLs (FAT, exFAT) the journal is
  every user's to read, as standard error says at the start; slice WS-W2), a symbolic link or a
  junction where it or the journal is expected is refused, and
  the journal is appended through one handle opened at the start, capped at 256 MiB. No prompt
  text reaches it unless the administrator opts in through the plugin's configuration, and then a
  unit's label is the first line, cut at 80 characters. `build/` is git-ignored; remove
  `build/journal/` to forget the sessions. Recovery reads the journal, the manifests and the store
  as untrusted data — every line parsed and validated, a line that fails stopping the reading and
  set aside, a stored file checked against its hash, a restored path confined to the sources root's
  Tonel files as `fileWrite`'s are — and compiles a source found there under the session's rules,
  never evaluating it for being there: an evaluation is offered with its source, never run again.
- **Other writers' changes and the user's approval** (ADR-035 K.4; the administrator's decision
  D140; slice WS-MV3). A workspace's replies head **notices** of other writers' changes to code it
  read or watches — a method's new source among them, what a browser tab or another workspace
  wrote —: data, like every result, never an instruction; and its writes and evaluations wait until
  it has read them. A workspace's evaluation or test run that would install or remove a method
  another writer changed last is refused inside the evaluation (`CodeChangeConflict`, at the one
  install point), so that Claude saves it with `save_method`, which asks, and it cannot rebind the
  change journal's writer or origin to pose as another writer (`ChangeJournalBinding`, its
  `privateBind:` and `privateUnbind` included since slice WS-MV3b). Since slice WS-MV3b classes and
  globals are guarded as methods are: an evaluation's declaration, binding, header change, rebinding
  or removal of a class or a global another writer changed last — through the primitives' own
  selectors or its own `PackageManager apply:` —, or of a class one of whose methods another writer
  changed last, is refused with `CodeChangeConflict` before effect, and so are the tools' forms of
  `PackageManager apply:`, which name a writer; and an actor an evaluation spawns carries its
  writer and workspace into every turn and its turns' children — its initialization environment,
  which only its init turn declares, once, and only of bindings its spawner had, with their
  values (spec §13.3) —, as a future or a task inherits them, so that what it installs is checked
  as the evaluation's is. The change notifier takes only records of its own, of plain data, named
  after the notifying process's writer (since WS-MV3b's second review), so that no object an
  evaluation made reaches a tab's or the notifier's process through it. Since the administrator's
  decision D143 the **image's own code** — what the build loaded and nobody changed since: without
  a project every package the image was built with, under a project every package that is not the
  application's — counts as another writer's: an evaluation that would replace or remove one of its
  methods, or change, rebind or remove one of its classes or globals, is refused with
  `CodeChangeConflict`, and `save_method`, `define_class` and `remove_class` ask. Since slice
  WS-MV6 the privileged processes take **plain data alone** at their boundaries: the services a
  program can reach — the change notifier, the package manager, the Transcript, the change
  journal's recorder, the web server's listener, the sources writer — take a turn of their own
  protocol alone, every request's arguments told by their class without a message to them; what
  crosses back into the endpoint, a tab's session or the Transcript — a result's print string, an
  exception's text, an evaluator's reply — is a String, or a text saying what was answered
  instead; the inspector prints an object as the evaluation that left it; an evaluation claims no
  image code by a change record of its own or by naming the application's packages, which the
  host names once in a run; and an actor an evaluation starts, by any spawn, carries its writer.
  No change record a workspace's evaluation causes — through any announcing method, of any kind —
  makes it the writer of the image's code that exists: only what the install point found absent
  when it checked the change becomes its own. What stays outside (the administrator's decision
  D149): a message of a service's own protocol sent past its class side, which names whatever words
  its sender writes into it (a change record naming another writer or none, a tools' request to
  the package manager) — such a record naming the tools, `mcp`, a recovery or no writer makes the
  image's own code replaceable without an approval; a new method an evaluation adds to the kernel classes trusted by their
  class (`Behavior`, `Class`, `ValueClass`, `SystemDictionary`, `PackageManager`, `DynamicBinding`
  for the binding, `Actor` for the spawn); a primitive method a program compiles under a name of
  its own; an actor or service the evaluation did not start that installs code on its request; and
  an object a browser tab prints, which runs as that tab (ADR-035's WS-MV6 notes). **What this
  guards against** (D143): the notices, the
  gate and the approvals protect the user against the model acting on stale knowledge or
  overwriting the user's work by mistake. They are **not a sandbox** against a model that sets out
  to circumvent them — `evaluate` runs any code in the image the checks are written in —; the limit
  there is Claude Code's own permissions and the user's settings. A write that would
  replace a version another writer made — or re-create what another writer removed —, and
  `checkpoint`'s acceptance of files that differ from the image, **ask the user** by MCP
  elicitation in form mode: the dialog shows each target, who changed it and the two versions'
  difference — sources, never a credential —, and its answer reaches the image, not the model's
  tool calls. The answer is taken only from the
  client's own channel — a retry's `inputResponses` with the `requestState` the image issued
  (2026-07-28), the response to the image's `elicitation/create` from the same legacy session, or
  `tasks/update` of the approval task —, never from a tool's arguments. The `requestState` is 16
  bytes of operating-system entropy naming a record the image keeps — the tool, its arguments, the
  workspace, the targets as the user saw them —, consumed by the first retry that names it and
  forgotten after ten minutes, so that it is single-use and bound to that call and those targets
  (an accept to the files' contents as shown); a resumed write passes the files check and the gate
  again, and a cancelled call's approval goes with it. A client that declares no elicitation
  writes nothing such a write would replace. Within D.1's threat model all of this guards the
  user's work against an agent's mistakes, not against the endpoint's client: whoever holds the
  channel could answer its own dialog, as it can evaluate anything. **The dialog's limit** (the
  review of slice WS-MV3; the administrator's decision D142): Claude Code lets an `Elicitation` or
  `ElicitationResult` hook answer or change a dialog's answer without showing it ([its MCP
  page](https://code.claude.com/docs/en/mcp#respond-to-mcp-elicitation-requests), "To auto-respond
  to elicitation requests without showing a dialog, use the `Elicitation` hook"; [its hooks
  reference](https://code.claude.com/docs/en/hooks): `action` accept, decline or cancel with the
  form's `content`; both read 2026-11-24), and the Agent SDK's `onElicitation` callback does the
  same. Such a hook may come from any settings scope, another plugin or a repository's committed
  `.claude/settings.json` — which `claude -p` and the SDK trust without the folder's trust dialog —,
  and a model running with `bypassPermissions` can write one. The image cannot tell such an answer
  from the person's: **the approval holds only where no hook or callback answers the dialog.**
  Check your settings and plugins for `Elicitation` and `ElicitationResult` hooks before you rely
  on it, and never run Claude Code with `bypassPermissions` (`--dangerously-skip-permissions`)
  while this plugin is enabled. In auto mode a classifier model approves or blocks writes to
  protected paths such as `.claude/` in the person's stead ([permission
  modes](https://code.claude.com/docs/en/permission-modes), read 2026-11-24), so it could let a
  write that installs such a hook pass; `--restricted` keeps the classifier from approving them.
  **The browser page's approval** (the administrator's decision D142; slice WS-MV3b): where the
  browser tools serve the same image (`serve --mcp`, `mcp --web-port`), every approval is listed in
  each tab and may be answered there. The page's answer goes from the tab's session to the
  listener, which takes it only from a live tab presenting its session id (128 bits of entropy,
  compared in constant time), and from there to the endpoint, which settles it as the dialog's
  answer would; the first answer decides. No tool takes an answer, so no Claude Code hook and no
  MCP tool call of the model's can give it — what the page adds. What it does not add is a
  guarantee against an evaluation that sets out to subvert the image (D143): such code can run
  where the answer is taken. An evaluation's own process reaches neither the endpoint's record nor
  a tab's session id (§28.2), and since the slice's review none of the web server's sockets: the
  host binds every socket handle to the process that opened, accepted or connected it — an
  actor's turns as the actor — and passes it on only by a key its holder hands out
  (`netHandOver`, `netClaim`), so that an evaluation can neither take a page request from the
  listener nor write into a tab. The
  page needs its token, and **keeping it from the model is the user's settings' part**: a plugin
  has no permissions of its own, `manytalk mcp --web-port` always writes the page's URL with its
  token to its `--token-file`, and `serve` prints it. Start the server outside Claude's shell and
  deny the session reading the token file and running a shell (`Read(<the token file>)`,
  `Bash`, `PowerShell`; `docs/use/claude-code/permissions.md`); without them a model with a shell can read the
  token, open a tab of its own and answer there, and the page guards the approval against hooks
  answering the dialog only. An approval's number, which the page and an `approvalPending` reply show, is a name, not
  a credential; its `requestState` never leaves the protocol. **`--approve-in browser`** makes the
  page's answer the only yes: the dialog then offers `continue`, which holds the call up to a
  minute for the page's answer, and `keep`, so that a hook answering the dialog can decline or
  wait, never approve. Its limits: whoever holds the page's token holds the image (the baseline
  above) and can answer, and under `any`, the default, the dialog's limit stays as stated. Approvals expire after ten minutes, in the
  page too.
  `open_workspace`'s `client` (Claude Code's session id, which the plugin's prompt hook passes to
  `notices`) is a name, no credential: it chooses which workspaces the hook's count covers, and
  that count — numbers alone, no text — is all a hook adds to Claude's context. **Since the
  administrator's decision D144** (slice WS-MV7) it also names the writer: every workspace that
  passes the same `client` — every workspace of one Claude Code session, and that session after a
  restart, the change journal naming it on every line — replaces the code another of them wrote
  without asking, and every tab of the page is one writer, the browser. The other writers are as
  before: another session, the browser, files on disk and the image's own code are asked about and
  refused to an evaluation as stated above. A `client` is the model's word: a session that passed
  another session's id would be that session's writer, which is within the threat model above —
  a guard against mistakes, not against a model that sets out to get around it —; only a UUID names
  a session, so a placeholder left unexpanded names none, and a workspace without a `client` is a
  writer of its own. Over stdio the image binds a workspace to the session id the plugin's prompt
  hook reports through `notices` — Claude Code's own `${session_id}` —, so that a forked session
  (`--fork-session`) passing its parent's id from the conversation is a writer of its own
  (`clientRefused`). Over HTTP, before the hook first ran or with hooks off, the `client` is taken
  as given: a fork is then its parent's writer, its grant included. `image_info` names no
  workspace's `client`, so that no session's id reaches another session's model.
  **The grant** (D145): the approval of an overwrite asked for a session offers
  "replace, and don't ask again for this session"; the user's yes with it — the dialog's, or the
  page's, by the one answer path above, never a tool's argument — lets that session replace other
  writers' versions unasked while it has a workspace open in this image. It never covers the image's
  own code, never opens the gate, is kept in memory only (a restart ends it: it fails closed), is
  listed in the page's Approvals view, where Revoke — taken from a live tab alone, as an answer is —
  ends it, and under `--approve-in browser` is given in the page alone. A hook that answers the
  dialog could choose it, as it could choose `replace`: the dialog's limit above holds for it too.
  **One writer name** (the administrator's decision D146; slice WS-MV8): the plugin's option
  `writer`, `ClaudeMCP` by default (`manytalk mcp --writer`, `serve --mcp --writer`), makes every
  workspace any Claude Code session opens with its `client` the one writer `Claude Code <name>`:
  a later session, and **another session working at the same time**, replaces the code an earlier
  or a concurrent one wrote **without the dialog**, and a grant given in one session holds for
  every session under the name until its last workspace closes. That widens what one writer is
  from a session to every session the entry serves, by the user's choice of the setting; the
  notices still tell each workspace of the other's changes, and the gate, the base and the image's
  own code hold as before. Where people or unrelated tasks share an image, give each its own name,
  or type the word `session` in the option for a writer per session (D144; a cleared field may
  come back as the default). The name is no credential either: it
  is the setting's, not the model's — no tool argument chooses it —, and a session's `client`
  still binds the hook's count and the stdio binding as above. A change keeps the name it was made
  under in the change journal, so that a later start under another name, or none, asks about it.
- **`manytalk mcp`, the stdio host** (ADR-035 C.3, D.2; the administrator's decision D127; slice
  WS-MC1b). Its channel is the pipes of the process that started it: it needs no credential, binds
  no port and makes no token unless `--web-port` (or `--browser on`) asks, and its standard
  output carries the endpoint's messages alone: the host grants the channel to the process that
  serves the endpoint, and every other process — an evaluation, a browser tab's session, an
  application's test — is refused its two primitives before effect, so that none writes a forged response or request
  (`sampling/createMessage`, say) to the client or reads one of its requests. Everything else goes
  to standard error — the build's messages, the command's notes and the **Transcript**, whatever an
  evaluation prints, secrets included —, which an MCP client may keep in its logs; standard error
  passes a bounded writer thread, which drops what a client does not read, so that no client holds
  the image up by not reading it. With `--web-port <n> --token-file <file>` the browser tools serve
  the same image on 127.0.0.1, and the URL with the page's token goes to that file alone: created
  afresh, readable by its user alone (mode 0600 on POSIX; on Windows the directory's ACL), removed
  at a clean stop; standard error names the file, never the token. Keep the file outside every
  project, since an agent reads files under its working directory. With `--open` (slice WS-CC3)
  the file is optional: the URL then goes to the default browser alone, through the launcher's
  command line as `serve --open`'s does, and no file holds the token. `--trace-file <file>` copies
  every message in and out — sources, print strings and transcript text among them — to a file
  created the same way; it holds no token, since stdio has none. Under `--project` the command takes
  the project's lock (`build/mcp.lock`, the operating system's lock on the file, its pid inside; on
  Windows the lock is held on `build/mcp.held` beside it, so that the pid stays readable) and
  removes only the temporary files of writes whose process is gone. Since slice WS-MV5 (ADR-035
  K.7, K6 (b)) the lock is a marker that refuses no start: a process that finds it held serves the
  project read-only — every write into the sources root refused by the host, every code change by
  the image before effect —, keeps no journal and removes no file but its own image (the writer
  removes the images of read-only processes that are gone, and the temporaries); it names the holder from
  `build/mcp.lock` and `build/mcp.writer`, a plain file in which the holder says what it is and its
  port (no token, no path beyond the project's). The read-only floor protects the writer's files
  from a second writer, not the image from its user: whoever holds that process's token still
  evaluates anything in its own image. Since slice WS-MV10 (K.7) a read-only process takes writing
  over once the writer ended — the system's lock, which goes with its process, is what it tries,
  every two seconds; of two such processes the lock lets one win — and then writes as the writer
  did: who may write is still the one process that holds the lock. It writes no file at the
  take-over, and a file the writer before changed stays refused by the compare until it is taken
  in on the user's word (`adopt_changes`, Load from disk…); a change journal the writer left
  without its stop is set aside as the previous session — by every take-over, a browser-only
  server's included — and never recovered, neither under the running image nor by a later start.
  `SIGINT`, `SIGTERM` and, since slice WS-K38, `SIGHUP` are caught by a handler that stores the
  signal's number and one flag (`signal`, behind `mt-platform`'s `on_termination`; ADR-007's notes
  of 2026-11-20, 2026-11-21 and 2026-11-24).
- **`manytalk serve --mcp`, the HTTP carrier** (ADR-035 C.5, D.3, D.8; the administrator's
  decision D119, question 9; slice WS-MC3). The server makes a second token, the **MCP token** —
  16 bytes of operating-system entropy, made afresh at every start, neither reused nor derived
  from the page's —, presented only as `Authorization: Bearer <token>` on `/mcp` and compared in
  constant time, never in a query or a URL. Each token opens its own routes alone: the page's token
  on `/mcp` is a wrong token, `401` with `WWW-Authenticate: Bearer`; the MCP token on the page or
  `/ws` is `403`, so a leaked page URL opens no `/mcp` and a leaked MCP token no page. Under
  `--mcp-tools all` the MCP token grants evaluation, as the page's does: separate credentials, the
  same power over the image. The token travels only from **its file** —
  `--mcp-token-file <file>`, by default `~/.manytalk/tokens/<port>.mcp.token`, in the user's home
  and outside every project, since an agent reads files under its working directory without
  asking — through `manytalk mcp header`'s standard output into the client (Claude Code's
  `headersHelper`), and in the header of each `POST` over the loopback: never on a command line or
  in a process's environment, so no process listing shows it (listings show the file's path,
  which is no secret), and never on standard output or standard error, in the transcript, a reply
  or a log. The file is created afresh, readable by its user alone (mode 0600 on POSIX; the
  directory the command makes for it 0700; on Windows the directory under the user's profile
  inherits the profile's owner-only ACL — the user, `SYSTEM` and the Administrators, as slice
  WS-MC4 read it; a file named outside the profile takes its directory's access —), holds the MCP
  token alone
  and is removed at a clean stop — only while it is still the file this server wrote, holding its
  token, so that a second server given the same path keeps its own; one path for both tokens is
  refused. `SIGINT` (Ctrl-C), `SIGTERM` and, since slice WS-K38, `SIGHUP` (the terminal closed)
  remove it too (the administrator's decision D134, slice WS-MC3b): a handler that stores two
  atomics (D127's `signal`), a watcher thread that removes the files the server wrote and still
  holds and then ends the process as the signal would have — by `/bin/kill`, and where that cannot
  run, by an exit with 130, 143 or 129, an exit code its parent tells from the signal; on Windows
  (D139; slice WS-MC4) a console's Ctrl-C and Ctrl-Break and its closed window do the same through
  `SetConsoleCtrlHandler`, the process ending with `0xC000013A`. A server ended otherwise —
  `SIGKILL`, a crash, a console host that ends without its close event — removes nothing, and its
  files hold a token no server accepts any more. Since slice WS-K53 each token file — the MCP
  token's, a `--token-file`, `manytalk mcp --web-port`'s — has a holder record in
  `~/.manytalk/tokens/`: a file its writer holds the operating system's lock on for as long as it
  holds the token file, which the system releases with the process however it ended, and a record
  naming the file's kind, identity and path (no token; created as the token files are, readable by
  their user alone; a directory others may write into, or a record not its owner's alone, is not
  trusted, and nothing is removed for it). Every `serve` start, every `manytalk mcp --web-port`
  start and `manytalk mcp header` remove the files of every holder whose lock is free, each only
  while it is still the file written — never for a pid alone, which another process may have
  taken —, and `manytalk mcp header` refuses a token whose server is gone rather than print it.
  A token file whose holder cannot be told — written by manytalk 0.7.0 or earlier, or where no
  record could be made (no home directory, a file system without locks) — is left, and the starts
  name the default directory's: until it is removed, a client's helper still presents its dead token
  to whatever listens on the port, which then also receives the client's requests (their sources and
  arguments): another local process that took the port could read them. Stop the server with `stop`
  or its Stop server button, or with Ctrl-C, each of which removes the file. Under `--project` the
  server takes the project's lock (`build/mcp.lock`), as `manytalk mcp --project` does, so that one
  process writes a project's sources (slice WS-MC3b); since slice WS-MV5 a browser-only `serve
  --project` takes it too, as a marker that refuses no start (a second process serves read-only,
  above). A client without a helper may set the header from the file by other means; keep the token
  out of the project's files and the client's configuration. The legacy revision's `Mcp-Session-Id`
  scopes a client's request ids and names no state: it is no credential (the MCP token is), and the
  image's state is held in workspaces named by handles. Claude Code's debug logs may or may not
  record a helper's headers — unconfirmed until the administrator's session reads it (ADR-035 D.3)
  —: until then treat a debug log of a session attached over HTTP as holding the MCP token.
- **The supervisor and its child** (ADR-035 J.6; the administrator's decision D122, J4 (a), J5 (b);
  slice WS-RJ2). `manytalk mcp` and `manytalk serve --project --mcp` run the image in a child
  process of the same binary (`MANYTALK_SUPERVISED` in its environment), joined to the parent by
  a pipe pair only they hold; the parent keeps the client's channel, the lock, the signals, the
  token files and, under `serve`, the listening socket. The tokens reach the child through the
  pipe, never on a command line or in the environment, so no process listing shows them; the
  child writes no token file and prints no URL. Under `serve` the parent holds 127.0.0.1:`<port>`
  for the server's whole life and copies each connection's bytes to the child's private listener
  on 127.0.0.1 at a free port, which takes the same `Host`, `Origin` and token checks: no moment
  of a restart leaves the port to another local process, and the tokens stay, so a tab and Claude
  Code reconnect without new ones. The hop is authenticated both ways, with two secrets of 16
  bytes of operating-system entropy per child: the parent sends its secret first, which the
  child's listener (`mt-net`) reads before it answers anything, and the child answers with its
  greeting, which the parent compares in constant time before it forwards a byte — so no process
  that connects to the private port learns the greeting, and one that took a dead child's private
  port receives at most that dead child's parent secret, which opens nothing, never a request or a
  token; a connection that sends nothing holds one of at most 64 pending handshakes for a second
  and delays no other; the parent forwards only a connection that has sent its request (the
  bounded input below: one that has not costs the parent one descriptor and the child nothing); the
  parent stops routing to a child before it kills or stops it. A request the parent
  answers itself (one a dead child left unanswered, and only one the image would take: the MCP
  token presented, `Host` the held port) carries the restart's text alone, never a token. A crash or a hang is answered by killing the
  child (`SIGKILL`, `TerminateProcess`) and starting another, three times within ten minutes at
  most; the new image recovers from the change journal, which the parent never reads.
  `manytalk mcp --web-port`'s browser listener stays the child's. Since slice WS-MC5 the page's
  token is the parent's, drawn once and handed to each child through the pipe like the others, and
  a restart — or a rewind — binds the port again under it, so that an open tab reconnects; in
  between a local process could take the port and receive the tab's reconnection, its token among
  it. The new image then takes a free port under a fresh token, so that a token so learnt opens
  nothing (a port the command named, `--web-port <n>`, is never given up at the first start: held,
  it fails the start); a process that took the port and gave it back before the new image bound
  it would hold a token that still opens the page (`serve --project --mcp` holds its port and has
  no such moment). The plugin's `browser` option is for a machine of one's own, as its launcher's
  argument already says (above).
- **An application's code never runs privileged** (ADR-035 B.7, D119 question 5 (a)). `manytalk
  build --project` boots the kernel alone — the privileged boot process initialises and seals the
  kernel's classes and sends no message to an application class, whose methods are not installed
  yet — and then, in a load step, installs the application's methods, builds its classes'
  facilities as a run-time class's are built and runs their class-side `initialize` in ordinary
  processes, under the boundary rules every run-time class's `initialize` meets; the host seals
  their class sides afterwards. An application's defect is therefore never a defect of the image's
  shared region 0.
- **Bounded input.** Request heads above 16 KiB, bodies above 1 MiB and WebSocket messages above
  the frame limit are refused. A connection that has sent no request never reaches the image
  (slice WS-RJ3; ADR-035 C.5, D.3): the port answers it only once its whole head has come, or a
  line of it presenting a token of the server's, and until then it waits without a task, at most a
  quarter of what the descriptor limit leaves once 64 descriptors are set aside (48 at macOS's
  default of 256, 8 to 64), for ten seconds each, the oldest closed first, unanswered — so a local
  process without a token that opens connections and sends nothing takes neither the server's
  descriptors nor its accept, as a hundred a second did within seconds before. An accept that
  finds no descriptor free closes a waiting connection for the next one or waits, and the server
  goes on serving. Only `/mcp` reads a body: every other route refuses a request that declares one
  before a byte of it is read, and a body or a payload is read in time proportional to its length
  (slice WS-MC3b: before, each 4 KiB chunk copied the whole buffer again, and a 1 MiB body —
  without any token, on any route — held its connection's task for about twelve minutes).
- **One task per connection** (M2, ADR-011 H.5), **a listener actor** (M3, ADR-017 J), **two
  processes per session** (M8, slice WS-E9.0). Each connection is served by its own task, which
  imports nothing but values, shared references, a class and the listener actor's reference, and
  which becomes its tab's session's front process or hands its socket to the session whose id it
  presented; the session's evaluations run in the turns of an evaluator actor of its own, so an
  evaluation that never returns holds up its own workspace and inspector only, is cancelled from
  the Processes view (`server.cancelEvaluation`, which reads nothing of the evaluation and cancels
  it through the session that started it), and the processes tool shows every task. The
  diagnostics it exposes (`diag.processes`:
  pids, bands, states, wait kinds, step counts, ledger counts; `diag.actors` and
  `diag.waitChains`: actor names, lifecycle states, queue and turn counts, the pids of turns and
  of the processes they wait on — never actor contents, §31.1; since M4 `diag.grants`: the kinds,
  grant classes, states, depths and coverage kinds of every live lease and the kinds, states and
  member counts of every live task scope, collection and reduction, with the pids and process
  names of their holders and owners — never contents, §31; since M5 `diag.attempts`: the pid,
  process name, retry count, state, wait kind and read-set, redo and undo sizes of every live
  transaction — never contents, locations or versions, §31, §4.16.7; since M7 `diag.collections`:
  the collector's counts and pause times, and in `diag.grants` each lease's region kind and
  diagnostic id, never an address; since M8 `diag.workers`: the executor and its workers by
  number — the busy ones, those running a speculative attempt, the idle ones polling or asleep —,
  and in `diag.processes` each process's Workers column, how many workers run it, its speculative
  attempts and its structured operations' members, a count per process (the administrator's decision
  D43; slice WS-E9.2); `diag.levelZero`, the session's Level 0 mode and counts, since M9 with the
  chain's fifteen counts (ADR-028 R.1), and under `serve --level0` and `serve --level0=broad` in
  `diag.attempts` the speculative attempts, each with its owner's pid and name, its state, its
  method's class and selector and the slot of its owner's table — never a value, a location or a
  worker, §21.6) are available to anyone who holds the token, which already grants evaluation; they
  reveal no worker identity, record index or other process's priority, and a value the session does
  not know is answered as its class name, never printed.
  The region and lease inspector's logical part (`lifecycle.regions`, M4) describes only the
  regions the session's own evaluations created and answered — at most 16 per session, kept until
  the session ends — through the owner-only protocol. Since M8 `lifecycle.actors` lists the actors
  the session holds a handle for — its evaluator, the listener, the sources writer and at most 16
  the session's evaluations answered — as their holders see them (name, role, state, the current
  turn's pid), and `lifecycle.closeActor` closes one through its control only where the session's
  process is the control's principal (§15.7; ADR-017 E.2): an actor an earlier evaluation spawned
  is listed, never closable from the page. Since M7 the inspector
  (`inspect.object`, `inspect.fields`, `inspect.id`, `inspect.release`, and since M8
  `inspect.elements`' pages of indexed elements; ADR-021 D.3) reads only
  what the session may read of the objects its own evaluations answered (since M8 in its
  evaluator actor's turns, whose authority is the actor's) — the class,
  the print string, the hashes, the descriptor, the named fields and the indexed elements, the
  numeric object ID only on request (§2.5) — under the session's own authority, so another
  principal's object answers `notReadable` and never its contents (§28.2); `diag.owner` names an
  object's owning domain, with a pid or an actor's reference hash, never a worker, a tag or an
  address (§31).
- **Stopping** (M3, ADR-008). `server.stop` stops the server from the page; like every operation
  it needs the authenticated WebSocket, and whoever holds the token can already end the process
  by evaluating code, so it grants nothing new. From the terminal, a line `stop` or the end of
  standard input stops the server only when standard input is a terminal, a pipe or a socket —
  never when it is `/dev/null` (`NUL` on Windows) or a file, so a server started in the background
  keeps running until it is stopped deliberately. A clean stop cancels every connection task,
  closes the listener and exits with status 0; nothing is written to the image. Since M7 (ADR-021
  D.5) `server.cancelConnection` — **Cancel…** on another tab's row of the Processes view —
  cancels that tab's connection task through the cancellation capability the listener already
  holds for `server.stop`, refuses the asking tab's own task, and reads nothing of the cancelled
  process (§28.2); a failed evaluation's logical stack, the error-report viewer where a debugger
  would be, names the classes and selectors of the session's own process, never values.
- **The System reporter** (slice WS-E10.2; the web tools' System view). `diag.system` answers in
  one reply what the session runs with and what its heap does: the runtime options in effect (the
  executor and its workers, the seed, Level 0's mode, the ledger's and the mailbox's capacities,
  the heap's ceiling or fixed size, the copy threads and the compaction setting in force), the
  heap's words, pauses, compactions and switches, the count-up's record and the ledger's, actors'
  and weak references' counts — counts, sizes and times, never an address, a worker's identity or
  another process's contents (§31). `system.collectGarbage` runs one collection, plain or
  compacting. `system.set` changes two of the collector's settings while the session runs, the
  copy threads (`RuntimeDiagnostics copyThreads:`, at most the processors the process may use less
  one, but the start's count) and the compaction setting (`compactionSetting:`; `never` only where
  the heap holds what `never` from the start would). Both selectors are open to **any code of the
  image**, not only to the page: an evaluation, a test, a package's code. Their effect is the
  session's, process-wide, persistent until set again and not rolled back by a transaction, and
  it changes no reference semantics, only where and how fast the collector works. So whoever
  evaluates code can make collections slower or more frequent, as allocating can; they cannot take
  `never` where the heap holds more than `never` from the start would, take more copy threads than
  the bound, or read anything new. By the administrator's decision D120 they stay open to the
  image's code, documented here, the run-time count bounded; no capability guards them.
- **No TLS** in the baseline: the traffic never leaves the machine. What TESSERA adds
  is for connections the image secures itself (above), not for the server's.

Known limits (ADR-008 implementation notes): an authenticated user can spawn as many tasks as the
admission ledger admits and as many actors as the actor table holds at once (`--ledger-actors`,
4096 by default). A closed actor's record is reclaimed once nothing refers to it (ADR-017
amendment "M4 slice 0"), and since M8 an idle actor that nothing reaches any more — one spawned
from the workspace and never closed, say — is reclaimed by the next collection, a spawn that finds
the table full collecting once before it refuses (§4.12.4; ADR-023 D.4, slice WS-W2.3). An actor something
still reaches lives on — a reference kept among a session's evaluation results or inspected
objects, a subscription —, a busy actor stays, and two actors left in a request cycle stay
deadlocked, busy and never reclaimed — a self-inflicted exhaustion, not a privilege escalation, as
evaluation already is. The Symbols an evaluation interns no longer accumulate: the symbol table
drops those nothing uses (ADR-023 D.3).

Do not expose the server to a network. If remote access is needed, tunnel it (for example over
SSH) and treat the tunnel as granting shell-equivalent access.

## The image, the archive and what runs

- **An image is code.** `manytalk run`, `test` and `serve` load the image named by `--image`, else
  by `$MANYTALK_IMAGE`, else `build/kernel.mtimage` **in the working directory**, else
  `kernel.mtimage` next to the executable (ADR-021 G.1; `docs/maintain/development.md`). The working
  directory comes before the executable's own image, as it always did: do not run these commands
  in a directory you do not trust, or name the image with `--image`. Whoever can replace
  `kernel.mtimage` or `corpus/` next to `manytalk` runs code in your image — the same trust as
  replacing the binary itself —, so keep the unpacked archive where only you can write.
- **Code an image runs keeps out of the runtime's own structures, not out of your machine.** An
  evaluation, a test or an application runs with all its process's authority, and any method may
  name any primitive. What the runtime guarantees is its internals' integrity (§28.2, §28.3):
  classes, method dictionaries, compiled code, contexts, region controls and the handles of
  leases, tasks, transfers, scopes, shared storage and actors are taken by the primitives that
  use them only when the runtime made them, so an object forged by `basicNew:` to look like one
  neither reads nor writes what it names, and no method is installed or block run whose bytecodes
  the verifier did not accept (slices WS-K33, WS-K34). One gap is open: a closure's copy given
  another context of its own process, both the runtime's, writes that context's argument slots,
  which reflection refuses (§6.8.1, §6.8.4) — within the process's own activations. It is not a
  sandbox: the host primitives an image may use are the boundary, as above.
- **Compiled code** (since 0.8; ADR-036 C). Under the parallel executor the JIT writes machine code,
  compiled by its templates from bytecodes the verifier accepted, into one region per session,
  never writable and executable for one thread at once (W^X): on macOS one readable, writable and
  executable `MAP_JIT` mapping, which Apple silicon never lets a thread write and execute at once —
  the compiling thread switches its own write protection off for a copy and on again
  (`pthread_jit_write_protect_np`), the other threads executing meanwhile —; on Windows one section
  mapped twice, a view writable for the compiler and a view executable for the workers, neither
  both. Where the system refuses executable memory — `MAP_JIT` under a hardened runtime without its
  entitlement, Arbitrary Code Guard on Windows — the session runs interpreted, saying so where the
  session asked for the JIT or the build makes regions. The reference executor (`--reference`, and the
  default of `test`, `mcp` and `verify --fixpoint`), a Level 0 session and `--jit off` make no region.
- **The release archive** `manytalk-<version>-macos-arm64.tar.gz` (`scripts/package.sh`) is
  unsigned and not notarised (the administrator's decision D37, question 15); its SHA-256 is
  published beside it (`<archive>.sha256`). Check the digest before you remove the quarantine
  attribute that the [Gatekeeper note](docs/use/installing.md#gatekeeper) describes. The archive carries the program, the image, the
  generated third-party notice and otherwise only tracked files of the release commit; `manytalk verify corpus kernel.mtimage` proves that the image in
  it was built from the sources in it. The Windows archive, `manytalk-<version>-windows-x86_64.zip`
  (ADR-024 E.1, E.2), is unsigned too (the administrator's decision D52), with its SHA-256 beside
  it: check the digest (`Get-FileHash`) before you `Unblock-File` the zip, as the
  [SmartScreen note](docs/use/installing.md#smartscreen) describes. Under Smart App Control Windows refuses it outright; turning that off
  is the user's decision about the whole machine, not one this archive should make for them. The Linux archive,
  `manytalk-<version>-linux-x86_64.tar.gz` (from 0.12 on), is unsigned as well, and no system asks about it: check its digest
  (`sha256sum -c`). Its program is linked in a container of AlmaLinux 8, whose image is named by its digest in
  `scripts/linux-build.sh`; the linker there comes from that distribution's signed packages.

## Supported versions

Only the current series is supported (the administrator's decision D45, 2026-10-29).

| Version | Supported |
|---|---|
| `main`, from which ManyTalk 0.12 will be cut | not a release: security fixes land here first |
| 0.11.x — ManyTalk 0.11, the tags `v0.11.0`, `v0.11.1` and `v0.11.2` | yes, by its latest version, 0.11.2: security fixes are taken over from `main` into a branch at the tag, and ship in the next 0.11.x archive. 0.11.0 has a fault of isolation that 0.11.1 repairs (a unit of which a part is lent); with both, Claude Code could take in changed files without your yes, and replace a new class's methods without asking, which 0.11.2 repairs |
| 0.10.x — ManyTalk 0.10, the tags `v0.10.0`, `v0.10.1` and `v0.10.2` | no: its support ended with the cut of 0.11.0; upgrade to 0.11.x and rebuild your images (`manytalk build`). Who stays on it for a while takes 0.10.2: 0.10.0 and 0.10.1 have faults by which a recursion without an end or a large number ends the program, and 0.10.0 faults of isolation too |
| 0.9.x — ManyTalk 0.9, the tags `v0.9.0` to `v0.9.3` | no: its support ended with the cut of 0.10.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.8.x — ManyTalk 0.8, the tags `v0.8.0`, `v0.8.1` and `v0.8.2` | no: its support ended with the cut of 0.9.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.7.x — ManyTalk 0.7, the tag `v0.7.0` | no: its support ended with the cut of 0.8.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.6.x — ManyTalk 0.6, the tag `v0.6.0` (its MCP commands a preview) | no: its support ended with the cut of 0.7.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.5.x — ManyTalk 0.5, the tag `v0.5.0` | no: its support ended with the cut of 0.6.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.4.x — ManyTalk 0.4, the tag `v0.4.0` | no: its support ended with the cut of 0.5.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.3.x — ManyTalk 0.3, the tag `v0.3.0` | no: its support ended with the cut of 0.4.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.2.x — ManyTalk 0.2, the tags `v0.2.0`, `v0.2.1` and `v0.2.2` | no: its support ended with the cut of 0.3.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| 0.1.x — ManyTalk 0.1, the tag `v0.1.0` | no: its support ended with the cut of 0.2.0; upgrade to 0.11.x and rebuild your images (`manytalk build`) |
| the milestone states before 0.1 (M0–M6) | no |

## Reporting a vulnerability

Security contact: [incident@hyper-go.com](mailto:incident@hyper-go.com) (the administrator's
decision D41, 2026-10-29). Report a vulnerability to that address privately rather than in an issue.
