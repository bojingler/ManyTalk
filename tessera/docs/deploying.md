# Running TESSERA nodes

A home's history is kept by a group of voters (§2.1). In one image a group is simulated
(`TesseraWorld`); on one machine each voter is a process of its own, a **node**. This page is how
to start and stop a group of nodes, how a caller reaches it, and what survives a node's end. How
to test an application on a group is [testing.md](testing.md); what each answer means is
[answers.md](answers.md). The design is ADR-T01's notes of TM3
([ADR-T01](../../docs/maintain/adr/ADR-T01-tessera-remote-objects.md)).

## A node

A node is one `manytalk run` process of the project, started by `TesseraNodeMain`. It holds:

- **its voter**, Raft over its own **data directory** (`run --data-dir`): the log as segments of
  checksummed records, each synced before it is acknowledged, and the term and vote in two
  copies (`TesseraFileStore`);
- **its replica of the home**, which applies every committed entry in order (§2.2);
- **two ports**, on loopback or on an address of its machine ([below](#on-several-machines)): a
  *peer port* the other nodes connect to, and a *client port* callers connect to;
- **its machine's trust store and keys**: which deployment it belongs to, the credential that says
  what the machine may do, and the private key by which it proves who it is (below);
- **its voter's lease** from the identity authority (below): without a live one the voter writes
  nothing durably and answers nothing (fencing mechanism 3, §6.4.3).

One loop (`TesseraNodeLoop`) runs the voter, the peer connections, the deadlines and the lease; the
callers are served beside it, so that whatever a caller does, the voter goes on. The home is opened
on whichever node leads first, and every node answers callers once its replica holds the home's
root.

**Give a node, the authority and the journal two workers** (`--workers 2`), as the examples here do.
Without the option `manytalk run` uses all cores but one, which brings such a group nothing: on a Linux machine with 32
processors three nodes and their authority used 24 % of a core at rest, and 17 % with two workers; a request
took as long either way, and cost the group a fifth less computing with two. Where many homes on one node compute at the same time, try more.

**An image holds no home.** `manytalk build` ends with an error that names the actor (`cannot save the
image: actor 'tessera home 1' holds a region …`) where a class-side `initialize` of a project has
started a home, its log, an identity authority or a simulated group: every system started from such an
image would go on with it, and all of them would give out the same object IDs (§1.1.1, §6.4.3). Start
them from the program that a process runs, as `TesseraNodeMain` and `TesseraAuthorityMain` do and
`TesseraExampleDeployment` does in one image; what they knew before comes back from the data directory.

## The identity authority

Phase 0's single identity authority (§6.4.1) is a process of its own, started by
`TesseraAuthorityMain` with a build directory, a data directory, a keys directory and a loopback
port of its own, once the deployment has its keys (below):

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir authority/build --data-dir authority/data --keys-dir authority/keys \
    --workers 2 --no-step-limit --eval "TesseraAuthorityMain runAuthority: 7400"
```

It writes `tessera authority lease <L> ms, margin <M> ms, guard <G> ms`, then
`tessera authority rotation period <P> s, revocations <N>`, `tessera authority session rate <R> a
minute to one caller`, `tessera authority keeps old data …` and `tessera authority ready`. Started
with `runAuthority: 7400 obeying: #('operator')`, it also carries out the acts of the operator whom
that caller stands for ([below](#excluding-a-machine)). The deployment's genesis is in its journal already, from the operator's
step `beginIssuer:…`: the group's voters `node-1` to `node-<voters>`, the lease's duration, the
deployment's homes with their first reservations; every later act is recorded in its journal in its
data directory before it is answered, and a restart replays the journal. It does not start where no
authority was begun or where its keys are missing. It answers on its port, each asker as the role
allows that its credential proves:

- **the deployment's facts**, from which every node builds the same home configuration and its
  lease holder;
- **sessions**: a caller asks for its own, and closes its own. One caller gets at most as many in any
  minute as the deployment's session rate says, 600 unless the deployment states another; a request
  past it is refused with `LimitExceeded(sessionRate)`, and other callers' are not concerned. State it
  on the authority's machine while its process does not run: `TesseraTrustSetup here sessionRate: 60`.
  How long the data of old machines are kept after a group was brought back from a backup is stated in the same way
  ([restoring.md](restoring.md#if-your-own-rules-forbid-keeping-them-that-long));
- **leases**: each voter asks for its own, and asks again when no more than the margin is left
  (Appendix A: 60-minute leases, a margin of 30 minutes; a test may scale them, decision T39).

## The non-production journal

A deployment whose homes dispatch their outbox (§6.4.5's NonProduction mode, L1789) runs a test
journal and a test recipient in a process of their own, started by `TesseraJournalMain` with a
build directory, a data directory, a keys directory and a loopback port of its own (TM6's slice
6k2), its machine admitted as journal and recipient (below), and granted the authority's port, where
the machine renews its credential:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir journal/build --data-dir journal/data --keys-dir journal/keys \
    --workers 2 --no-step-limit --connect 7400 \
    --eval "TesseraJournalMain runJournal: 7404 recipient: #idempotent authorityPort: 7400"
```

It writes `tessera journal ready`. The recipient is `#idempotent` (it offers `createIfAbsent`),
`#nonIdempotent` or `#seenBeforeCreate`, as the simulated runs' recipients are. Every call a
home's leader makes — register, authorize, deliver, report, acknowledge, look up — is recorded in
its data directory before it is answered, and a restart replays the records, so that the journal
answers on as it would have, as a durable journal outside image rollback does (§6.4.1 L1605). It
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
operator carried to it once ([below](#letting-machines-enroll)): two steps, and the machine helps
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
run, `beginIssuer:…` adds the further homes. After an update from ManyTalk 0.11 or earlier start every node
once before you add one, so that it records which homes it has. Then start the nodes with the new number, one
after the other if you like. One that still runs without the new home keeps the group's whole log from that
home's first entry on, and its storage grows: do not leave it so for long. If you were adding a home under
0.11 or earlier when the update came, start every node with it before you update any: a node that never
heard of the home may have let its entries go, and cannot know that afterwards.

- **Compare two digests by eye.** `makeRoot` prints the digest of the trust root's public key, and
  every step that takes `root.pub` prints it again: they must be the same, since a machine
  believes whatever root it is given. `makeIssuerFor:…` and `certifyIssuer:` both print the digest
  of the issuer's request: compare them before you carry `issuer.cert` back.
- **The files you carry are public.** They stand in the data directories, each with a checksum,
  and what matters in them is signed. A private key never leaves its keys directory.
- **Keep the root apart.** Its machine needs no network, and its key signs one issuer, and another one if the group ever has to
  be brought back from a backup ([restoring.md](restoring.md)). Put the directory away afterwards, and never lose it: whoever has that key can name another issuer, and without it no new
  issuer can be certified.
- **A step may be run again**, after a stop or a mistake: it makes no second key, issuer or
  credential. The authority's steps need its data directory, so they run while its process does
  not.
- **Keep the names short.** A machine's name and its roles together take at most 4 KiB in their
  encoding, the names of the callers it speaks for among them; `expect:roles:` and `admit:roles:`
  refuse more (`TesseraProfile machineBound`). The deployment's name takes at most 256 bytes, an
  umlaut counting as two; the steps that begin a machine refuse a longer one (`deploymentBound`).
  Both bounds are Appendix A's: a machine's credential travels in the opening of every channel,
  which may have 128 KiB, and the deployment's name is in every signed object.
- **Never let the authority run again from an older copy of its data directory.** Its journal records
  every session, range and lease that it gave out. An older copy does not know the latest, so the
  authority would give the same ones out again: a new request can then be taken for an old one of the
  same session, and is answered with that one's result without being run. Nothing finds that out for you. Keep the
  directory on storage that survives a disk, and see "When the authority's data are lost" below.
- **A copy is good for one thing: moving the directory.** Stop the authority's process, copy the data,
  the keys and the secrets, start it from the copy, and never start the old one again.

### Letting machines enroll

A machine that holds an **enrollment secret** asks the identity authority for its credential itself
(§6.5.3, "Enrollment"; TM7's slice 7f). The first four steps of the table stand as they are; then:

| Machine | Step | Carry to |
|---|---|---|
| authority, once | `makeEnrollmentSecret` | |
| authority | `expect: 'node-1' roles: { TesseraTrustRecords replicaOfGroup: 1 }` | `node-1.prov` from its data directory, and `node-1.p1` from its **secrets directory**, to the node's |
| the node | `takeIn: 'node-1.prov'` | |
| authority | `forget: 'node-1.p1'` | |

A machine's name is 1 to 100 letters, digits, dots, hyphens and underscores, and does not begin with
a dot: files are named after it. The step refuses any other name and records nothing.

Every process then gets its directory of secrets as well, the authority's process too:
`--secrets-dir <secrets>`, beside `--keys-dir`. The authority derives each machine's secret from one
**enrollment master secret** of its own, so it keeps none of them.

- **The secret is the one thing you carry that nobody else may see.** Carry it over a way that you
  trust, and remove what is left of it on the way. `takeIn:` says whether it is there.
- **A network filter may slow the first start.** One that judges each program's connections was seen to
  hold up the first opening of a new `manytalk` file for 5 to 11 seconds, once for each file. Past ten
  seconds the opening is refused; the process asks again by itself.
- **Start the machine's process soon.** Until the machine has enrolled, whoever has its secret can
  ask first and take its identity over (§6.5.3, "What a disclosed secret can do"). Afterwards the
  secret alone gains nothing: the authority certifies no second key.
- **Watch the authority's lines.** `tessera authority: the machine node-1 is contested: …` says that
  somebody asked for that machine's credential with its secret and another key. If the machine
  itself runs well, its secret was seen by others; if it cannot start, somebody was faster, or it has
  lost its key pair. In each case revoke the machine and provision it again
  ([below](#excluding-a-machine)). One cause is harmless: the machine changed its key a moment ago,
  and a request that it had sent before was held up on the way. You cannot tell that from the line
  alone; where you are not sure, revoke.
- **Keep the secret of an enrolled machine** where it is: the machine enrolls again on it, over the
  key it has.
- **A lost master secret** stops nothing that runs, but no machine can enroll or change its key
  until every machine has a new secret (next section).

### When the authority's data are lost

If the directory is gone or damaged, or was put back as it stood earlier, the authority must not give out
anything any more (§6.4.1: "stop ordinary identity issuance and dispatch"). Phase 0 has no way back from
that: the authority is one instance, and its history is one of the deployment's assumptions (§6.3).

- **What goes on**: requests, queries and status lookups in sessions that callers have already, until the
  voters' leases end, an hour at most under the profile's values. After that the nodes answer nothing.
- **Start no node again**, and stop whatever would (`Restart=always`): a node that starts asks for a lease
  that nobody can give, and answers nothing from then on. When two have started again, nothing is left.
- **What to do**: stop the authority's process if it still runs, and query the state you need at once.
  Begin a new deployment, with a new name, new keys and new data directories, and enter that state there
  by requests of your own. Keep the old nodes' directories: they hold the record of what was done.
- **What not to do**: put an older copy back, or begin the authority anew under the same name.

### When the master secret is lost

The enrollment master secret, `enrollment` in the authority's secrets directory, is needed whenever a
machine enrolls or changes its key. If it is gone, and a backup of the directory does not bring it
back, make another and give each machine a **new secret** (§6.5.3, "A new secret"; TM7's slice 7o).
Nothing is revoked, no machine that has enrolled changes its key, and the machines go on renewing
meanwhile. A backup of the old one is worth nothing afterwards: put back, it would void the secrets
that you carried.

**Only if nobody else can have seen it.** Whoever has the old master secret knows the secret of every
machine. Then a new one is not enough: revoke each machine and provision it again
([below](#excluding-a-machine)).

| Machine | Step | Carry to |
|---|---|---|
| authority, its process stopped | `replaceLostMasterSecret` | for each machine that it names, `node-1.prov` and the secret `node-1.p2`, to the machine |
| each machine, its process stopped | `takeIn: 'node-1.prov'` | |
| authority | `forget: 'node-1.p2'` | |

- **Start the authority again as soon as the first step is done.** The machines can wait for their
  secrets, one after another. `takeIn:` says `its key pair stays` for a machine that has enrolled, and
  `it takes a new key pair` for one that has not since you provisioned it last.
- **First the machines that are to change their key.** One that has an order (`rotate:`) and has not
  carried it out cannot do so before its new secret is there. Bring it within a rotation period,
  30 days: a machine that was away for longer is refused by its peers until it has the secret. It
  then changes its key and comes back by itself.
- **The step replaces no master secret that is there**: it refuses. After a stop, or if you lost one
  of the files on the way, run it again: it gives the same numbers and writes the files again.
  `makeEnrollmentSecret`, for its part, makes no second one where machines hold secrets already.
- **A machine that was revoked or excluded gets nothing.** `expect:roles:` brings it back, as always.
- **An old `.prov` file is refused** by a machine that has taken a later one in.

### How a credential stays current

A credential belongs to an **epoch**. The authority begins an epoch every 30 days (Appendix A), and
the **floor**, the lowest epoch that anybody still accepts, follows one period behind: a credential
is good for 30 to 60 days after a machine got it. Nobody has to do anything for it.

Each process asks the authority for its machine's credential when it starts, and once every ten
minutes after that (Appendix A, "Order check interval"; `TesseraCredentialKeeper`), on a channel
that it opens for the purpose. A node, and the journal's process, stay on that channel, and the
authority tells them of a new epoch or floor at once (TM7's slice 7g). They ask again after half a minute
of quiet, so that they find out when the path has forgotten the channel. The operator reads then `the channel to
the identity authority gave no answer (…) and is made again`: the first time at once, and once an hour at most with
the number of times since. Again and again, it means a firewall or a router that forgets quiet connections early. They open their other
channels again under the new credential, each beside the old one, which closes once the new one is
open, so that a floor that rises interrupts nothing that is in reach. A caller's process asks again
when it finds its credential refused. While the authority is down a process goes on with the
credential it has, and asks again. If the authority refuses the credential, because the machine was away for longer
than two periods of the deployment's keys, the machine enrolls again; for that it needs its secret.
What stands in the way is on the process's standard output, once for each reason: `tessera node 1:
the identity authority is not reached`.

### Excluding a machine

Whoever has a machine's key speaks as that machine. If a key may be in other hands, **revoke** the
machine (§6.5.3, "Exclusion"; TM7's slice 7g): the authority signs a floor that names its
credentials, every machine that hears of it closes its channels to it, and nothing more is issued to
it. This takes a machine of the operator's own, admitted as a caller, `{ TesseraTrustRecords caller:
'operator' utf8Encoded }`, and an authority started with `obeying: #('operator')`. Each act is a
process on that machine, which prints what stands of the machine afterwards:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir operator/build --data-dir operator/data \
    --keys-dir operator/keys --secrets-dir operator/secrets --connect 7400 \
    --eval "(TesseraAdministrator at: 7400) revoke: 'node-3'"
```

`revoked: machine node-3, number 1, disabled, credentials 0; floor 5 at epoch 2, issuing at epoch 3`

| Act | When |
|---|---|
| `revoke: 'node-3'` | its key may be in other hands: it is out at once, wherever the new floor arrives |
| `exclude: 'node-3'` | it leaves in good order: nothing more is issued, and its credentials fall with the epochs |
| `expect: 'node-3' roles: { … }` | it is to come back, or its secret was seen: provisioned again under the next number |
| `clearMark: 'node-3'` | it was contested, and you know why |
| `rotate: 'node-3'` | it is to change its key pair and goes on working (next section) |
| `withdrawOrder: '<order>'` | it is not to, after all, and has not yet |
| `stateOf: 'node-3'` | you want to see its number, credentials and unused orders, and the floor |

**How soon a revocation counts.** Each process refuses the machine from the moment at which it has the new floor:

| The process | It has the new floor |
|---|---|
| stays on its channel to the authority: a node, the journal | in less than a second |
| the same, where the path forgot that channel (a firewall that started again) | after some 40 seconds at most |
| a caller's | with the next channel that it opens to the authority or to a node that has the floor; it holds no state that others rely on |
| cannot reach the authority | not before it can again, or before a channel opens between it and a machine that has the floor: a floor passes when a channel opens, and not on one that is open |

So a machine that is cut off from the authority may go on trusting one that you revoked. If a key is in other hands
and a part of the network is cut off, stop the revoked machine itself, or the processes in that part.

- **To bring a revoked node back**, ask for `expect:roles:`, which writes `node-3.prov` and the new
  secret, `node-3.p2`, into the directories of the authority's machine; stop the node, carry the two
  to it, run `takeIn: 'node-3.prov'` there, and start it. It makes a new key and keeps its log: it is
  the same voter. **Only with its data directory**: see the next point. The authority's process needs its `--secrets-dir` for this. After `exclude:` the
  authority refuses this while a credential of the machine still stands: revoke it, or wait for the
  floor.
- **A node whose data directory is lost does not come back.** What it acknowledged is gone, and with an empty
  log it could help to elect a leader that lacks requests which were answered. The authority knows the
  storage on which each voter had its leases and refuses any other: the node says `otherStorage another
  storage: …` and takes no part. Its place stays empty until a change of the group's members is
  supported. The group goes on with the other two, and bears no further loss: plan the move of its state to
  a new deployment. A directory that you move whole to another disk of the same machine, as below, is
  the same storage.
- **Never start a node from an older copy of its data directory**, as little as the authority. The copy lacks what
  the node acknowledged since, and nothing finds that out: requests that were answered can be lost. Leave the data
  directory out of every backup of the machine: it holds the identity of the storage, by which the authority knows
  the voter, and that must be lost when the data are.
- **To move a node to another disk of the same machine:**
  1. Stop the node.
  2. Copy its whole data directory. The identity is in two places there, `raft-begun` and `raft/storage`: see that
     both are in the copy, and compare the copy with the original, byte by byte (`diff -r`).
  3. On the old disk rename or remove both, `raft-begun` and `raft/storage`. A node that finds its log and no
     identity does not start: its process ends, with `no identity of its storage` on its standard error.
  4. Only then start the node from the copy, and never start the old one again.

  With these steps no two copies of a voter run, which §2.1 asks a deployment to see to. **Not to another machine:**
  a node's key never leaves its machine (§6.5.3), so a node whose machine is replaced is one whose data are lost.
- **A revoked voter counts as one that is down**: a group of three goes on with two, and stops if
  another one ends. Bring it back soon.
- **A restored backup or a copied disk** may hold a key that was used elsewhere: revoke the machine.
- **At most 1,024 revocations** stand at a time (Appendix A). The authority begins an epoch early
  when half of them are used, and a revocation that finds the list full raises the floor, which
  empties it. The machines in reach have the next credential by then; the act waits for them, for ten
  seconds at most. A machine that was away enrolls again when it returns.
- **An act may be asked again**: `TesseraAdministrator` does so for a minute if the authority does
  not answer, and it takes effect once. If `expect:roles:` is refused because its files could not be
  written, make room for them and ask again: the machine keeps its number.

### Changing a machine's key

A machine changes its key pair while it runs, on an operator's order (§6.5.3, "Key rotation"; TM7's
slice 7h). The order is an act as those above are, asked from the operator's machine:

```sh
    --eval "(TesseraAdministrator at: 7400) rotate: 'node-3'"
```

`ordered: machine node-3, number 1, enabled, credentials 1; floor 5 at epoch 2, issuing at epoch 3, rotation order 5f0c…`

Nothing else is to be done by hand. A machine at work hears of the order at once, any other when it
starts or asks for its credential. It makes a new key pair, asks the authority to certify it, and
the authority revokes its old credentials in the same step. The machine destroys the old pair, opens
its channels again, and says on its standard output: `tessera node 3: this machine's key was changed
on the order 5f0c…`. The group goes on meanwhile. An answer that is lost, and a stop at any moment,
cost nothing: the machine asks again with the same pair until it knows which one holds.

- **The machine needs its enrollment secret**, `node-3.p1` in its secrets directory. One that was
  given its credential by hand has none and cannot change its key: it says so once, and the order
  waits. Provision it again instead ("Excluding a machine").
- **`rotate:` orders once.** While an order for the machine is unused, asking again places no second
  one and the answer begins with `ordered before`. `stateOf:` names the unused orders;
  `withdrawOrder:` takes one back.
- **The authority's machine changes its own key** in the same way, within a second:
  `rotate: 'authority'`. It says so on its standard output (`tessera authority: this machine's key
  was changed on the order …`). Every channel to it ends and is opened again, the voters ask for
  new leases, and sessions are stated anew. The issuer's key is another one, and stays.
- **`this machine's key is not changed yet: …`** gives the reason, once for each. The machine goes
  on with the key that it has, and tries again.
- **If a key may be in other hands and the secret is not**, a rotation is the answer: whoever has
  the old key alone cannot rotate, and is out as soon as the machine has. If the secret may be seen
  too, or the wait is too long, revoke the machine and provision it again.
- **How many at a time.** Each rotation puts one or two revocations on the floor's list, which leave
  it within two periods. The authority begins an epoch early at half of the list (512), and a
  rotation that finds it full raises the floor; it then waits for the machines in reach, as a
  revocation does. Rotate a large fleet in parts: up to some 120 machines in 30 days the half is
  never reached.

## Starting a group of three

Choose seven free loopback ports: the authority's, three peer ports and three client ports, listed
by node id. Start the authority, then the nodes. Each node gets a build directory, a data directory
and a keys directory of its own, those of its operator's steps, and is granted the other nodes' peer
ports and the authority's port (a process connects only to its own listeners and to the ports named
when it starts, decision T32):

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir nodes/1/build --data-dir nodes/1/data --keys-dir nodes/1/keys \
    --workers 2 --no-step-limit --connect 7402 --connect 7403 --connect 7400 \
    --eval "(TesseraNodeMain node: 1 peerPorts: #(7401 7402 7403) \
            clientPorts: #(7411 7412 7413) authorityPort: 7400) \
            root: #TesseraStock classes: #(#TesseraStock); run"
```

and the same for nodes 2 and 3, with their own id, directories and grants. A node writes
`tessera node <n> ready` once it listens on both ports, and runs until its process is stopped. If the
part of it that serves the callers fails, the process ends with that error, and is to be started
again ("What starts a process again" below). What else
a node is told stands before `; run`, the same for every node of the group.

- **The machine** says which deployment a node belongs to. A node does not start on a machine that
  holds no credential which stands and cannot enroll, or whose name is not the one of voter `<n>`:
  node 1 runs on `node-1`. It asks the authority for the deployment's facts until it answers, judges
  them as it judges a peer, keeps a copy in its data directory (the file `deployment`), and starts
  again from that copy while the authority is down. A copy that is damaged and facts of another
  deployment are refused: the node does not start.
- **`--no-step-limit`** lets a node with `--reference` run without the evaluation's step budget; any
  other has none.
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
- **Callers at a time**: a node, and the authority, takes 1,024 callers at most, and fewer where the operating
  system lets a process open fewer files and connections. It keeps 160 of them for itself: 64 for its files, 64 for
  connections that are still opening and 32 for the other machines. So with Linux's usual limit of 1,024 it takes 864 callers,
  and with the 256 that a Mac often has, 96. It says so at its start: `tessera node 1 takes 864 callers at a time, for it may
  open 1024 files and connections. 1024 callers need 1184 (ulimit -n)`. For all of them allow 1,184: `LimitNOFILE=1184` in a systemd
  unit, `ulimit -n 1184` in a shell, `SoftResourceLimits` with `NumberOfFiles` in a launchd job. Windows has no such limit.
  With fewer than 176, which leaves 16 callers, neither of them starts, and says what it needs.
  Only the node that leads runs requests, so every node needs places for all callers, and more nodes give no more of them. A caller keeps its
  place while it is connected, for ten minutes without a question ("Limits"): let one that has nothing to ask for a while close its
  connection. A further caller is refused: its connection is closed without an answer, as the specification has it (§6.5.4), and it
  tries again. For a gate run `callerChannels: 4` sets another number, and a line reports it: `tessera node <n> channels
  with callers 4`; the node then needs 160 and that number.
- **What happens in a node**: `tellsEvents: true` writes a line for each event of its loop, `tessera
  node <n> at <milliseconds> ms: …`: a change of leader, a lease given or refused, a channel that
  ended and why; and `tessera node <n>, callers: ended <machine> <why>` for a caller's channel. It is
  for finding out what a run did; without it a node says only what an operator has to know.
- **Stopping**: `SIGTERM` or `SIGINT` ends a node; so does `SIGKILL`, which is a crash.
- **What starts a process again.** Nothing in TESSERA does: a node, the authority or the journal whose
  process ended stays down until somebody starts it with the same command. Have the operating system do
  it: a systemd unit with `Restart=always` and `RestartSec=2`, a launchd job with `KeepAlive`, a service
  on Windows. It is safe after any end, since what a process promised is on its disk before it is said,
  but for one case: while the authority's data are lost no node may start again ("When the authority's
  data are lost"). A process that ends again and again needs a person: its standard error says why
  ("What survives a node's end").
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

## On several machines

Everything above names a process by a port, which is a port of loopback. Wherever a port stands, an
address with its port may stand instead, as a string: `'192.0.2.7:7401'`, an IPv6 address in brackets
(`'[2001:db8::7]:7401'`). The address is a literal one; no name is resolved. The two forms may be
mixed, as where the authority runs on the machine of a node.

A process is granted each address when it starts: its own with `--listen`, those it connects to with
`--connect`. The machines `node-1` to `node-3` at 192.0.2.1 to 192.0.2.3, the authority beside node 1:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir node/build --data-dir node/data --keys-dir node/keys \
    --workers 2 --no-step-limit \
    --listen 192.0.2.2:7401 --listen 192.0.2.2:7411 \
    --connect 192.0.2.1:7401 --connect 192.0.2.3:7401 --connect 192.0.2.1:7400 \
    --eval "(TesseraNodeMain node: 2 \
            peerPorts: #('192.0.2.1:7401' '192.0.2.2:7401' '192.0.2.3:7401') \
            clientPorts: #('192.0.2.1:7411' '192.0.2.2:7411' '192.0.2.3:7411') \
            authorityPort: '192.0.2.1:7400') \
            root: #TesseraStock classes: #(#TesseraStock); run"
```

This is node 2. The authority is started with `--listen 192.0.2.1:7400` and `TesseraAuthorityMain
runAuthority: '192.0.2.1:7400'`.

- **An address gives nobody a role.** Who answers there is what its credential says. An address that
  leads to another machine of the deployment opens no channel, and the group goes on without that
  link.
- **Nothing goes in the clear.** Beyond loopback ManyTalk carries a connection over TLS 1.3 or not at
  all; the opening then proves both machines over it (§6.5.4).
- **Each machine keeps its own keys.** Make them on it, and carry between the machines only the public
  files and, once, each machine's enrollment secret ([above](#giving-a-deployment-its-keys)).
- **The firewall** of each machine has to let the two ports in from the other machines and from the
  callers, and the authority's port from everybody of the deployment. ManyTalk changes no setting. A
  machine whose incoming connections are blocked while its outgoing ones pass cannot lead its group:
  it steps down after some four seconds, and another node leads.
- **What was tried.** `tessera/tools/machines_run.py` plays these steps and a group's cases on the machines
  that an inventory names ([testing.md](testing.md), "On several machines"). It did so on 2026-12-25 between
  two Macs and a Linux machine of one network, and between the two Macs and a Windows machine. Longer
  and slower paths were tried with a relay on one machine.
- **A slow path** delays the node behind it, not the group. A node that was away until its peers dropped
  the log that it lacks gets a checkpoint whole, then the entries since, each once; the leader stays
  meanwhile. A path that carries less than its group commits keeps the node behind: it counts toward no
  majority until it has caught up.
- **All nodes run one version.** What the voters say to each other may change from one version of TESSERA
  to the next, and nodes of two versions form no group.

### When a machine is not reached

Nothing has to be done: whoever made a channel makes it again by itself. How soon it notices depends
on what happened.

| What happened | When the channel ends | What follows |
|---|---|---|
| The other process ended, or its machine shut down | at once | an attempt every quarter of a second (a node), or the next node is asked (a caller) |
| The other machine lost its power, a cable is out, or a firewall started again and forgot its connections | ten to eleven seconds after the first message that nothing answered | the same; an attempt that nobody takes is given two seconds |
| The other machine reads nothing of what is sent to it | ten seconds after it last took something | the same |
| This machine slept, or its process was stopped | not for that alone; the seconds are counted while the process runs | the channels go on if the path still knows them |

At a port where nobody listens an attempt is refused at once on macOS and Linux. Windows tries again by
itself and says so after two seconds. No node waits for that, since its loop only begins a connection and goes on;
a caller does, at each node whose process has ended.

A process that got a message and has no answer ready says so within two seconds with a sign of four
bytes. So a node or an authority that is slow is not taken for one that is gone, as long as its loop
runs; a home may work on one request for as long as it did before. A loop that stands still for more
than ten seconds loses the channels on which others wrote to it, and they open them again. Two sides
with nothing to say send nothing. A path that forgets connections on which nothing was said for a
while is therefore noticed at the next message, and that message waits the ten seconds.

The operator reads `the peer was silent for 10000 ms` beside the machine's name in a node's events
(`TesseraNodeLoop status`). Once in a while it means a path that was interrupted; again and again for
one machine, a firewall or a router that forgets connections early, or a machine that is overloaded.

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
the caller sends it there at once, or after a short wait to the next node when the hint is empty or
gone. A second redirect in a row waits too: while a leader is elected two nodes can name each other.
The next request begins at the node that answered last, which spares it the redirect. `TesseraNodeCaller`
is such a caller, and it keeps what it sends and receives as the checker's history
([testing.md](testing.md)).

- **Sessions** come from the identity authority and from nobody else: it issues one to the caller
  that asks on its own channel. While it is down there are no new sessions; those issued go on.
- **A caller speaks for itself.** A request, a retry or a status lookup under a key of another
  caller is refused by the node, before the home sees it (§1.4).
- **A channel stays open** for the caller's next delivery. A node closes one on which nothing was
  asked for ten minutes; one delivery at a time is answered on a channel. A caller to whom a node
  gives no sign for ten seconds after a request gives the channel up and asks the next node
  ("When a machine is not reached"); where the path forgot its channels to several nodes, it finds
  out each at its turn.
- **A retry** goes under the same key wherever it is sent (§1.4): the new leader answers it from
  the record, never by running it again.
- **A caller that runs for days** calls the keeper's `step` from time to time, after its
  connections' `step`: that is what renews its machine's credential. One whose channels are refused
  calls `refreshWithin:`, which asks at once.
- **What a caller asks of the authority, it waits for**: a session, a session stated anew
  (`attest:as:`), a credential (`refreshWithin:`). While the authority's machine is off, each attempt takes
  two seconds, on Windows also where only its process has ended, and `within:` says for how long attempts
  are made. A caller that has requests to send
  meanwhile asks in a Task of its own, with a keeper and connections of its own, which no other Task uses:
  `TesseraNodeCaller commitsWithPorts:authorityPort:` does.
- **`SessionUnverified`** says that the home cannot verify the caller's session: the credential that
  signed it fell under the floor. Ask the authority to state the session anew
  (`TesseraAuthorityClient attest:as:`; §6.5.5) and send the request again under the same key.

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
  written tail, or a checkpoint that is gone, stops its voter; it is never skipped or repaired by guessing.
  Found while the node runs, its process runs on and answers nobody, and says so in one line:
  `tessera node 2 at 512 ms: stopped the log of node 2 …`. Found as the node starts, its process ends, with the
  reason on its standard error: `Unhandled TesseraLogFault: … fails its checksum: node 2 stops`. To start it again
  changes nothing, so let a service manager give up after a few attempts. Watch for both: the group goes on
  without the node, and bears no other loss meanwhile. Rebuilding a voter from its peers is not yet a command.
- **Do not empty a node's data directory** to have it start again. What a voter acknowledged and whom it
  voted for would be gone, and requests that were answered could be lost with it. A node whose `raft`
  directory was emptied finds the file `raft-begun` beside it and does not begin anew. Its place in the
  group stays empty until a change of the group's members is supported.
- **Why a node ended** is on its standard error: an error nothing handled ends the process with
  a line `Unhandled <class>: <text>`. Keep each node's standard error in a file.

## Updating to a newer version

**There is no way back.** The identity authority does not start with ManyTalk 0.11 again once a backup is registered, and a node that ran a newer version never does. Such a node ends with
`Unhandled TesseraLogFault: the record of eligibility of node 3 fails its checksum: it stops`. Nothing is damaged
then: start it with the newer version, and delete nothing. So keep the newer version's folder once a node ran it.

- **Update one process after another,** the three nodes and the identity authority, in any order. End one, start it over the
  same directories with the new version, and wait for its `ready` line before you go on to the next. The group goes on
  meanwhile, with nodes of both versions in it.
- Callers of both versions reach a group of either, and a request of before the update is answered with the same receipt.
- This was tried from 0.11.0 on macOS, Linux and Windows, with groups of three nodes: with one home and with two, in both orders, with
  a home added afterwards, and with logs that 0.11 had shortened. Leave the group in a mixed state for
  no longer than the update takes, and add no home before every node ran the new version ("Giving a deployment its keys").

## Backups of a group

**A group cannot be brought back from its backups yet** ("Limits"; [restoring.md](restoring.md) says what that will need). A node can make them already, and has the identity
authority register each, without which none can ever be used.

Tell a node `backsUpEvery: 86400 keeping: 7` before `; run`, and it makes a backup of its group once a day and keeps the last seven.
Ten minutes, 600, are the shortest interval. One node of the group is enough. A second one that does it too makes up for the loss of the first.

- **Copy them to another machine.** Each is one file under `backups` in the node's data directory, on the same disk as what it is a
  backup of. Its name says the group, the node, the recovery lineage and the entry of the log at which it ends: `g1.n2.l1.000000001234`.
  No two nodes give the same name. A file that you copied while the node was writing it is no backup, and is refused when it is
  read; the next copy of it is one.
- **They hold what the homes hold,** readable by anybody who has the file. Keep them like a node's data directory.
- **The first one** is made a minute after the node started, once one of its homes was opened. The next ones follow the interval by the
  wall clock, also after the node was started again. Where nothing was committed since, none is made.
- **A node says when there is none:** `tessera node 2: no backup: ` and why, once for each reason until the next one is registered, and it tries
  again after a minute. Watch for that line; a node that hears no leader of its group says it too. `tellsEvents: true` has it say each backup that
  is registered as well.
- **What the node registers it has read again** from the disk and compared. It deletes its own old ones, all but the last so many and the last
  one that is registered, and nothing else: a file that it finds damaged stays, and is told, and so does whatever you put beside
  them under a name of your own. What you copied elsewhere is yours to delete.
- **Leave room on the disk** for three more files than are kept, each as large as the node's log with its checkpoints, 64 MiB at most. A
  disk that is full stops the node: its voter cannot write its log any more. The part of a backup that found no room is deleted
  at once and tried again after an hour, but a node that wrote in that moment has stopped, and is to be started again.
- **Give the node memory.** A backup of a log of 48 MiB, nearly all that a node stores, took up to 850 MB beside the 500 to 750 MB of the node
  itself. ManyTalk takes a quarter of the machine's memory at most, unless `--heap-limit` says otherwise, so a node that makes backups wants
  a machine of 8 GB. Where the memory does not suffice, the making of the backup ends (`… ended on ResourceExhausted`) and is tried again
  after an hour, or the node itself ends.
- **It holds nobody up:** that backup took 6 seconds of one processor core, and the node's loop never waited as long as 0.2 seconds, measured on a
  Linux machine with a fast disk.

## Whom TESSERA trusts

TESSERA keeps its promises when machines crash, stop, sleep, lose their network or their messages, and
against anybody on the network who holds none of their keys (§6.5.1). **It does not keep them against a
machine of the deployment that lies.** A machine that holds a credential which stands and does not follow the
protocol is outside the fault model, as is one whose private key somebody else has: if it is a voter, requests
that were answered may be lost or run twice. Give a credential only to machines you run yourself, keep their
keys where nobody else can read them, and exclude a machine as soon as you doubt it ("Excluding a machine").

## Limits

- **TESSERA is new and has run in tests only.** Do not keep anything in it that you have nowhere else.
- **There is no way back from a backup yet.** A node can make backups ("Backups of a group"), and no real group can be restored from
  them so far: the identity authority refuses it. How it will go, and what it will need, stands in [restoring.md](restoring.md). A copy of a node's data directory is no backup. Do not put one back: the node would return to a state that it has left, and what the group answered since
  could be lost. Where two of three nodes have lost their data, the group's data are lost.
- **A node stores 64 MiB** (`TesseraNodeMain quota`), its log and its checkpoints together. A home may take an
  eighth of it, **8 MiB** with its log and its pending effects, and all homes together 70 percent. A home
  that is full refuses what would make it larger, and goes on answering ([guide.md](guide.md), "Limits").
- **The classes whose objects a home stores keep their instance variables, in the same order.** A node that is started with a
  class that has one more or one less ends with `a version of <class> with another shape`, and so does the next one: start them
  with the earlier class again, nothing is lost. A node that is started with two of them in another order, or with another name in the
  place of one, does not start either: it says which names it stored the objects with. The superclasses' variables count as well. For another shape, add a class
  and move the state by a request. Methods may change: stop every node, then start all of them with the new code.
- **A variable that only gets another name** keeps its values, since a stored object holds them in their order and without names. Stop every node, remove the file `classes` in the
  data directory of each, and start them with the new class. The nodes write that file anew. So do that for a mere renaming alone: nothing looks at the order then.
- **The names are looked at from the second start on** with this version or a later one: at the first each node takes them as it finds them. So don't change a stored class in the same step as the update from ManyTalk 0.11. An order that changed
  just then isn't noticed, nor one that changed while 0.11 ran: that looks at the number alone.
- **A request may take 256 MiB of memory while it runs,** what its home needs for it aside, and each home of a node runs one at a time. A request that asks for more is refused, and the node goes on. But a node whose homes all ask for
  much at once, or that makes a backup meanwhile, can still run out: give it a `--heap-limit` that has room for both.
- **The `initialize` of a home's root runs without a bound** on its work or its memory, once, when the home is opened. It is your own class: keep it short.
- **A node at rest uses 5 to 9 % of a processor core**, measured on a Linux machine, and 500 MB of memory; the identity
  authority uses 3 %. The first request after more than a second without one takes some 10 ms longer than the ones
  that follow it, and some 25 where the node that the caller asks first does not lead: a node at rest looks every
  25 ms whether its homes ask it something.
- Where a path forgets its connections, only the side that made a channel finds it out by the
  silence ("When a machine is not reached"). The other side's half keeps its place until a newer
  channel of the same voter comes, or of the same machine where it stays at the authority; or until
  nothing was asked on it for ten minutes at a node, thirty at the authority and the journal.
- The key of the issuer and that of the trust root stay: only a machine's key pair is changed while
  the deployment runs ("Changing a machine's key").
- An operator cannot change the roles of a machine that stands: revoke it, and expect it with the
  other roles.
- A node, the authority and the journal keep every floor they met in their trust journal, up to 54 KB
  for each, which counts towards the data directory's quota.
- A channel ends when the other machine takes nothing of what is sent to it for ten seconds, or when
  more than 32 MiB wait for it; the machine that made it opens another. A caller whose answers wait
  (1 MiB) is not heard until it reads them.
- A caller closes its session at the authority's process (its wire's record 3; §1.5 L834); the
  homes learn of it by their own requests for certification over the same wire (record 4), at the
  interval a run's fourth scaled interval gives (TM6's slice 6k).
- Every home of a deployment is in one group (T52), a node running a replica of each.
- Outbox items are dispatched across processes only to the non-production journal's process, a
  test journal and recipient (TM6's slice 6k2); the gate's case runs it with one home, though a node
  takes several.
- The ports are fixed when the nodes start; membership does not change.
