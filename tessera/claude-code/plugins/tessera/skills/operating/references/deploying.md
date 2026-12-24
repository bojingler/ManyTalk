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
  connect to;
- **its machine's trust store and keys**: which deployment it belongs to, the credential that says
  what the machine may do, and the private key by which it proves who it is (below);
- **its voter's lease** from the identity authority (below): without a live one the voter writes
  nothing durably and answers nothing (fencing mechanism 3, §6.4.3).

One loop (`TesseraNodeLoop`) runs the voter, the peer connections, the deadlines and the lease; the
callers are served beside it, so that whatever a caller does, the voter goes on. The home is opened
on whichever node leads first, and every node answers callers once its replica holds the home's
root.

## The identity authority

Phase 0's single identity authority (§6.4.1) is a process of its own, started by
`TesseraAuthorityMain` with a build directory, a data directory, a keys directory and a loopback
port of its own, once the deployment has its keys (below):

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir authority/build --data-dir authority/data --keys-dir authority/keys \
    --no-step-limit --eval "TesseraAuthorityMain runAuthority: 7400"
```

It writes `tessera authority lease <L> ms, margin <M> ms, guard <G> ms` and then
`tessera authority ready`. The deployment's genesis is in its journal already, from the operator's
step `beginIssuer:…`: the group's voters `node-1` to `node-<voters>`, the lease's duration, the
deployment's homes with their first reservations; every later act is recorded in its journal in its
data directory before it is answered, and a restart replays the journal. It does not start where no
authority was begun or where its keys are missing. It answers on its port, each asker as the role
allows that its credential proves:

- **the deployment's facts**, from which every node builds the same home configuration and its
  lease holder;
- **sessions**: a caller asks for its own, and closes its own;
- **leases**: each voter asks for its own, and asks again when no more than the margin is left
  (Appendix A: 60-minute leases, a margin of 30 minutes; a test may scale them, decision T39).

## The non-production journal

A deployment whose homes dispatch their outbox (§6.4.5's NonProduction mode, L1778) runs a test
journal and a test recipient in a process of their own, started by `TesseraJournalMain` with a
build directory, a data directory, a keys directory and a loopback port of its own (TM6's slice
6k2), its machine admitted as journal and recipient (below), and granted the authority's port, where
the machine renews its credential:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir journal/build --data-dir journal/data --keys-dir journal/keys \
    --no-step-limit --connect 7400 \
    --eval "TesseraJournalMain runJournal: 7404 recipient: #idempotent authorityPort: 7400"
```

It writes `tessera journal ready`. The recipient is `#idempotent` (it offers `createIfAbsent`),
`#nonIdempotent` or `#seenBeforeCreate`, as the simulated runs' recipients are. Every call a
home's leader makes — register, authorize, deliver, report, acknowledge, look up — is recorded in
its data directory before it is answered, and a restart replays the records, so that the journal
answers on as it would have, as a durable journal outside image rollback does (§6.4.1 L1594). It
is a test journal: no fault is injected into it, and a production journal is not part of Phase 0.

## Giving a deployment its keys

Every machine of a deployment has a key pair of its own and a credential for it, which the
deployment's **issuer** signed; the issuer's key is held by the identity authority's machine and
certified by the **trust root** (§6.5.3). An operator begins it once, before anything runs (§7.1),
with the steps of `TesseraTrustSetup`. Without them nothing starts: every connection between
TESSERA's processes is a **channel** on which each side proves which machine it is and in which role
it speaks, and nothing is said before that (§6.5.4).

There are two ways to give a machine its credential. **Out of band** the operator carries a request
from the machine and the credential back, as the table below says: three steps, and nothing in them
is secret. Or the machine **enrolls** by itself when its process starts, on a secret that the
operator carried to it once (below): two steps, and the machine helps
itself again if it was away for so long that its credential lapsed. A machine without a secret does
not.

Each step is a process of its own on the machine it belongs to, which ends when it is done:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir <build> --data-dir <data> --keys-dir <keys> --eval "TesseraTrustSetup here <step>"
```

| Machine | Step | Carry to |
|---|---|---|
| root | `makeRoot` | `root.pub` to every machine |
| authority | `makeIssuerFor: 'shop' machine: 'authority' root: 'root.pub'` | `issuer.req` to the root |
| root | `certifyIssuer: 'issuer.req'` | `issuer.cert` to the authority |
| authority | `beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 3600000 homes: 1` | |
| each node | `makeMachine: 'node-1' deployment: 'shop' issuerMachine: 'authority' root: 'root.pub'` | `node-1.req` to the authority |
| authority | `admit: 'node-1.req' roles: { TesseraTrustRecords replicaOfGroup: 1 }` | `node-1.cred` to the node |
| each node | `install: 'node-1.cred'` | |

The journal's machine and each caller's take the last three steps as a node does, with other roles:

| Machine | `roles:` |
|---|---|
| a node | `{ TesseraTrustRecords replicaOfGroup: 1 }` |
| the test journal's | `{ TesseraTrustRecords journal. TesseraTrustRecords recipient }` |
| a caller's | `{ TesseraTrustRecords caller: 'alice' utf8Encoded }`, one for each caller it speaks for |

`homes:` is the number of homes; run again with a higher one while the authority's process does not
run, `beginIssuer:…` adds the further homes.

- **Compare two digests by eye.** `makeRoot` prints the digest of the trust root's public key, and
  every step that takes `root.pub` prints it again: they must be the same, since a machine
  believes whatever root it is given. `makeIssuerFor:…` and `certifyIssuer:` both print the digest
  of the issuer's request: compare them before you carry `issuer.cert` back.
- **The files you carry are public.** They stand in the data directories, each with a checksum,
  and what matters in them is signed. A private key never leaves its keys directory.
- **Keep the root apart.** Its machine needs no network, and its key signs one issuer. Put the
  directory away afterwards: whoever has that key can name another issuer, and without it no new
  issuer can be certified.
- **A step may be run again**, after a stop or a mistake: it makes no second key, issuer or
  credential. The authority's steps need its data directory, so they run while its process does
  not.
- **Back up the authority's data directory together with its keys** and its secrets. Its journal is
  the only record of which key each machine holds.

### Letting machines enroll

A machine that holds an **enrollment secret** asks the identity authority for its credential itself
(§6.5.3, "Enrollment"; TM7's slice 7f). The first four steps of the table stand as they are; then:

| Machine | Step | Carry to |
|---|---|---|
| authority, once | `makeEnrollmentSecret` | |
| authority | `expect: 'node-1' roles: { TesseraTrustRecords replicaOfGroup: 1 }` | `node-1.prov` from its data directory, and `node-1.p1` from its **secrets directory**, to the node's |
| the node | `takeIn: 'node-1.prov'` | |
| authority | `forget: 'node-1.p1'` | |

Every process then gets its directory of secrets as well, the authority's process too:
`--secrets-dir <secrets>`, beside `--keys-dir`. The authority derives each machine's secret from one
**enrollment master secret** of its own, so it keeps none of them.

- **The secret is the one thing you carry that nobody else may see.** Carry it over a way that you
  trust, and remove what is left of it on the way. `takeIn:` says whether it is there.
- **Start the machine's process soon.** Until the machine has enrolled, whoever has its secret can
  ask first and take its identity over (§6.5.3, "What a disclosed secret can do"). Afterwards the
  secret alone gains nothing: the authority certifies no second key.
- **Watch the authority's lines.** `tessera authority: the machine node-1 is contested: …` says that
  somebody asked for that machine's credential with its secret and another key. If the machine
  itself runs well, its secret was seen by others; if it cannot start, somebody was faster. In both
  cases the machine is to be excluded and provisioned again.
- **Keep the secret of an enrolled machine** where it is: the machine enrolls again on it, over the
  key it has.
- **A lost master secret** stops nothing that runs. No machine can enroll until you make another
  with `makeEnrollmentSecret` and provision the machines again that have not enrolled yet.

### How a credential stays current

Each process asks the authority for its machine's credential when it starts, and once every ten
minutes after that (Appendix A, "Order check interval"; `TesseraCredentialKeeper`), on a channel
that it opens for the purpose. While the authority is down it goes on with the credential it has,
and asks again. If the authority refuses the credential, because the machine was away for longer
than two periods of the deployment's keys, the machine enrolls again; for that it needs its secret.
What stands in the way is on the process's standard output, once for each reason: `tessera node 1:
the identity authority is not reached`.

## Starting a group of three

Choose seven free loopback ports: the authority's, three peer ports and three client ports, listed
by node id. Start the authority, then the nodes. Each node gets a build directory, a data directory
and a keys directory of its own, those of its operator's steps, and is granted the other nodes' peer
ports and the authority's port (a process connects only to its own listeners and to the ports named
when it starts, decision T32):

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir nodes/1/build --data-dir nodes/1/data --keys-dir nodes/1/keys \
    --no-step-limit --connect 7402 --connect 7403 --connect 7400 \
    --eval "(TesseraNodeMain node: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) authorityPort: 7400) \
            root: #TesseraStock classes: #(#TesseraStock); run"
```

and the same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once it listens on both ports, and runs until its process is stopped. What
else a node is told stands before `; run`, the same for every node of the group.

- **The machine** says which deployment a node belongs to. A node does not start on a machine that
  holds no credential which stands and cannot enroll, or whose name is not the one of voter `<n>`:
  node 1 runs on `node-1`. It asks the authority for the deployment's facts until it answers, judges
  them as it judges a peer, keeps a copy in its data directory (the file `deployment`), and starts
  again from that copy while the authority is down. A copy that is damaged and facts of another
  deployment are refused: the node does not start.
- **`--no-step-limit`** lets the node run without the evaluation's step budget.
- **Scaled intervals** for a gate run: `scaled: #(6400000 60000000 12800000)` starts the node with a
  tick interval, `T_retire` and an inclusion lag bound of its own, in microseconds, in place of the
  profile's (60 s, 1 hour, 1 hour), so that a completion is included and retired within the run.
  Every node of a group takes the same; a run that scales them reports them (Appendix A: `T_retire`
  no less than 60 s). Under the profile's intervals a node cuts its first checkpoint half an hour
  after a completion.
- **Several homes in one group** (TM5's slice 5i1): begin the authority with `homes: 2`, which makes
  the deployment's homes 1 and 2 and their first reservations, and tell every node `homes:
  #(#(#TesseraStock #(#TesseraStock)) #(#TesseraStock #(#TesseraStock)))` in place of
  `root:classes:`, one `{ root. classes }` for each home in the deployment's order. Each node runs a
  replica of each home on its one voter, opens each on whichever node leads, and serves callers of
  all of them on its client port: a caller names the home in each delivery (`TesseraNodeClient
  home:`), and a delivery that names none goes to the first home, as a caller of a one-home
  deployment sends it.
- **Staging across the homes of a node** (TM5's slice 5i2): a request or query that declares an
  object of another home of the deployment is staged on the node that leads. The node's own
  replica of that home supplies it, and the node signs the answer with its machine's key, under its
  credential as a replica of the group. The replica also answers a request for an
  observation of publication. A lookup of an OID that no home holds goes to the authority on
  the node's channel to it, and goes again on each new channel until it is answered. A
  node answers a request, a status lookup and a query without references once its home has
  answered them, after a staging too; it waits at most 50 s, then refuses the delivery. A
  deployment of one home stages nothing across homes, as before.
- **Dispatching the outbox** (TM6's slice 6k2): with the journal's process on the machine `journal`
  and port 7404, tell every node `journal: 'journal' port: 7404 outboxQuota: 2000000` and grant it
  the port (`--connect 7404`). The home's
  items then leave the outbox through the journal's process, under an outbox quota of that many
  bytes for the home and its group alike (Appendix A's 2 MB, or a run's scaled value, which it
  reports); `outboxQuota: nil` keeps the profile's. A call that finds the journal's process down
  is answered unavailable at once, and one whose connection ends before its answer is answered
  lost: the leader backs off and asks again, and the items wait in the outbox, a full outbox
  refusing new effects (`NotAdmitted(OutboxBacklogExceeded)`) until they drain. A node that is told
  of no journal dispatches nothing, as in Phase 0a.
- **Evidence for a checker**: `givesEvidence: true` lets every caller read the group's committed log
  (`entriesFrom:`), which holds what every other caller asked. It is for the runs of a harness:
  leave it out, and the node refuses.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; so does `SIGKILL`, which is a crash.
- **One process per data directory**, enforced: two nodes over one directory would corrupt each
  other's log and could vote twice in a term (§2.1), so `run` locks its directory, and a second
  `run` over it exits 1 with `in use by another process` before its image loads (decision T48).
  The lock is the operating system's, on the file `.manytalk+lock` in the directory, which the
  image never sees; it goes with the process however the process ends, so a killed node restarts
  over its directory with nothing to clean up. Keep data directories on local disks.
- **Keys and secrets.** A process signs with a private key of its own, which it uses by name and
  never holds in its image (§6.5.3; decision T69). `run --keys-dir <dir>` grants the directory of
  the key pairs and `--secrets-dir <dir>` that of the enrollment secrets, an issuer's master secret
  among them. Give every process directories of its own, outside its
  data directory, which `run` enforces. State for your deployment where the two stand (§6.5.3):
  whoever has both a machine's key and its secret can take its identity over, so keep the secrets
  where a disclosure of the keys does not reach them, on another disk or volume. Where one
  disclosure may have reached both, provision the machine again; changing the key is not enough.
- **Encrypt the disk** the two directories are on. The files are readable by their user alone, and
  `run` refuses a directory others may enter, but they are not encrypted: whoever reads the disk, a
  backup or a snapshot has the keys, a destroyed one perhaps as well. Leave the directories out of
  shared backups.
- **Data directories from before TM4's slice 4f2** are refused: their log records lack the term
  each entry was accepted in (§6.4.3). Start the nodes on fresh directories.

## A caller

A caller is a process granted the client ports and the authority's (`run --connect`), on a machine
that the operator admitted in the role of that caller. It begins with `TesseraCredentialKeeper
startOn:suite:at:telling:`, which enrolls the machine or renews its credential, and has the
connections (`connections`). On these it opens a
channel to the authority (`TesseraAuthorityClient`), of which it asks a session (`sessionFor:`), and
one to a node (`TesseraNodeClient`), of which it asks the home's facts (`hello`: timeline, home,
root) and to which it delivers requests (`submit:`), status lookups (`lookUp:`) and strict queries
(`query:references:`). `TesseraNodeExample exchangeWithNode:port:authorityPort:` is a whole caller
in one method. A machine may be admitted for several callers; each speaks over a channel in its own
role. A node that does not lead answers a request with a **redirect** naming the leader's node id;
the caller sends it there, or to the next node when the hint is empty or gone. `TesseraNodeCaller`
is such a caller, and it keeps what it sends and receives as the checker's history
(`tessera/docs/testing.md`).

- **Sessions** come from the identity authority and from nobody else: it issues one to the caller
  that asks on its own channel. While it is down there are no new sessions; those issued go on.
- **A caller speaks for itself.** A request, a retry or a status lookup under a key of another
  caller is refused by the node, before the home sees it (§1.4).
- **A channel stays open** for the caller's next delivery. A node closes one on which nothing was
  asked for ten minutes; one delivery at a time is answered on a channel.
- **A retry** goes under the same key wherever it is sent (§1.4): the new leader answers it from
  the record, never by running it again.
- **A caller that runs for days** calls the keeper's `step` from time to time, after its
  connections' `step`: that is what renews its machine's credential.

## What survives a node's end

- **A node killed at any moment** keeps everything it acknowledged. Restarted over the same data
  directory, it reads and verifies its log, cuts a record a kill left half written, rejoins as a
  follower, and its replica applies the log again and catches up from the leader.
- **The group goes on** while a majority runs: with one node of three down, the other two elect a
  leader and commit. A request whose leader ended before answering is retried by its caller under
  the same key (§1.4, §8).
- **The authority's end** stops nothing at once: every lease held goes on to its end, and the
  authority's restart replays its journal. Leases are renewed at the margin, so an outage shorter
  than the margin stops no commit; once every voter's lease has ended, nothing commits until the
  authority is back and grants again (§7.2). While it is down no session is issued.
- **Damage stops a node** (§2.1, §7.3): a record that fails its checksum, anywhere but a half
  written tail, leaves the node silent; it is never skipped or repaired by guessing. The group
  goes on without it. Rebuilding it from its peers is not yet a command.
- **Why a node ended** is on its standard error: an error nothing handled ends the process with
  a line `Unhandled <class>: <text>`. Keep each node's standard error in a file.

## Limits on this branch

- Loopback only: a deployment's processes run on one machine until TM7's connections between
  machines.
- The deployment's keys do not change while it runs: the monthly change of credentials, the change
  of a machine's key and a floor that excludes a machine come with TM7's next slices. Until then
  every credential stands, a renewal answers the one the machine has, and a machine is excluded by
  stopping everything.
- A caller closes its session at the authority's process (its wire's record 3; §1.5 L823); the
  homes learn of it by their own requests for certification over the same wire (record 4), at the
  interval a run's fourth scaled interval gives (TM6's slice 6k).
- Every home of a deployment is in one group (T52), a node running a replica of each.
- Outbox items are dispatched across processes only to the non-production journal's process, a
  test journal and recipient (TM6's slice 6k2); the gate's case runs it with one home, though a node
  takes several.
- The ports are fixed when the nodes start; membership does not change.
