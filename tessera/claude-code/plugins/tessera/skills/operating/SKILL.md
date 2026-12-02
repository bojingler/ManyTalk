---
name: operating
description: >-
  Running a TESSERA group as node processes on one machine: what a node is (TesseraNodeMain,
  TesseraNodeLoop, TesseraFileStore over run --data-dir), starting three nodes with manytalk run
  (peer ports, client ports, --connect grants, --build-dir, --data-dir, --no-step-limit, the
  deployment name, the 'tessera node <n> ready' line), stopping and killing them, a caller in
  another process (TesseraNodeClient: hello, sessionFor:, submit:, lookUp:, query:references:,
  following redirects, retrying under the same key), what survives a node's end (an acknowledged
  log, a torn tail cut, replay on restart, the majority going on), damage that stops a node, and
  the limits of this branch (loopback only, no security layer, one home per group, no
  checkpoints, fixed membership). Use when starting, stopping or restarting TESSERA nodes,
  writing a caller of a group, or reading why a node ended.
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

One loop (`TesseraNodeLoop`) runs the voter, the peer connections and the deadlines; callers are
served beside it. The home is opened on whichever node leads first; every node answers callers
once its replica holds the root.

## Starting a group of three

Choose six free loopback ports: three peer ports and three client ports, listed by node id. Each
node gets its own build directory and data directory, and is granted the other nodes' peer ports:
a process connects only to its own listeners and to ports named when it starts.

```sh
manytalk run --project . \
    --build-dir nodes/1/build --data-dir nodes/1/data --no-step-limit \
    --connect 7402 --connect 7403 \
    --eval "TesseraNodeMain runNode: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) deployment: 'shop' \
            root: #Shop classes: #(#Shop)"
```

The same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once its loop listens, and runs until its process ends.

- **One deployment, one group.** Every node of a group gets the same `deployment:`, root class
  and classes. Phase 0's authority is deterministic, so each process builds the same home
  configuration from them:

```smalltalk run
| a b |
a := TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: 'shop' utf8Encoded)
    deployment: 'shop' utf8Encoded root: #TesseraStock classes: #(#TesseraStock).
b := TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: 'shop' utf8Encoded)
    deployment: 'shop' utf8Encoded root: #TesseraStock classes: #(#TesseraStock).
{ a home = b home. a group = b group. a manifest = b manifest. a lowSerial = b lowSerial }
"=> #(true true true true)"
```

- **`--no-step-limit`**: a node runs until it is stopped, without the evaluation's step budget.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; `SIGKILL` is a crash, which it survives.
- **One process per data directory**, always. Two nodes over one directory corrupt each other's
  log; nothing on this branch locks the directory yet.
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
- **Sessions come from one node**: every process holds its own copy of Phase 0's authority,
  whose statements verify at every node but whose session numbers are its own.
- **Bound every wait**: a connection, an answer, the loop over nodes; a caller with no answer
  retries later under the same key.

## What survives a node's end

- **A node killed at any moment** keeps everything it acknowledged. Restarted over the same data
  directory, it verifies its log, cuts a record a kill left half written, rejoins as a follower
  and catches up from the leader.
- **The group goes on** while a majority runs: with one node of three down, the other two elect a
  leader and commit. A request whose leader ended before answering is retried by its caller
  under the same key (§1.4, §8).
- **Damage stops a node** (§2.1, §7.3): a record that fails its checksum, anywhere but a half
  written tail, leaves the node silent; it is never skipped or repaired by guessing. The group
  goes on without it.
- **Why a node ended** is on its standard error: an error nothing handled ends the process with
  a line `Unhandled <class>: <text>`. Keep each node's standard error in a file.

## Limits on this branch

- Loopback only, and no security layer until TM7: anyone on the machine may ask a node for a
  session.
- One home per group, of the root class given at start.
- No checkpoints: a restarted node replays its whole log.
- Fixed ports and membership: the ports are named when the nodes start.

[references/deploying.md](references/deploying.md) is the page this skill follows.
