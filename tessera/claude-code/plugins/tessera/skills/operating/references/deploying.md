<!-- A copy of tessera/docs/deploying.md, its links as plain paths: the plugin carries it, since an
     installed plugin does not see the repository. Change both in the same commit (T36). -->

# Running TESSERA nodes

A home's history is kept by a group of voters (§2.1). In one image a group is simulated
(`TesseraWorld`); on one machine each voter is a process of its own, a **node**. This page is how
to start and stop a group of nodes, how a caller reaches it, and what survives a node's end. How
to test an application on a group is `tessera/docs/testing.md`; what each answer means is
`tessera/docs/answers.md`. The design is ADR-T01's notes of TM3
(`docs/adr/ADR-T01-tessera-remote-objects.md`).

## A node

A node is one `manytalk run` process of the project, started by `TesseraNodeMain`. It holds:

- **its voter**, Raft over its own **data directory** (`run --data-dir`): the log as segments of
  checksummed records, each synced before it is acknowledged, and the term and vote in two
  copies (`TesseraFileStore`);
- **its replica of the home**, which applies every committed entry in order (§2.2);
- **two loopback ports**: a *peer port* the other nodes connect to, and a *client port* callers
  connect to.

One loop (`TesseraNodeLoop`) runs the voter, the peer connections and the deadlines; the
callers are served beside it. The home is opened on whichever node leads first, and every node
answers callers once its replica holds the home's root.

## Starting a group of three

Choose six free loopback ports: three peer ports and three client ports, listed by node id. Each
node gets a build directory and a data directory of its own, and is granted the other nodes'
peer ports (a process connects only to its own listeners and to the ports named when it starts,
decision T32):

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir nodes/1/build --data-dir nodes/1/data --no-step-limit \
    --connect 7402 --connect 7403 \
    --eval "TesseraNodeMain runNode: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) deployment: 'shop' \
            root: #TesseraStock classes: #(#TesseraStock)"
```

and the same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once its loop listens, and runs until its process is stopped.

- **The deployment** names the group: every node of a group is started with the same
  `deployment:`, root class and classes, and builds the same home configuration from them
  (Phase 0's authority is deterministic).
- **`--no-step-limit`** lets the node run without the evaluation's step budget.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; so does `SIGKILL`, which is a crash.
- **One process per data directory**, always: two nodes over one directory corrupt each other's
  log, and nothing on this branch locks the directory yet.
- **Data directories from before TM4's slice 4f2** are refused: their log records lack the term
  each entry was accepted in (§6.4.3). Start the nodes on fresh directories.

## A caller

A caller is any process granted the client ports (`run --connect`). Through `TesseraNodeClient`
it asks a node for the home's facts (`hello`: timeline, home, root), a session (`sessionFor:`),
and delivers requests (`submit:`), status lookups (`lookUp:`) and strict queries
(`query:references:`); a harness may also ask for the group's committed log (`entriesFrom:`),
the checker's evidence. A node that does not lead answers a request with a **redirect** naming
the leader's node id; the caller sends it there, or to the next node when the hint is empty or
gone. `TesseraNodeCaller` is such a caller, and it keeps what it sends and receives as the
checker's history (`tessera/docs/testing.md`).

- **Sessions** come from one node: each process holds its own copy of Phase 0's authority, whose
  statements verify at every node, but whose session numbers are its own.
- **A retry** goes under the same key wherever it is sent (§1.4): the new leader answers it from
  the record, never by running it again.

## What survives a node's end

- **A node killed at any moment** keeps everything it acknowledged. Restarted over the same data
  directory, it reads and verifies its log, cuts a record a kill left half written, rejoins as a
  follower, and its replica applies the log again and catches up from the leader.
- **The group goes on** while a majority runs: with one node of three down, the other two elect a
  leader and commit. A request whose leader ended before answering is retried by its caller under
  the same key (§1.4, §8).
- **Damage stops a node** (§2.1, §7.3): a record that fails its checksum, anywhere but a half
  written tail, leaves the node silent; it is never skipped or repaired by guessing. The group
  goes on without it. Rebuilding it from its peers is not yet a command.
- **Why a node ended** is on its standard error: an error nothing handled ends the process with
  a line `Unhandled <class>: <text>`. Keep each node's standard error in a file.

## Limits on this branch

- Loopback only, and no security layer until TM7: anyone on the machine may ask a node for a
  session.
- One home per group, of the root class given at start.
- No checkpoints yet: a restarted node replays its whole log (TM4 brings compaction).
- The ports are fixed when the nodes start; membership does not change.
