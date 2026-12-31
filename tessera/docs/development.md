# Working on TESSERA

This page is for people who change TESSERA itself. How to install and use it is in the
[README](../README.md).

TESSERA was specified as a system of its own. Here it is part of ManyTalk: `RemoteObject`, a third
hierarchy under `Object`, written in ManyTalk on its actors, transactions and structured concurrency,
with the changes it needs in the kernel and the VM kept small and listed. It was developed on a branch
of its own and merged after ManyTalk 0.10.0 (D256).

## Its contract, and what is claimed

The contract is the TESSERA specification,
[`spec/TESSERA_foundation_specification.md`](../../spec/TESSERA_foundation_specification.md) (version
1.6), with its reproducibility part, edition 18
([`spec/TESSERA-A1-edition-18.md`](../../spec/TESSERA-A1-edition-18.md), the vectors and the reference
program beside it).

- **Phase 0 is built.** Its steps 0a, 0b and 0c are claimed in conformance reports
  ([0a](conformance-0a.md), [0b](conformance-0b.md), [0c](conformance-0c.md)). Phase 0 as a whole is not
  claimed, since changing code through a home's log (`CodeControl`) is not built.
- **The security layer (§6.5) is built and claimed** in the report of 0b, under version 7 of the
  [port's profile](profile.md).
- [profile.md](profile.md) is the port's execution profile MT-P0-1 (§1.3), with every bound and every
  difference from TESSERA as written; [edition.md](edition.md) is the port's edition of the
  reproducibility part beside edition 18.

What comes next is in [ROADMAP.md](../ROADMAP.md), and what each step brought in
[CHANGELOG.md](../CHANGELOG.md).

## What it consists of

The design record is [ADR-T01](../../docs/maintain/adr/ADR-T01-tessera-remote-objects.md), Accepted. Each package
has its tests (`Tessera-Tests` and `Tessera-<package>-Tests`):

| Package | What it holds |
|---|---|
| `Tessera-Encoding` | edition 18's canonical encoding `TCE-1` with the port's float type (T12), SHA-384 (the kernel's `Sha384 digest:`, a computation in Smalltalk beside it as the tests' second opinion), the values of R2, the records of R6 to R8 (`KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG`), the profile `P0-default-24`, the port's OIDs |
| `Tessera-Trust` | the trust seam (ADR-T01 H) with the open stub suite `TS-0`: credentials, the floor, signed statements, verification records; the signed suite `TS-1` (`TesseraSignedSuite`), what one machine trusts (`TesseraMachineTrust`), what the issuer signs (`TesseraIssuer`), the floor under which nothing is accepted (`TesseraFloor`), and the opening of a secure channel apart from its socket (TM7) |
| `Tessera-Authority` | the Phase 0 identity authority as an actor: homes, OID and effect-ID reservations, sessions; what the issuer of credentials, epochs and floors records and answers (`TesseraIssuerRecords`, `TesseraIssuerDesk`, §6.5.3); the static directory from home to group (`TesseraDirectory`) |
| `Tessera-Log` | log entries with their checksums and a one-replica local log |
| `Tessera-Objects` | `TesseraObject`, the application's remote objects, under the kernel's third root `RemoteObject` (hood item H1), a home's object table and allocation block with the immutable flag, the object codec of R3 and the copy of a graph |
| `Tessera-Homes` | a home as an actor that allocates from blocks committed in its own term (§1.1.1, its readiness entry the term's first block): one keyed request as one turn that evaluates in a transaction it abandons and applies the committed transition, its operation a send or a clean block found by its code identity (`TesseraCode`, decision T22) and run after its preconditions, TESSERA §1.1.3's deeply immutable objects (`publishDeeplyImmutable`, `deeplyImmutableCopy`, `isDeeplyImmutable`; T23), recorded rejections, refusals that record nothing, sessions verified by their statement of issuance, logged status lookups and strict queries, effects as self-contained outbox items, recovery from the log |
| `Tessera-Requests` | the caller's side: the router (stand-ins' forwarded messages as strict queries, or inside a turn decided from what was staged for it), sessions and request IDs, the façade: §1.2's block form `Tessera atomicOn:requestId:do:` (with preconditions `atomicOn:requestId:provided:do:`) and edition 18's send form `atomicOn:requestId:send:withArguments:` |
| `Tessera-Recovery` | TM9's reading of what a fenced lineage's voters left behind (§6.4.4), pure objects: one voter's retained state (`TesseraRetainedVoter`), the keys that the logs and checkpoints hold (`TesseraRetainedKeys`), and the verdicts on entries and keys (`TesseraVerdicts`); a group's backup and what a reconciliation makes of it (`TesseraBackup`, `TesseraReconciliation`) |
| `Tessera-Simulation` | TM2's simulated deployment, deterministic so that a schedule replays: a seeded generator that decides faults (splitmix64), the simulated time's event queue, a node's durable store (checksummed entries and vote, a quota, one writer, corruption and rebuild), Raft's voter (`TesseraRaftNode`) with its accounts of what a store may still take by class and by home (`TesseraStorageAccount`) and of the group's outboxes, and `TesseraWorld`, the actor that owns time, the network, the voters, the faults and the callers and hands the home replicas the baton one at a time; its tests include §8's decisive test |
| `Tessera-Examples` | TESSERA §1.2's example: a stock whose last item two buyers race for, each sale with its shipment instruction in one transition, deployed in one image by `TesseraExampleDeployment`, the request in §1.2's own text; its tests are §7.2's one-home cases, with a sequential model that explains the log's history |
| `Tessera-Net` | TM3's connections between processes: frames over loopback connections (hood item H4), each with its length and its checksum, verified on read (§7.3); channels on every one of them, on which both sides proved who they are (`TesseraChannelLink`, `TesseraConnections`; §6.5.4, TM7), one kept open to another machine and replaced before the floor ends it (`TesseraKeptLink`), and who may ask for what on each wire (`TesseraWireRoles`); a machine that stops reading holds nobody else up; the wire forms of a caller's deliveries and a home's answers; homes served to many callers in other processes (`TesseraNodeServer`, `TesseraNodeClient`); the wires to the identity authority's process and to the test journal's, and their clients (`TesseraAuthorityWire`, `TesseraAuthorityClient`; `TesseraJournalWire`, `TesseraJournalClient`) |
| `Tessera-Node` | a TESSERA node as a process of its own: one loop (`TesseraNodeLoop`) owns the voter over its file store, the listener and connections to its peers and its deadlines, polling without waiting; Raft's messages as checksummed frames taken only whole (`TesseraPeerWire`, `TesseraFrameReader`); the home's port to its loop (`TesseraNodeLogPort`); `TesseraNodeMain` starts a node under `manytalk run --data-dir --keys-dir --connect` on a machine whose credential stands, its configuration from the deployment's facts and its voter's lease from the identity authority's process, which `TesseraAuthorityMain` starts and `TesseraAuthorityLoop` runs (TM4's slice 4f4); a machine's keys, credentials and floors in its files (`TesseraTrustStore`), its enrollment, renewals and new epochs (`TesseraCredentialKeeper`), and the operator's steps and acts (`TesseraTrustSetup`, `TesseraAdministrator`; TM7); a caller of a group, in a process of its own, that keeps its deliveries, replies and the faults it sees as the checker's history (`TesseraNodeCaller`, TM3's gate); the backups of a node's group, made beside its loop (`TesseraBackupKeeper`), and an operator's side of a restoration (`TesseraRestorer`; TM9) |
| `Tessera-Store` | a voter's durable state in files (`TesseraFileStore`), the simulated store's protocol over a disk — the data directory of a process (hood item H5) or a disk in memory for the tests: the log as segments of checksummed records, each synced before it is acknowledged, the term and vote in two copies replaced atomically, every record verified when read, a torn tail cut on open and any other damage stopping the voter until it is rebuilt (§2.1, §7.3); a backup of a group as one file (`TesseraBackupFile`) |
| `Tessera-Spikes` | TM0's spikes, which tested the design's load-bearing assumptions |

Edition 18's vectors TCE, VAL, OBJ, KEY, BIND, QRY, SKEY, RES, REJ, RCPT, CMP, OBS, OBX, JREG, CHG
and the trust suite's records are reproduced byte for byte, and the port's float type (T12) has
tests of its own. A block shipped in a request has the port's code identity (T22), since turns run
ManyTalk bytecode, not `TIS-1` (T1): edition 18's `CODE` vectors are not reproduced.

## Building and testing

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
8 to 9 s a test, close to the parallel runner's 10 s default ([docs/testing.md](testing.md)).

Code is changed in the running image through the endpoint's code tools, which write it back to
the Tonel files under `src/` ([docs/use/claude-code.md](../../docs/use/claude-code.md)); the files are the
truth, and every start rebuilds the image from them. Changes to the kernel, the crates or the
specifications are made apart from the project, each with its ADR amendment.

## Histories and the checker

From TM2 on, the gate runs write what happened as a history in the format of
[docs/history-format.md](history-format.md), now its version 12 (13 where a group is restored from a backup), which a checker written apart
from the implementation reads (TESSERA §7.1, §7.2, §7.8). `python3 tessera/tools/export_histories.py`
writes the six scenarios' histories to `tessera/build/histories/`, and with `--every` those of all
simulated group cases (264 on 2026-12-24), and the checker in `crates/mt-conformance`
([docs/checker.md](checker.md)) accepts every one. The gate runs across processes write
their runs' histories too, from their callers' deliveries and the group's committed log, and
check them with the same checker.

## The second peer

[tools/second_peer](../tools/second_peer/README.md) is a second implementation of the machine trust, written
from the specification alone. `python3 -B tessera/tools/two_peer_run.py` runs it against this one (TESSERA
§7.10). It needs a release build of `manytalk` and a Python linked to OpenSSL 3.5 or later, and does not run
on Windows. The tests that start several processes (`tessera_gate`, `tessera_nodes` and `tessera_relay` in
`crates/manytalk/tests`) run on macOS, Linux and Windows.

## The update run

`python3 -B tessera/tools/update_run.py --old <folder>` updates running groups from the last published version to
this one, and sees that they lose nothing. It is run before every release, on macOS and Windows:
[update-run.md](update-run.md).

## Pages and plugin

The pages in this directory and the Claude Code plugin in [claude-code/](../claude-code/README.md) are kept
true in the same commit as the code they describe (T34, T36). `python3 -B tessera/tools/plugin_check.py`
checks the plugin against the project, its marked examples evaluated in the project's image.
