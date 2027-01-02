# 11. The web server, its sessions and the sources

**Modules:** `corpus/Web-Server` · `corpus/Web-Tools/ToolSession.class.st` · `corpus/Web-Tools/ToolEvaluator.class.st` ·
`corpus/Web-Tools/EvaluatorRequest.class.st` · `corpus/Web-Tools/SourcesWriter.class.st` ·
`corpus/Web-Tools/WebTools.class.st` · `corpus/Mcp-Server/McpHttp*.st` · `crates/manytalk/src/serve.rs` ·
`crates/manytalk/src/sources.rs` · `crates/manytalk/src/sources/walk.rs` · `crates/manytalk/src/takeover.rs` · `crates/manytalk/src/token_holders.rs` ·
`crates/mt-net/src/admission.rs` · `crates/mt-net/src/handshake.rs` · `crates/mt-net/src/sources.rs`

The image serves its own tools. `manytalk serve` binds a port on `127.0.0.1` and runs a server that is written in ManyTalk;
Rust contributes the sockets, the files and the clock, and knows of no connection and no session. This part says how a
request becomes a session, what a session is made of, how agents reach the same image, and how the image and the files on
disk are kept in step. The messages themselves are [part 12](web-protocol.md); what the operations do with the code is [part
10](web-tools-and-mcp.md). The design records stand [with the tools' development](../../maintain/web-tools.md#records), and
the threat model in [Security](../../../SECURITY.md).

- [The routes](#the-routes) · [Tokens and origins](#tokens-and-origins)
- [The listener](#the-listener) · [A connection](#a-connection) · [A session](#a-session) · [When the connection
  ends](#when-the-connection-ends) · [Cancelling](#cancelling) · [The transcript](#the-transcript) · [Stopping](#stopping) ·
  [What follows from this](#what-follows-from-this)
- [An agent's workspace](#an-agents-workspace) · [The MCP endpoint at `/mcp`](#the-mcp-endpoint-at-mcp) · [Services for other
  programs](#services-for-other-programs)
- [Writing the sources](#writing-the-sources) · [Files that change outside the image](#files-that-change-outside-the-image) ·
  [A second process](#a-second-process)

## The routes

`HttpServer` and `HttpRequestHandler` speak HTTP/1.1 and WebSocket (RFC 6455).

| Request | Answer |
|---|---|
| `GET /?token=…`, `GET /index.html?token=…` | `200`, the page |
| `GET /web/app.js`, `/web/style.css` and the page's other files | `200`, the file with its media type. They need no token: they are the same files as in the repository |
| `GET /ws?token=…` with the WebSocket's headers | `101`, and then frames, the first being `session.attached` |
| `GET /ws?token=…&session=<id>` | the same; the socket goes to the living session that the id names, or else to a new one |
| `POST /mcp`, `DELETE /mcp` under `--mcp` | [the MCP endpoint](#the-mcp-endpoint-at-mcp) |
| `GET /favicon.ico` | `204`. There is no icon, and the browser's console stays quiet |

And what is refused, in the order in which it is checked:

| Request | Answer |
|---|---|
| a head above 16 KiB | the connection is closed without an answer |
| a malformed head | `400` |
| a `Host` other than `127.0.0.1:<port>` or `localhost:<port>` | `403` |
| a method other than `GET`, but for `/mcp` | `405` with `Allow: GET` |
| a `GET` that announces a body | `400`, and no byte of the body is read |
| `/ws` with an `Origin` that is not the server's own | `403` |
| `/`, `/index.html` or `/ws` without the right token | `403` |
| `/` or `/index.html` with the right token and the `Host` `localhost:<port>` | `307` to the same page at `127.0.0.1`, [its home](#tokens-and-origins) |
| `/ws` without the WebSocket's headers | `400` |
| any other path, `/mcp` without `--mcp` among them | `404` |

Every ordinary response closes the connection and carries these headers:

```
Content-Security-Policy: default-src 'self'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none'; frame-ancestors 'none'
Cache-Control: no-store
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Connection: close
```

The page repeats the policy in a `<meta>` element, without `frame-ancestors`, which works as a header only.
`default-src 'self'` forbids scripts and styles inside the page, which is why its custom elements build plain DOM and take
their looks from `style.css`. `connect-src` names the WebSocket, for some browsers do not count `ws:` under `'self'`. Nothing
comes from outside, and there is no build step.

A connection that has not sent its head, or a line with the right token, does not reach the image at all: [the host keeps it
waiting](../../use/cli.md#token-files-a-kill-leaves), and closes the oldest when too many wait.

## Tokens and origins

- **The page's token** is 16 bytes of the operating system's entropy as 32 hex digits. The command makes it at every start,
  apart from the image, prints it once in the URL, and hands it to the image. It is checked before anything else about `/ws`,
  and then the connection is authenticated for as long as it lasts.
- **The id of a session** is made in the same way, by the image. The page keeps it for its tab and presents it beside the
  token. The token is checked first, so the id grants nothing that the token does not.
- **The MCP token** is a third one. It opens `/mcp` alone, and there the page's token is a wrong one.
- `SessionToken` holds such a text. It is a value, compared by content. `matches:` compares every character, so that the time
  tells nothing of a wrong guess, and its `printString` never shows the text.
- **The `Host` rule** is the second line against a foreign page that had its name resolved to this machine: it names its own
  host and fails before its token is looked at. **The `Origin` rule** refuses a WebSocket or an MCP request from another
  site's page.

The page takes the token from its own address, which stays in the address bar so that a reload works. If a page has no valid
token when it first connects, it shows a field for one.

**The page is at home at 127.0.0.1.** The server listens there alone, while `localhost` may mean `[::1]` as well, which a
browser asks first and where another program can listen. A page at `localhost` would show its token to that program at its
next connection. So the server sends it to `127.0.0.1` before any of its scripts has run, and its address, its storage and
its connections are there.

**After a new start** a page that is still open has the token of the start before, which is refused as any wrong one is. The
server tells it nothing else, and above all not the new token, which whoever listened at the port could ask for. The page
stops trying, keeps what was typed, and takes the new address from the person who started the server. It sends that nowhere
itself: it opens the address in a tab of its own.

## The listener

`manytalk serve` evaluates `WebTools spawnListenerOn:assetsDir:sourcesDir:` in a process of its own. This binds the port, so
that a port which can't be had fails the command at once; starts the [sources writer](#writing-the-sources) where there is a
sources root; and hands the port to a new actor named `web server`, whose behaviour is the `HttpServer`. Only values cross:
the socket's handle, the port, the token's text, the assets' directory, the writer's reference and the session class.

Each turn of this actor is one round, `serveNext`: it takes a connection if one comes within 250 ms, starts a task for it,
forgets the tasks that have ended, and sends `serveNext` to itself. So a message such as `#stop`, which came meanwhile, is
served between two rounds (§15.9.4). A turn is a fresh process each time (§13.2), which is why the listener's pid changes all
the time while its name stays. A round that fails is reported on the Transcript, and serving goes on.

The actor takes the messages of its own protocol alone (`HttpServer class >> listenerProtocol`), with plain data as their
arguments, whoever holds its reference, and what asks for an approval or answers one (`approvalsProtocol`) from no evaluation of a workspace.
The MCP endpoint asks it for its port, to tell it from those that the image's programs listen on (`NetListener openPorts`).

**The connection table** belongs to the listener, and its turns alone read and write it. A `Task` belongs to the process that
made it, and the next turn is another one; so the table keeps for each connection what any later turn may use: the task's
observation, a `Future`, and the capability to cancel it, beside the socket's handle and the task's control cell. The task
writes its state and its pid into that cell, and the pid of the evaluation that runs. Tasks that have ended are forgotten,
and one that *failed* is reported on the Transcript, for a failure of the network ends a task normally.

## A connection

`ConnectionTask` is the body of the task. It is built inside the child from the values that crossed: nothing of the server
does, neither its object nor a block nor a socket object (§14.3). It names its process `connection <handle>`, waits for the
request's head by short reads of the socket, 20 ms each, in which the process is parked, and lets the handler answer. Head,
body and each frame have ten seconds to arrive, so a peer that stalls holds up its own task alone.

**A socket has a holder.** The host lets only one process use a socket's handle, the one that opened or accepted it, so that
no evaluation gets at the server's sockets. To pass a socket on, its holder asks for a key (`NetSocket class >> handOver:`),
and the next one claims it with that key. So it goes from the listener to the task, and from a task to a living session.

After the upgrade to a WebSocket the task asks the listener to attach it, with the id that the page presented. The listener
compares it with the id of every living session, in constant time:

- **It is a living session's.** The listener puts the socket on that session's queue and answers `#attached`. The task ends
  and leaves the socket open.
- **It is nobody's**, or there is none. The task itself becomes a new session, under the next number and a fresh id.

A WebSocket frame, `WebSocketFrame`, is a value of four fields, the last-fragment flag, the kind, the payload and the mask,
so it may cross any boundary.

## A session

A session is two processes:

| | Its name | What it does |
|---|---|---|
| The **front process** | `session <n>` | reads the requests and answers all those that don't touch the evaluations' objects; sends the events |
| The **evaluator**, an actor (`ToolEvaluator`) | `session <n> evaluations` | evaluates, runs tests, and answers what reads the objects that an evaluation answered |

The line between them is `ToolSession class >> evaluatorOperations`. The front process hands such a request to the evaluator
as the text that came, one actor request each; the evaluator handles them in their order, each in a turn of its own, and
answers the reply's text. So nothing of the session's objects crosses.

That is why a long evaluation holds up its own tab's Workspace and Inspector, and nothing else. What an evaluation allocates
belongs to the actor, and so outlives its turn: a later evaluation finds it, the inspector reads it, and the regions that it
made are the actor's to manage. A cancelled turn ends alone.

The front process runs in rounds (`serveSlice`): send what its queues hold, which are the transcript, the changes, the
activity and the approvals; deliver the evaluator's answers that are ready; take what the listener handed over; and read one
message if one comes within 20 ms. In the same round a tab's session lets the sources writer [look at the
files](#files-that-change-outside-the-image), and compares the heap's count of low-space changes with the one that it told
last, one load that allocates nothing.

A session that serves no listener, such as one that a test builds over a connection of its own, has no evaluator and
evaluates in its own process.

## When the connection ends

A session outlives its connection. When the tab is reloaded or closed, or the network drops, the session **detaches**: it
keeps its subscriptions, whose queues fill meanwhile, and waits for a minute (`graceMillis`). As long as an evaluation of it
runs it waits on, and then for a minute again. Only the approvals it gives up, so that the listener knows whether a page is open
that shows a question (`HttpServer >> showsApprovals`); a page subscribes to them each time it connects.

- **Reattached**: the listener hands it a new socket. It sends `session.attached`, and then `eval.completed` if an evaluation
  ended meanwhile.
- **Taken over**: the same while it still has a connection, because a second tab presents the id. The older connection gets
  `session.takenOver` and is closed. Its page does not connect again by itself, for otherwise two tabs would take the session
  from each other for ever. It offers to take it back, or a new session.
- **Retired**: the time is up. The session asks the listener to forget its id, closes what was handed over meanwhile, closes
  its evaluator, and ends. A page that presents the id later gets a new session.

## Cancelling

Whoever started a process may end it, and nobody else holds that right.

**An evaluation.** The front process holds the request that it made, and cancels it. For another session's evaluation,
`server.cancelEvaluation` asks the listener, which finds the session by the pid in its control cell and puts the cancel on
its queue. An agent's workspace is not in the listener's table; the MCP endpoint announces its workspaces to the listener and
gives it a queue for their cancels. The turn unwinds at its next send, backward jump or wait, and the session and its objects
go on. What happens if it doesn't end is [part of the protocol](web-protocol.md#cancelling).

**A session.** `server.cancelConnection` asks the listener, which cancels the front process through the capability in its
table, having forgotten the session's id first. The process closes its evaluator, whose evaluation ends with it, and its
socket, and the tab connects to a new session.

Neither is a debugger. Nothing of the process that ends is read: not its stack, not its objects (§28.2).

## The transcript

`Transcript show:` from any process is a one-way message to the `Transcript` service, an actor. Its turn writes the text to
the host's device, which `serve` discards, and offers it to every subscriber. `transcript.subscribe` makes a queue of 256
pieces for the session and subscribes its reference: the service is the one that puts, the session the one that takes. The
service never waits for a subscriber, so what a session doesn't take in time is lost to it. The text travels on a way of its
own, which is why it may come after the reply of the evaluation that wrote it.

The runtime's reports of errors that reach no handler go the same way. The host queues them, at most 64 and each cut at 16
KiB, with a line for those beyond that, and `serve` hands them to the service between two rounds of the executor. One that is
still queued when the server stops goes to standard error, so none is lost.

## Stopping

A clean stop comes from a line `stop` or the end of standard input, or from `server.stop`. The listener cancels every
connection task, each of which closes its socket, and closes the port; the `serveNext` that is queued behind it then closes
the actor, so that nothing queued is thrown away. Before that the sources' writer tries once more what it could not write. The command waits up to five seconds for the cancelled tasks, empties the
transcript, says `manytalk serve: stopped` on standard error, and exits with 0.

Standard input is watched if it is a terminal, a pipe or a socket, and not if it is `/dev/null` or a file, which is what the
background job of a script gets. Between two rounds of the executor the command looks at that input and at the listener's
state. [The command line](../../use/cli.md#serve) describes signals and the files that hold tokens.

## What follows from this

- Several tabs evaluate at the same time, and an evaluation that never ends costs its own Workspace and Inspector alone.
- Every wait of the server is a short one: 250 ms for a connection, 20 ms for a read. Each holds one of four threads of the
  host's pool as long as it lasts, so with more than three idle connections they queue, and the time to notice a message
  grows by about 20 ms for every three tabs. A stop waits for the round in progress, 250 ms at most.
- A request that was served leaves no process behind: its task is a child, and the scheduler forgets a child that has
  settled. A session leaves its two processes until it retires or is cancelled; its evaluator's record goes once the actor is
  closed and nothing refers to it. The listener's record is one, however many connections it serves.
- `SystemClock sleepMillis:` lasts its time in an evaluation and in its children, for `serve` sleeps on the monotonic clock,
  under either executor. A task that still sleeps when the server stops is abandoned after the five seconds.

## An agent's workspace

The MCP endpoint (`corpus/Mcp-Server`; under `manytalk serve --mcp`, and under `manytalk mcp`, whose `--web-port` serves the
page beside it) opens each workspace of an agent as a session like a tab's, two processes and all, over a channel inside the
image instead of a WebSocket. Its front process is named `session <n> mcp <name>`, and its role is `mcp`. The listener gives
out the numbers when tabs share the image, so a tab and a workspace never have the same one. The workspace belongs to the
endpoint and not to the listener: its row in the Processes view can't be cancelled, its evaluations can.

The endpoint uses two arguments of `eval.evaluate` that a tab may use too, [`arguments` and
`printLimit`](web-protocol.md#evaluating). A workspace's evaluator writes the progress of a test run into its control cell,
the tests selected and the name of the one that runs, and last the number of tests done. The endpoint reads that number
first, so that it never names a test that has already ended.

## The MCP endpoint at `/mcp`

`manytalk mcp` speaks to one agent over standard input and output ([the stdio host](web-tools-and-mcp.md#the-stdio-host)).
Under `manytalk serve --mcp` the same endpoint is reached over HTTP, beside the page and on the same image: a tab sees the
agents' evaluations and can cancel them, and **Stop server…** closes their workspaces with the server.

Each request is a connection task (`McpHttpExchange`), as every request is one. It checks, in this order:

| What is wrong | Answer |
|---|---|
| the `Host`, and then an `Origin` of another site (an MCP client sends none) | `403` |
| the MCP token in `Authorization: Bearer` is missing or wrong | `401` with `WWW-Authenticate: Bearer` |
| a method other than `POST` or `DELETE` | `405` with `Allow: POST, DELETE` |
| a malformed `Content-Length`; a body above 1 MiB, which is not read | `400`, `413`, with JSON-RPC's parse error (-32700) |
| a body that is no JSON, or no single request or notification | `400` with -32700 or -32600 |
| an `id` that is neither a text nor a whole number of at most 64 bits | -32600 under the `id` null |
| a request of the revision `2026-07-28` whose `MCP-Protocol-Version`, `Mcp-Method` or `Mcp-Name` is missing or differs from its body | `400` with `HeaderMismatch` (-32020) |
| a request of an older revision without its `Mcp-Session-Id`, or with one that the endpoint does not hold | `400`, `404` |

Then it puts the message on the endpoint's **inbox**, as a value (`McpHttpItem`) with an id of the exchange and the reference
of a reply queue of its own, and waits on that queue while it looks at its socket every 20 ms. The inbox has many producers,
the connection tasks and the listener, whose stop puts the end of serving there, and one consumer, `McpHttp`, which runs in
the process that started the server. While the endpoint waits for a work that takes long, `McpHttp` goes on taking from the inbox
and puts aside what has to wait ([work beside the loop](web-tools-and-mcp.md#work-beside-the-loop)). The endpoint itself knows nothing of HTTP. What comes back:

| On the reply queue | What the task does |
|---|---|
| `#event` | sends a notification of the request, such as its progress |
| `#response` | sends the answer, and ends |
| `#session` | notes the id of a new session of an older revision, for the `Mcp-Session-Id` header |
| `#accepted`, `#deleted`, `#unknownSession` | `202` for a notification, `200` for a session that was ended, `404` |
| `#ended` | `202` without a body: the client cancelled the call |
| `#stopped`, `#failed` | `503`, `500`, with JSON-RPC's internal error (-32603) |

The answer is a JSON object. If a notification comes first and the client takes `text/event-stream`, it is a stream instead:
an `event: message` and one `data:` line for each, the response last, with `X-Accel-Buffering: no`. An unknown method is
`404`, and an unsupported revision `400`.

A client of the newer revision that closes the stream cancels its request. One of an older revision that leaves doesn't; it
cancels by `notifications/cancelled`. The endpoint never waits for a task: a reply queue that is full or whose task is gone
drops what comes.

Under `--project` the command supervises the image: it holds the port, both tokens and the project's lock, and forwards each
connection to a child process ([Supervision](web-tools-and-mcp.md#supervision)). Both tokens are made by the command, apart
from the image, so that they outlive a restarted child. The options are on [the command line's
page](../../use/cli.md#the-mcp-endpoint-at-mcp).

`NetSocket` reads in time proportional to what it reads, and its memory follows what has arrived, not what was announced.
Only `/mcp` reads a body.

## Services for other programs

`corpus/Web-Server` also wraps services that the nodes of TESSERA use. Each is an external effect and refused inside a
transaction, but for the check of a signature:

- `NetSocket class >> connectToPort:timeoutMillis:` connects to a port of `127.0.0.1`, and
  `connectToAddress:port:timeoutMillis:` to another address, and both serve the connection as an accepted one. They answer
  nil when the connection is refused or not made in time, and signal `NetError` for a place that the process was not granted.
  `beginConnectToAddress:port:timeoutMillis:` answers at once, over a connection that is still being made.
  `NetListener class >> onAddress:port:` listens on an address granted for it. Beyond loopback a connection carries nothing
  before it is secured.
- `NetSocket >> secureAs:` carries a connection through TLS 1.3 before its first byte, `isSecured` tells when the handshake
  is over, which no process waits for, and `exporterFor:` answers what its two ends alone share, over which they prove who
  they are: the carrier does not. `NetSocket class >> readyAmong:timeoutMillis:` waits for the first of up to 1,200 sockets
  and listeners. `NetListener >> pendingPlaces:deadlineMillis:` bounds the connections that have not opened, until
  `NetSocket >> opened`. The web server uses none of it: its listener stays under `serve`'s own admission.
- `SystemData`'s class side reads and writes the data directory: an append with an optional sync, a read of a range, a size,
  a listing, a delete, an atomic replace and a truncate. A path has one to four plain names. It and every number and byte
  argument are checked before the host is asked, and a refused or failed operation signals `SystemDataError`.
- `SystemTrust`'s class side makes, uses, lists and destroys key pairs and enrollment secrets by name, and answers no private
  key and no secret: signatures of the two schemes `#composite` and `#root` with a context, and codes of 48 bytes by a secret
  or by one derived from a master. `verify:of:context:key:scheme:` is pure, needs no grant and runs inside a transaction. A
  refused or failed operation signals `SystemTrustError`.
- `SystemClock class >> continuousMicros` answers microseconds from the machine's start on a clock that goes on while the
  machine sleeps.

The grants are the command's ([part 1](layers.md#the-crates)), the operations `mt-net`'s ([part
4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)).

## Writing the sources

The browser changes the running image, and an image is not saved while it runs. With a **sources root** each change goes into
the Tonel files as well, so that the files stay the truth: `git diff` shows the change, and `manytalk build` and
`manytalk verify` see it. The root is the directory of `--sources-dir`, a working copy of `corpus/`, or the sources of the
project under `--project`.

**The grant.** The command resolves the directory once, ends with an error before the server starts if there is none, and
hands it to the host. The image writes through `SystemFile write:contents:`, an external effect (§30.1) that is refused
inside a transaction. The host admits three kinds of file and no other: `<Package>/<Class>.class.st`,
`<Package>/<Class>.extension.st` and `<Package>/package.st`, in a directory one level below the root. A package's name has
ASCII letters, digits, `-` and `_`, a class's name begins with a letter and has letters, digits and `_`. There is no way up,
no deeper directory, and no symbolic link that leads outside; a package's directory that is missing is made. A file has 16
MiB at most. It is written beside its target and renamed over it, so nobody reads half a file. The same files can be read
back, and without a grant none can be written.

**The writer** is an actor, `sources writer` (`SourcesWriter`). Each session asks it after a change that succeeded, and waits
for its answer. Its turns are the only ones that write, so two tabs that save one class never write over each other, and each
turn renders what the image holds at that moment:

| After | It writes |
|---|---|
| a method saved or removed | that method's place in the class's file, or in the `<Class>.extension.st` of the package whose extension protocol `*Package` the method has. A method that moves joins the one file before it leaves the other |
| a class defined, changed or made anew | the class's files, the header rendered afresh |
| a package defined or changed | its `package.st`. With the first one of a package that a program has defined, the methods that it takes from another package's files move to its own |
| a class moved to another package | its file there. The old one stays, and a warning names it: delete it by hand, or the next build finds the class twice |
| a class or package removed | nothing, and what is owed of a class is dropped. A warning names the files, those of a class in other packages too, or the directory to delete by hand, for the writer replaces files and deletes none |

**In place.** The writer cuts a file into its header and its methods' chunks as the build's reader does, and replaces, adds
or removes one chunk. Every other byte stays: the comment, the header's forms, the formatting, the order. So a save shows in
a diff as that method alone, a new one after the last. A file that does not exist yet is rendered whole. Before it writes, it
reads the new text back, so that it never writes what the next build could not read. The methods and the chunks are filed by their keys
once for each of these steps (`methodsByKeyOf:`, `chunksByKeyOf:`), so a write takes time by the number of the class's methods.

**Where a method is** the writer looks up before it writes it into a file that has not got it (`formerFilesOf:for:only:from:`), and when one that
was removed is not where its category says. For a category can come to name another file without a save: an evaluation changes it, a
package with the name is defined, or one is removed and its folder left. The host names the class's files in whatever folder from what it
keeps in memory (`sourcesDiverged` with the folder `*`), and the writer reads those, which takes half a second where 2,000 packages extend the class. A save of a method that is in
its file looks at no other. In a folder that is a link or has a name like `Café` the image can read nothing, and a build reads it all the
same: of such folders the host gives the files with their texts (`foreign`). Nothing there can be written, so the method waits.

**A method that moves** is written into its new file first, and taken out of the old one only once it is there. If the new
file can't be written, it stays in the old one as it was. Before that the old one takes a write of what it has. If it can't, the new one
waits, and with it each file that gets a method from one that waits (`hold:for:of:only:in:`). A process that ends between the two leaves it in both: with a
[journal](web-tools-and-mcp.md#the-change-journal-and-recovery) the next start puts the files back, and without one the build refuses, and names both
places and what to delete.

**Failures.** A file that can't be written becomes a sentence in the reply's `warnings`, and the image keeps its change. What
the file lacks is owed, from before the first write until a file has been seen to have it, and a later save adds to it: each later save, of whatever class or package, writes it, or says it again. So does a file that is taken in from the disk, a
`checkpoint`, and a clean stop, which has the last word on standard error or on the page that asked for it. `image_info` lists what is owed. A method of the class that no file holds, because its category names no package, or
one of the kernel, is such a sentence too, by whatever way it came into the image.

**The folder of a package** is the one of its name, and it has a `package.st`, for a build passes over a folder without one. The host takes the
letters A to Z, digits, `-` and `_` for it, and `PackageManager` refuses to define a package with another name.
A process that writes does not start where a `package.st` names another package than its folder (`Sources::take`), the
host writes no class's file beside a missing `package.st`, and the writer makes the one of a package that an evaluation has defined, after those of the packages that it requires.
With its `package.st` a new package also takes what stands under its star in the files of another one, for the next build. So the writer asks those files
before (`whatKeepsBack:`). If one of them can't give a method up, or has one that an evaluation changed or removed in the image alone, the package waits. Likewise a method
waits whose star names a removed package with a folder that is still there (`folderLeftFor:`).

**Capitals.** Names that differ in capitals alone are one file on a Mac and on Windows. `PackageManager` refuses such a class and such a package to the tools. A program may
define them: the writer never writes over the file of another class, and where the disk tells the two apart its answer says that the project can't be opened elsewhere.

**A class that only an evaluation has defined** is in no file either. Before the file of its subclass, or of an extension of it, the writer makes its own
(`writeClassBefore:written:warnings:`), and where that can't be written, the other one isn't and is owed: no build takes a class without
its superclass. A class whose file somebody has deleted stays deleted.

**What is not written:** a method that an evaluation compiles and installs changes the image alone. Under a project, no file
of the kernel's packages is written, and [no change of the kernel's code is accepted](web-protocol.md#under-a-project).

**Security.** The grant is asked for by an option, and the directory that it names is the one place to which the image may
write. Whoever has the page's token controls the image anyway, by evaluating code, and with the grant can also write the
Tonel files of that one directory.

## Files that change outside the image

The host keeps the **base** of each Tonel file in the sources root: the bytes that the image last read there, which is every
file right before the image was built, wrote, or took in. The files of a folder without a `package.st` have none: no build reads them, the
start names them (`words_of_unread`), and they differ for no poll. Once the folder has its `package.st` they are new on disk. The
host compares a file with its base before every write and once more
right before the rename, and refuses the write if the file changed, appeared or went meanwhile. So an edit by hand, a
`git checkout` or an agent's own editor is not overwritten. What remains is a file that another process puts in place by a
rename of its own, in the moment between that last look and this rename.

**The poll.** While a tab is connected, its session has the writer look at the files, every two seconds at most, however many
tabs there are; the MCP endpoint does it before each of its calls. A look is a listing of the directories and a stamp for
each file: its size, its time and, where the system has them, its inode and its time of change. The endpoint's comparison with
the last unit, which follows in the same call, takes this look and makes none of its own. A file whose stamp differs is
read and hashed. The writer cuts the base's and the file's text into chunks and compares them with the image, a few files at
a time, once for each version.

Each method, class header or package record whose version on disk differs from its base and from the image is published once,
as a change of the writer `disk`. The image has not changed; but whoever shows or depends on that code hears of it. Where
more than 30 files differ at once, the change is marked as one of many, and a workspace of Claude's gets [one notice for
all](web-tools-and-mcp.md#notices-the-gate-and-the-users-approval). A file
whose bytes differ and whose code is the image's becomes its own base. Of a class's header and of a
`package.st` what they declare is compared, so that another order or formatting alone is no change.

**The refusal.** Until the file is taken in, or is the image's again, a change to its class or package is refused as
`conflict`, before any effect.

**Taking it in.** `code.loadFromDisk` applies the versions on disk through the package manager, under the writer `disk` and
the session's rules ([the operation](web-protocol.md#files-on-disk)). A requirement that the registry does not hold, and a
circle, are refused with the manager's own words; several `package.st` files of one load are tried again after the others, so
that their order does not matter. So are several headers: a variable that moves to the class above clashes as long as the one below
has it.

**Many files at once.** A poll compares the first sixteen files with the image. Whoever shows files or takes them in has the writer
go on until all are compared (`ToolSession >> comparedDiskChanges:`, `compareNext:`), so that nobody is asked about a file whose
changes nobody knows. After the changes are applied, the writer settles the files a hundred at a time (`adoptedFiles:`): one poll for
them, a comparison of each with the image as it is then, and its new base. In between it serves others, and the session notes how far
it is. So the time grows with the number of files.

Where a class's file is gone, the writer says for all of them at once which went to another folder (`classFilesOf:`). Such a class goes to the package of that
folder. Of the others each goes with its methods in one change, subclasses first; one that has a subclass left stays whole.

The folder is a part of what is compared, for it decides the package, as in a build: a class whose file was only moved differs, and a `#package` in its header that names another
package is said and put right by the next save. What a build reads is taken in, and nothing differs afterwards, in whatever form it is written.
Of a class that has files in two folders nothing comes in until one of them is deleted.

A file that says what the image has, in another form, is the image's from the comparison on, for the writer and for the journal: other line ends, which a checkout on Windows gives
to every file, or another order of keys. A save writes the line end of the file's first line. The host has the build's reader read each changed file that it hands over: one that
a build refuses differs as a whole, and nothing of it comes in. While there is one, `rewind_image` is refused but with `force`, for no image would start, and no unit closes.

What a header does to the instance variables of a class that exists is a `DiskHeaders`' matter. It classifies each before anything is taken in, has a
question where values would go or a name is open, and knows the files' versions of the methods that use such a variable, which go
along with the header in one change (`adoptClass:path:application:headers:`). The methods that got the new name by themselves are
written once the files are taken in (`writeNewNamesOf:`). Where a file that needs it differs on disk and isn't taken in with them, nothing is
(`refusesNewNames:taking:except:id:`), and a method that uses new names of two classes of the load comes with the lower one (`DiskHeaders >> along:`); what can't be written for another reason the sources writer owes the file, and writes it later.

Left as they are, each with a sentence that says why:

- a file that does not read as Tonel, a class's header that would need a new version, and one that leaves out a variable which a
  method still uses that no file corrects;
- a `package.st` that is gone, one of a package that the registry does not hold, one that names another package than its
  directory, and under a project one of the kernel's;
- a `package.st` whose `#temporaries`, `#classVariables` or `#globals` changed: the build reads those, and a running image
  keeps them.

A class file in a directory that is new on disk is refused, for there is no such package; one that went with its directory is
taken in as the class's removal, and the package stays. Starting the server again, or reconnecting the agent, builds the
image from what is on disk.

**Put back.** When a file is as it was before, each of its targets is published once more, marked `returned`, so that the
page's bar goes and an agent hears that the change is gone. One that can't be read is marked `unread`.

## A second process

One process at a time writes a project. Every `serve --project` and `mcp --project` takes the project's lock. A process that
finds it held serves the project **read-only** instead of refusing to start: it has an image of its own, browses, evaluates
and tests, and refuses every change of code with `readOnly`. It looks at the files like any other, so what the writer writes
reaches it as changes on disk.

**Taking writing over.** The read-only process tries the lock every two seconds. When the writer has ended, by a stop or a
crash, the system has released the lock, and exactly one of those that try gets it:

1. It says what it is, and removes what the writer before left behind, half-written files and images of its kind.
2. Under `--mcp` it opens the project's change journal. Until the image has read the journal's start, the host still names
   the writer before, and every save is refused. A session that the writer before left without its stop is put aside and not
   recovered: this image was never its own.
3. The host opens the files for writing. The sources writer reads that at its next poll, each tab's session sends
   `session.floor`, and the agent's next reply says so.

It writes no file by that. What the writer before had changed still differs from this image, and is refused until it is taken in.
