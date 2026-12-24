# TESSERA on ManyTalk

An extension of ManyTalk with **remote objects**: persistent objects grouped into *homes*, each
home with one serial history kept by a replicated log, requests that run at most once per key, and
honest answers under failure. Its contract is the TESSERA specification,
[`spec/TESSERA_foundation_specification.md`](../spec/TESSERA_foundation_specification.md) (version
1.5), with its reproducibility part, edition 16
([`spec/TESSERA-A1-edition-16.md`](../spec/TESSERA-A1-edition-16.md), the vectors and the reference
program beside it).

TESSERA was specified as a system of its own. Here it becomes part of ManyTalk: `RemoteObject`, a
third hierarchy under `Object`, written in ManyTalk on its actors, transactions and structured
concurrency, with the changes it needs in the kernel and the VM kept small and listed. The work is
done on branch `TESSERA`, whose outcome is its merge into `main`.

## Status

Milestone TM1, one home in one image, is complete (2026-11-27; ADR-T01's notes of milestone TM1),
and so is TM2, three replicas simulated in one image (2026-12-01; ADR-T01's notes of milestone
TM2): TESSERA §8's decisive test passes on a simulated group of three, with §6.2's coalescing by
key, §7.2's receipt, coalescing, allocation and leader-change cases, §7.3's crash and corruption
cases, stale reads (§2.3) and expected versions (§2.1). TM3, three processes on one machine, is
complete too (2026-12-02; ADR-T01's notes of milestone TM3): §8's decisive test passes across
three node processes, each over its own files, with their leaders killed and restarted
(`crates/manytalk/tests/tessera_nodes.rs`), and the checker written apart accepts the run's
history. TM4, Phase 0a, is complete (2026-12-04; ADR-T01's notes of milestone TM4): it is claimed
under the port's profile MT-P0-1 ([docs/profile.md](docs/profile.md)) in the conformance report
[docs/conformance-0a.md](docs/conformance-0a.md), with retirement and the ledger of elapsed time,
session lifetime, compaction, the profile's bounds and fencing mechanism 3. TM5, Phase 0b's
staging half, is complete (2026-12-05; ADR-T01's notes of milestone TM5): it is claimed under the
profile's version 2 in the conformance report
[docs/conformance-0b.md](docs/conformance-0b.md), the trust layer's half waiting for TM7.
Several homes share one group (with the history format's version 3 and the
checker for it), a request declares what it reads at other homes, and a replica supplies what a
stager fetches as a closure bundle under a statement of type 14, which a home's leader verifies
and stages before the turn, within its staging places, bound and deadline, and the turn reads
what was staged: a declared mutable object or an undeclared one rejects it as TESSERA says; the
simulated world hosts several groups on the same machines, and a staging reaches another group's
replicas; a staging place is held no longer than its deadline when suppliers are slow or silent,
and a run reports its reply times and holds; a leader probes the homes it stages from, and sheds
the attempts that wait for a place where its own probe of their home has just failed; and the
home an OID belongs to answers another home's request for an observation of publication from
one logged entry, whether something is published under the OID, nothing is, or it is spent;
an attempt that finds nothing published under a declared OID awaits that answer, and a turn
that sends to the object is recorded `NotYetPublished` or `ObjectGone`; once an answer shows the
object published, a supplier that lags it declines and the fetch goes to the next supplier;
an attempt that still awaits at its deadline gives up its place and waits at its position, gives
way to another delivery on a full queue, and ends `ClosedSession` when its session closes; an
OID that no home holds is looked up at the identity authority, and a send to it is recorded
`NotYetPublished` at the turn's own home; every answer is kept with the record of what answered,
and a rise of the floor drops the answers it refuses and asks for them again, or ends an attempt
that staged a member under a refused credential before it is evaluated; under a full queue
of the home's own work, each request is still answered within two of its entries, and the home's
ledger ticks while its entry waits; more attempts than one request names are named over several
requests, whole and in the order of their positions, each within the rounds §2.3 bounds; and a
staging keeps up to 16 fetches on their way, their limits together within the staged-byte bound,
and an attempt that awaits more OIDs than one request holds is named k at a time, each next
request at once; an attempt begins a further wait for a home whenever a fetch of it finds nothing
published, while another home still holds its fetches back too, an answer from before a commit
decides no later key, and a chain that alternates between two homes behind a lagging replica is
awaited once, every fetch after the answer naming its revision; and a home's leader may keep a
cache of the objects and facts it verified, from which it stages a later attempt with the same
outcome and the same count toward the bound, and spares from early shedding an attempt whose
declaration it holds; and a strict query declares what it reads at other homes and is staged
as a request is, failing as a turn would be recorded, or answered `Unavailable` where what it
declares cannot be staged or does not fit; one evaluation serves the deliveries of a query key
that arrived before every fact it relied on, which could have changed, was requested, and the
others are served by the key's next attempt, staged afresh; a supplier whose answer states
another recovery lineage or timeline is refused, even signed; and across processes three node
processes run a replica of each of two homes of one group and stage across them, a lookup going
to the identity authority's process, through a lost reply and its leader's crash.
Since TM5 the port takes TESSERA v1.6 (2026-12-05) in slices 5k to 5q (ROADMAP, 'Left open by
TM5'): among them, a turn records its dependency set, each published object of its own home that
it read, tested or stored into, with the version it read, which every replica checks before it
installs the turn (the kernel's read set, H14; the history format's version 5).
TM6, Phase 0c, is complete (2026-12-17; ADR-T01's notes of milestone TM6): it is claimed under the
profile's version 5 in the conformance report [docs/conformance-0c.md](docs/conformance-0c.md),
with two of §7.3's runs named as not yet run (decision T66). A home asks the identity authority
for the certification of closed sessions, records certified ranges as coverage and compacts them
to retired ranges below a horizon, within the bound on open sessions; its outbox is registered,
dispatched, resolved and compacted against a test journal and a test recipient, with
reconciliation for what stays unresolved and §7.3's drain test across processes against the
journal's own process; and two models of §7.8, for reclamation and the outbox, are written apart
from the implementation.
The design record is
[ADR-T01](../docs/adr/ADR-T01-tessera-remote-objects.md), Accepted. Built so far, each package
with its tests (`Tessera-Tests` and `Tessera-<package>-Tests`):

| Package | What it holds |
|---|---|
| `Tessera-Encoding` | edition 16's canonical encoding `TCE-1` with the port's float type (T12), SHA-384 (the kernel's `Sha384 digest:`, a computation in Smalltalk beside it as the tests' second opinion), the values of R2, the records of R6 to R8 (`KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG`), the profile `P0-default-22`, the port's OIDs |
| `Tessera-Trust` | the trust seam (ADR-T01 H) with the open stub suite `TS-0`: credentials, the floor, signed statements, verification records; the signed suite `TS-1` (`TesseraSignedSuite`), what one machine trusts (`TesseraMachineTrust`), what the issuer signs (`TesseraIssuer`), the floor under which nothing is accepted (`TesseraFloor`), and the opening of a secure channel apart from its socket (TM7) |
| `Tessera-Authority` | the Phase 0 identity authority as an actor: homes, OID and effect-ID reservations, sessions; what the issuer of credentials, epochs and floors records and answers (`TesseraIssuerRecords`, `TesseraIssuerDesk`, §6.5.3); the static directory from home to group (`TesseraDirectory`) |
| `Tessera-Log` | log entries with their checksums and a one-replica local log |
| `Tessera-Objects` | `TesseraObject`, the application's remote objects, under the kernel's third root `RemoteObject` (hood item H1), a home's object table and allocation block with the immutable flag, the object codec of R3 and the copy of a graph |
| `Tessera-Homes` | a home as an actor that allocates from blocks committed in its own term (§1.1.1, its readiness entry the term's first block): one keyed request as one turn that evaluates in a transaction it abandons and applies the committed transition, its operation a send or a clean block found by its code identity (`TesseraCode`, decision T22) and run after its preconditions, TESSERA §1.1.3's deeply immutable objects (`publishDeeplyImmutable`, `deeplyImmutableCopy`, `isDeeplyImmutable`; T23), recorded rejections, refusals that record nothing, sessions verified by their statement of issuance, logged status lookups and strict queries, effects as self-contained outbox items, recovery from the log |
| `Tessera-Requests` | the caller's side: the router (stand-ins' forwarded messages as strict queries, or inside a turn decided from what was staged for it), sessions and request IDs, the façade: §1.2's block form `Tessera atomicOn:requestId:do:` (with preconditions `atomicOn:requestId:provided:do:`) and edition 16's send form `atomicOn:requestId:send:withArguments:` |
| `Tessera-Simulation` | TM2's simulated deployment, deterministic so that a schedule replays: a seeded generator that decides faults (splitmix64), the simulated time's event queue, a node's durable store (checksummed entries and vote, a quota, one writer, corruption and rebuild), Raft's voter (`TesseraRaftNode`) with its accounts of what a store may still take by class and by home (`TesseraStorageAccount`) and of the group's outboxes, and `TesseraWorld`, the actor that owns time, the network, the voters, the faults and the callers and hands the home replicas the baton one at a time; its tests include §8's decisive test |
| `Tessera-Examples` | TESSERA §1.2's example: a stock whose last item two buyers race for, each sale with its shipment instruction in one transition, deployed in one image by `TesseraExampleDeployment`, the request in §1.2's own text; its tests are §7.2's one-home cases, with a sequential model that explains the log's history |
| `Tessera-Net` | TM3's connections between processes: frames over loopback connections (hood item H4), each with its length and its checksum, verified on read (§7.3); channels on every one of them, on which both sides proved who they are (`TesseraChannelLink`, `TesseraConnections`; §6.5.4, TM7), one kept open to another machine and replaced before the floor ends it (`TesseraKeptLink`), and who may ask for what on each wire (`TesseraWireRoles`); a machine that stops reading holds nobody else up; the wire forms of a caller's deliveries and a home's answers; homes served to many callers in other processes (`TesseraNodeServer`, `TesseraNodeClient`); the wires to the identity authority's process and to the test journal's, and their clients (`TesseraAuthorityWire`, `TesseraAuthorityClient`; `TesseraJournalWire`, `TesseraJournalClient`) |
| `Tessera-Node` | a TESSERA node as a process of its own: one loop (`TesseraNodeLoop`) owns the voter over its file store, the listener and connections to its peers and its deadlines, polling without waiting; Raft's messages as checksummed frames taken only whole (`TesseraPeerWire`, `TesseraFrameReader`); the home's port to its loop (`TesseraNodeLogPort`); `TesseraNodeMain` starts a node under `manytalk run --data-dir --keys-dir --connect` on a machine whose credential stands, its configuration from the deployment's facts and its voter's lease from the identity authority's process, which `TesseraAuthorityMain` starts and `TesseraAuthorityLoop` runs (TM4's slice 4f4); a machine's keys, credentials and floors in its files (`TesseraTrustStore`), its enrollment, renewals and new epochs (`TesseraCredentialKeeper`), and the operator's steps and acts (`TesseraTrustSetup`, `TesseraAdministrator`; TM7); a caller of a group, in a process of its own, that keeps its deliveries, replies and the faults it sees as the checker's history (`TesseraNodeCaller`, TM3's gate) |
| `Tessera-Store` | a voter's durable state in files (`TesseraFileStore`), the simulated store's protocol over a disk — the data directory of a process (hood item H5) or a disk in memory for the tests: the log as segments of checksummed records, each synced before it is acknowledged, the term and vote in two copies replaced atomically, every record verified when read, a torn tail cut on open and any other damage stopping the voter until it is rebuilt (§2.1, §7.3) |
| `Tessera-Spikes` | TM0's spikes, which tested the design's load-bearing assumptions |

To walk through the example, evaluate `TesseraExampleDeployment walk` in a workspace of the image
(the browser tools' or an MCP one) and read the Transcript: it deploys the example, races two
buyers for the last item, retries both, shows a receipt and its log entry, sends §1.2's block
request, rebuilds a replica from the log, and closes the deployment.

Edition 16's vectors TCE, VAL, OBJ, KEY, BIND, QRY, SKEY, RES, REJ, RCPT, CMP, OBS, OBX, JREG, CHG
and the trust suite's records are reproduced byte for byte, and the port's float type (T12) has
tests of its own. A block shipped in a request has the port's code identity (T22), since turns run
ManyTalk bytecode, not `TIS-1` (T1): edition 16's `CODE` vectors are not reproduced.

| Milestone | What it brings |
|---|---|
| TM0 | the design record, and spikes in the running image that test its load-bearing assumptions |
| TM1 | one home in one image: the object model and the request contract (TESSERA §1), the first outcome |
| TM2 | three replicas in one image, simulated: the decisive test of TESSERA §8 |
| TM3 | three processes on one machine |
| TM4 to TM6 | TESSERA's Phase 0, steps 0a to 0c |
| TM7 | the security layer (TESSERA §6.5) |
| TM8 | the merge into `main` |

## For application developers

- [CHANGELOG.md](CHANGELOG.md) and [ROADMAP.md](ROADMAP.md): what changed, milestone by milestone,
  and what comes next.
- [docs/guide.md](docs/guide.md): programming with TESSERA — homes, remote objects, requests, the
  rules of a turn, keys and retries, reading without changing, the limits.
- [docs/answers.md](docs/answers.md): every answer, whether it is authoritative, and the caller's
  next step.
- [docs/modelling.md](docs/modelling.md): designing an application's objects — what a home may
  hold, what crosses, deep immutability, the collections' hashed order, what a turn costs.
- [docs/testing.md](docs/testing.md): testing an application under faults, from one home in one
  image to node processes killed and restarted.
- [docs/deploying.md](docs/deploying.md): running a group as node processes, a caller, and what
  survives a node's end.
- [docs/profile.md](docs/profile.md): the port's execution profile MT-P0-1 (§1.3), every bound
  and every difference from TESSERA as written; [docs/edition.md](docs/edition.md), the port's
  edition of the reproducibility part beside edition 16.
- [claude-code/](claude-code/README.md): the Claude Code plugin `tessera` (the branch's decision
  T34), which needs ManyTalk's `manytalk` plugin. Its skills `requests`, `modelling`, `testing`
  and `operating` teach the pages above. Both are kept true in the same commit as the code they
  describe (T36), and `python3 -B tessera/tools/plugin_check.py` checks the plugin against the
  project, its marked examples evaluated in the project's image.
- [tools/second_peer](tools/second_peer/README.md): a second implementation of the machine trust,
  written from the specification alone. `python3 -B tessera/tools/two_peer_run.py` runs it against
  this one (TESSERA §7.10); it needs a release build of `manytalk` and a Python linked to OpenSSL
  3.5 or later.

## Histories

From TM2 on, the gate runs write what happened as a history in the format of
[docs/history-format.md](docs/history-format.md), now its version 2 with retirement, session
control, ticks, checkpoints and further ranges, which a checker written apart from the
implementation reads (TESSERA §7.1, §7.2, §7.8). `python3 tessera/tools/export_histories.py`
writes the six scenarios' histories to `tessera/build/histories/`, and with `--every` those of
all 77 simulated group cases, and the checker in `crates/mt-conformance`
([docs/checker.md](docs/checker.md)) accepts every one. The gate runs across processes write
their runs' histories too, from their callers' deliveries and the group's committed log, and
check them with the same checker.

## Working on it

The project is an application project (ADR-035 B): this directory's `project.st`, its packages
under `src/`, built over the kernel's corpus.

```sh
manytalk build --project tessera --kernel corpus     # the image, tessera/build/Tessera.mtimage
manytalk test --project tessera --kernel corpus      # the project's tests, reference executor
manytalk test --project tessera --kernel corpus --parallel --timeout 30   # parallel, JIT on
manytalk test --project tessera --kernel corpus --workers 2 --timeout 30  # two workers
manytalk mcp --project tessera --kernel corpus --workers 4 --jit on   # the image's MCP endpoint
```

A change passes all three test runs before it is committed. Under the parallel executor the JIT is
on by default since ManyTalk 0.8.0 (ADR-036), and the project's tests run with it; `--jit off`
beside `--parallel` tells a failure of the JIT from another. The two worker counts give a second
interleaving. `--timeout 30` leaves the real-time loop cases room: by their schedules they take
8 to 9 s a test, close to the parallel runner's 10 s default ([docs/testing.md](docs/testing.md)).

Code is changed in the running image through the endpoint's code tools, which write it back to
the Tonel files under `src/` ([docs/claude-code.md](../docs/claude-code.md)); the files are the
truth, and every start rebuilds the image from them. Changes to the kernel, the crates or the
specifications are made apart from the project, each with its ADR amendment.
