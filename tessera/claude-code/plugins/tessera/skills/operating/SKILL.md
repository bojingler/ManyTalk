---
name: operating
description: >-
  Running a TESSERA group as node processes on one machine or several: what a node is (TesseraNodeMain,
  TesseraNodeLoop, TesseraFileStore over run --data-dir, its machine's keys and credential, its
  voter's lease), giving a deployment its keys (TesseraTrustSetup's steps, letting machines enroll
  on a secret, contested machines, TesseraCredentialKeeper), revoking a machine and bringing it
  back, changing a machine's key pair while it runs (TesseraAdministrator), starting the identity
  authority (TesseraAuthorityMain) and three nodes with manytalk run (ports, --connect grants,
  --data-dir, --keys-dir, --secrets-dir, --no-step-limit, the ready lines), stopping and killing
  them, the authority's outages, a caller in another process (TesseraAuthorityClient, TesseraNodeClient,
  redirects, retries under the same key), the non-production journal's process
  (TesseraJournalMain), what survives a node's end, damage that stops a node, and the limits
  (one group, fixed membership, 8 MiB a home). Use when setting up a deployment, starting, stopping or restarting TESSERA nodes or the journal,
  writing a caller of a group, or reading why a node did not start or ended.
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
- **Two ports**, on loopback or on an address granted to it: a *peer port* the other nodes connect
  to, a *client port* callers connect to.
- **Its machine's trust store and keys**: which deployment it belongs to, the credential that says
  what the machine may do, and the private key by which it proves who it is.
- **Its voter's lease** from the identity authority: without a live one the voter writes nothing
  durably and answers nothing (fencing mechanism 3, §6.4.3).

One loop (`TesseraNodeLoop`) runs the voter, the peer connections, the deadlines and the lease;
callers are served beside it. The home is opened on whichever node leads first; every node
answers callers once its replica holds the root.

## Giving a deployment its keys

Every connection between TESSERA's processes is a **channel** on which each side proves which
machine it is and in which role it speaks (§6.5.4). So nothing starts before the operator took the
steps of `TesseraTrustSetup` (§7.1, §6.5.3), each a process on its machine's own directories:

```sh
manytalk run --project . --build-dir <build> --data-dir <data> \
    --keys-dir <keys> --secrets-dir <secrets> --eval "TesseraTrustSetup here <step>"
```

| Machine | Step | Carry to |
|---|---|---|
| root | `makeRoot` | `root.pub` to the authority |
| authority | `makeIssuerFor: 'shop' machine: 'authority' root: 'root.pub'` | `issuer.req` to the root |
| root | `certifyIssuer: 'issuer.req'` | `issuer.cert` to the authority |
| authority | `beginIssuer: 'issuer.cert' voters: 3 leaseMillis: 3600000 homes: 1` | |
| authority | `makeEnrollmentSecret` | |
| authority | `expect: 'node-1' roles: { TesseraTrustRecords replicaOfGroup: 1 }` | `node-1.prov`, and the secret `node-1.p1`, to the node |
| each node | `takeIn: 'node-1.prov'` | |
| authority | `forget: 'node-1.p1'` | |

The last three are for each machine: the nodes `node-1` to `node-3`, the journal's and the callers',
each with its roles:

```smalltalk run
{ TesseraTrustRecords replicaOfGroup: 1.
  TesseraTrustRecords journal.
  TesseraTrustRecords recipient.
  (TesseraTrustRecords caller: 'alice' utf8Encoded) first }
"=> #(#(1 1) #(4 nil) #(5 nil) 7)"
```

- **Compare the digests** that the steps print: the root's wherever `root.pub` or a `.prov` file is
  taken in, the request's before `issuer.cert` is carried back. All files are public but one: the
  enrollment secret, in the secrets directory, is for its machine alone.
- **A machine enrolls when its process starts**, and renews its credential every ten minutes
  (`TesseraCredentialKeeper`). Start it soon after its secret was carried: until then whoever has
  the secret can ask first. `tessera authority: the machine <name> is contested: …` says that
  somebody asked with that secret and another key: revoke the machine and expect it again (below).
- **Credentials change by themselves**: an epoch every 30 days, the floor one period behind. A node
  and the journal's process stay on a channel to the authority, hear of it at once, and open their
  other channels again before the old credentials fall.
- **Steps may be run again**; they make no second key or credential. The authority's run while its
  process does not: a data directory has one process.
- **A lost enrollment master secret** stops nothing that runs. If nobody else can have seen it,
  `replaceLostMasterSecret` on the authority's machine, its process stopped, makes another and writes
  `<machine>.prov` and a new secret for each machine: carry them, run `takeIn:` with the machine's
  process stopped, and start it. Its key pair stays. Otherwise revoke each machine and expect it again.
- **Names have bounds**: a machine's with its roles 4 KiB, the deployment's 256 bytes.
- **Without secrets** a machine's request and credential are carried by hand
  (`makeMachine:deployment:issuerMachine:root:`, `admit:roles:`, `install:`); such a machine cannot
  enroll again by itself.

## The identity authority

Phase 0's one identity authority (§6.4.1) is a process of its own, started before the nodes:

```sh
manytalk run --project . \
    --build-dir authority/build --data-dir authority/data \
    --keys-dir authority/keys --secrets-dir authority/secrets --workers 2 --no-step-limit \
    --eval "TesseraAuthorityMain runAuthority: 7400"
```

It writes `tessera authority lease <L> ms, margin <M> ms, guard <G> ms`, `tessera authority
rotation period <P> s, revocations <N>`, then `tessera authority ready`. It records every act in a journal in its data directory before it
answers, and a restart replays it. It answers, each asker as its credential's role allows, the
deployment's facts (every node builds its home's configuration from them), a caller's own sessions,
credentials, and the voters' leases, which each voter renews once no more than the margin is left
(Appendix A: 60-minute leases, a 30-minute margin).

### Excluding a machine

Whoever has a machine's key speaks as that machine. An operator revokes it (§6.5.3, "Exclusion")
from a machine of its own, admitted as a caller, while the authority runs with `runAuthority: 7400
obeying: #('operator')`; each act is a process there, granted the authority's port:

```sh
manytalk run --project . --build-dir operator/build --data-dir operator/data \
    --keys-dir operator/keys --secrets-dir operator/secrets --connect 7400 \
    --eval "(TesseraAdministrator at: 7400) revoke: 'node-3'"
```

- **`revoke:`** when the key may be in other hands: out at once. **`exclude:`** for a departure in
  good order. **`expect:roles:`** provisions a machine again: carry the new `node-3.prov` and
  `node-3.p2` to it, run `takeIn:` there, start it. **`clearMark:`** ends the mark of a contested
  machine; **`stateOf:`** tells what stands.
- Each answers a line: `revoked: machine node-3, number 1, disabled, credentials 0; floor 5 at epoch
  2, issuing at epoch 3`. An act may be asked again.
- A revoked voter counts as one that is down: a group of three goes on with two.

### Changing a machine's key

`rotate: 'node-3'`, asked in the same way, orders that a machine change its key pair while it runs
(§6.5.3, "Key rotation"). The machine does the rest by itself: it hears of the order at once where
it is at work, otherwise when it starts or renews, asks with a new pair until it has an answer, and
then says `this machine's key was changed on the order …`. The group goes on.

- It needs its enrollment secret (`node-3.p1`) in its secrets directory. Without it the machine says
  so once, and the order waits.
- `stateOf:` names an unused order, `withdrawOrder: '<order>'` takes it back, and `rotate:` places
  no second one beside it. `rotate: 'authority'` changes the key of the authority's own machine.
- It answers a key that may be in other hands only where the secret is not: otherwise revoke the
  machine and provision it again. Rotate a large fleet in parts, some 120 machines in 30 days.

## The non-production journal

A deployment whose homes dispatch their outbox (§6.4.5's NonProduction mode) runs a test journal
and a test recipient in a process of their own, on a machine admitted in both roles:

```sh
manytalk run --project . \
    --build-dir journal/build --data-dir journal/data \
    --keys-dir journal/keys --secrets-dir journal/secrets --workers 2 --no-step-limit \
    --connect 7400 \
    --eval "TesseraJournalMain runJournal: 7404 recipient: #idempotent authorityPort: 7400"
```

It writes `tessera journal ready`. The recipient is `#idempotent` (`createIfAbsent`),
`#nonIdempotent` or `#seenBeforeCreate`. Every call a home's leader makes is recorded before it is
answered, and a restart replays the records. Nodes told `journal:port:outboxQuota:` dispatch their
homes' outbox to it; while it is down a call is answered `unavailable` and the items wait, until the
outbox quota refuses new effects with `OutboxBacklogExceeded`.

## Starting a group of three

Choose seven free loopback ports: the authority's, three peer ports and three client ports,
listed by node id. Each node gets directories of its own, those of its machine's steps, and is
granted the other nodes' peer ports and the authority's port: a process connects only to its own
listeners and to ports named when it starts.

```sh
manytalk run --project . \
    --build-dir nodes/1/build --data-dir nodes/1/data \
    --keys-dir nodes/1/keys --secrets-dir nodes/1/secrets --workers 2 --no-step-limit \
    --connect 7402 --connect 7403 --connect 7400 \
    --eval "(TesseraNodeMain node: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) authorityPort: 7400) \
            root: #Shop classes: #(#Shop); run"
```

The same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once its loop listens, and runs until its process ends. What else a node is
told stands before `; run`, the same for every node: `homes:` for several homes, `scaled:`,
`journal:port:outboxQuota:`, `givesEvidence:`.

- **The machine says which deployment** a node belongs to: node 1 runs on the machine `node-1`. The
  node asks the authority for the deployment's facts and builds the home's configuration from them.
- **The facts are kept**: a node caches them in its data directory (the file `deployment`) and
  starts again from that copy while the authority is down; a damaged copy, or one of another
  deployment, keeps it from starting.
- **`--workers 2`** for a node, the authority and the journal: all cores but one, the default, bring such a
  group nothing and cost it more computing, at rest and for each request.
- **`--no-step-limit`**: a node runs until it is stopped; needed with `--reference` alone, whose runs
  end after 200 million steps.
- **Scaled intervals, for a gate run only**: `scaled: #(6400000 60000000 12800000)` gives every node
  of the group a tick interval, `T_retire` and an inclusion lag bound of its own, in microseconds,
  so that a completion retires within the run; report them, and keep `T_retire` at 60 s or more.
  Under the profile's values (60 s, 1 hour, 1 hour) a node cuts its first checkpoint half an hour
  after a completion.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; `SIGKILL` is a crash, which it survives.
- **One process per data directory**, enforced: `run` locks its directory (the file
  `.manytalk+lock`), and a second `run` over it exits 1, `in use by another process`, before its
  image loads (T48). A killed node's lock goes with it, so a restart needs no cleanup. Keep data
  directories on local disks.
- **A data directory from before TM4's slice 4f2 is refused** (its log records lack each entry's
  term of acceptance): start the nodes on fresh directories.

## A caller

A caller is a process granted the client ports and the authority's (`run --connect`), on a machine
admitted in the role of that caller. It asks the authority for its session and delivers requests
(`submit:`), status lookups (`lookUp:`) and strict queries (`query:references:`) to a node:

```smalltalk
| keeper alice authority statement node facts attempt response |
keeper := TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new at: 7400
    telling: [ :why | Transcript show: why; cr ].
alice := TesseraTrustRecords caller: 'alice' utf8Encoded.
authority := TesseraAuthorityClient to: keeper store issuerMachine port: 7400 role: alice
    over: keeper connections.
statement := authority sessionFor: 'alice'.
node := TesseraNodeClient to: 'node-1' utf8Encoded port: 7411 role: alice
    peerRole: (TesseraTrustRecords replicaOfGroup: 1) over: keeper connections within: 5000.
facts := node hello.    "ask again while its root, facts at: 3, is nil"
attempt := TesseraNodeClient attemptFor: facts send: #sellOneFor: with: { 'order-a' }
    caller: 'alice' statement: statement token: 'order-a' attempt: 1.
response := node submit: attempt.
node close.
response kind
```

- **Redirects**: a node that does not lead answers `#redirect`, its `text` the leader's node id
  when it knows one. Send there, or to the next node when the hint is empty or that node is gone.
- **Retries** go under the same key (the same statement and token, the next `attempt:`),
  wherever they are sent: the new leader answers from the record, never by running it again.
  `TesseraNodeCaller` is a caller that does both, and keeps what it sends and receives as the
  checker's history (`tessera:testing`).
- **Sessions come from the authority**, each to its own caller. While it is down there are no new
  ones; those issued go on.
- **A caller speaks for itself**: a node refuses a request under another caller's key before its
  home sees it (§1.4).
- **`SessionUnverified`**: the credential that signed the session fell under the floor. Ask the
  authority to state it anew (`TesseraAuthorityClient attest:as:`) and retry under the same key.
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

## Limits

- TESSERA is new and has run in tests only: keep nothing in it that you have nowhere else.
- A home may take 8 MiB on a node, with its log and its pending effects.
- On several machines each process is granted the addresses it uses, `run --listen <address>:<port>`
  and `run --connect <address>:<port>`: the page's section "On several machines".
- The issuer's key and the trust root's stay; a machine's key pair changes by `rotate:`.
- A caller closes its session at the authority's process (`TesseraAuthorityClient close:as:`);
  the homes learn of it by their own requests for certification over the same wire.
- Every home of a deployment is in one group, a node running a replica of each.
- Outbox items go across processes only to the non-production journal's process.
- Fixed ports and membership: the ports are named when the nodes start.

[references/deploying.md](references/deploying.md) is the page this skill follows.
