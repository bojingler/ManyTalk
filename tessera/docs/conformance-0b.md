# Conformance report: Phase 0b

TESSERA §7 asks a conformance report to identify what it claims and on what it rests. This is the
port's report for Phase 0b, the second of Phase 0's three steps (§7.1): other homes, and the trust
layer. The first half, the homes and their staging, is milestone TM5's (runs of 2026-12-04 and 05),
and the text up to 'Unresolved limitations' is of that time and claims that half alone. The second
half is milestone TM7's and has its claim, its runs and its numbers in 'The trust layer' at the end.
The report for Phase 0a is [conformance-0a.md](conformance-0a.md); a step's report claims what its
step and the steps before it assign (§7.1, "What a step claims"), so this one claims 0a's as well,
under the same differences.

**This report is a claim about one implementation**, the port of TESSERA to ManyTalk on the branch
`TESSERA`. It makes no claim of performance (§7.9), and nothing here shows that two
implementations interoperate: no second implementation has been checked against this one.

## The claim

Phase 0b's staging half, under the profile MT-P0-1, version 2 ([profile.md](profile.md)), with the
differences the profile states, among them three that bound the claim:

- **The trust layer's part of 0b was not built** at TM5 (T38). There was no enrollment,
  renewal, key rotation, revocation, exclusion or re-attestation, and no floor statement after the
  first. A supplier's statement and an observation answer were TS-0 records under the supplier
  machine's credential, which signs nothing; a rise of the floor was the stub suite refusing a
  signer from a point on. §6.5's rules for 0b, the signed statements of staging among them, and
  §7.10's two-peer run came with milestone TM7 ('The trust layer', below).
- **`CodeControl` and resident code are not built**, as in 0a (difference 19).
- **Across processes every home of a deployment is in one group** (T52; difference 26). Two
  groups, a supplier's group down while the staging home's is up, and fetches from another node's
  replica run in the simulated world (T50).

Within that scope it claims what §7.1 assigns to Phase 0b's first half: more than one home in a
group; declared cross-home dependencies and their staging, with observations of publication and
early shedding (§1.2, §2.3), lookups at the identity authority (§1.2 rule 5), the optional cache
(§1.2 rule 8) and queries with declared dependencies (§2.3); and row 1 of §2.5 for work that
declares dependencies (§7.1, "What a step claims"). Its gate is the staging model of §7.8 (below).
Phase 0 conformance is not claimed: it is claimed only at the end of 0c.

## The profile

| | |
|---|---|
| Profile | MT-P0-1, version 2 ([profile.md](profile.md)) |
| Trust suite | TS-0 (difference above) |
| Reproducibility part | edition 16, as [conformance-0a.md](conformance-0a.md) names it under its three hashes, without `TIS-1`, and the port's edition MT-1 ([edition.md](edition.md)) `e3b8454779731020975eda9d832d05f6e1da3bc86af69d5d92ad056431048d1c6e58bf2310b461ce03015e8dcdaadf9b`, unchanged since version 1 |
| Staging values | Appendix A's: 1 MiB staged bytes a binding, 256 bytes a fact, four staging places, a deadline of 10 s, a fetch window of 16, the cache off unless a configuration sets it; `k` 478 (difference 24). The gate staging scale, 256 KiB with four places, where §7.2 names it; every other scale a case uses is reported in the profile's 'Gate runs' |

## The fault budget and the dependencies

As for 0a ([conformance-0a.md](conformance-0a.md)): one voter domain of each group of three, the
identity authority a single instance with no budget of its own, storage, timers and the fencing
machinery of mechanism 3. What 0b adds:

- **Supplier homes.** A staging home is supplied by the replicas of the declared objects' homes
  (§1.2 rule 4). A supplier that is slow or silent costs the attempts that declare its objects
  their staging, `NotAdmitted(UnstagedDependency)` at the deadline, and never another key's place
  or progress (§1.2 rules 6 and 8; §2.5 row 1). Evidence: `TesseraStagingTimeTest`,
  `TesseraProbeTest` and `TesseraSeveralGroupsTest`, whose second group can be down.
- **The identity authority** answers lookups of OIDs in no reserved range (§1.2 rule 5). An outage
  delays the attempts that await a lookup and nothing else (`TesseraLookupTest`); across
  processes a lookup rides the node's connection to the authority's process and is asked again on
  each new one (difference 27).
- **The directory**: static, from home to group; one group across processes, two in one simulated
  configuration.
- **Machine trust**: under TS-0 a supplier's answer is taken by its structure and its machine's
  identity. The staging and query models each show, as a variant, what falls when machine trust
  fails (§7.8 L2817).

## Clock-rate and staging assumptions

0a's (the timer's rate bound 1.01, ε = 0.01, the leases), and the staging deadline on the leader's
monotonic timer, 10 s from the start of each pass of an attempt's staging, scaled in the cases the
profile lists. A place is held no longer than the deadline while its attempt is still fetching
(§7.8 L2830, L2831), as the staging model checks in every reachable state and
`TesseraStagingTimeTest` asserts of each run.

## Models and checkers

Each is written apart from the implementation (T27), in Rust, and runs with `cargo test -p
mt-conformance` ([checker.md](checker.md)).

- **The staging model of §7.8, the gate of 0b** (`tessera_staging_model.rs`, on `stateright`):
  one staging home, two supplier homes and the identity authority, with places, the queue, the
  deadline, rises of the floor, probes, the cache, a change of leader, publications and
  reservations as events. It checks in every reachable state what [checker.md](checker.md) lists
  (L2824–L2838), and progress for every key under weak fairness. §7.1's third first run is among
  its cases: every staging place taken (L2831), invalidated evidence (L2827) and a read chosen by
  local state (L2825). Each staging fault of L2885–L2897 and L2909–L2913, and further faults of
  L2923–L2964, is a switch whose run yields a counterexample. Its 19 tests pass in 15 s.
- **The query model** (`tessera_query_model.rs`): queries with declared dependencies (L2839) and
  the joined query after a publication (L2840), every combination of its switches, its faults
  seeded. Its 10 tests pass in 15 s.
- **The oracle of §7.2 in the history format's version 3** ([history-format.md](history-format.md)):
  each home checked over its own entries and invocations, the homes bound by one log; declared
  dependencies read, encoded and compared; observations of publication in their home's log; a
  rejection `NotYetPublished` or `ObjectGone` naming another home decided from that home's log. Its
  own 121 tests pass: histories accepted, and histories seeded with defects.
- **0a's model and the run's fence oracle**, as in 0a.

## What was tested

The commit that carries this text, on the branch `TESSERA`, under one full `scripts/check.sh` on
its exact tree before it was pushed (the branch's rule, T21, T33):

- every test of the project from its files under both of ManyTalk's executors: 559 tests, 522
  passed and 37 skipped under the reference executor, 558 passed and 1 skipped under the parallel
  one with 15 workers and with 2 (the reference executor's 36 extra skips are the node and
  authority loops' cases, which run in real time; the one skip under both is a power loss, which
  cannot be injected into real files);
- on simulated groups, 119 tests in TM5's twenty classes: several homes in one group, two groups
  on three machines, declared dependencies and their staging, the deadline, probes and early
  shedding, observations of publication and their rounds under load, awaiting publication and
  lookups, the fetch window, the cache, a rise of the floor, a misstating supplier, a change of
  leader during staging, and queries with declared dependencies, joined and from a deposed leader.
  The oracle accepts the history of each (below, 'The oracle over every simulated case');
- across processes, `staging_across_homes` (TM5's slice 5i3) beside 0a's cases: three node
  processes, each a replica of two homes of one group, and the identity authority's process. At
  the second home three requests declare for reading an item the first home published, staged
  from the leader's own replica of it; an OID of the first home under which nothing is published,
  observed there; and an OID of a home never issued, looked up at the authority's process. Each
  commits. A fourth request's reply is lost and its leader killed; the retry commits once. The
  oracle accepted its history in version 3 in each of its runs;
- in one image, the node loops of two homes stage a read, an observation and, under leases, a
  lookup (`TesseraSeveralHomesNodeLoopTest`, `TesseraLeasedSeveralHomesNodeLoopTest`).

## The oracle over every simulated case

`export_histories.py --every` writes the history of every simulated group case: 159 of
2026-12-06, every one of which the oracle accepts. At TM5's close-out it accepted 87 of 151 and
decided none of the other 64: the staging cases used operations no operation specification
defined, and a world of two groups wrote its first group's history alone. Slice 5j answered both
([history-format.md](history-format.md)): the operation specification `shop-2` defines the staging
cases' shop, and the format's version 4 writes every group in which a home is open, with its
whole committed log. The checker that reads them is written apart from the implementation (T27).

## Disabled

Everything Appendix A disables (migration, deletion, `ProtectedInputsOnly`, retained history,
forks, production dispatch, restore activation, Appendix B); of Phase 0b, the trust layer
(enrollment, renewal, key rotation, floor rises by statement, revocation, exclusion,
re-attestation, the signed statements of staging) and the evidence bound and dependency sets
beyond one statement a bundle; and everything of Phase 0c: certified coverage, retired ranges,
horizons, pins, the bound on retirement records and the outbox lifecycle against the journal and
the recipient.

**A case missing from these runs** (found with slice 6i2, 2026-12-22). §7.3's general exhaustion test
with concurrent homes and entries of the largest size waits for Phase 0b (L2521), and this report
neither ran it nor named it as not run. Until slice 6i2 the homes of a group shared one ceiling, an
eighth of each voter's store, so that one busy home could use up its neighbours' quota, against
§1.1.2 'Size' and §2.4's per-home quota, and a busy home beside a quiet one could stay full with
checkpoint storage at hand (L2519). The quota, the fix and the test are built since
(`TesseraHomeQuotaTest`, `TesseraGeneralExhaustionTest`; ADR-T01's note of slice 6i2).

## Unresolved limitations

The differences [profile.md](profile.md) lists, among them those above; across processes, one group
and one case. What the oracle cannot see is named in [checker.md](checker.md), 'Not yet checked':
the requests for observations of publication and their answers are in no entry, so their timing
(L966, L967) is checked by the models and the simulated cases, not in histories; a strict query's
`NotYetPublished` naming another home is not decided. This report's runs are those of v1.5's
fourteenth draft; its line numbers cite v1.6 (2026-12-05), in the repository, whose changes the port
takes in slices 5k to 5q (ROADMAP, 'Left open by TM5'). Among them, the administrator's eighteenth
draft of v1.5 moves the parts of L2312, L2313 and L2316 that need a collected member to the deletion
gate (§7.5), and asks two things of 0b that the runs above did not show: that a member reached
through another home's closure is fetched at the revision of the answer that showed it published
(L2312), which slice 5k's assertion shows, and L2316's repeat without the collection, at most one
wait at the identity authority and one at the object's home, which slice 5m's routing shows
(`TesseraLookedUpRangeTest`). Its nineteenth draft lets an observation of publication follow another
where no other work waits for the slot, and so forbids the NoOp that the port committed at an idle
home to keep the fourteenth draft's alternation (finding 9; slice 5l dropped it). And until slice 5m
the port routed a declared OID by the home its bits name where the directory placed that home, so an
OID of a placed home outside its reservations, or of its own home's key outside its own, was decided
without being looked up at the identity authority as §1.2 rule 5 requires (finding 10). Slice 5m
routes by range reservation records — the ranges its home's state holds, the directory's records of
every home's first reservation, and the ranges the authority's answers named, which the leader
caches — and looks up an OID that none holds; a rejection for an OID in no range names the turn's
own home and the revision its evaluation read (L456). A rise of the floor that refuses a lookup's
answer takes the range cached from it, and the OIDs routed by it are looked up again (L465, L2294);
early shedding looks only at objects of a known range (L493). Until slice 5n a fact's charge that
took what staging counted past the staged-byte bound refused nothing, so a closure that filled the
bound beside an OID under which nothing is published was admitted; slice 5n refuses it
`LimitExceeded(stagedBytes)` in either order of the answer and the closure (L470, L2229). Slice
5o logs a retired request's status as edition 16's answer 4, an observation of publication as a
`PublicationObservation` (L918, L923), and runs L2297 and L2300 in one group as L2142 makes them
(`TesseraFailingHomeTest`). Until slice 5q a transition recorded
the expected versions of the objects it changed alone, and charged the dependencies its binding
declared, since the runtime kept no read set (the profile's difference 4); slice 5q records the
turn's dependency set, each published object of its home it read, tested or stored into, with the
version it read, charges it, refuses a set past 10,000 objects (L582, L923, L3332, L2205), and has
every replica check it; the history format's version 5 carries it. The case at that bound runs
with the bound scaled to 100 objects, which a run may do and reports (the configuration's
`dependencySet`): at 10,000 it would publish 9,999 objects in one turn, past a test's step budget.
The
findings against the specification's text that the branch has sent to the administrator, and the
administrator's answers,
are listed in the design record (ADR-T01).

## The trust layer

Milestone TM7 (2026-12-24 and 25), under the profile MT-P0-1, version 6
([profile.md](profile.md)), the suite TS-1, edition 17 and the port's edition MT-3
([edition.md](edition.md), SHA-384
`d026a44c5f32a0fb093b42e2066d7ed798fb073c1aa34a9ff418871a9c055a69fdfa0c8487f06c083226d927dc363dd9`).

### The claim

**The trust layer's part of 0b is built**: enrollment, renewal, key rotation, the rises of the floor
and its statements after the first, revocation and exclusion, re-attestation, and the signed
statements of staging. With the staging half this report claims Phase 0b, except:

- a change of the suite or of the trust root (§7.10): there is one suite (difference 25);
- a second home that installs a signed manifest (§7.10, 'Rotation under backlog'; `CodeControl`,
  difference 19);
- the acceptance of a supplier's unsigned assertion on its own channel: the port asks for the
  signature every time (difference 32);
- announcements and decisions of a directory: Phase 0's is a static table, and so is the port's;
- the activation of a replacement, which no deployment of Phase 0 has (§7.10, 'Not a fence');
- the destruction of the keys of a machine that leaves, which is an act of the deployment;
- a validation of the cryptographic modules, which the gate does not replace (§7.10): the crates are
  in pure Rust and hold no certificate. Side channels were not examined.

### What ran of the machine-trust gate (§7.10)

The runs on Windows, on Linux and between machines and the numbers below are of the branch before `main`'s
changes to the Foundation came into it on 2026-12-25. The tests, the models and the two peers ran again
after that, with the counts that stand here.

- **Known answers and vectors**: the tests of `mt-trust`, 48 (one of them on request alone), and the
  profile's trust vectors (`TesseraTrustTest`, `TesseraChannelRecordsTest`).
- **Two independent peers**: the port, and a peer in Python that implements §6.5 and nothing else, its
  own handshake of the carrier among it (`tessera/tools/two_peer_run.py`). They share no code above
  the interfaces of the primitives. 251 cases, none failed. The peer is a test peer, written apart in
  this project; no second implementation of TESSERA is known. The administrator waived §7.10's
  requirement of one for that reason (T72), and the run's transcripts are not published;
  `two_peer_run.py --transcripts` writes them anew.
- **Cases with processes of one machine**: `tessera_gate.rs` 12, `tessera_nodes.rs` 14,
  `tessera_relay.rs` 24, the harness's own cases included. After each the files that the processes
  left are searched for private keys and secrets, and none was found.
- **Cases in one process**: the project's 1,045 tests, those of the milestones before it included:
  997 passed and 48 were skipped under the reference executor, 1,043 passed and 2 were skipped
  under the parallel one and with two workers; none failed. The checker accepted the 264 histories.
- **The model of machine trust** with its broken variants (`tessera_trust_model.rs`): 80 tests, four of
  them on request alone, all passed ([checker.md](checker.md)).
- **On Windows** (2026-12-25): the tests of `mt-trust` and `mt-net`, the cases of the command `run`, and four
  classes of the project with 56 tests; all passed.
- **On Linux** (2026-12-25, x86_64): the tests of `mt-trust`, `mt-net` and `mt-platform`, the three programs
  of cases with processes, and the project's 1,042 tests of that time under both executors and with two
  workers, 48 skipped under the reference executor and 2 otherwise. All passed; one case of `mt-net` with a deadline of 0.4 seconds failed
  once on the machine, which was busy with other work, and in none of 40 repeats.
- **Between machines** (`tessera/tools/machines_run.py`; [testing.md](testing.md)): nine runs without
  anybody at a machine, between two Macs and a Linux machine of one network, at most some 16 ms apart,
  one voter on each. All passed: channels between every pair; statements of seven types judged on
  machines that did not sign them; §8's decisive case with the leader killed twice; a first
  enrollment; the leader revoked and provisioned again; its key changed under load, with 0.4 to 0.7
  seconds at most between two commits in three runs; a data directory copied to another machine; the
  second peer on another machine; and one checkpoint held by three machines. The checker accepted the
  six histories. A tenth run left the group alone for 70 minutes, longer than a channel keeps its
  keys: it committed again when it was asked, no process had grown by more than 0.1 MB or held more
  files than before, and the checker accepted the history. The run does not tell whether a channel
  changed its keys or was opened again. The nine runs without anybody passed again with a Windows
  machine in the Linux machine's place, one of them at the second go, since the program that drives
  the runs had lost what it sent there; and on it, with somebody at the machine, the last three, each
  while its node led the group. Its network interface was deactivated for a minute: another node led
  on, with 15.3 seconds between two commits, and the first came back to the same log. It was
  hibernated for more than two minutes, far beyond its lease of 20 seconds: 10.8 seconds between two
  commits, and its log is the others'. Its wall clock was set an hour ahead and right again: nothing
  changed, with 0.5 seconds at most between two commits. The checker accepted these histories too.

### The numbers that §7.10 asks for

All were taken on one Mac, between processes or in one process over loopback, except where a row says
"between machines". None is a claim of performance (§7.9).

| Case | Asked for | Measured |
|---|---|---|
| A forced rise | machines; time until the last is counted; acts | 8 machines through 4 pending places; 0.6 to 1.1 s, 2.2 s at most; no act |
| Ordinary revocation | enrollments that it caused | none of a machine in reach; one of the machine kept out |
| A lost key pair | acts | 2: the exclusion and one provisioning |
| A secret taken before the first enrollment | acts; how the mark reaches an operator | 3; by a line of the authority's process |
| A key and its secret in two hands | acts in each run | 3 in each, the order among them |
| A suspected key | time from the order to the transition; to the last peer's floor; acts | 25 to 33 ms; 25 to 34 ms; none beyond the order |
| A rotation under load | the same two times | a node 7 to 9 ms and 12 to 20 ms; the authority's own machine 0.2 to 0.7 s for both, since it looks for an order once a second |
| … of the authority's own machine | the longest time without a commit | 0.25 to 0.38 s in one process, 0.72 s between processes |
| A rotation of the fleet | the most revocations listed; epochs advanced early | 5 machines and a list of 4: 4 listed, 1 early |
| The issuer away under load | epochs advanced beside the rotation periods; the longest time without a commit | 3 in 3 periods of 60 s, each lengthened to 73 s, since the issuer's clock stood while it was away; 0.9 s; no act |
| … its machine kept away until the floor had passed it | – | it enrolled and held a lease 8.1 s after its return. Where another voter was killed at that moment, 15.3 s went by between two commits. With periods of 12 s it was 3.2 s, in which the machine took in the some 200 entries that it lacked; in the long case nobody counted them |
| A suspected secret | time from the provisioning until the machine is counted; steps at the machine | ready after 0.5 s, two commits had its vote after 4.9 s; its record and its new secret are brought, taken in, and the node is started. Between machines, in one run: ready after 1.1 s, ten commits had its vote after 9.2 s |
| At the profile's bounds | the sizes | an opening 95,012 bytes, an enrollment's answer 104,739, of 131,072 allowed |

### Faults that the gate found in the port

All are repaired, and none lost a committed result; the checker had accepted the histories.

- A machine that had lost its key pair did not come back after a new provisioning: an opening that it
  could not sign ended its loop's pass.
- A leader that was cut off from its group took requests until its lease ended. It steps down now
  after about 4 seconds.
- A channel whose path swallowed everything was held for ever. It is given up after 10 seconds now.
- A voter that came back over a path on which a checkpoint takes as long as an election deposed its
  leader again and again. It asks now before it campaigns, and everything goes to it once.
- A caller reached no machine that was farther away than 25 ms, since a waiting connect was begun
  anew at every slice of its wait. The runs between machines found it.
- **Bytes from a party that has proved nothing could end a process.** The decoder believed the counts that a
  message states: nine bytes in place of an opening message asked for an array of 2^32 elements, and the
  process ended; a bignum of 131,000 bytes held a node's loop for two minutes. The review before the merge
  with `main` found it (2026-12-25). The decoder believes no count now beyond the bytes that are left, takes
  no bignum above 512 bytes, which is R2's bound, and no more than 4,096 arrays and maps in each other, for
  which the edition states no bound. Every reader of outside bytes is tested with thousands of falsified
  messages ([testing.md](testing.md), 'Bytes from outside').
- A voter whose request for a lease was refused repeated the refused request for up to an hour, where
  its leases were shorter than that.

### What the gate found in the text

35 findings against the specification's section 6.5 and what belongs to it were sent to the
administrator, who agreed with all of them; the drafts of 2026-12-24 and 25 and edition 17 hold the
changes ([ADR-T01](../../docs/maintain/adr/ADR-T01-tessera-remote-objects.md)). None is open.

### Since version 7 of the profile (2026-12-26)

TESSERA v1.6's thirteenth draft, with edition 18 and `P0-default-24`, answers the two findings of the review
before the merge, and the fourteenth the three that taking it in had brought (38 to 40). The claim above stands under the profile's version 7 and the port's edition MT-4
([edition.md](edition.md), SHA-384
`b3b78144451f77c546a3babd9224d98529b98c86fb7fd5cd9ca7e9b8af28677429d99f2836a3b9f384d1959981208c02`). What the
drafts ask for, and what ran:

- **Too deep a value** (§7.2, L2195), at the depths that the case names and one level more: a binding and a result of
  4,095 levels, an instruction of 4,093, and beside them an object version and a query of 4,096, an Array that holds
  itself, and an Integer of 2^4096 (`TesseraHomeTest`, 'tests - nesting'). What is accepted comes back from the log and
  from a checkpoint. The completion, the receipt, the observation, the outbox item and the journal registration around
  such values are encoded within R1's bound (`TesseraRecordsTest`, 'tests - nesting'). Values that hold the same part
  many times are bounded by their bytes while they are encoded.
- **A deep opening** (§7.10, L3077): 128 KiB of arrays in each other, from a stranger in one process
  (`TesseraLoopRequestsTest`), and in every exchange between the two independent peers, on both sides
  (`two_peer_run.py`, `deep-nesting`). The connection is closed and the machine serves on.
- **Its broken variant** (L3221) was run by hand: the port's decoder without the bound follows such an opening to its
  end in 0.4 to 0.7 seconds, holding the machine up that long, the second of the two ends that the text names. It
  exhausts no stack, since ManyTalk's frames lie on the heap.
- **A rebuilt voter that votes too early** (§7.3, L2499): the case had come with the port's rule, before the draft
  (`TesseraRaftNodeTest`, `TesseraGroupRecoveryTest`, 'L904').
- **Edition 18's vectors**: by the port, by the checker, and by the second peer, the four new ones among them.
- **Everything else again** on the tree of this version: the project's 1,136 tests, 1,087 passed and 49
  skipped under the reference executor, 1,134 passed and 2 skipped under the parallel one and with two workers; the
  two-peer run, 257 cases; the cases with processes, 13, 15 and 25; the model of machine trust, 76 tests, and 4 on request
  alone, which did not run again; 265 histories. None failed, and the checker accepted every history. The runs on
  Windows, on Linux and between machines were not repeated: what crosses a machine's border changed in the profile's
  name alone.
- **On Windows** (2026-12-28), for the first time the three programs of cases with processes: their 54 cases passed at
  the second go. At the first, three failed over what the cases themselves had taken from macOS and Linux: how a path is
  written, that a file can be read which a running process has locked, and that a connection to a port where nobody
  listens is refused at once. The project's 1,181 tests ran there too: 1,130 passed and 51 were skipped under the
  reference executor, 1,179 passed and 2 were skipped under the parallel one.

