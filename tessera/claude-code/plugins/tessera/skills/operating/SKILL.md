---
name: operating
description: >-
  Running a TESSERA group as node processes on one machine: what a node is (TesseraNodeMain,
  TesseraNodeLoop, TesseraFileStore over run --data-dir, its voter's lease), starting the
  identity authority (TesseraAuthorityMain) and three nodes with manytalk run (peer ports, client
  ports, the authority's port, --connect grants, --build-dir, --data-dir, --no-step-limit, the
  deployment name, the ready lines), stopping and killing them, the authority's outages, a caller in
  another process (TesseraNodeClient: hello, sessionFor:, submit:, lookUp:, query:references:,
  following redirects, retrying under the same key), the non-production journal's process for a
  deployment that dispatches its outbox (TesseraJournalMain, a test journal and recipient, a
  node's journalPort:outboxQuota:), what survives a node's end (an acknowledged log, a torn tail
  cut, replay on restart, the majority going on), damage that stops a node, and the limits of this
  branch (loopback only, no security layer, every home of a deployment in one group, fixed
  membership). Use when starting, stopping or restarting TESSERA nodes or the journal, writing a
  caller of a group, closing a session at the authority's process, or reading why a node ended.
---

# Running TESSERA nodes

A home's history is kept by a group of voters (§2.1). On one machine each voter is a process of
its own, a **node**: one `manytalk run` of the application's project. This skill is how to start
and stop a group, how a caller reaches it, and what survives a node's end. How to test on a
group is `tessera:testing`; what each answer means is `tessera:requests`.

## A node

- **Its voter**: Raft over its own data directory (`run --data-dir`, `TesseraFileStore`): the
  log as segments of checksummed records, each synced before it is acknowledged, and the term
  and vote in two copies.
- **Its replica of the home**, which applies every committed entry in order (§2.2).
- **Two loopback ports**: a *peer port* the other nodes connect to, a *client port* callers
  connect to.
- **Its voter's lease** from the identity authority: without a live one the voter writes nothing
  durably and answers nothing (fencing mechanism 3, §6.4.3).

One loop (`TesseraNodeLoop`) runs the voter, the peer connections, the deadlines and the lease;
callers are served beside it. The home is opened on whichever node leads first; every node
answers callers once its replica holds the root.

## The identity authority

Phase 0's one identity authority (§6.4.1) is a process of its own, with its own build directory,
data directory and port, started before the nodes:

```sh
manytalk run --project . \
    --build-dir authority/build --data-dir authority/data --no-step-limit \
    --eval "TesseraAuthorityMain runAuthority: 7400 deployment: 'shop' \
            voters: 3 leaseMillis: 3600000"
```

It writes `tessera authority lease <L> ms, margin <M> ms, guard <G> ms`, then
`tessera authority ready`. It records every act in a journal in its data directory before it
answers, and a restart replays it. It answers the deployment's facts (every node builds its home's
configuration from them), sessions (the nodes relay them for their callers) and the voters'
leases, which each voter renews once no more than the margin is left (Appendix A: 60-minute
leases, a 30-minute margin).

## The non-production journal

A deployment whose homes dispatch their outbox (§6.4.5's NonProduction mode) runs a test journal
and a test recipient in a process of their own, with a build directory, a data directory and a
loopback port of its own:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir journal/build --data-dir journal/data --no-step-limit \
    --eval "TesseraJournalMain runJournal: 7404 recipient: #idempotent"
```

It writes `tessera journal ready`. The recipient is `#idempotent` (`createIfAbsent`),
`#nonIdempotent` or `#seenBeforeCreate`. Every call a home's leader makes is recorded before it
is answered, and a restart replays the records. Nodes started with `journalPort:outboxQuota:`
dispatch their homes' outbox to it; while it is down a call is answered `unavailable` and the
items wait, until the outbox quota refuses new effects with `OutboxBacklogExceeded`.

## Starting a group of three

Choose seven free loopback ports: the authority's, three peer ports and three client ports,
listed by node id. Each node gets its own build directory and data directory, and is granted the
other nodes' peer ports and the authority's port: a process connects only to its own listeners
and to ports named when it starts.

```sh
manytalk run --project . \
    --build-dir nodes/1/build --data-dir nodes/1/data --no-step-limit \
    --connect 7402 --connect 7403 --connect 7400 \
    --eval "TesseraNodeMain runNode: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) authorityPort: 7400 deployment: 'shop' \
            root: #Shop classes: #(#Shop)"
```

The same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once its loop listens, and runs until its process ends.

- **One deployment, one group.** The authority and every node of a group get the same
  `deployment:`, the nodes the same root class and classes. Each node asks the authority for the
  deployment's facts and builds the home's configuration from them — the configuration any
  process builds from a fresh authority of the deployment, since Phase 0's authority is
  deterministic:

```smalltalk run
| authority a b |
authority := TesseraAuthority new setDeployment: 'shop' utf8Encoded.
authority ensureGenesisHome.
a := TesseraNodeMain configurationFromFacts: (authority factsOfHome: 1)
    root: #TesseraStock classes: #(#TesseraStock).
b := TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: 'shop' utf8Encoded)
    deployment: 'shop' utf8Encoded root: #TesseraStock classes: #(#TesseraStock).
{ a home = b home. a group = b group. a manifest = b manifest. a lowSerial = b lowSerial }
"=> #(true true true true)"
```

- **The facts are kept**: a node caches them in its data directory (the file `deployment`) and
  starts again from that copy while the authority is down; a damaged copy, or one of another
  deployment, keeps it from starting.

- **`--no-step-limit`**: a node runs until it is stopped, without the evaluation's step budget.
- **Scaled intervals, for a gate run only**: `… classes: #(#Shop) scaled: #(6400000 60000000
  12800000)` gives every node of the group a tick interval, `T_retire` and an inclusion lag bound
  of its own, in microseconds, so that a completion retires within the run; report them, and keep
  `T_retire` at 60 s or more. Under the profile's values (60 s, 1 hour, 1 hour) a node cuts its
  first checkpoint half an hour after a completion.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; `SIGKILL` is a crash, which it survives.
- **One process per data directory**, enforced: `run` locks its directory (the file
  `.manytalk+lock`), and a second `run` over it exits 1, `in use by another process`, before its
  image loads (T48). A killed node's lock goes with it, so a restart needs no cleanup. Keep data
  directories on local disks.
- **A data directory from before TM4's slice 4f2 is refused** (its log records lack each entry's
  term of acceptance): start the nodes on fresh directories.

## A caller

A caller is any process granted the client ports (`run --connect`). Through `TesseraNodeClient`
it asks a node for the home's facts (`hello`: timeline, home, root, the root `nil` until the
node's replica holds it), a session's statement (`sessionFor:`), and delivers requests
(`submit:`), status lookups (`lookUp:`) and strict queries (`query:references:`); a harness may
also ask for the group's committed log (`entriesFrom:`):

```smalltalk
| client facts statement attempt response |
client := TesseraNodeClient connectToPort: 7411 within: 5000.
facts := client hello.    "ask again while its root, facts at: 3, is nil"
statement := client sessionFor: 'alice'.
attempt := TesseraNodeClient attemptFor: facts send: #sellOneFor: with: { 'order-a' }
    caller: 'alice' statement: statement token: 'order-a' attempt: 1.
response := client submit: attempt.
client close.
response kind
```

- **Redirects**: a node that does not lead answers `#redirect`, its `text` the leader's node id
  when it knows one. Send there, or to the next node when the hint is empty or that node is gone.
- **Retries** go under the same key (the same statement and token, the next `attempt:`),
  wherever they are sent: the new leader answers from the record, never by running it again.
  `TesseraNodeCaller` is a caller that does both, and keeps what it sends and receives as the
  checker's history (`tessera:testing`).
- **Sessions come from the authority**: a node relays the request, and answers that the
  identity authority is unavailable while it is down.
- **Bound every wait**: a connection, an answer, the loop over nodes; a caller with no answer
  retries later under the same key.

## What survives a node's end

- **A node killed at any moment** keeps everything it acknowledged. Restarted over the same data
  directory, it verifies its log, cuts a record a kill left half written, rejoins as a follower
  and catches up from the leader.
- **The group goes on** while a majority runs: with one node of three down, the other two elect a
  leader and commit. A request whose leader ended before answering is retried by its caller
  under the same key (§1.4, §8).
- **The authority's end** stops nothing at once: the leases held run on, and its restart replays
  its journal. An outage shorter than the margin stops no commit; once every lease has ended,
  nothing commits until the authority is back and grants again (§7.2).
- **Damage stops a node** (§2.1, §7.3): a record that fails its checksum, anywhere but a half
  written tail, leaves the node silent; it is never skipped or repaired by guessing. The group
  goes on without it.
- **Why a node ended** is on its standard error: an error nothing handled ends the process with
  a line `Unhandled <class>: <text>`. Keep each node's standard error in a file.

## Limits on this branch

- Loopback only, and no security layer until TM7: anyone on the machine may ask for a session
  or a lease; the authority's statements are TS-0's, signed by nothing.
- A caller closes its session at the authority's process (`TesseraAuthorityClient close:as:`);
  the homes learn of it by their own requests for certification over the same wire.
- Every home of a deployment is in one group, a node running a replica of each.
- Outbox items go across processes only to the non-production journal's process.
- Fixed ports and membership: the ports are named when the nodes start.

[references/deploying.md](references/deploying.md) is the page this skill follows.
