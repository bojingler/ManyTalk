# Conformance report: Phase 0a

TESSERA §7 asks a conformance report to identify what it claims and on what it rests. This is the
port's report for Phase 0a, the first of Phase 0's three steps (§7.1): one home in one group, its
history and its answers. Its measured values come from the gate runs of milestone TM4's last
slice (2026-12-03 and 04).

**This report is a claim about one implementation**, the port of TESSERA to ManyTalk on the branch
`TESSERA`. It makes no claim of performance (§7.9). As Appendix A.1 says of edition 16, the
reproducibility part has been checked by its own reference program and now by this port, which
reproduces its vectors; no second implementation has been checked against this one, so nothing
here shows that two implementations interoperate.

**Since milestone TM7** the trust layer's part of 0a is built, which this report's claim leaves out:
see 'Since milestone TM7' at the end. The rest of the text is that of milestone TM4.

## The claim

Phase 0a, under the profile MT-P0-1 ([profile.md](profile.md)), with two differences the profile
states (decision T38):

- **The trust layer's part of 0a is not built.** The suite is TS-0, which checks structure and
  identities and signs nothing; there are no secure channels, and the issuer's credential and
  floor are TS-0 records the identity authority makes at initialization. §6.5's rules for 0a
  (L2061–2067) are not claimed; they come with milestone TM7.
- **`CodeControl` and resident code are not built.** A home's manifest identity is the digest of
  its deployment's name, every node of a group running one corpus; code manifests are not claimed.

Within that scope it claims what §7.1 assigns to Phase 0a: strict turns, serialized admission and
leader readiness; atomic application, checksums and recovery; request identity, exact results,
durable status and the classes of response; logged reads, status observations, held replies and
coalescing by key; retirement, session lifetime, closure and compaction to individual markers,
with their dispositions and the ledger of elapsed time; effects recorded in completions, as
self-contained outbox items, against the outbox quota; and the leases of fencing mechanism 3,
under which every durable write of the lineage is made from its first entry, with the fence check
bound to the write and records of eligibility (§6.4.3). It claims row 1 of §2.5 for work that
declares nothing, and row 2 while the outbox quota has room; it claims no bound on retirement
records (§7.1, "What a step claims").

## The profile

| | |
|---|---|
| Profile | MT-P0-1, version 1 ([profile.md](profile.md)) |
| Trust suite | TS-0 (difference above) |
| Reproducibility part | edition 16 — `TESSERA-A1-edition-16` `2a6cac3a2f210d2c0d003c254cb9565cfb152ac33865c5997cc4bec8c0ef1ab08f4ea9641275c2a33b593e887f10528b`, its vectors `69717262a3fb2e3c6aa0f0bc83ede02c49ee6b44dd409da773a5de5e4d3be02b5e4cb7c20a333cec4a41aec02eef52df`, its reference program `a771cfcc90aca88e1c2952d84a4af96bbfa2b17f786ab95e4d36a8c260f43492c2e119757444bb89f947954835394d57`, without `TIS-1` — and the port's edition MT-1 ([edition.md](edition.md)) `e3b8454779731020975eda9d832d05f6e1da3bc86af69d5d92ad056431048d1c6e58bf2310b461ce03015e8dcdaadf9b` |

## The fault budget and the dependencies

The fault budget is that of the home group's voters: one voter domain of three (Appendix A). It
does not cover the trusted dependencies (§6.3); each is stated here with its own budget.

- **The identity authority** (§6.4.1): a single instance, as Phase 0 allows (L3368): an actor on a
  simulated group, a process of its own across processes (T41), every act recorded in its journal
  before it is answered and its state what the journal's replay rebuilds. Its fault budget is
  none: it is one instance. An outage stops nothing while the leases a quorum holds last (with
  Appendix A's values, the 30 minutes of the margin); a longer one stops commits until it returns,
  and new sessions and ranges are refused meanwhile. Evidence: `TesseraAuthorityTest` (replay,
  torn journal, restart), `TesseraLeaseTest` and the outage cases across processes
  (`tessera_nodes.rs`).
- **The directory**: static, one group for the home; not a dependency that fails in 0a.
- **Storage**: a voter's store keeps what it acknowledged; every record carries a checksum
  verified on read, and damage stops the voter until it is rebuilt from its peers (§2.1, §7.3).
  A rebuilt voter keeps its term and vote where their record verifies; where it does not, the
  rebuild is refused and the voter votes no more under its membership (L904, L2499; slice 5p). It
  votes again, and stands for election, only once it holds its leader's log as far as that went after
  the rebuild, which has all that it acknowledged before (the review before the merge, 2026-12-25;
  finding 37). A store whose directory was emptied does not open as a new one, and the authority
  grants a voter its leases on one storage alone, so that none comes back with an empty disk.
  Of the group only one voter's storage may be rebuilt at a time: two that restore their logs need
  the leader that they had, and nobody can be elected if that one starts again before they have them.
  Its budget is the voter's: one voter's storage may fail.
- **Timers**: the leader's monotonic timer for the ledger of elapsed time, assumed to run at no
  more than 1.01 times real time (Appendix A, an assumption); a lease holder's clock counts through
  the machine's sleep (hood item H13), its oscillator assumed within ε = 0.01 of real time.
- **The fencing machinery**: mechanism 3's leases, granted by the identity authority above; the
  fence is checked after every durable write and before every report.
- **The journal and the recipient** of the outbox lifecycle are Phase 0c's; no item leaves the
  outbox in 0a.

## Clock-rate and fencing assumptions

The timer's rate bound 1.01 (every credited span divided by it); ε = 0.01 for lease holders and
the authority; leases of 60 minutes with a margin of 30 and Δ_guard of 62 (Appendix A), scaled to
20 seconds, a margin of 10 and Δ_guard of 20.404 across processes (T39), and run at the profile's
60 minutes on the simulated group. Restoration is not enabled, so no lineage is activated from a
backup (restore activation is disabled, Appendix A).

## Inclusion

The inclusion lag bound is 1 hour (Appendix A), scaled in the gate runs that measure it: there
`T_retire` is 60 s, ticks come every 6.4 s and the bound is 12.8 s. A leader cuts a checkpoint
half the bound after a completion, and again every half bound while completions wait (§1.5,
L812–813). Largest lag measured:

- **On the simulated group** (`TesseraRetirementTest`, its seven cases), from a completion's
  commit to the commit of the inclusion record that covers it, a bound from above: 6.8 s in the
  six cases that keep checkpoint storage. In the case that withholds it on two voters for 80 s
  (§7.3, "Checkpoints withheld"), 90.1 s from the commit, so at most 10.2 s from the storage's
  return, within the bound of that moment, which the case asserts.
- **Across processes** (`a_key_retires_across_processes`), as the caller sees it, from the
  commit's answer to the first log it fetched that holds the inclusion record: 8.7 to 8.8 s
  (8,757 and 8,730 ms in two runs of 2026-12-04 04:4x to 04:5x, the caller fetching the log every
  100 ms). The earlier runs fetched
  it every 2 s, which rounds up to the next fetch: 7.8 s in the two runs of 2026-12-03 and 7,840 ms
  in that of 2026-12-04 02:1x.

## Models and checkers

- **The oracle of §7.2 and the executable model of §7.8** ([checker.md](checker.md)), written apart
  from the implementation (T27), in Rust: the oracle checks every gate history in the history
  format's version 2 ([history-format.md](history-format.md)) — the operations' results computed
  again (`stock-1`, `shop-1`), the classes of response and the order of a key's statuses, the
  real-time order, admission and closes, retirement under §1.5's four conditions with its
  disposition, compaction, the ledger's ticks, checkpoints' inclusions on a qualifying set of
  voters, the home's reservations and allocations, stale reads and the outbox; the model, on
  `stateright`, checks authority,
  no duplicate application, exact outcomes and outbox, exact responses, the status order, real
  time, reads and allocation in every reachable state, and progress under its published fairness
  assumption. Its bounds and assumptions are those [checker.md](checker.md) lists.
- **The run's fence oracle** (`TesseraWorldLeases`) on every simulated group case: no validation
  outside a committed grant's guard or under an earlier incarnation's lease, no grant added after
  its proposal, no report beyond what was validated.

## What was tested

The commit that carries this text, on the branch `TESSERA`, under one full `scripts/check.sh` on
its exact tree before it was pushed (the branch's rule, T21, T33); the counts are those of
2026-12-04's runs of the same code:

- every test of the project from its files under both of ManyTalk's executors: 400 tests, 373
  passed and 27 skipped under the reference executor, 399 passed and 1 skipped under the parallel
  one with 15 workers (the reference executor's 26 extra skips are the node and authority loops'
  cases, which run in real time and so in the image and under the parallel executor, not under
  the reference executor's virtual clock; the one skip under both is a power loss, which cannot
  be injected into real files);
- on a simulated group of three under mechanism 3, 122 tests: the decisive test of §8 and the
  receipt, coalescing, allocation, recovery, stale-read, retirement, session, storage-class,
  lease, ledger, checkpoint and further-range cases of §7.2, §7.3 and §7.6 that 0a enables; the
  history of each of the 77 group cases (`export_histories.py --every`) is accepted by the
  oracle;
- across three node processes and the identity authority's process on one machine, 8 tests: the
  decisive test of §8 (TM3's gate) under the authority's leases, the authority's outages, and a
  key that retires; both gate runs' histories accepted by the oracle;
- the oracle's own 89 tests (80 histories, accepted and seeded with defects) and the model's.

## Disabled

Everything Appendix A disables (migration, deletion, `ProtectedInputsOnly`, retained history,
forks, production dispatch, restore activation, Appendix B), and everything of Phase 0b and 0c:
other homes, declared dependencies and staging, observations of publication, enrollment, renewal,
key rotation and revocation; certified coverage, retired ranges, horizons, pins, and the outbox
lifecycle against the journal and the recipient.

**Since TESSERA v1.6** (2026-12-05), L2113 places in 0a the coverage of a range of one session that
a close on the authority's certification records (L832); this report was written under v1.5, which
left all certified coverage to 0c. TM6's slice 6a builds it (2026-12-15): a certification of one
session now closes the range of one and records it as certified coverage
([ROADMAP.md](../ROADMAP.md), TM6). This report's next version claims it.

**Since its second draft** (2026-12-15), v1.6 also bounds the sessions open at a home and at the
authority, with the refusal `LimitExceeded(openSessions)` (L627, L823, L1104) and the case 'Open
sessions at their bounds' (L2555); the bound at a home is §1.4's, so 0a's (L2112). TM6's slice 6b
builds the bound at the authority (2026-12-15: no session is issued while 100,000 are open there, a
count the suites scale), and slice 6e the bound at a home. This report claims neither: its next
version does, once both are built.

**Two ledger cases were not run** (found 2026-12-16). "What was tested" below names the ledger's
cases of §7.3 that 0a enables; two of them have no case: 'Leaders that do not stay' (L2525 to
L2530: the leader changed at intervals, a new leader's timer started far from the last one's, each
term's credit and each waiting tail's sampled span asserted) and 'A delayed anchor' (L2532 to
L2537: a compaction's commit, or the leader's knowledge of it, held back past its period). The
ledger's own cases (`TesseraLedgerTest`) and retirement across a change of leader are run. TM6's
slice 6d2b builds them (2026-12-16; [ROADMAP.md](../ROADMAP.md)), but for L2537's late commit
across a change of leader, which slice 6n builds once the simulated Raft node holds eligibility
back from one entry on (2026-12-17); this report's next version claims what is built.

**A fault found later** (2026-12-18, slice 6n). §7.3's steps 1 to 12 under leaders that do not stay
found that a checkpoint's content carried each voter's own allocation cursors, which differ once
every voter has led a term with no transition after its block: then no two copies of a cut agreed,
no cut qualified, and nothing was retired or compacted, against L2525. 'Leaders that do not stay'
(L2525 to L2530) passed in this report's runs because their cases allocated almost nothing after a
change of leader. The content now carries what the committed blocks give, and a case of its own
holds it (`TesseraLeadersThatDoNotStayTest>>testACutQualifiesOnceEveryVoterHasLed`); the run and
the fix are in the conformance report of Phase 0c ([conformance-0c.md](conformance-0c.md)).

**Another fault found later** (2026-12-22, slice 6i2). A home cut a checkpoint by itself only while
a completion or a closure waited for its inclusion, so a home that its logged reads had filled, or
one that had just retired what it held, stayed full although checkpoint storage was there, against
§7.3's general exhaustion test, item 4 (L2519). The runs of this report fill a home with writes,
whose completions wait for their inclusion, and did not show it. A refusal for want of room now has
the group's homes cut a checkpoint (`TesseraHomeQuotaTest`; ADR-T01's note of slice 6i2).

**A third fault found later** (2026-12-26, with TESSERA v1.6's thirteenth draft). An Array that holds
itself, as the result of a turn or a query or as an instruction, kept its home busy without end, since
the home encoded it outside the turn's work bound; so did one that holds another twice, forty levels
deep; and a result nested too deep was answered with an internal error. §1.3's bounds were asserted
with values that could be encoded. Each ends the attempt by the bound that it passes now, with §7.2's
case L2195 (`TesseraHomeTest`, 'tests - nesting'; [conformance-0b.md](conformance-0b.md), 'Since
version 7 of the profile').

## Unresolved limitations

The differences [profile.md](profile.md) lists, among them: the trust layer and `CodeControl`
(above); loopback only; a session's close not yet carried between processes; turn work counted in
ManyTalk's steps, and reflection on the home's activations able to lift a turn's limit until the
security layer; private allocation counted for remote objects alone (since 2026-12-28) and by size for deeply
immutable copies, and for the rest bounded by what a turn allocates in the heap (since 2027-01-02). The findings against the specification's text
that the branch has sent to the administrator are listed in the design record (ADR-T01).

## Since milestone TM7

**The trust layer's part of 0a is built** (profile version 6, suite TS-1; §6.5, §7.1). Between
processes every connection is a secure channel within Appendix A's bounds. The floor statement that
a machine installs, the issuance of a session, its closure at the authority and a lease of mechanism
3 are signed statements that their receivers verify. The statement that publishes a code manifest is
not claimed, as before (`CodeControl`, difference 19).

§7.1 lets 0a's machines hold credentials that were issued out of band. The port's processes enroll
in band from their first start, which is 0b's rule, so the runs with true signatures are those of
0b's gate ([conformance-0b.md](conformance-0b.md), 'The trust layer'). The simulated world and its
histories run under TS-0, which signs nothing: what they show rests on §7.8's assumption that every
message has its true sender.
