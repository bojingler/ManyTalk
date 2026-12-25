# Conformance report: Phase 0c

TESSERA §7 asks a conformance report to identify what it claims and on what it rests. This is the
port's report for Phase 0c, the third of Phase 0's three steps (§7.1): reclamation at scale, and
the outbox. Its runs are those of milestone TM6 (2026-12-15 to 17) and of slice 6n (2026-12-17 to
18), which ran the two runs decision T66 had left out. The reports for the steps
before it are [conformance-0a.md](conformance-0a.md) and [conformance-0b.md](conformance-0b.md); a
step's report claims what its step and the steps before it assign (§7.1, "What a step claims"), so
this one claims 0a's and 0b's staging half as well, under the same differences.

**This report is a claim about one implementation**, the port of TESSERA to ManyTalk on the branch
`TESSERA`. It makes no claim of performance (§7.9), and nothing here shows that two
implementations interoperate: no second implementation has been checked against this one.

## The claim

Phase 0c's step, under the profile MT-P0-1, version 5 ([profile.md](profile.md)), with the
differences the profile states, among them four that bound the claim:

- **Phase 0 conformance is not claimed** (decision T61). It is claimed at the end of 0c only where
  0b is whole, and 0b's trust layer is milestone TM7's (difference 25): no enrollment, renewal, key
  rotation, revocation, exclusion or re-attestation, and §6.5's rules for 0b and 0c with §7.10's
  two-peer run are not claimed. `CodeControl` and resident code are not built either
  (difference 19); they get a milestone of their own after TM7.
- **Across processes every home of a deployment is in one group** (difference 26), and TM6 runs
  one case of each half across processes (decision T62): a session closed at the authority's
  process and its range compacted, and the drain test's item 4 against the journal's process.
- **The test journal reconciles nothing it does not know** (difference 30): a journal that does
  not know an item leaves it `UnresolvedDelivery` (§6.4.1 L1628), and the new registration that
  L1630 describes is not offered.
- **Production dispatch is disabled**, as Appendix A disables it: the outbox runs in
  NonProduction mode against the test journal and the test recipient (§6.4.5).

Within that scope it claims what §7.1 assigns to Phase 0c: certified coverage of more than one
session, with the certification of a range of sessions, retired ranges, horizons, pins, and the
bound on session-retirement records (§1.5); rows 2 and 3 of §2.5 once a quota is reached; and the
outbox lifecycle against the non-production journal and recipient (§6.4.1, §6.4.2, §6.4.5). Its
gate is §7.3's drain test with its repeat, §7.6's outbox lifecycle cases (L2111), and the models
of §7.8 for reclamation and the outbox (below).

## The profile

| | |
|---|---|
| Profile | MT-P0-1, version 5 ([profile.md](profile.md)) |
| Trust suite | TS-0 (difference above) |
| Reproducibility part | edition 16, as [conformance-0a.md](conformance-0a.md) names it under its three hashes, without `TIS-1`, and the port's edition MT-2 ([edition.md](edition.md)) `48462cc1251d5e5debfdf0954393fd0be91e1e457ae93db0ed6f15f8b08471df3c77f7f7113b77a501470e1824805e23`, its section 5 naming TM6's records |
| Reclamation values | Appendix A's: certification at least every 6 hours and at once past 1,024 sessions closed outside coverage, at most 64 runs an answer (the port's), 10,000 sessions open at a home and 100,000 at the identity authority. The scales the suites use are reported in the profile's 'Gate runs' |
| Outbox values | Appendix A's: 32 MiB a home, 256 MiB a group, a ratio of 1/8; backoff from 50 ms doubling to 5 s; an unresolved item looked up every 5 s |

## The fault budget and the dependencies

As for 0a and 0b ([conformance-0a.md](conformance-0a.md), [conformance-0b.md](conformance-0b.md)):
one voter domain of each group of three, the identity authority a single instance with no budget
of its own, storage, timers and the fencing machinery of mechanism 3. What 0c adds:

- **The identity authority's certifications.** A home asks the authority for the certification
  of closed runs (§1.5 L879) and records a certified range as coverage; an outage of the
  authority delays coverage and the compaction it allows, and nothing else
  (`TesseraCertificationTest`). Across processes the request rides the node's connection to the
  authority's process.
- **The test journal and recipient** (§6.4.5) are the outbox's dependencies. Their unavailability
  holds items back until the outbox quota refuses new effects, and nothing else (§7.3's drain
  test); a lost or ambiguous answer is taken as a lost reply; a journal that fails its assumption
  (§6.3) leaves its items `UnresolvedDelivery` (§6.4.1 L1628; `TesseraForgettingJournalTest`).
  Across processes they are a process of their own, which records every call before it answers.
- **The operator** reconciles an `UnresolvedDelivery` item (§6.4.5 L1793); in the runs the test
  takes the operator's part.

## Clock-rate assumptions

0a's (the timer's rate bound 1.01, ε = 0.01, the leases). The certification interval and the
backoff run on the leader's monotonic timer; the ledger of elapsed time and `T_retire` as in 0a,
`T_retire` scaled to Appendix A's least for a gate run, 60 s, in the drain test's repeat.

## Models and checkers

Each is written apart from the implementation (T27), in Rust, and runs with `cargo test -p
mt-conformance` ([checker.md](checker.md)).

- **The reclamation model of §7.8** (`tessera_reclaim_model.rs`, on `stateright`; slice 6l):
  retirement, closure at the authority and certified ranges, compaction to markers, retired
  ranges and the horizon, a pin without a time bound, retirement under churn and late inclusion
  (L2801, L2842, L2844, L2846). Every reclamation fault of L2854 to L2978 that one home can show
  is a switch whose run yields a counterexample. Its 14 tests pass in about 13 s.
- **The outbox model of §7.8** (`tessera_outbox_model.rs`; slice 6l): an item's lifecycle against
  the test journal and recipient with their faults, reconciliation as the only way out of
  `UnresolvedDelivery`, the home and group quotas with the drain test, and scoped progress (L2806,
  L2811, L2815); the outbox's deliberate faults (L2869, L2887 and eleven more) each yield a
  counterexample. Its 47 tests pass in about 30 s. It models a journal that loses an
  authorization, and one that loses a whole registration (L1628): the leader sends nothing it
  holds under the lost registration and reports it. With v1.6's fifth draft one finding decides a
  further attempt before a loss and after one (L1646, L1628): no order at the recipient, nothing
  in flight, nothing held unsent by a leader or by a deposed leader's worker; a new registration
  carries each item resolved, quarantined or open (L1630), so a lost dispatch no longer
  quarantines an item for ever (slice 6n). With the sixth draft the leader learns reconciliation's
  decisions by lookup at the journal (L1624), and after a loss a `Resolved` item is compacted once
  the journal acknowledges it in the new registration (L1630). With the seventh and the eighth,
  reconciliation may resolve an item as not ordered on the finding a further attempt needs, after
  which no order is made, and a leader gives up for good what it holds unsent when its item becomes
  `UnresolvedDelivery`, at either kind of recipient (L1648), two properties more; and a resolution
  stands after a loss, recorded again from reconciliation's own record (L1628), which with the ninth
  is of its findings and resolutions: an attempt let stand on the recipient's idempotency alone is
  not answered. The faults of L2872 to L2874 each break them, at each recipient, L2875's leaves an
  item unresolved for good, and L2876's shows at the idempotent recipient (slice 6o; the sweep 429
  combinations). No attempt is authorized before the home commits `Registered` (L1624), a property
  of its own. Six faults of
  those answers and of L1624 each yield a counterexample: a registration again on the home's own,
  a compaction on no evidence, a send after the loss was found, a new registration on no finding
  or on L2871's finding of the recipient and the flight alone, and L2877's attempt authorized
  while the item is `Pending`; two more of the fifth draft, a reconciliation over an attempt held
  unsent and a new registration without the state found, do too, and of the sixth a compaction
  on evidence outside the journal.
- **The oracle of §7.2 in the history format's version 11** ([history-format.md](history-format.md)):
  closures of certified ranges, a session's first closure the earlier of its own and its range's
  (version 7); compaction of runs to retired ranges, each token's answer under them, and the
  horizon (version 8); the outbox's control transitions in the lifecycle of §6.4.1, checked
  against the calls to the journal and the recipient as events, with their faults and
  reconciliation, and an item dispatched only under an attempt the journal authorized (version
  9); two effects of one key registered together (version 10); and a journal that no longer
  knows an item, which takes it to `UnresolvedDelivery` and is never registered again (version
  11). A call after an unknown outcome is taken for the attempt's late packet where it can be
  one, and a reconciliation that allows another attempt after an order at a recipient without
  idempotency is rejected (L1646, v1.6's fifth draft). Since slice 6o it reads version 12: each
  call to the recipient is judged by the attempt it was sent under and the time it was sent, and a
  resolution by what it says it rests on; the first call of an attempt that a leader sends once its
  item is `UnresolvedDelivery`, and a resolution that denies an order while a call can still arrive,
  are rejected at either kind of recipient (L1648, v1.6's eighth draft), and so is an attempt
  allowed or authorized after a resolution (L1628). Its own 415 tests pass: histories accepted, and
  histories seeded with defects.
- **0a's model, the staging and query models of 0b, and the run's fence oracle**, as before.

## What was tested

The commit that carries this text, on the branch `TESSERA`, under one full `scripts/check.sh` on
its exact tree before it was pushed (the branch's rule, T21, T33):

- every test of the project from its files under both of ManyTalk's executors: 696 tests, 656
  passed and 40 skipped under the reference executor, 695 passed and 1 skipped under the parallel
  one with 31 workers and with 2 (the reference executor's 39 extra skips are the node, authority
  and journal loops' cases, which run in real time; the one skip under both is a power loss,
  which cannot be injected into real files);
- on simulated groups, the cases of TM6's sixteen classes: certification and coverage
  (`TesseraCertificationTest`), retired ranges and their compaction (`TesseraRetiredRangeTest`,
  `TesseraRetirementRecordsTest`), the ledger's anchors and inclusion held back, and L2533's late
  commit across a change of leader with eligibility held per entry (slice 6n)
  (`TesseraDelayedAnchorTest`, `TesseraHeldInclusionTest`, `TesseraLedgerVariantTest`), terms
  shorter and longer than the tick interval, a cut that qualifies once every voter has led, and a
  session that expires at the authority under idle leaders (`TesseraLeadersThatDoNotStayTest`;
  slice 6n), the waiting tail
  (`TesseraWaitingTailTest`), the outbox's dispatch, its effect gate and quotas
  (`TesseraDispatchTest`, `TesseraEffectGateTest`, `TesseraGroupOutboxQuotaTest`,
  `TesseraTwoEffectsTest`), an unresolved delivery, which the test as the operator authorizes a
  further attempt of, or resolves as not ordered, only on its finding that no attempt made an order
  and none can still arrive (§6.4.2 L1646, L1648), and the drain test's repeat
  (`TesseraUnresolvedDeliveryTest`, `TesseraUnresolvedDrainTest`), the recipient that writes
  "seen" first (`TesseraSeenBeforeCreateTest`, L2669) and a journal that does not know an item
  (`TesseraForgettingJournalTest`, L1628);
- across processes, beside 0a's and 0b's cases: a key retired and a closed session's range
  compacted across the identity authority's process (`a_key_retires_across_processes`, slice 6k1),
  and §7.3's drain test against the journal's process, killed with items pending and started
  again (`the_outbox_drains_across_the_journals_restart`, slice 6k2);
- the gate runs at the profile's counts and times, apart from the suites, whose step budget they
  pass (decision T64), in the live image under the parallel executor with four workers:
  - 100,000 sessions open at the identity authority, the next request refused
    `LimitExceeded(openSessions)` with nothing recorded, the same count after a restart
    (`TesseraAuthorityTest>>openSessionsAtTheAuthoritysCount`, 12.7 s, a journal of 1.67 MB);
  - 10,000 sessions recorded and open at a home, the first use of one more refused
    `NotAdmitted(LimitExceeded(openSessions))` (`TesseraHomeTest>>openSessionsAtTheProfilesCount`,
    121.7 s);
  - §7.3 step 10 at the count of 1,024 and the interval of 6 hours: 1,025 sessions closed at the
    authority and then one by one at the home make it ask once, past the count, record the run
    of 1,025 as certified coverage and clear the count, with no early request after it
    (`TesseraCertificationTest>>gateRunAtTheProfilesCount`, 122.8 s);
  - §7.3's drain test repeated with a delivery unresolved for three `T_retire` and three
    certification intervals at `T_retire` 60 s, 190 simulated seconds
    (`TesseraUnresolvedDrainTest>>gateRunAtTheLeastRetireTime`, 1.6 s);
  - §7.3's steps 1 to 12 under leaders that do not stay (L2521 to L2526 with L2537 to L2548;
    slice 6n), the retirement and session test as one sequence while the leader is changed at
    intervals shorter than `T_retire` throughout, each new leader's timer far from the last one's,
    one fast by the rate bound and one slow, the steps asserted as the suites assert them, and at
    the end every retirement and every compaction against the run's clock and every waiting tail
    (`TesseraChurnStepsTest`, the profile's gate values): terms of 15 to 25 s, longer than the
    tick interval, 224 changes of leader, 82 waiting tails (82 held to (L − c) / 2, 81 to L less
    one interval and c), 22 keys' and 69 sessions' delays measured, 4,848 simulated seconds
    (`gateRunUnderTermsLongerThanTheTickInterval`); terms of 1 to 4 s, shorter than it, 1,461
    changes, 595 tails (592 and 11), 22 and 69, 5,045 simulated seconds
    (`gateRunUnderTermsShorterThanTheTickInterval`). Each new leader asked for certification once
    its term began, ready or not (L2521, v1.6's fifth draft): 224 and 1,467 leaders, each within
    22 ms of its election. A's record of its disposition went 82 s and
    199 s after its period of real time, the credited time lagging real time under churn; step 9's
    session-retirement records stayed between 6 and 11 over five rounds while the retired range
    advanced. The run found two faults of the port, which slice 6n fixed (ADR-T01): a checkpoint's
    content carried each voter's own allocation cursors, so that once every voter had led no cut
    qualified (L2521), and a new leader asked for certification only once ready, which an idle
    leader never was, so that no leader asked (L879; the profile's difference 31).

## The oracle over every simulated case

`export_histories.py --every` writes the history of every simulated group case: 250 of
2026-12-18, in the format's version 11, every one of which the oracle accepts, the cases of TM6
among them. The checker that reads them is written apart from the implementation (T27); it
learned each of TM6's versions, 7 to 11, in a round of its own beside the slice that wrote it.

## Disabled

Everything Appendix A disables (migration, deletion, `ProtectedInputsOnly`, retained history,
forks, production dispatch, restore activation, Appendix B); of Phase 0b, the trust layer
(enrollment, renewal, key rotation, floor rises by statement, revocation, exclusion,
re-attestation, the signed statements of staging); `CodeControl` and resident code; and §7.6's
cases of old backups and fences (L2658 to L2670), which wait for restoration (decision T44).

## Unresolved limitations

The differences [profile.md](profile.md) lists, among them those above; across processes, one group
and one case of each half. What the oracle cannot see is named in [checker.md](checker.md), 'Not
yet checked'. The gate runs of §7.3's steps 1 to 12 under churn run in the live image, not
across processes. The outbox model, like the simulated cases, runs a journal that loses a whole
registration (L1628). This report's runs are those of v1.6's third to sixth drafts (2026-12-17
and 18), the outbox model's and the oracle's also those of the seventh
to ninth (2026-12-23), whose line numbers it cites. The findings
against the specification's text that the branch has sent to the administrator, and the
administrator's answers, are listed in the design record (ADR-T01).

## Since milestone TM7

The trust layer is built ([conformance-0b.md](conformance-0b.md), 'The trust layer'), so that the
first bullet of the claim holds for `CodeControl` and resident code alone (difference 19): Phase 0
conformance is still not claimed, because of these. Certifications of ranges, closures of sessions and
the journal's attestations are signed statements now; the runs of this report were made under TS-0.
