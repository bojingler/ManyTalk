# Conformance report: Phase 0b (its staging half)

TESSERA §7 asks a conformance report to identify what it claims and on what it rests. This is the
port's report for Phase 0b, the second of Phase 0's three steps (§7.1): other homes, and the trust
layer. It claims the first half, the homes and their staging; the trust layer is milestone TM7's
and is named below as not built. Its runs are those of milestone TM5 (2026-12-04 and 05). The
report for Phase 0a is [conformance-0a.md](conformance-0a.md); a step's report claims what its
step and the steps before it assign (§7.1, "What a step claims"), so this one claims 0a's as well,
under the same differences.

**This report is a claim about one implementation**, the port of TESSERA to ManyTalk on the branch
`TESSERA`. It makes no claim of performance (§7.9), and nothing here shows that two
implementations interoperate: no second implementation has been checked against this one.

## The claim

Phase 0b's staging half, under the profile MT-P0-1, version 2 ([profile.md](profile.md)), with the
differences the profile states, among them three that bound the claim:

- **The trust layer's part of 0b is not built** (T38; difference 25). There is no enrollment,
  renewal, key rotation, revocation, exclusion or re-attestation, and no floor statement after the
  first. A supplier's statement and an observation answer are TS-0 records under the supplier
  machine's credential, which signs nothing; a rise of the floor is the stub suite refusing a
  signer from a point on. §6.5's rules for 0b, the signed statements of staging among them, and
  §7.10's two-peer run are not claimed; they come with milestone TM7.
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
  fails (§7.8 L2813).

## Clock-rate and staging assumptions

0a's (the timer's rate bound 1.01, ε = 0.01, the leases), and the staging deadline on the leader's
monotonic timer, 10 s from the start of each pass of an attempt's staging, scaled in the cases the
profile lists. A place is held no longer than the deadline while its attempt is still fetching
(§7.8 L2826, L2827), as the staging model checks in every reachable state and
`TesseraStagingTimeTest` asserts of each run.

## Models and checkers

Each is written apart from the implementation (T27), in Rust, and runs with `cargo test -p
mt-conformance` ([checker.md](checker.md)).

- **The staging model of §7.8, the gate of 0b** (`tessera_staging_model.rs`, on `stateright`):
  one staging home, two supplier homes and the identity authority, with places, the queue, the
  deadline, rises of the floor, probes, the cache, a change of leader, publications and
  reservations as events. It checks in every reachable state what [checker.md](checker.md) lists
  (L2820–L2834), and progress for every key under weak fairness. §7.1's third first run is among
  its cases: every staging place taken (L2827), invalidated evidence (L2823) and a read chosen by
  local state (L2821). Each staging fault of L2881–L2893 and L2905–L2909, and further faults of
  L2919–L2960, is a switch whose run yields a counterexample. Its 19 tests pass in 15 s.
- **The query model** (`tessera_query_model.rs`): queries with declared dependencies (L2835) and
  the joined query after a publication (L2836), every combination of its switches, its faults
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
with concurrent homes and entries of the largest size waits for Phase 0b (L2517), and this report
neither ran it nor named it as not run. Until slice 6i2 the homes of a group shared one ceiling, an
eighth of each voter's store, so that one busy home could use up its neighbours' quota, against
§1.1.2 'Size' and §2.4's per-home quota, and a busy home beside a quiet one could stay full with
checkpoint storage at hand (L2515). The quota, the fix and the test are built since
(`TesseraHomeQuotaTest`, `TesseraGeneralExhaustionTest`; ADR-T01's note of slice 6i2).

## Unresolved limitations

The differences [profile.md](profile.md) lists, among them those above; across processes, one group
and one case. What the oracle cannot see is named in [checker.md](checker.md), 'Not yet checked':
the requests for observations of publication and their answers are in no entry, so their timing
(L963, L964) is checked by the models and the simulated cases, not in histories; a strict query's
`NotYetPublished` naming another home is not decided. This report's runs are those of v1.5's
fourteenth draft; its line numbers cite v1.6 (2026-12-05), in the repository, whose changes the port
takes in slices 5k to 5q (ROADMAP, 'Left open by TM5'). Among them, the administrator's eighteenth
draft of v1.5 moves the parts of L2308, L2309 and L2312 that need a collected member to the deletion
gate (§7.5), and asks two things of 0b that the runs above did not show: that a member reached
through another home's closure is fetched at the revision of the answer that showed it published
(L2308), which slice 5k's assertion shows, and L2312's repeat without the collection, at most one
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
own home and the revision its evaluation read (L455). A rise of the floor that refuses a lookup's
answer takes the range cached from it, and the OIDs routed by it are looked up again (L464, L2290);
early shedding looks only at objects of a known range (L492). Until slice 5n a fact's charge that
took what staging counted past the staged-byte bound refused nothing, so a closure that filled the
bound beside an OID under which nothing is published was admitted; slice 5n refuses it
`LimitExceeded(stagedBytes)` in either order of the answer and the closure (L469, L2225). Slice
5o logs a retired request's status as edition 16's answer 4, an observation of publication as a
`PublicationObservation` (L915, L920), and runs L2293 and L2296 in one group as L2139 makes them
(`TesseraFailingHomeTest`). Until slice 5q a transition recorded
the expected versions of the objects it changed alone, and charged the dependencies its binding
declared, since the runtime kept no read set (the profile's difference 4); slice 5q records the
turn's dependency set, each published object of its home it read, tested or stored into, with the
version it read, charges it, refuses a set past 10,000 objects (L579, L920, L3326, L2201), and has
every replica check it; the history format's version 5 carries it. The case at that bound runs
with the bound scaled to 100 objects, which a run may do and reports (the configuration's
`dependencySet`): at 10,000 it would publish 9,999 objects in one turn, past a test's step budget.
The
findings against the specification's text that the branch has sent to the administrator, and the
administrator's answers,
are listed in the design record (ADR-T01).
