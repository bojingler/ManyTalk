# Roadmap

The milestones follow the specification's own implementation sequence (§34). Each stage is
usable without later ones. Sizes are relative (S/M/L/XL). Exit criteria cite specification
sections and conformance groups (see [conformance.md](conformance.md)); from M5 on, reference mode
and the production VM must agree on every row.

## Decisions

| # | Decision |
|---|---|
| D1 | VM in Rust |
| D2 | Self-contained bootstrap: Rust-hosted compiler and image builder read Tonel sources; the image is a build artefact |
| D3 | First outcome = spec stages 1–6; Level 0 (stages 7–8) deferred, not precluded |
| D4 | Core web tools early, served by the image, no Node toolchain |
| D5 | Object ID = 48-bit counter in the low bits + 16 high bits reserved for future use |
| D6 | Standard Smalltalk first; syntax extensions only as shortcuts that desugar to a standard form |
| D7 | Claude Code artifacts excluded from git |
| D8 | Bootstrap in three phases — Rust lowering, in-image boot (`Smalltalk bootstrap` in the shared boot process), self-hosting boot — and a corpus that uses ManyTalk's facilities itself (ADR-009, accepted 2026-10-17) |
| D10 | Collections and streams share the Iterable contract: `do:` required, the derived protocol in terms of it, enumeration may consume, repeatability by tier (value sequence always, owned collection while unmutated, stream never); two roots because of the branch rule, `Iterable` (identity) and `ValueSequence` (value), aligned by a contract test (ADR-010; requested 2026-10-17 after GNU Smalltalk); done 2026-10-17: `Iterable`, `Stream`, `CollectStream`, `SelectStream`, `Kernel-Tests` (`IterableContractTest` over 12 classes, `StreamTest`), compatibility rows 20–23; `WriteStream` is not iterable (decided in ADR-010); open: `Generator` over a logical process (M2) |
| D11 | Temporaries are immutable bindings by default: `\| x \|` assign-once, `\| x := expr \|` initialised, `\| var y \|` a mutable cell; one syntactic rule enforced by the compiler; classic packages load under `#temporaries : #classic` or are converted by `manytalk convert` (ADR-012; requested 2026-10-17 after M2 showed 95 capture-plan clauses, nearly all naming temporaries assigned once) Done 2026-10-17 (WS-B3): parser forms, the rule with six error kinds, `#binding` slots, the package policy, `manytalk convert` and `lint --fix`; corpus migrated (200 `var` markers, 67 redundant plan entries removed); Pharo 12 check green (all 89,255 compilable methods convert with identical bytecode, 18.5 % of plain temporaries gained `var`) |
| D12 | One capture-and-authority plan per operation, passed with `under:`: `CapturePlan` values (snapshot names, `BorrowRequest`s, `AllocationRequest`s) composed with `,` or built with a cascade (`CapturePlan build:`); plain and `under:` forms only, no keyword per facet; the transfer receiver stays in the operation; no ambient plans (ADR-013; requested 2026-10-17, keyword confirmed by the owner) Done 2026-10-17 (WS-C4): `CapturePlan` protocol (`asCapturePlan`, `,`, `build:`, value equality, `printOn:`), the `under:` façades with `Generator >> capacity:`, lint checks `unknown-snapshot` and `plan-selector`, 39 call sites migrated; deviations in ADR-013's implementation notes |
| D13 | Class-side state is sealed after its class's initialisation (the boot phase for the corpus): class variables and class-side instance variables are constants unless declared `var`, global bindings are sealed, and every rebinding is code modification (§28.3, `Smalltalk at:put:` for the §28.6.2 workflow); system state with several writers lives behind services, actors from M3 (`Transcript`, `SystemChangeNotifier`, later `PackageManager`) (ADR-014; requested 2026-10-17, `var` confirmed by the owner) Done 2026-10-17 (WS-B4): `var` markers and `#classVariables`, `bootstrapSeal` with the privileged `bindingsSeal`, sealed globals and `Smalltalk at:put:` as code modification, the class-side converter; corpus migrated (`'var Armed'`); `inspect` reports what the boot phase sealed |
| D14 | Memory model through ownership: plain access (relaxed single-word atomics, no fence, no log) for owned, actor-owned and immutable data; sequentially consistent operations only for shared cells; every movement of a process, authority or turn between workers through one of eight listed synchronizing hand-overs; attempts switch handlers instead of testing per access (ADR-015; requested and accepted 2026-10-17) |
| D15 | Failure export stays strictly declarative in the baseline (§19.11): reference-free completed values cross every boundary without a walk (FORMAT bit 14); classes may declare export projections that the trusted encoder turns into bounded `ProjectedDescription` values; application describers are an optional, off-by-default extension outside conformance that runs contained in the failing execution, never inside the encoder (ADR-016; requested and accepted 2026-10-18) |
| D16 | The records of M0–M2 bind: ADR-001 to ADR-005, ADR-007, ADR-008 and ADR-011 are accepted, and ADR-006 in part (its instrumentation rule and day-one hooks; the transaction design stays Proposed until M5). Every open question of these records is answered or assigned to the milestone that decides it (acceptance review, accepted 2026-10-18) |
| D17 | The record of M3 binds: ADR-017 is accepted as built, with the departures in its implementation notes, and its open questions are answered as recommended; freeing actor records is M4's first slice; no priority band is reserved for system services (acceptance review, accepted 2026-10-18) |
| D18 | The record of M4 binds: ADR-018 is accepted as built, with the departures in its implementation notes and the amendments made at M4's close (the test runner's clean-up, the handshake's yielding waits, the second retirement batch), and its open questions are answered as recommended; reissuing retired tags and the in-image compiler's `parallelCollect:` go to M7 (acceptance review, accepted 2026-10-19) |
| D19 | Class-side state beyond constants: the Foundation's §4.9.1 names five forms of global and class-side bindings — constant, write-once, shared cell, process-local, dynamic — and §4.9.2 constrains a shared allocation extension; ManyTalk adds `local`, `dynamic` and `once` markers and a `SharedCache` with the main corpus work, decides their transactional questions in M5's design round, considers shared class-side allocation after M5, and makes classic packages' mutable class variables process-local in the compatibility parcel (ADR-014 amendment, Proposed; approved 2026-10-19) |
| D20 | Default allocation leases: a structured child allocates without an allocation plan under a default allocation lease in the allocation domain its invoker selected when the child was accepted, reached by the invoker after the child settles; private allocation becomes the request `AllocationRequest private`; redelegation has no depth bound — structured lifetimes bound it — and an owner may make a lease nondelegable (the Foundation and Companion revision of 2026-10-19, approved 2026-10-19; ADR-018 amendment A9, built as M4's follow-up slice A9 and accepted as built on 2026-10-19) |
| D21 | Scoped results observed per child: a fork's result is readable once that fork has settled, before or after its scope settles — a result request before waits for the fork, a cancellation point that leaves the scope open — instead of only after the scope settled; scope arbitration unchanged (Foundation §10.3 as revised, approved 2026-10-19; ADR-018 amendment of E.7, built as slice A10 and accepted as built on 2026-10-19) |
| D22 | Observing a cancelled producer: `value`, `join`, a request future's observation and a transfer claim on a cancelled independent producer signal the cancelled-producer condition (`ProducerCancelled`), an ordinary failure of the observer, instead of cancelling it; the observer's own pending cancellation is delivered first; outcome-mediated cancellation stays for structured observation only (Foundation §8.8, §9.3, §4.19.3 as revised, approved 2026-10-19; ADR-011 amendment, built as slice A11 and accepted as built on 2026-10-19) |
| D23 | Suspended and waiting shared-storage access: an access whose authority a live ordinary grant suspends signals `AccessSuspended`, a refinement of `OwnershipError`; `awaitAt:` and `awaitAt:put:` wait instead — a cancellation point, in waiting order, revalidated, at once `AccessSuspended` when the grant is held by the waiter or a structured ancestor, with no progress promise against ordinary grants — while transaction-local conflicts keep §4.16.6 (Foundation §4.11.3, §4.11.4, §4.14.2, §4.15.6, §31 as revised, approved 2026-10-19; built in M5 beside §4.16.6's transparent suspension) |
| D24 | Synchronous closed child transactions: `atomicNested:` is a closed child of the enclosing attempt in the invoking process — merged on success, discarded and exported on an escaping exception (resumption `TransactionBoundaryError`), cancellation continuing outward, invalidation retrying at least the outer attempt, `atomic:` outside a transaction; `atomic:` stays flattened (Foundation §18.1, §20.1, §20.14 as revised, approved 2026-10-19; built in M6a beside the serial closed children) |
| D74 | ADR-028's ten questions (the owner, 2026-11-08, on four questions: "Conformance + no harm", "Defer all three", "As proposed", "All as recommended"): one form, `broad`, behind `--level0=broad` beside `restricted`, bare `--level0` staying restricted (1); `broad` kept, off by default, when the stage-8 gate passes and the no-harm criteria hold, the win measured and published, not required, ADR-006's measured-win rule amended for stage 8 (2); §24 in its conservative form (3); heap-slot deferred references, borrowed storage under validation and speculation inside transactions deferred past M9, D40's placements of ADR-022's questions 10 to 12 changed (4–6); segment-wide coordination at every release (7); `R-23.7.5-01` as two segments (8); ManyTalk 0.3.0 at the close if `broad` is kept, 0.2.3 if not, the owner's Windows machine about 1 h 30 min at the end of round 2 and about 5 h 30 min for the release gate (9); the hand-overs as tabled, WS-L1.7 folded into M9 and WS-K12 with D73's two items and six beside them (10) | ADR-028 "Owner decisions (D74, 2026-11-08)" |
| D75 | M9's go/no-go, the first answer (the owner, 2026-11-09, on WS-P6.2's table: "Bounded look first", "Amend ADR, build later"): `broad`'s fate waits for one bounded look at the flag-off cost and `restricted`'s idle cost, slice WS-P6.4, a fix only if small, otherwise the cost shipped named (1); R.1's segment state and chain count left for later (2) | ADR-028 "Owner decisions (D75, 2026-11-09)" |
| D76 | M9's go/no-go, the final answer (the owner, 2026-11-09, on WS-P6.4's result: "Keep, take the fix"): `broad` kept, off by default, 0.3.0 (1); WS-P6.4's attempt taken against its brief's rule (2); `restricted`'s idle cost of about 3 % accepted for this release alone against G.5 (ii)'s 2 %, published (3); the flag-off rows beyond their spread read by WS-P6.3 on the candidate and named, not fixed (4) | ADR-028 "Owner decisions (D76, 2026-11-09)" |
| D77 | ADR-028 accepted as built and M9 closed (the owner, 2026-11-09, on the two release gates' results: "Accept, publish" and "Accept and release"): `--level0=broad` kept, off by default, with the departures in ADR-028's implementation notes and the amendments made at the merges (1); the idle-cost readings over their limits — `--level0=broad` on two of G.1's twelve kernel rows, +2.03 % and +2.72 % against `--level0` where L.5's limit is 2 %, and a second reading of `--level0`'s idle cost, +2.90 to +4.72 %, median about 3.5 %, beside D76's exception of about 3 % — accepted for this release alone and published (2); the release verified by the release gate over 1000 seeds on the release machine and, from a `git clone`, on the owner's Windows machine, each passing 19 of its 21 steps on 00e6d5a7, the two others, which failed in test tools alone, passing on both machines on 700b76a8, which changes no product code; no full gate repeated (3); ManyTalk 0.3.0 tagged `v0.3.0` with both archives, replacing 0.2.2's (D45; ADR-028 P.4) (4). |
| D78 | The Level 0 levers' round started (the owner, 2026-11-10, their word to go on after 0.3.0's release, on the integrator's list of the next rounds): the first of the rounds ADR-028 places after 0.3.0, its design round first (ADR-029, documents only), which collects ADR-028 M rows 1a, 1c, 1f and 1h with G.4 and C.3, D75's two diagnostics left for later and the follow-ups of ADR-028 "Verification at the release", and answers what D76 and D77 accepted for 0.3.0 alone: the idle costs over their limits. The transactions' Level 0 round, the platform round and M10 stay after it | this row; ADR-029 (to come) |
| D79 | ADR-029's five questions (the owner, 2026-11-10: "Fix them now", "Defer and recheck later with larger corpus.", "Keep 2 %, decide later", "As proposed"): the two-stage study's thresholds fixed before any number exists (1); a lever whose own target kernels pay and whose corpus does not is deferred, neither built nor rejected, its numbers kept and re-measured later with a larger corpus (2); the idle limits of 2 % stand, the owner deciding should a release come (3); ManyTalk 0.4.0 if a lever is kept, no release otherwise (4); a kept lever changes `--level0=broad` in place (5) | ADR-029 "Owner decisions (D79, 2026-11-10)" |
| D80 | The study's calibration failing as fixed (the owner, 2026-11-10: "Weight primitives by cost"): stage 2's clock counts each primitive by its measured cost, from a table taken once; A.4's programs and every threshold stay as D79 fixed them, and the calibration can still fail | ADR-029 "Owner decisions (D80, 2026-11-10)" |
| D81 | The Level 0 levers' study closed (the owner, 2026-11-10: "We close the study and build nothing. Anyway, the JIT compiler will likely still shift measurements."): stage 2's calibration read A.5's outcome (1) on D80's clock, so its numbers are information; no lever is built, nothing ships, ADR-029 is accepted with the study and "not built" (L.6's off-ramp 2), and the levers stay deferred to a re-measurement on a larger corpus (D79), which begins by fixing the calibration | ADR-029 "Owner decisions (D81, 2026-11-10)" |
| D82 | The engine's next steps planned (the owner, 2026-11-10, asking that the references to a JIT be consolidated and planned where it best fits, adding that "one other goal still is to have a concurrent GC" and asking the integrator to decide before or after the JIT, and "We then defer idle cost to later tuning steps."): `docs/engine-plan.md` gathers the record; the integrator's decision, the concurrent collector before the JIT, because a compiler bakes in its barrier, allocation path, header bits and frame scanning; new work streams R and J, the collector's design round the next round on the owner's word, ahead of the JIT, Level 0 inside transactions, the platform round's LTO rows and M10; the idle costs read again in the tuning after both and no longer a condition of the next release | [The engine plan](engine-plan.md); ADR-029 "Owner decisions (D82, 2026-11-10)" |
| D83 | The concurrent collector's round started (the owner, 2026-11-10: "Please go on as you suggest.", on the integrator's proposal of one small fix slice, WS-K14, then the collector's design round): WS-K14 makes `scripts/check.sh` run the whole image suite; step R0 of `docs/engine-plan.md` begins as ADR-030, documents first | [The engine plan](engine-plan.md) |
| D84 | ADR-030 parked and an alternative asked for (the owner, 2026-11-10, answering its first questions: "Let us park ADR-030 and have an alternative approach ADR-030A to compare afterwards."): a design around tri-color marking, incremental-update or snapshot-at-the-beginning marking, a roots protocol, a coordinator for allocation and reclamation with newly allocated objects live for the current cycle, barriers for certain objects, sweeping coordinated with the allocator, and marking declared complete only when roots, marking queues and pending barrier records are accounted for. ADR-030's round E does not start. Answered should it be taken up: level one's unit is the process or actor, and twins come after level one on the worker | ADR-030 "Owner decisions (D84, 2026-11-10)" |
| D85 | The collector's next step (the owner, 2026-11-10: "Yes, have an agent make a synthesis and have it reviewed."; "we should first try something simple" with a loop allocating a buffer, varying its size; and, on a context never being interrupted but captured at its next park, "yes, that is true."): a synthesis of ADR-030 and ADR-030A as ADR-031, reviewed, planning one shared evidence round whose first code sample is that loop; the base design is not chosen before its numbers | ADR-030A "Owner decisions (D85, 2026-11-10)" |
| D86 | The evidence round's first reading (the owner, 2026-11-10, asked whether a barrier's limit is the slow path's maximum latency: "I would need a first reading to decide on this. In the end it is about weighting in synchronisation overhead against a stop-the-world."; and on the first sample: "My sample was meant to show level one effects, you may change it to cover the full spectrum."): two slices read both sides, numbers only. WS-P8.3 reads the barriers' fast and slow paths on the release machine; WS-P8.0 reads rung 1, the owner's loop in grids over buffer size, iterations, heap limit and workers, widened into single properties around one base cell (survivors, a retained heap, two escapes). The limit, the weighing and the next rung stay the owner's, after reading them | ADR-031 "Implementation notes of slice WS-P8.3" and "… WS-P8.0" |
| D87 | Rung 2 of the evidence round (the owner, 2026-11-10: "Thank you, please go on with rung 2.", on the integrator's recommendation of rung 2 with the store and load count switched on): slice WS-P8.1a reads rung 2, rung 1's loop with one reference store per iteration into a holder allocated before the loop, and builds the census's first part (I.2: stores and loads by holder and value kind, per step), so that the barrier spike's costs can be set against each sample's rates (E step 3, a derived figure labelled so). Rung 2's status is not counted unless the owner says otherwise before its reading (L.2) | ADR-031 H, I.2, K row 2 |
| D88 | Rung 3 of the evidence round (the owner, 2026-11-11: "Please continue with rung 3.", on the integrator's recommendation of rung 3 with the census switched on, after reading rung 2): slice WS-P8.0b reads rung 3, rung 2's loop with its store into a sliding window of buffers, so that survivors grow while the store count stays at one per iteration: the pause and the time in pauses against what survives, beside rung 2's same cell, at today's threshold rule and at held heaps, and the census and E step 3's derived figure per sample. Rung 3's status is not counted unless the owner says otherwise before its reading (L.2) | ADR-031 H, I.1, I.2, K row 2 |
| D89 | Rung 4 of the evidence round (the owner, 2026-11-11: "please do rung 4 as you suggest.", on the integrator's recommendation of rung 4, real blocks, with the census switched on, after reading rung 3): slice WS-P8.0c reads rung 4, rung 1's loop with a block created each iteration that captures the doit's binding, in two forms of the one property (the block created in the doit's own frame, whose `Context` lives the whole loop; and a frame entered each iteration that creates the block, whose `Context` dies each iteration), beside rung 1's same cell, at today's threshold rule and at held heaps, with the census telling `Context`s and closures from the runtime's other objects and E step 3's derived figure per sample. Rung 4's status is not counted unless the owner says otherwise before its reading (L.2) | ADR-031 H, I.1, I.2, K row 2 |
| D90 | Rung 11's first part of the evidence round (the owner, 2026-11-11: "please go on as you suggest.", on the integrator's recommendation, after reading rung 4, of real code next: the corpus's test suite and the compiler, with the census on): slice WS-P8.0d reads the image's test suite, its five heaviest test classes and the in-image compiler's bootstrap fixpoint (whole and one package), under today's threshold rule at the reference executor and 15 workers and at held heaps, with the census per program (stores, loads and allocations by class, `Context`s apart) and E step 3's derived figure per program. Rungs 5 to 10 are skipped for now (H: the owner may skip or reorder); the service session is rung 11's later part. Rung 11's status is not counted unless the owner says otherwise before its reading (L.2) | ADR-031 H, I.1, I.2, K row 2 |
| D91 | Rung 10 of the evidence round (the owner, 2026-11-11: "please go on as you suggest.", on the integrator's recommendation, after reading rung 11's first part, of rung 10, churn over a large retained heap at held heaps with the census on, where both sides peak and the corpus's code never got): slice WS-P8.0e reads rung 10, rung 1's loop with one retained 16-slot Array replaced each iteration in a retained heap of 128 MiB, 512 MiB and 1 GiB, beside rung 1 and the same retained heap left unchanged, under today's threshold rule at the reference executor and 15 workers and at held heaps about 1.75 and 3.5 times the live set, with the census and E step 3's derived figure per sample. Rung 10's status is not counted unless the owner says otherwise before its reading (L.2) | ADR-031 H, I.1, I.2, K row 2 |
| D92 | E step 1's numbers and the counted samples (the owner, 2026-11-11, on the integrator's recommendation with third-source reference points: "I agree to the 50ms and the 5%."; and "regarding the memory ceiling: a quarter of physical memory would be fine as a default, if --heap-limit can go beyond (which I understood is currently not the case). The rest is fine, please go on that way."): per counted sample, the longest pause at most **50 ms** and the time in pauses at most **5 %** of elapsed. Memory adapts to the 5 % target: a threshold rule from each collection's own readings (the words live and in use, the pause, the time since the last collection; no counter on the allocation path), under a ceiling of **a quarter of physical memory** by default, which `--heap-limit` can raise beyond (today it cannot: the semispaces' 64 GiB spacing keeps it below 32G and the default reservation is 2 GiB; the rule's slice raises both, with its ADR amendment). Counted: rung 11's eight programs and rung 10's three heaps, read again as counted after this record (L.2: their earlier readings were not counted and stay as they are); rungs 1 to 4 are not counted. Next: WS-P8.2, the counted reading of today's collector (K row 3, E step 1), and WS-P8.5, parallel copying on a branch (K row 6, E step 2), on the counted samples; then the 5 % rule as the slice of "the threshold rule alone" | ADR-031 E steps 1 and 2, J.2, K rows 3 and 6, L.2 |
| D93 | E step 2's outcome: **parallel copying alone** (the owner, 2026-11-11, after reading WS-P8.2's counted reading and WS-P8.5's parallel copying on a branch: "Yes, a shorter stop is acceptable in place of no stop at all. ManyTalk was not meant to provide realtime serivices."). On the counted samples the prototype met 50 ms and 5 % at 15 workers under both rules (at 8 workers the 1 GiB heap missed 50 ms by 4.5 to 5.7 ms); today's collector met them on rung 11 only. So the outcome is ADR-030's off-ramp 1 (WS-R1P, a parallel copy, no barrier) with D92's 5 % heap rule, and the goal "a concurrent collector" (D82) is **parked** with its evidence (ADR-030, ADR-030A, ADR-031's readings), to be reopened if heaps grow well beyond the counted ones or the numbers tighten. The owner's open question, how the serial and the parallel copy coexist and whether the interpreter pays for it, goes into the design of the build, which comes back to the owner before anything is built | ADR-031 E step 2, N; ADR-030 off-ramp 1 |
| D94 | ADR-032's fourteen questions (the owner, 2026-11-12: "all as recommended"): one collector, the parallel copy shipped and the existing copier the tests' oracle; the reference executor copies with threads, deterministic by exact accounting; parked copy threads beside the stopped workers; the start-up count-up with a break-even volume, at every start within 5 ms, nothing kept between starts (the owner's words of 2026-11-11 23:47 and 23:51); its choice checked by WS-P9.x's grid, accepted within 10 % of the grid's best longest pause; online observation only; the heap rule's numbers (2.5 % target, a floor of twice the live words, shrinking after four intervals under 1 %, pages given back at 25 % and 64 MiB); the reference executor's rule on counts; the ceiling over both semispaces, `--heap-limit` the ceiling and `--heap-fixed` the hold; stale stack slots, the to-space touched ahead and Windows' parallel path carried, the method cache's flush left; 0.4.0 at the end of the build, then J0; `SPACE_STRIDE` 2^42; every foreign function of D.8 approved, each behind a safe wrapper in `mt-platform` (ADR-007 and ADR-024 amended by the slices); a pass by the run's length does not count for the pause number | ADR-032 (open questions 1 to 14), H |
| D95 | The count-up's order and size, ADR-032 D.4 to D.6 and question 5 as the owner meant them (the owner, 2026-11-12: "I did not really fix a floor of 15 threads. What I said was that determining the minimum size for applying any paralellism needs to be determined first and the spin-up has to happen with that size. If this is really 64 KiB on the Mac than we may need to refine: a value beyond the cache size."): no fixed floor of 15 threads on the release machine (question 5's parenthesis withdrawn; the integrator had asked WS-R1P.4 for it, a misreading of D94); the prelude first determines V₀, the smallest copy at which parallelism pays, then counts up on a scratch copy of that size, and of at least a size beyond the last-level cache, so that the knee reflects memory rather than cache; V₀ itself is re-examined on a scratch that is not cache-resident; WS-R1P.4 builds it and reports the prelude's time. The prelude's budget is raised from 5 to 10 ms (the owner, 2026-11-12: "We can raise the budet for the tune-in to 10ms. No problem.") | ADR-032 D.4 to D.6, question 5 |
| D96 | The count-up stays in the start-up path (the owner, 2026-11-13: "We should keep the tune-in in the start-up path."): a start waits until the count-up has ended, as built; no count-up in the background with a default count in force meanwhile (the integrator's proposal, not taken). On its scratch heap, the owner: "This should be one single allocation call and a size larger than the core cache." The budget that lets the count-up finish on the Threadripper machines waits for the owner's word on the reading the owner asked for ("Please measure what it would cost to complete the step on the Threadripper.") | ADR-032 D.4 |
| D97 | The count-up's budget is 100 ms (the owner, 2026-11-13: "A tune-in of 100 ms would still be acceptable (anyway program intialization may still take much longer on the application side)."), so that it finishes on the Threadripper machines, where it took about 45 ms as built (the reading of 2026-11-13 on the owner's Linux machine; 10.6 ms on the release machine). On the scratch heap's memory, the owner: "There should be a way to allocate a fixed buffer of real memory. Maybe we should go that route (for the scrap heap only)." Memory filled in advance in one call saved nothing in that reading, since the system clears every page it hands out either way; larger pages did (about 13 ms less), so the integrator's reading of the owner's route is huge pages for the scratch heap alone where the system grants them without a setting changed (Linux), recorded in ADR-032's notes | ADR-032 D.4 |
| D98 | Windows reads the processor its copies' leader runs on (the owner, 2026-11-13: "Ok for GetCurrentProcessorNumberEx on Windows."): `GetCurrentProcessorNumberEx` joins D.8's Windows functions, so that the copy threads' order is made around the leader's processor there as on Linux, its core left out. On the owner's Windows machine (2026-11-13, WS-R1P.2) no start of 300 found no break-even, while a leader held on copy thread 0's processor did in 28 of 30 starts and on its SMT sibling in 16 of 30; the residual of a later collection's leader stays WS-P9.2's to read | ADR-032 D.3, D.8 |
| D99 | Zoning is measured before the JIT (the owner, 2026-11-13, on a review of two papers, VisualWorks' memory management and arXiv 2512.23768: "we should at least measure zoning to have a decision base and I think we need to do this before JIT as any decision on the GC will affect JIT. I leave the planning details to you."): zones by age (a young zone with tenuring) and by provenance (the image), never by access frequency, are read in an evidence round of ADR-031's form before the JIT's design round J0; the planning is the integrator's: after release 0.4.0, a design record first, then readings, the barrier's spike rows and a prototype, then the owner's decision; `docs/engine-plan.md` is amended by that design | ADR-033 (to come); `docs/engine-plan.md` |
| D100 | No target for the share of time in pauses after the JIT and no tolerance for a barrier's cost (the owner, 2026-11-13: "Not really, but we should know the impact it will have in the overall comparison against the refrence interpreter."): the zoning round reports each zone's and barrier's effect on §34.4's baseline, the comparison against the reference executor, beside its own readings (the integrator's reading of "the reference interpreter") | ADR-033 (to come) |
| D101 | The store barrier's contract is fixed before the JIT's first tier J1 (the owner, 2026-11-13: "Ok for D101!", on the integrator's recommendation of the same day): every store of a reference into an object passes one store site, which has the holder, the slot, the old value and the new value; compiled code emits an inline check of a few instructions and calls an out-of-line path that may record the holder in a per-worker buffer but never allocates on the heap, reaches a safepoint or collects; bulk stores (the copying primitives, `become:`, a rollback, the image's load) take a range form; one site serves a young zone's check (the new value) and a concurrent marker's (the old value). The zoning design states the contract and J0 takes it as an input; in shipped code it stays a no-op until the owner decides on zoning, with a test that no store bypasses the site | ADR-033 (to come); `docs/engine-plan.md` |
| D102 | ADR-033's questions 4 to 15 (the owner, 2026-11-13): "Re 7: we should build sliding compaction in any case as we do not know the memory constraints of real applications and effective --heap-limit settings. Re 9: the default should stay a full collection. However, we may also want to expose other collection stages if they can be called safely. This may help application designers to mitigate pauses in critical workflows. Re 8: not sure why you recommend "not by default". Please explain. Re 15: the threshold for the young zone seem to contradict 11: these objects will already be gone. Let's assume: "would survive a second time" then my verdict would still be that this and zoning in general is to measure in MiBs copied not in number of objects and that there should not be a threshold a priori. This needs to be decided on metrics (i.e. what percentage would be a break-even between both concepts. Rest approved as written."): questions 4, 5, 6, 10 to 14 as recommended; sliding compaction is built whatever zoning's outcome (question 7), in a design record of its own; a requested collection stays full by default, and the collection stages that can be requested safely are exposed to applications (question 9); zoning is read in MiB copied, against the break-even share of words that would survive a second time, with no threshold fixed before the readings (question 15); question 8 waits for the integrator's explanation | ADR-033 (amended) |
| D103 | ADR-033's question 8 and D.5's memory clause (the owner, 2026-11-13, after the integrator's explanation and question: "Understood and agreed. Please continue with question 8 with "not by default"."): no collection when every worker is idle by default, read on the `serve` soak; D.5's memory clause becomes a reported metric, no criterion (the integrator's reading of "Understood and agreed" as the answer to whether D102's principle applies to it) | ADR-033 (amended) |
| D104 | ADR-034's questions 1 to 9, all as recommended (the owner, 2026-11-13: "I am fine with all recommendations. However, a question regarding the compactor: how is he supposed to split work to execute in parallel? I understand that the sliding mode is basically serial and paralellizing it seem a complex optimization problem that likely will not pay off. However, we could have at least one working in both zones to gain something."): the parallel mark, the slide by regions in dependency order and `--gc-compact auto` as designed; the integrator answered the question from ADR-034 A.2 to A.4 (every thread works both zones; the slide's parallel gain is E.2's `compact` row to read, the slide on one thread with the mark parallel the fallback on those readings) | ADR-034 |
| D105 | The count-up's scratch graph gains salt; no floor or cap from the release machine's readings (the owner, 2026-11-14, on WS-P9.1's question 5: "Re 1: my understanding of the reading is that the scrap heap does not match "real heaps" to pick up 15 threads. This is, however, still an observation of this particular machine and should not be over-generalized and "a floor of 8" would likely be a bad idea on another Apple silicon model. My suggestion is to scatter in a significant number of very small objects as "salt" and have a look if that works for Linux and Windows as well."): none of question 5's candidates is taken (as built, a floor of 15, a floor or cap of 8); slice WS-R1P.7 scatters very small objects among the scratch graph's trees and pages and reads salted shares beside the share as built on the release machine (the knee, rung 10 against the grid's best, rung 11, the count-up's time), with a measuring knob so that WS-P9.2 reads the same shares on the Linux and Windows machines; the share is decided on those readings, not a priori (D102's principle) | ADR-032 D.4, D.6, question 5 |
| D106 | G.3's guard rows accepted as read (the owner, 2026-11-14: "2. is accepted."): WS-P9.1's ρ of the build over its base, the interpreter's rows within about 2 %, the reference executor's `loop` and `Plain` about 2 % and `send` at L1 3.4 % slower, recorded and not root-caused (D75) | ADR-032 G.3 |
| D107 | A start on a busy machine counts up as it finds the machine (the owner, 2026-11-14: "3: it is ok that a busy machine results in a different tune-in as the machine can well also stay busy. So a CLI override would be a better idea to handle this."): no re-count and no floor for it; the override is `--gc-threads <n>` (or `MANYTALK_GC_THREADS`), which skips the count-up (the integrator's reading: the option exists since WS-R1P.1), and slice WS-R1P.7 names it in the CLI help and `docs/architecture.md` for that case | ADR-032 D.4 |
| D108 | More threads tried on real collections, as a last check (the owner, 2026-11-14: "Please try more threads on real collections as you suggest as a last check. Then we leave it as it is and refer to  --gc-threads."): after the salt (D105) and slice WS-R1P.8's variants of the knee copy — its length, its reference density, its empty slots filled as nil — and the knee from the marginal rate left the count-up's knee at 8 on the release machine, slice WS-R1P.9 builds the integrator's option of 2026-11-14 in the measuring build: the full collections over 64 MiB live that the observer compares (D.5) try the next count up and keep it where it copies at least `KNEE_GAIN` faster per live word, else go back; it is read on the release machine and, where ready, by WS-P9.2 on the Linux and Windows machines; D.5's observation-only rule is set aside for this check alone. Afterwards the count-up is left as it then stands and the documents refer to `--gc-threads` for large heaps (the integrator's reading: whether a probe that passes is shipped is put to the owner with its readings) | ADR-032 D.4, D.5, question 5 |
| D109 | The probe of D108 is not shipped (the owner, 2026-11-14: "I follow your recommendation regading the probe question."): the integrator's recommendation after slice WS-R1P.9's readings on the release machine — the probe passes rung 10's 1 GiB churn at 50 ms, but its one-collection comparison is confounded both ways (a keep flattered by the growth's size, a loss deflated by the collection's place in the loop) — was not to ship it. The shipped build keeps D.5 as written and the count-up as it stands (D108: "Then we leave it as it is and refer to  --gc-threads."); the probe stays in the measuring build `count-up-knobs` under `MANYTALK_GC_PROBE=1`, so that WS-P9.2 reads it on the Linux and Windows machines; the release's documents (WS-H) refer to `--gc-threads` for large heaps, with the counts the three machines' readings give | ADR-032 D.5 |
| D110 | The release's gates after two test fixes (the owner, 2026-11-16, answering four questions: "Take the fix (Recommended)", "Re-measure (Recommended)", "Full gates again (Recommended)", "Accept, publish all"): slice WS-K18's fix of the thrash test is taken beside WS-K17's of the busy-writer test, both corpus test changes with the runtime unchanged (neither failure a runtime defect; both seen at 0.3.0 too); 0.4.0's §34.4 baseline is measured again on the final commit, since `tools/baseline_check.py` asks for it after any change under `corpus/`, though every `manytalk` binary stayed byte for byte the one measured; the full release gate runs again on both machines from that commit; and should a gate's bench rerun of the third check (10 µs bodies inside one transaction, at least 5×; D38, D46) read under 5× again while the recorded baseline's check passes, it is accepted as noise at the limit and every reading is published (the readings so far 5.52× (5.03×) recorded, 5.24× and 4.96× rerun; D75) | ADR-032 H; ADR-022 G; ADR-028 J.4 |
| D111 | Release 0.4.0 accepted (the owner, 2026-11-17, answering two questions: "Accept, release now (Recommended)" and "ADR-031 and ADR-032 (Recommended)"): the release gate on main 423e4ce3 passed every step on the release machine and every step but one seed of stage 8's broad soak on the owner's Windows machine, `Level0OperandTest>>testAReturnIsResolvedFirst`, which slice WS-K19 read as the test's assumption (ADR-022 C.7, C.8), shared by 0.3.0; 0.4.0 is released as gated with that seed named a known limit and the test's fix merged after the release; ADR-031 and ADR-032 accepted as built; ADR-033 and ADR-034 stay Proposed, to be built later; tagged `v0.4.0` with both archives | ADR-031, ADR-032 "Verification at the release" |
| D73 | M9 started (the owner, 2026-11-07: "Please go on.", on the integrator's recommendation after 0.2.2's release): M9 Broader Level 0 (stage 8) is the next milestone, its design round first (ADR-028), which also places every follow-up recorded at M8's close (ADR-022, "Verification at M8's close") and in the levers' rounds (ADR-026, ADR-027) in a slice of M9 or defers it with its reason; two of them, the termination sweep reading the producer's child record inside the endpoint slab's lock against ADR-018 D.1's order (WS-K11's notes) and `ActorDiagnosticsTest` failing when it runs a second time in one image (WS-P2.3's notes), a fix slice in M9's first round; the performance questions (WS-L1.7's rows, fat LTO for the Windows build alone, the transaction rows both LTO forms slowed) left to a later round unless the design places them | this row; ADR-028 (to come) |
| D72 | ADR-027 accepted as built (the owner, 2026-11-07: "Accept and release"): the heap's access path for Windows alone kept with D62's switch, thin and fat LTO not, with the departures in its slices' notes and the amendments made at the merges; the release verified by the release gate over 1000 seeds on the release machine and, from a `git clone`, on the owner's Windows machine; 0.2.2 tagged `v0.2.2` with both archives, replacing 0.2.1's (D45); the round's worktrees and merged branches, and the work directories and transfer folders on the owner's machine, removed after the release. Fat LTO for the Windows build alone (on the owner's machine `interp`'s mean at 0.760 / 0.754 of the base's): "Record for later", an open question for a later round, nothing designed or measured now | ADR-027 "Verification at the release" |
| D71 | The holds' plan (the owner, 2026-11-06: "E5: 15 holds, ~9.8 h"), after `plan` put the sets with fat LTO's pairs at 24 holds on the owner's Windows machine and 6 on the release machine: on the owner's Windows machine A.1's guard commands at three rounds, the heap's own target rows over the thin group alone, D59's rows at three rounds and the data configurations at L0 alone — 15 holds, about 9.8 hours —; on the release machine the guard rows at three rounds — 5 holds, about 3.3 hours —; the levers' target rows at five rounds, the rules unchanged | ADR-027 "Owner decisions (D71, 2026-11-06)" |
| D70 | Fat LTO measured (the owner, 2026-11-06: "Measure fat beside thin"), on WS-P5.1's smoke data — fat LTO's `interp` mean at 0.752 / 0.747 of the base's on the owner's Windows machine against thin's 0.834 / 0.815, 0.946 / 0.945 against 0.987 / 0.952 on the release machine —: `lto = "fat"` a lever pair beside thin in both sets, the heap's form read with each; the better of the two kept by A.2's LTO row; build times recorded (D64); D69 item 5 replaced | ADR-027 "Owner decisions (D70, 2026-11-06)" |
| D69 | ADR-027's five questions (the owner, 2026-11-06: "All as recommended"): ManyTalk 0.2.2 at the round's end should a lever be kept — the baseline re-taken on the candidate, D.4's run if the profile changed, both release gates —, no release when none is kept (1); the owner's Windows machine needed again — WS-N4.1's tests and WS-P5.1's smoke as data, about ten holds in one window, with a release the gate and the archive —, the Linux machine not needed (2); D62's switch for Windows alone, off by default, macOS refusing the option, shipping alone on WS-N1.3's path should the heap's form not be kept (3); 2 % at both layouts for the heap's form (the reference suite or `interp`'s mean, the owner's Windows machine) and for thin LTO (on one machine it ships to), the commit charge within 10 %, the form measured on the release machine should the proof of its unchanged code fail (4); fat LTO named, its smoke as data (5) | ADR-027 "Owner decisions (D69, 2026-11-06)" |
| D68 | The next round (the owner, 2026-11-06: "Please also clean up the Mac. I assume Windows is no longer needed. Please state otherwise. Then continue with the follow-ups."): the follow-ups that ADR-026's verification at the release records — on the owner's Windows machine, D62's run-time switch `--zeroed-semispaces` and a form of the heap's access path for Windows alone, the release machine's heap code unchanged (D65, item 2; D66, item 2; WS-N3.1's branches hold both); thin LTO for the release build, read as D64 reads the release build: execution time decides, the build's time recorded (D64, item 3); the measuring kit's findings of WS-P4.3 and WS-P4.5 fixed or answered — its design (an ADR) first | ADR-026 "Verification at the release" |
| D67 | ADR-026 accepted as built (the owner, 2026-11-06: "Accept and release"): the release build in one codegen unit and Windows' timer thread kept, with the departures in its slices' notes and the amendments made at the merges; the release verified by the release gate over 1000 seeds on the release machine and, from a `git clone`, on the owner's Windows machine, and by ADR-024 D.4's run; 0.2.1 tagged `v0.2.1` with both archives, replacing 0.2.0's (D45); the round's worktrees and merged branches, and the work directories and transfer folders on the owner's machine, removed after the release | ADR-026 "Verification at the release" |
| D66 | 0.2.1 without D62's switch (the owner, 2026-11-06, on the integrator's correction to D65: the switch `--zeroed-semispaces` had been built on WS-N3.1's branch with the heap's path and went with it, where D65's question had said it would remain; "Release without it", of two options, the other the switch ported alone onto WS-N1.3's path with the baseline re-taken and both gates run again, about a day): 0.2.1 ships as its two gates test it; the switch goes to the later round with the Windows-only form of the heap's path; D65's records corrected | ADR-026 "Owner decisions (D66, 2026-11-06)" |
| D65 | The heap's access path not kept (the owner, 2026-11-05, on the integrator's three options after B.1 (d)'s rule (ii) read false on the release machine in five rounds: "I still confirm option 1 of P4.4"): neither B.1 path ships in 0.2.1 — (d)'s reference suite at 1.015 / 1.000 (σ 0.013) and empty transaction inside at 1.060 / 1.028 (σ 0.037) above 1 + σ, (c)'s 63 rows —; a Windows-only form a later round's question; D62's switch, built on the same branch, went with the path (D66) | WS-P4.4's verdicts; ADR-026 "Owner decisions (D65, 2026-11-05)" |
| D64 | Execution time over build time (the owner, 2026-11-05, on the integrator's preliminary readings, the codegen unit's whole build at 2.1 times the base's clean build on both machines: "Please note (on the intermediate sideline) that execution time alsways outrules build time. However, we may apply this only on finaly checks and release builds. Intermediate tests should actually have the inverse approach, at least if they are unlikely affected by the build mode."): for the release build and the final checks execution time decides — the codegen unit's build-time price recorded, not checked, and the whole build's form kept unless the crate alone gains as much —; intermediate tests the build mode is unlikely to affect build for build time (`scripts/check.sh` debug as today; the optimised development commands on a profile with Cargo's default codegen units, should a form be kept) | WS-P4.4 reads the codegen unit by it; the lever's merge writes the profiles; thin LTO (ADR-021 E.4 (c)) a later round's question; ADR-026 A.2 as amended ("Owner decisions (D64, 2026-11-05)") |
| D63 | The platform levers' budget (the owner, 2026-11-05, on the integrator's options after WS-P4.1's smoke runs, which put the lever sets at 37 holds in 22.2 hours on the owner's Windows machine and 12 in 7.8 hours on the release machine against ADR-026 C.4's about 13 and 5: "Lean guards"): on the owner's Windows machine each lever measured on its own target rows at five rounds and the guard rows once, at three rounds, in the combined candidate's session — about 20 holds in 13 hours, a guard row above its spread there measured again per kept lever before the candidate is kept —; on the release machine every lever with the guard rows at three rounds and its target rows at five, the interpreter's crate alone on its target rows — about 8 holds in 5.5 hours —, the candidate's session P4.5's baseline | WS-P4.2 (the release machine) and WS-P4.3 (the owner's Windows machine) measure by it; ADR-026 C.3 and C.4 as amended ("Owner decisions (D63, 2026-11-05)") |
| D62 | ADR-026's five questions (the owner, 2026-11-04: "as recommended, but then install a CLI switch for the Windows VM for enabling D61's zeroed semispaces."): as recommended — ManyTalk 0.2.1 at the round's end with the levers kept, the baseline on the candidate with its reshuffle beside every row, D39's checks re-taken there and both release gates (1 (a)); the owner's Windows machine for the round as asked, the N slices' tests and the kit's smoke runs as data and about thirteen holds counted as measurements, the Linux machine not needed (2); A.2's thresholds and prices as stated, D39's checks with their reshuffle reported, never checked (3); the timer's six `kernel32` functions added to D52's list (5 (a)); D61's fallback in the release build dropped — the heap's new access path ships for what it gains, its remainder against the zeroed semispaces recorded (4 (b)) — and in its place a run-time switch of `manytalk` that gives a process the zeroed semispaces on Windows, at their 4 GiB of commit (the owner's addition) | Slices WS-P4.1 and WS-N3.1 (with the switch) to N3.3 first, WS-A13.1 after P4.1's counts (ADR-026 F.3) |
| D61 | The next round's scope (the owner, 2026-11-04: "We should leave x86-64-v3 to specific builds and not release this as baseline. I agree to all other suggestions you made."): beside D60's two levers — the heap on Windows committed as the allocator advances, for the zeroed semispaces' speed (V4) without their 4 GiB of commit per process (zeroed semispaces for the `manytalk` binary alone if that does not reach V4's numbers; ADR-024 B.6), and the interpreter in one codegen unit (the whole build and the interpreter's crate alone measured) —, the round measures the segment heap on Windows (through the application manifest), a high-resolution timer for the runtime's own timed waits on Windows (against `timeBeginPeriod`, V3) and a larger or two-way method cache, and fixes the measuring kit's three findings (`--clock-peak` on multi-worker doits, the images rebuilt right before the floor, the holds' model without the repeats); `x86-64-v3` (V5) stays out of the released baseline, left to specific builds; ADR-025's question 3 decided (d): every baseline row with a reshuffle's range beside it, each change of the round measured over two code layouts | The next round (the platform levers): its design first, on the owner's word |
| D60 | The platform study closed and what it carries forward (the owner, 2026-11-04: "Thank you. We can close ADR-025 then. What should we carry forward for the next round? I suggest: zeroing out the pages on Windows and compiling the interpreter in one unit. We should leave the stack alignment out for the moment and revert on these optimizations when the JIT compiler arrives. What else do you suggest? You may also clean up all machines."): ADR-025 accepted as built with its amendment "placement" and the departures in its slices' notes; the next round carries forward the heap's zeroed semispaces on Windows (V4; its 4 GiB of commit per process for that round's design, ADR-024 B.6) and the interpreter compiled in one codegen unit (the whole build or the interpreter's crate, measured); the stack band (H.5) left out for now; these optimizations revisited when a JIT compiler arrives; the amendment's question 3 to that round's design, its default (a) until then | The next round's design (the integrator's further candidates put to the owner); the study's work directories on both x86 machines, the share's transfer folders and the slice worktrees removed |
| D59 | The placement follow-up's questions 5 and 6 (the owner, 2026-11-03: "Questions 5 and 6 approved (re-measure Linux main and exteded memory-handling comparison in Windows)."): set A measured once more on the owner's Linux machine at boost (two holds at EPP `performance`), and V4's pinned builds also over the rows V4 did not run (set A's one-worker image-level rows, the rollback of 10 001 undo entries) | Slices WS-P3.8 (two more holds on the Linux machine) and WS-P3.9 (six holds on the Windows machine); question 3 after the data |
| D58 | The platform study's follow-up on placement and the clock (the owner, 2026-11-03: "We still should check that."; and, of the Linux machine, "kernel.perf_event_paranoid = 2 done. As I am fine with continuing with EPP performance, I'll leave it as it is."): ADR-025's amendment "placement" (Proposed) measures code, data and stack placement and the cores' clock on the three machines; its questions 4 and 7 decided changed — the owner's Linux machine at EPP `performance` and `kernel.perf_event_paranoid` 2 for it, the owner restoring both after its last hold — and 3, 5 and 6 open, their defaults applying | Slice WS-P3.7, the placement kit, then the three machines' slices and the analysis's (WS-P3.8 to WS-P3.11); every Linux hold of the follow-up at a fixed clock, with `perf`'s counts |
| D57 | The Windows machine's background for the study (the owner, 2026-11-02: "ProBalance has been switched off and noteburner has terminated."): Process Lasso's ProBalance, which had lowered the priority class of `manytalk.exe` and of the benches throughout slice WS-P3.1's runs (multi-worker rows and a single-threaded probe alike), is off (`OocOn=false`), and the application that held about one logical processor has ended; the idle floor read 0.28 %, so D55's 1 % stands without `--quiet-limit`. Consequence: slice WS-P3.3's holds began (2026-11-02 18:57), each checking `OocOn` before it and counting ProBalance's entries after it; the Windows timings taken before ran with ProBalance on, which slice WS-P3.5 notes |
| D56 | Hyper-threads against real cores (the owner, 2026-11-02: "We should also consider some test to distinguish timings on hyper-threading vs. real cores."): an addition to ADR-025's kit — a section `smt` of `platform_costs` (the interpreter's send loop, an integer loop, a chase past an L3 slice and a streaming read, each alone on a core, twice on one core's two hardware threads and twice on two cores of one L3 slice; the SMT yield and the per-thread slowdown) and equal worker counts of 8, 16, 32 and 64 on real cores against hyper-threads in V1 and V2 —; S5 names SMT. Consequence: built by slice WS-P3.1 (ADR-025 "The owner's addition (D56)"); P3.2 and P3.3 run it on the two x86 machines, the Mac having no SMT |
| D55 | ADR-025's two questions (the owner, 2026-11-02: "Please consider either machine (Windows / Linux) as quite below 1% CPU. I am not sure about the system wide 1 ms timer on windows. We should consider standard installations. However, we may later still do A/B tests for Hyper-Visor influence and add specific notes on what can still be optimized on specific platforms. Maybe we'll have first hints out of this test."): standard installations — no configuration experiment in the round, O3 (a session-wide timer) dropped, O1 and O2 (the hypervisor's security off, a Defender exclusion) left to a later A/B test of the hypervisor's influence, V3 (our own process's timer request) kept —; quiet on the two x86 machines below 1 % in place of 5 %. Consequence: the kit's driver takes the threshold per machine; P3.5 reports the round's hints on the hypervisor's share and notes per platform what could still be optimized |
| D54 | A measuring round on three platforms (the owner, 2026-11-02: "Next, I would like to look into the performance differences between the Windows and the Mac build. For this purpose, I suggest to do a Linux build on similar hardware first to evaluate processor specific aspects and then turn back to Windows to evaluate OS specific aspects.", and, with a Linux machine of the Windows machine's processor, "I agree to a measuring only round and we'll decide on builds and what learnings to carry over to the next relase later on."): the study of ADR-025 — one measurement set on the release machine, the owner's Linux machine and the owner's Windows machine, Linux on the same processor the pivot between the processor's share and the system's; measuring only, nothing shipped; the owner's toolchain on the Linux machine, a timing inside the integrator's announced holds a measurement on both machines, reading anything there and every configuration change the owner's (13:33, 13:36). Consequence: ADR-025 (Proposed) and the stream WS-P3; the decision on builds and on the learnings for the next release after the round |
| D53 | The records of M8 bind: ADR-022 and ADR-023 are accepted as built, as D49 decided for M8's close, with the departures in their implementation notes and the amendments made at the merges, and ADR-024 as built, its "verified" (D52) met by a `git clone` and the release gate over 1000 seeds on the owner's x86_64 machine, its browser step passing when rerun alone after one console error, ADR-007's amendment (`mt-platform`) and ADR-021's (the archive, the quickstart and the gate on Windows) with it (the owner, 2026-11-02: "I consider D52 as 'verified' and accept ADR-022 to ADR-024 'as built'. You may clean up as you suggest."); M8's slice worktrees and their branches removed, and on the owner's machine the work directories and the share's transfer folders, once the tag's archives are built. Consequence: ManyTalk 0.2 tagged `v0.2.0`, its two archives and their `.sha256` attached to the release in the private repository; the rows for after 0.2.0 — WS-L1.7 (D51), the Windows workers over the processor groups, `run --eval`'s step budget, WS-K11's three rows, the test runner's re-run of `ActorDiagnosticsTest`, the browser check naming a failed resource's path — in ADR-022 "Verification at M8's close" |
| D52 | The Windows version's five questions (ADR-024, Proposed; the owner, 2026-11-01: "Do the small separate platform crate for Windows support. "verified" shall mean: git clone and full release gate. Otherwise, I follow your recommendations.", with access to their machine): Windows' foreign calls behind safe wrappers in a small crate of their own, `mt-platform`, which ADR-007's rule names beside `mt-core` and `mt-heap`; the archive unsigned; "verified" a `git clone` of the candidate and the full release gate over 1000 seeds on the owner's x86_64 machine, D.1's other items as recommended; the owner's own SSH access and a share of the machine mounted on the Mac in place of a dedicated key and `scp`; the baseline on Windows as information. Consequence: slices WS-N1.1 (the crate and the platform layer) and WS-N1.2 (the scripts and tools) start in round 3, WS-N1.3 (the heap's reservation) after N1.1, WS-N2.1 on the machine after the three; the owner installs Visual Studio's ARM64 build tools (ADR-024 "Owner decisions (D52, 2026-11-01)") |
| D51 | A hint to speculation, a better compiler, or the runtime (slice WS-C9.1's question for the owner, D48's question; the owner, 2026-11-01: "I follow your recommendations (1). Please plan changes as they best fit."): no hint pragma and no compiler analysis — ADR-022 A.5 stands, restricted Level 0 adding no syntax — and the runtime learns what a hint would say, by the review's rows for WS-L: the summary counting a push of `self` as a read of the receiver (3.0 % of the corpus's tests under the flag in the review's prototype), the predictor keeping its lessons until a method changes and sharing them among the workers (4.1 %), a constant-time ownership test. Consequence: the first is slice WS-L1.6 in round 3, before P2.3; the other two are slice WS-L1.7 of a 0.2.x release after the tag `v0.2.0` (ADR-022 "Owner decisions (D51, 2026-11-01)") |
| D50 | An actor an earlier workspace evaluation spawned (slice WS-E9.2's departure 1; the owner, 2026-10-31: "Regarding my decisions 1. and 2.: approved", the integrator's recommendation): ADR-017 E.2's rule stays — such an actor is closed by the evaluation that spawned it or by its own turns, and the processes tool lists it and says so. Consequence: no change; the documents describe it as built (ADR-022 "Owner decisions (D49, D50, 2026-10-31)") |
| D49 | The go/no-go of restricted Level 0 (ADR-022 G.5; the owner, 2026-10-31, the same answer): the flag is kept, off by default — all four criteria met on WS-P2.2's table: the 4-way kernel of 100 µs bodies 3.15–3.45× and the 8-way 5.10–5.53× on 15 workers, the idle cost −0.22 % and −0.65 %, the thrash workload 0.98–1.02×, the flag-off checks 10.19×, 9.10× and 5.81× —; ADR-022 and ADR-023 are accepted as built at M8's close, after the corpus review and the Windows version (D48) add their notes. Consequence: round 3 follows ADR-022 L.6's kept branch as amended by D47 and D48, and ends with the acceptance and the tag `v0.2.0` |
| D48 | Two more items for 0.2.0 (the owner, 2026-10-31, after round 2's report: "Please earmark still for version 0.2.0: 1. a code review of the corpus with regard to a Level 0 optimization and 2. a Windows version/port."): a review of the corpus with regard to restricted Level 0 — methods the static summary could admit and does not, candidates the guards drop or rewind again and again (the corpus's own tests run 10–12 % longer under the flag, ADR-022 G.3), the corpus side of WS-L's round-3 questions — with the changes that pay, measured under the flag; and a Windows version of `manytalk`, designed first in a record of its own (ADR-024: the targets and toolchain, the platform's few differences — the entropy source, the scripts and gates, the archive —, the machine that verifies it, the owner's questions) and built in round 3. The review's two targets and its question, and the port's platforms (the owner, the same day: "Please note two targets for the review: 1) make use of level0 features and 2) minimize penalties when running under level0 flag. Both targets should result in better code efficiency and should also answer the question of whether a "language mechanism" (of a pragma kind) providing hints to speculation and or a better compiler (doing some kind of data flow analysis) would help to optimize further. Regarding the windows port: I will provide access to a x86_64 machine. Just tell me when the time comes. For the time beeing, we do not provide binaries for Win11 ARM64, but should ensure as much as possible (without having tested) that the Windows version will also compile and run on ARM64."): the review makes the corpus use Level 0 where it gains and lowers what the flag costs where it does not, both measured as the code's efficiency, and answers with its findings whether hints to speculation (a pragma, standard syntax) or a compiler with data-flow analysis would gain more; the Windows version ships for x86_64, verified on a machine the owner provides when the port needs it, and is kept compiling — and, as far as can be ensured untested, running — for ARM64, with no ARM64 binaries. Consequence: 0.2.0's cut and tag wait for both, and P2.3's baseline on the candidate and the release gate over 1000 seeds run after them; the go/no-go on P2.2's table and ADR-022's acceptance stay round 3's and need neither |
| D47 | Weak references decided (ADR-023, Proposed): the owner's answers on 2026-10-30 to its eleven questions — nine as proposed (the two steps, W1 holding strongly; runtime layout 10 with W2.1's policy and ephemerons with W2.2; strong holds in shared storage and while an owner is inside a transaction or its region is lent; the weak symbol table with W2.3; WS-W1.1 opening round 2, W2.1 after A12.3, W2 gating only P2.3 and the release gate; the stream letter `WS-W`; four rows) and two otherwise: a weak structure refuses values at the store ("there is no use in having weak references to values in ManyTalk. We should refuse them and take a note for the compatibility package"; the compatibility plan's row 36), and the test runner relies on weak references ("the test runner should use weak references here so that actors will be collected once the weak feature is fully implemented"): W2.3 ends `manytalk test`'s close of idle actors, which stays until then. The release is 0.2.0 whether or not the Level 0 flag is kept, which changes D40's third answer and ends D45's case of a 0.1.1 (ADR-023 "Owner decisions (D47, 2026-10-30)"; ADR-022's notes). Consequence: round 2 launched with WS-W1.1 beside ADR-022's round-2 slices |
| D46 | D38's row after slices WS-A12.1 and WS-P2.1 (the owner, 2026-10-30, D40's question 4 answered as the integrator recommended: "proceed as you suggested"): the check stays at least 5× in the cold shape on the release machine — the warm shape reads the same 5.76× —, and the owner's 8× target for 10 µs bodies inside one transaction is closed for 0.2; A12.1's three changes to the establishment's shared structures (the relabel without the chunk table's lock, member starts off the acceptor's lines, parked wakes off its tenure) are recorded for after M8 (ADR-022 "Owner decisions", question 4). Consequence: no lever slice for the row in M8 |
| D45 | Supported versions: only the current series (the owner, 2026-10-29, at slice WS-H2.1's question): when 0.2.0 is cut, `SECURITY.md` names 0.2.x alone and 0.1.x leaves support; if M8 ends with 0.1.1, 0.1.x stays current. Consequence: WS-H2.2 writes the table at the cut (ADR-022 M as amended) |
| D44 | Weak references in M8 (the owner, 2026-10-29, after asking how weak references are handled — they existed only inside the runtime: the heap's weak format, the id table, two exception records): scheduled for M8, the round left to the integrator, possibly in two steps — the full corpus concept first with its contracts final, even where the runtime does not clear yet, then the runtime that makes every part weak —, and the corpus using the concept now wherever necessary or useful, so that it needs no major revision. Consequence: ADR-023 (a design round during round 1) designs them and proposes the slices; ADR-022 L.5 as amended |
| D43 | The processes tool's Workers column (the owner, 2026-10-29, after asking that "Processes of the scheduler" show the number of workers active for each process; the integrator's recommendations followed): for each process, the workers running it, its speculative attempts and the members of its structured operations, so that a workspace evaluation running a `parallelCollect:` over 15 workers shows 15; a line above the table with the busy workers of the total; a running process listed with its name and steps under the parallel executor. Consequence: slice WS-E9.2 builds it in round 2 with `diag.workers`, a small scheduler change and WS-L1.1's attempts (ADR-022 L.5 as amended); §31 allows physical workers in diagnostics |
| D42 | Durable tool sessions (the owner, 2026-10-29, after reporting that a long workspace evaluation leaves the tab's tools unresponsive, that a reload starts a new session and leaves the old one unreachable, and that the `web server` row's pid keeps changing): a session id kept in the tab's session storage reattaches a reload to its session, a new session only without a known id, a detached session living for a grace period and while an evaluation runs, a newer tab presenting the same id taking the session over and the older one saying so; two processes per session, one serving the socket and the tools, the other the evaluations and the inspector's objects; the workspace text and the browser's selection kept across a reload; during an evaluation the workspace stays unresponsive with a busy cursor, with no Cancel button there, and the evaluation is cancelled from the Processes tab as another connection is ended; the listener shown as one actor row (slice WS-E9.2). Consequence: slice WS-E9.0 in M8's round 1 (ADR-022 L.4 as amended), which amends ADR-008's "A reconnection is a new session" |
| D41 | The security contact named by the owner on 2026-10-29: `incident@hyper-go.com`, in `SECURITY.md`'s "Reporting a vulnerability", while the repository stays private past 0.1 — D37's question 7 had deferred the contact until the repository goes public; its timing stands. Consequence: `SECURITY.md`, `CONTRIBUTING.md`'s release steps and decision queue item 12 name it; ADR-021 G.7 and ADR-022 M.4 amended |
| D40 | The design of M8 binds as proposed: ADR-022's twelve questions decided by the owner on 2026-10-29 — the go/no-go rule as G.5 proposes it (the flag kept, off by default, when the 4-way kernel of 100 µs bodies reaches 2× and the 8-way 3× on 15 workers, the idle cost at most 2 % of the `Plain` loop, the thrash workload within 1.5×, the flag-off rows and the three checks holding on the release machine); `--reference --level0` as the deterministic test form, the flag-off reference executor the oracle; one release at M8's close through the extended gate, 0.2.0 if the flag is kept and 0.1.1 if not, the 0.1.x cuts with it and no 0.1.1 before; D38's row's check 5× cold on the release machine and the owner's 8× the target by the number, re-decided after slices A12.1 and P2.1; the hand-overs as tabled, all nine slices in M8; the stream letter `WS-L`; the leftover-turn check a report in the runner's summary; the defaults of questions 9 to 12 — runtime guards with a static candidacy summary, stack-only deferred references, borrowed storage out, no speculation inside transactions — accepted (owner's decisions 2026-10-29; ADR-022 "Owner decisions (D40, 2026-10-29)"). Consequence: Slice M8.0, then round 1 beginning with WS-L1.1 and WS-A12.1; the design worktree removed after the merge |
| D39 | The record of M7 binds: ADR-021 is accepted as built, with the departures in its implementation notes and the amendments made at the merges — the baseline re-checked on the release tree by what slices WS-K8 and WS-K9 could move (WS-P1.4; "No need to re-measure everything"), a clean installation on a second machine before the tag (WS-P1.5) and the A/B experiment on the workers' idle wait (WS-A11.6) among them —; ADR-014's amendment (D19) and ADR-006's transaction design are accepted as built; the release gate's three regression checks bind the release machine, the second machine's numbers published beside them; building a literal `under:` plan once goes to M8, with a warmer measurement of the checks; M7's 30 slice worktrees and slice P1.2's three prototype branches are removed, WS-A11.6's switches kept on the branch `a11.6-idle-switches` (acceptance review, accepted 2026-10-28). Consequence: ManyTalk 0.1 is tagged `v0.1.0`, its archive attached; M8 starts from the released base |
| D38 | The §34.4 target after slice WS-A11.2, which brought 10 µs bodies inside one transaction from 1.90× to 6.02× on 15 workers against D37's 8×: one more lever, then the number decides — slice WS-A11.4 takes each shared lock once per run of establishments instead of once per position; at least 8× meets the target, below it the measured value becomes 0.1's check for the row and the remaining levers go to M8 (the owner's decision, 2026-10-27: "One more lever, then by the number"; ADR-021 "Owner decision D38"). Consequence: Slice WS-A11.4, then the release gate's step 5 reads its number; the outcome (2026-10-27): 6.04×, the target not met — the row's check at least 5×, its levers to M8 |
| D37 | The M7 design (ADR-021, Proposed) decided on its sixteen questions: the textarea editor; an error-report viewer and no debugger; a §34.4 target for finer closed-child bodies — 10 µs bodies inside one transaction at least 8× on 15 workers (M4 parity), which brings ADR-020 Q.2's structural levers into 0.1 —; the form word inside the declaration string, `once` as the `WriteOnce` facility; the release profile by the rule; size L with the three least-loss cuts (`diag.workers` and `lifecycle.actors` to a 0.1.x, `inspect.elements` paging, the `--cancel` leg); the repository private past 0.1, the security contact when it goes public; `0.1.0`, "ManyTalk 0.1"; `--sources-dir` and `--open` built; the tag budget's horizon published, the reissue in M8; the owner adds `docs/history.md`; new versions of classes with subclasses refused; the Rust path for doits; the fixpoint only (ADR-009 phase 3 amended); an unsigned archive; a run-time class's forms allocated by the declaration path into region 0, its hand-written `initialize` under ADR-011 E.3; Appendix A's 42 homes accepted as tabled; the design worktree removed (owner's decisions 2026-10-23). Consequence: Slice M7.0, then round 1 beginning with C8.0 |
| D36 | The record of M6 binds: ADR-020 is accepted as built, with the departures in its implementation notes and the amendments made at the merges; WS-A10.2's two open departures stay as built — a sequential regrant's wait parking the materialised member, and I.5's count holding back a sub-borrow beneath the transaction's own grant, which makes such a nested plan retry — until a measurement or a row asks; F-34.3-194's broken reference ("§3.1 item 3") waits for the next revision of the Foundation; M6's 16 stream worktrees removed (acceptance review, accepted 2026-10-23). Consequence: M7 starts from a fixed closed-children base |
| D35 | The M6 design (ADR-020, Proposed) decided on its ten questions: whole-outer-attempt retry as the only recovery of an established outcome, members not yet established re-executed alone (ADR-006's open question 2); `Transaction atomicNested:`; two rounds, M6a's serial members (41 rows) before M6b's members run ahead (9 rows); `stateright` for the model check; between transactions over transaction-local grants, an older waiting transaction keeps younger ones from re-granting; no re-staging, F-34.3-194 tested unconditionally and its broken reference noted for a correction of the specification; no scaling target yet ("Measure first": the owner sets one after WS-F4.3 has measured); `leaseTemporaryFootprints` over the transaction's own leases only; an explicit return of a transaction-local lease completing at the member's establishment; and authority in the witness, in the owner's words: "A child's witness records each authority verdict on which its evaluation depends. At establishment, validate those verdicts against the authority that would apply at their corresponding evaluation points, starting from the child's actual entry state. A differing verdict invalidates the candidate." — and "recording a verdict need not make it an establishment-time revalidation obligation", so a verdict of external authority holds as recorded (owner's decisions, 2026-10-21); and, during round 1, F-34.3-084 and 105, which no authorized construction reaches, in the owner's words: "Please resume with F-34.3-084 and 105 unchanged, but conduct on the assertation that they must result in an error." — the rows unchanged, each test asserting its error before effect (2026-10-22, ADR-020 R.2); and, after WS-F4.3's measurements, M6's scaling target, the owner's choice "Ratify, levers to M7": G.5's 100 µs bodies inside one transaction at least 7× the inline loop on 15 workers (measured 7.95×), no target for finer bodies, Q.2's levers, WS-F4.3's bottlenecks and M4's quadratic footprint registration ("With M7's baseline") to M7's §34.4 baseline (2026-10-23, ADR-020 Q.2) |
| D34 | The record of M5 binds: ADR-019 is accepted as built, with the departures in its implementation notes and the amendments made at the merges; the commit clock stays one `GVC` ticked by writing commits (D.8's measurement); thin LTO is not adopted, and M7's §34.4 baseline first tries `#[inline]` on the heap accessors that shared reads cross crates for, measured against thin LTO; the reference executor leaves a blocking-service wake's flag for the next park, as parallel mode does (fix slice WS-K5); WS-D5's five open ambiguities go to M6 and M7 (acceptance review, accepted 2026-10-21) |
| D33 | Exceptions at the abort boundary: a `Warning` or `Notification` that no handler within a transaction accepts does not cross — its default action runs at the signal point within the transaction, which goes on —; a handler within the transaction forwards the exception it handles with `pass`, `outer` or `signal`, and a forwarded exception crosses, aborting the transaction and arriving outside as a non-resumable reconstruction; every other exception crosses as before; `pass` and `outer` of an exception handled outside the transaction stay refused inside it (Foundation §18.1 and §34.3 as revised after the owner proposed combining ADR-019's two options for its question 9, approved 2026-10-20; ADR-019 L.1; built in M5 by WS-T1.3; F-34.3-229 and F-34.3-230 at stage 5) |
| D32 | The M5 design (ADR-019, Proposed) decided as recommended on its questions 1 to 8: the twelve transaction-local-grant rows that need closed children re-staged to stage 6; `Transaction atomic:` as the receiver; one TM in both executors, the plan's M5a and M5b split by facility; a conflicting access to a transaction-local grant waits for it, with `pending_external` fairness, and one commit clock ticks at writing commits until a measurement decides; D19's rules for `once` bindings and `SharedCache`; one reserved `TransactionFailure` per abort boundary; striped orecs for every shared location but `SharedStorage` cells, subject to a measurement before the first slice, with an inline orec for `var` bindings as the fallback — the measurement (WS-T2.0, the same day) took the fallback; `afterCommit:` the only deferred effect, the `Transcript` through it. Question 9 was decided the same day through a revision of the Foundation (D33) (owner's decisions, 2026-10-20) |
| D25 | Shared regions of ordinary objects: `SharedRegion create` makes an empty shared region filled only by allocation under `allocateDuring:` — no conversion of existing objects —; every execution may read and write its objects' slots, each access a shared access, unless a borrow suspends it; slots hold only repeatedly shareable data and shared-region references, anything else `BoundaryViolation` before the store; compound updates atomic only in a transaction; lending through the owner-bound management capability; class-side shared objects become a use of it (Foundation §4.5, §4.9.2, §4.14.1, §4.14.5, §6.8.7, §6.9, §7.5 as revised, approved 2026-10-19; built in M5 with the shared-access protocol of transactions) |
| D31 | Collection cost under parallel execution: stop-the-world pauses grow with live heap and root set, not with workers, and collections with the aggregate allocation rate, so collection is a serial fraction that bounds speedup; runtime structures (ledger, grants and leases, endpoints, transaction logs and witnesses, speculative state) are roots whose contribution should follow live obligations; §34.4 measures collection apart (Foundation §29.1, §34.4 as revised, approved 2026-10-19). ManyTalk: the ledger traced its slabs up to their high-water mark — slice A15 makes it trace live records only (a live bitmap per slab); collection enters M7's §34.4 baseline; a parallel copying collector after M7 only if measured worthwhile (ADR-011 note) |
| D30 | Mailbox capacity and admission outcomes: a mailbox created without a capacity declaration is bounded by a published default (ManyTalk 1024, `--mailbox-capacity`) and admits by rejecting; unbounded and waiting must be declared; a send ends before acceptance as accepted, mailbox full, waiting, actor unavailable, resource failure or validation failure; runtime admission resources are never waited for; accepted messages count in admission accounting (Foundation §15.1, §15.10, §27.6.2, §27.6.10, Companion §3, §6 as revised, approved 2026-10-19; ADR-017 amendment, built as slice A14 and accepted as built on 2026-10-20; C-6-017 to C-6-019, X-27.6.10-08 at stage 3) |
| D29 | Instrumentation follows authority: the Foundation states ownership as the baseline's mechanism for confining transactional instrumentation (§3.4.1) — immutable storage untracked, owner-only storage (process, actor, cells, bindings, the attempt's allocations) rollback coverage only, shared storage full conflict detection with ordinary accesses in the isolation protocol; the class fixed per attempt and kept for lent storage in closed-child families; "should not" instrument owner-only storage beyond rollback; Level 0 excluded (Foundation §3.4.1, §17.2, §34.4 as revised, approved 2026-10-19; ADR-006's accepted rule, built by M5; R-3.4.1-01 at stage 5) |
| D28 | Live-cell policies are extensions: the minimum protocol requires snapshot capture of a mutable lexical cell only; live shared and borrowed bindings are extensions, rejected before acceptance where not provided — a lexical cell is not registrable storage, and an extension lending one must define its region and subdivision, the suspension of its activation's own accesses, its lifetime and its rollback; mutable state is lent as an object of registrable storage (Foundation §6.8.5, §6.8.10 as revised, approved 2026-10-19; ManyTalk provides neither extension, ADR-018 B.9 as built) |
| D27 | Boundary-capture warnings: the corpus declares its boundary operations with `<boundaryBlock:kind:>`; the compiler warns — never rejects, since whether `self` crosses depends on the receiver — about a block literal sent to one that captures a `var` cell no literal plan snapshots or `self` of an identity class, in `manytalk build`, `run --eval`, `lint` (a `check.sh` gate) and the web workspace; run-time capture failures name the capture and the fix; the corpus shows the idioms (bind the values first, ask an actor, lend to structured work); input transfer into independent futures deferred (after the owner's review of lexical `self` and futures, §6.8.4, 2026-10-19; ADR-013 amendment, built as slice A13 and accepted as built on 2026-10-20) |
| D26 | No parallel sequential fold: `parallelFold:initial:` leaves the baseline — a fold whose every step depends on its predecessor's result has no parallelism, so it is `inject:into:` in the invoking process, on which Level 0 may speculate; the fixed-tree and associative reductions stay (Foundation §12.2, §12.5, §12.7 as revised, approved 2026-10-19; ADR-018 amendment, built as slice A12 and accepted as built on 2026-10-19) |

## Milestones

| Milestone | Stage | Size | Status |
|---|---|---|---|
| [M0 Foundation](#m0-foundation) | — | S | done (2026-10-17) |
| [M1 Executable reference core](#m1-executable-reference-core) | 1 | XL | done (2026-10-17) |
| [M2 Scheduler and independent concurrency](#m2-scheduler-and-independent-concurrency) | 2 | L | done (2026-10-18) |
| [M3 Actors](#m3-actors) | 3 | M | done (2026-10-18) |
| [M4 Structured execution](#m4-structured-execution) | 4 | XL | done (2026-10-19) |
| [M5 Transactions](#m5-transactions) | 5 | L | done (2026-10-21) |
| [M6 Closed parallel transactions](#m6-closed-parallel-transactions) | 6 | L | done (2026-10-23) |
| [M7 First outcome](#m7-first-outcome-manytalk-01-for-macos) | — | L (D37) | done (2026-10-28) |
| [M8 Restricted Level 0](#m8-restricted-level-0-as-a-flagged-experiment) | 7 | L (ADR-022) | done (2026-11-02) |
| [M9 Broader Level 0](#m9-broader-level-0-as-a-flagged-experiment) | 8 | L (ADR-028) | done (2026-11-10) |
| M10 Extensions | 9 | — | after first outcome |

### M0 Foundation

Repository, `.gitignore` (D7), `spec/`, documentation set, Cargo workspace skeleton, conformance
matrix generator, ADR-001..008, check gates, four pre-M1 spikes (authority-barrier cost,
flat-loop re-entrancy, toy heap with copying GC and ID/hash invariants, `VersionedCell` cost).

Exit: workspace builds; `mt-syntax` parses the local Pharo 12 `.sources` file syntax-only with
zero false rejections; matrix generated; spike numbers recorded in the ADRs; documentation set
present.

Status: **done 2026-10-17.** All gates pass; `mt-syntax` parses all 138,076 Pharo 12 methods in
0.28 s; 249 matrix rows generated and staged; spike results recorded in ADR-001 (lazy side-table
IDs confirmed), ADR-002 (per-operation tag-set cache adopted), ADR-003 (native continuation
frames confirmed) and ADR-006 (ordinary shared writes must not tick the global clock). MIT
license installed. The security contact followed on 2026-10-29 (D41).

### M1 Executable reference core

Scope: §1–3, §4.1–4.4, §4.9–4.13, §5, §6.1–6.7, §6.8 manifests, §6.9 safe callables, §8.1–8.5,
§28.1–28.3, §29. Four parallel sub-milestones: M1a object memory (mt-core, mt-heap, mt-values);
M1b compiler and bootstrap (mt-syntax, mt-compiler, mt-bytecode, mt-boot); M1c interpreter with
one process and process-owned regions (mt-process, mt-interp, mt-authority minimum); M1d kernel
corpus (~70 classes) and web transcript/workspace over an in-image HTTP/WebSocket server.

Exit: `manytalk run --eval '3+4'`; save/restore round-trip preserving IDs, hashes and
descriptors; `manytalk verify` green; every stage-1 matrix row green (§34.3 value block,
§4.12–4.13 registration bullets, "ordinary mutation followed by exception", runtime value-evolution
bullets, non-concurrent safe-callable bullets); browser transcript shows evaluation output;
`docs/getting-started.md` and `docs/web-tools.md` created; every kernel class has a class comment.

Progress (2026-10-17): M1a slice 1 landed (`mt-core`, `mt-heap`, 39 tests); M1d kernel corpus
landed (12 packages, 102 classes, 984 methods, syntax-checked; `corpus/PRIMITIVES.md` is the
117-primitive contract for M1c; 8 of 28 stage-1 rows have planned tests); the web server and
the first two browser tools landed (`mt-net`, `corpus/Web-*`, `web/`); conformance tooling
landed. M1b slice 1 landed: the Tonel reader reads all packages, `mt-bytecode` defines the
33-opcode set with verifier and disassembler, `mt-compiler` compiles the whole corpus with 0
errors (and 89 262 Pharo methods with 0 panics). M1a slice 2 landed (`mt-values`, 30 tests).
M1b slice 2 landed: `manytalk build` lowers the corpus into a 1.08 MB image, `inspect` and
`verify` work with `mt-values` as the real completer (20 value classes declared, state persisted
and restored). M1c slice 1 landed: `mt-authority`, `mt-process` and `mt-interp`. **First light
2026-10-17**: `manytalk run --eval '3 + 4'` prints `7` against the kernel image — the host glue
(values adapters, `Compiler evaluate:` through a runtime lowering of doits into the live heap,
transcript, network) is in place and integers, big integers, floats, fractions, strings,
collections, closures and unhandled-error reporting work. Every M1 exit criterion is met (see the close below).
M1c slice 2 landed: 127 of 130 primitives; from the kernel image the ownership suite passes 6/6,
safe callables 9/9 and the numeric-agreement value test runs after the corpus coercion fix.
M1d increment 2 landed: Conformance-Execution, -Ownership, -ValueEvolution and -SafeCallables
(27 tests, 18 more rows), binding blocks in use in the kernel, `basicResize:` and
`registeredFootprints` added (119 primitives); 26 of 28 stage-1 rows have planned tests, the two
left are the programming-model examples E-33.6-07 and E-33.6-10. M1b slice 3 landed: `manytalk
build` boots the image (`Smalltalk bootstrap` in the shared boot process, `BOOTED` flag),
`Transcript show:` works from the CLI, value classes can be declared at run time, escape schemas
are lowered into the class objects, and `manytalk test --coverage` runs the whole corpus suite
from the image (111 tests, 109 passing before the corpus fixes that follow). **Stage-1 gate passed
2026-10-17**: `Examples-ProgrammingModel` carries E-33.6-07 and E-33.6-10 (narratives in
`docs/programming-model/`), `ValueEvolutionTest` compares `equalityKeyNames`, 113 corpus tests
pass from the booted image and `tools/conformance_results.py build/results.json --stage 1`
reports all 28 stage-1 rows passing. **M1 closed 2026-10-17**: `manytalk serve` starts the in-image
web server (one cooperative server process, token-gated page, `fileRead` behind `--assets-dir`;
ADR-008 implementation notes), `docs/web-tools.md` and `SECURITY.md` describe the served protocol,
and the browser transcript first light is verified in headless Chrome with
`tools/browser_check.py` (which caught the transcript component not rendering). 118 corpus tests
pass from the image; every exit criterion above holds. **View-only system browser landed
2026-10-17** (pulled forward from M7 at the owner's request; ADR-008 implementation notes):
main menu with the Browser first, `code.*` read operations over logical reflection, bytecode
version 2 so that method protocols live in the image; M7 keeps the editing half (method saves
through §28.3, class-header classification §28.6.1), the inspector and the debugger. Corpus
suite: 127 tests.

### M2 Scheduler and independent concurrency

Scope: §5.3, §6.8 boundary invocation, §7, §8 incl. §8.11, §9, §4.14, §4.17–4.20, §27.1–27.5,
§27.6 ledger skeleton, Companion §1 and §5. N workers with stealing, migration, helping,
quiescence handshake, `--reference` deterministic scheduler with checkpoints, grant table and
access barrier, `SharedStorage` as versioned cells, boundary validation, capture plans, futures
and tasks with the §8.11.2 handle table, `awaitOutcome`, transfer results and endpoints,
trusted failure encoder, process inspector.

Progress (2026-10-17): started with a design round — ADR-011 fixes the cross-stream interfaces
(reference executor and wait protocol, facility layouts and primitives, shared storage as
versioned cells, endpoints, failure publication, ledger skeleton, the Checkpoint hook), the
`spikes/multi-worker-heap` spike measures the quiescence handshake, per-worker TLABs, stop-the-world
collection across workers and work stealing on 16 cores, and the stage-2 conformance plan
(`docs/conformance.md`, `conformance/stage2-plan.toml`) assigns the 59 rows their test form and
package. Implementation streams follow the ADR: reference executor (WS-A), facilities (WS-F),
corpus (WS-C), conformance (WS-D), processes tool (WS-E), parallel executor (WS-A2). Slice 0 of
ADR-011 I landed the same day: the id newtypes, `InjectionPoint`/`FaultOperation` and the C.2
layouts in `mt-core` (runtime layout version 2, 50 well-known classes), `WaitReason`/`wait_edge`
in `mt-process`, the fault hook in `mt-ledger`, `ScheduleProgress::arrive` and the
`FaultGovernor` adapter in `mt-conformance`, the corpus skeletons `Kernel-Concurrency`,
`Kernel-Shared`, `Kernel-Transfer` with `Exception cause`, and the ADR amendments; the spike's
numbers are in ADR-011's Evidence. Slice 1 (round 1 of ADR-011 I) landed the same day in two
streams and a merge: WS-A's reference executor (`mt-sched` `Scheduler` with seeds, bands,
arrive-and-hold checkpoints, scripts with roles, deadlock reports, the virtual clock), the wait
protocol, the admission ledger with allocation-free settlement under a debug allocator guard,
`childCreate`/`Future`/`Task`, the harness (`Checkpoint`, `ScheduleScript`,
`RuntimeFaultInjection`, `TestCase >> runSchedule:during:`) and the seed-aware results schema;
WS-F's boundary engine, shared storage as versioned cells with boundary-validated region-0
writes, the capture engine, `TransferUnit define:`/`unseal`, `boundaryAssessmentFor:mode:` and
the trusted failure encoder with `Conformance-Transfer`, `-Closures`, `-Schemas`; the merge wires
the facilities into the primitive registry and the capture and boundary engines into
`childCreate` and settlement. Suite 379 tests, 375 passing (4 forward-written for `awaitOutcome`
and the child's reflection protocol); stage-1 gate 28 of 28; 44 rows passing. Round 2 of the
facilities (WS-F2, the same day) landed the ledger-dependent primitives of C.4 —
`awaitOutcome`/`Outcome`, `exception`, `Task cancellation`/`CancellationCapability`,
`TransferReceiver` endpoints with escrow publication, claim, abandonment and managed discard,
failure publication through the encoder with typed and descriptive delivery, resumable
settlement at the escrow checkpoints — and the corpus protocol of H landed with WS-C:
`SharedQueue`, `SharedDictionary`, `Generator`, `TestRunner isolated`, `TransferResult build:`
(R-33.5-01), `Context >> tempNames` (F-34.3-041) and examples 5, 9, 11, 21, 22. Suite 449 tests,
all passing; stage-1 gate 28 of 28; 54 rows passing. Round 2 of conformance (WS-D) and its merge
(the same day): every stage-2 row has its test in the planned form — 42 SUnit, 11 scripted
interleavings with one method per order, 3 Rust rows through the `cargo test` adapter
(`MT_RESULTS`), 3 fault-injection rows asserted in the `--features fault-injection` build and
skipped without it (`TestCase >> skip:`, results status `skipped`) — and all 59 are green in
reference mode under seeds 1, 7 and 1..20; the merge added the `regionCreate` hook and
`#regionCreateBeforeAcceptance`, read-only `RegionDescriptor`s and the application-class hook of
`childCreate`. The stage-2 gate is `conformance_results.py build/results.json
build/results-fi.json build/rust.json --stage 2 --require-mode reference` (87 of 87 rows). Suite
497 tests, 490 passing, 7 skipped without the feature. WS-E landed one task per connection
(`ConnectionTask`, `HttpRequestHandler`; the acceptor spawns and prunes), the `transcriptTake`
fan-out over per-connection `SharedQueue`s and `<mt-processes>` over `diag.processes` and
`lifecycle.self`, with the two-tab browser check green (the second tab answered in 14 ms while
the first evaluated for 3.3 s); suite 505 tests, 498 passing. ADR-012 landed the same evening
(WS-B3): temporaries are immutable by default, the corpus is converted and 67 redundant capture
plans are gone; suite 507 tests, 500 passing. ADR-013 landed next (WS-C4): every capture plan is one
`under:` argument, and `manytalk lint --fix` rewrote the 39 keyword-per-facet call sites; suite
516 tests, 509 passing. ADR-014 landed the same evening (WS-B4): class-side state and global
bindings are sealed after the boot phase and every rebinding is code modification; suite 526
tests, 519 passing. The parallel
executor (WS-A2) merged with all of this on 2026-10-18 (ADR-011, merge notes): 533 tests, 526
passing, 7 skipped under each executor; the 1000-seed soak is clean and the one-command stage-2
gate over both executors passes all 87 rows. M2's exit work (WS-A3, 2026-10-18; ADR-011,
"Implementation notes (M2 exit)") added batch stealing, spawning into polling idle workers,
per-pool injection queues and an idle protocol with one wake per push; a sharded slot table,
ledger and checkpoint log, and no shared lock on the allocation fast path (Chase–Lev deques are
not needed: the queue locks take about 1 % of the samples); `Task priority:` with a band-change
protocol under both executors; `Task execute:on:` with a secondary pool (`--secondary-pool N`);
and parallel-safe symbol interning (one lock for the interpreter and the live compiler) and
run-time value-class definition (published as a code modification). Suite 545 tests, 538
passing, 7 skipped under each executor; the 1000-seed soak of 182 tests and the one-command
gate pass. **M2 closed 2026-10-18** on the owner's decisions (ADR-011, "Owner decisions at M2's
close"): the futures criterion is met as restated below and cheaper futures move to M4; the
secondary pool keeps workers of its own; a task's priority range stays all three bands; the
processes tool shows each process's pool; `Task execute:on:under:` keeps its keyword order.

Parallel executor measurements (WS-A2, 2026-10-17; ADR-011 Evidence has the details):
the parallel executor (slice 2) passes the whole suite with the reference counts (504 tests,
497 passing, 7 skipped, 76 s on 15 workers) and the 1000-seed soak of every stage-1/2 test
(168 tests, 168 000 runs, 524 s); the full stage-2 gate is `conformance_results.py ...
--stage 2 --require-mode reference,parallel --require-soak 1000` (`docs/conformance.md`). The
16-core futures demo (§34.4, medians of three runs, load average about 2) shows three regimes:

- 1 ms futures scale to 7.0× on 8 workers and 10.7× on 15;
- 100 µs futures reach 7.2× on 15 workers;
- 10 µs futures peak at 2.4× on 4 workers and lose on 8 or more, because one producer and
  one-task steals from its deque saturate.

The overhead of one independent future (creation, settlement, `value`) is 3.2 µs. Batch
stealing and bulk spawn are needed before short futures scale.

M2 exit measurements (WS-A3, 2026-10-18; ADR-011 Evidence, "M2 exit measurements"), the same
program and machine, before and after:

- 1 ms futures: 11.1× → 12.0× on 15 workers; 100 µs futures: 5.9× → 10.3×.
- 10 µs futures from one producer: 0.26× → 2.0× on 15 workers; they peak at 4 workers as
  before (2.1× → 2.4×) but no longer collapse beyond. The producer creates, awaits and sums
  every future, about 5 µs of its own time each on 15 workers, so it keeps about two other
  workers busy whatever their number; 1 µs futures stay at 0.3×.
- 10 µs futures created by 20 producers: 1.6× → 6.1×; 1 µs futures by 20 producers: 0.21× →
  1.1×. The executor scales once creation is parallel.
- The exit criterion "futures scale on 16 cores" therefore holds for bodies of 100 µs and more
  and for 10 µs bodies created in parallel. It does not hold for 10 µs bodies created by one
  producer, which that producer bounds, nor for 1 µs bodies, which a future's own overhead of
  about 3.9 µs bounds — neither is the scheduler. The owner accepted this as M2's exit
  (2026-10-18); making a future cheaper moves to M4.

Exit: every stage-2 matrix row green — the §34.3 groups for futures, transfers, closures, safe
callables, outcome observation, endpoints and handles, plus the escape-schema bullets that do not
involve transactions; Companion §6 termination and shareability bullets; injection rows 1–2; 100%
in reference mode, then a 1000-seed parallel soak; futures scale on 16 cores (met as restated
at the close: bodies of 100 µs and more, and 10 µs bodies created in parallel).

### M3 Actors

Scope: §13–15, §15.9, §31.1, Companion §3, §34.1 restricted stage first. Actor domain and
regions, FIFO acceptance linearization, fresh turn process per turn, non-reentrant exclusion
across waits enforced by the scheduler, requests, lifecycle, bounded mailboxes, wait-chain
diagnostics, actor inspector.
System services become actors (ADR-014): `Transcript` (buffer and subscribers; the host device stays its output, and since WS-E4 its subscribers replace `transcriptTake`) and `SystemChangeNotifier` (immutable change records to subscribed actors and queues); an idle actor is quiescent and can be saved in the image.
Assigned to M3 at the ADR acceptance review (2026-10-18): a clean stop of the web server from the
terminal (ADR-008) and `SharedDictionary`'s single-writer discipline (ADR-011).
Alongside M3, one slice implements ADR-016 §2–3: reference-free values (FORMAT bit 14, admitted
by the boundary engine and exported as `#completedValue` without a walk) and declarative export
projections (`#exportProjection`, the field kind `#projection`, the kernel collections' built-in
projections, `ProjectedDescription`), tested under both executors. ADR-016's describers wait for
M5a's enforced effect classes and are built only on request.
*Done 2026-10-18 (WS-V, runtime layout version 3; ADR-016 implementation notes):* completion
writes the mark in O(slots) at no measurable cost, and the boundary engine, the shared-cell write
and the encoder admit a marked value in O(1) — a 61-level value's shared-cell write is 7× faster
and a 1000-level value now crosses at all; `#exportProjection` is validated completely when a
class is established (boot or `ValueClass … exportProjection:`), eleven kernel collections and
streams have built-in projections, and `#projection`/`#described` fields cross as
`ProjectedDescription` values with `#truncated`, `#cycle`, `#unreadable`, `#noProjection` and
`#inherited` marks. `ReferenceFreeValueTest` and `ExportProjectionTest` (19 tests) joined the
soak selection.

Progress (2026-10-18): started with a design round. ADR-017 (Proposed) fixes the actor runtime
interfaces: an actor is a ledger record with a home region in `Domain::Actor`, a shareable
`ActorReference` and an owner-bound `ActorControl`; every accepted message is a child record whose
turn process materialises only when the turn starts, so exclusion is structural (a queued
message has no process to help or inline); acceptance follows §15.2 under the actor's lock, inside
a world stop when the message carries transfer envelopes; mailboxes declare a capacity and
rejecting (`MailboxFull`) or waiting admission with a FIFO hand-off; requests answer a `Task`
(withdrawal before turn start, cooperative cancellation after); lifecycle `Accepting` →
`Closing` → `Terminated` in the seven steps of §15.7; `RuntimeDiagnostics actors` and
`waitChains` present known edges and cycles (§31.1); idle actors are saved in the image (runtime
layout version 3). Round 1: WS-A4 (the actor core, slices A4.0–A4.7) beside WS-V (ADR-016 §2–3);
round 2: WS-D3 (stage-3 conformance, example 6) and WS-E4 (`Transcript`,
`SystemChangeNotifier` and the web listener as actors, the clean stop, the actor inspector);
round 3: the soak and the stage-3 gate (`--stage 3 --require-mode reference,parallel
--require-soak 1000`).

WS-A4 progress (ADR-017, "Implementation notes (WS-A4)"): A4.0 vocabulary — layout version 3,
the actor table, turn authority, the `Kernel-Actors` skeleton with its primitives registered;
A4.1 spawn, one-way sends, requests and turns with exclusion and reporting (F-34.3-007,
F-34.3-115 and the exclusion leg of F-34.3-113 green in `ActorTest`); A4.2 request withdrawal
and cooperative cancellation (F-34.3-114, F-34.3-116 without its transfer leg); A4.3 bounded
mailboxes, waiting admission with its hand-off, closing and termination (C-6-007 to C-6-009
without transfers). Round 2 may branch from A4.3. A4.4 transfer envelopes accepted inside a
world stop and transfer replies (the transfer legs of C-6-007 to C-6-009, F-34.3-116's retained
alias). A4.5 `RuntimeDiagnostics actors` and `waitChains` with cycles, and actor terms in the
deadlock report (F-34.3-117's first version). A4.6 idle actors in the image: the build's drain
to quiescence, persisted roots 1 and 2, the restore by region tag, the save refusals, `manytalk
inspect`. A4.7 ADR-015's H5 hand-over with its visibility test, the actor tests under both
executors and `MANYTALK_GC_STRESS`, a 200-seed soak of the stage-2 selection with `ActorTest`
(the stage-2 gate 87 of 87), and the fixes of an independent review (ADR-017 notes: a stale
handle across the envelope stop, a stale Symbol in closing, a denied init turn, argument Arrays
read without the barrier in five primitives, bindings inside the acceptance, the senders' index
under the actor's lock, the reference's state cache dropped).

WS-D3 progress (round 2, branched from A4.5; ADR-017, "Implementation notes (WS-D3)"): the ten
stage-3 rows have their tests in `corpus/Conformance-Actors` (21 tests; the interleavings
scripted over `#actorSendBeforeAcceptance`, `#actorAccepted`, `#actorTurnStarted`,
`#actorTurnEnded` and `#actorClosing`, one method per order) and example 6 in
`Examples-ProgrammingModel` (E-33.6-06, three tests, narrative
`docs/programming-model/06-actor-wait-cycle.md`); all pass under both executors, over 300
reference seeds and in a 200-seed parallel soak. `conformance/stage3-plan.toml` and
`tools/stage_plan.py --stage 3` keep the plan in step with the matrix; `docs/conformance.md`
states the stage-3 gate and the extended soak selection. Under `MANYTALK_GC_STRESS` with
`--parallel` the tests found one A4.4 defect — a request carrying a transfer envelope, accepted
while another worker collects, leaves a stale reply handle in the ledger — reported to WS-A4 with
its evidence and fix (ADR-017, WS-D3 notes). The 1000-seed gate run is round 3's.

WS-K1 (fix stream, 2026-10-18; ADR-002, the note on primitives in its ADR-017 amendment): an
audit of the trusted accessors found more primitives than A4.7's five that read or wrote
application storage without the barrier, so a retained alias into a unit sent to an actor
reached the unit through them. The primitives are value completion, the `StringBuilder`
appends, `Exception >> signal`, `Error >> defaultAction`, the host primitives (`netWrite`,
`fileRead`, `valueClassDeclare`) and the schedule-script and checkpoint names. All of them now
refuse with `OwnershipError` before any effect, which is part of §34.1 isolation through
retained aliases and native interfaces. `PrimitiveBarrierTest` joined the stage-3 soak
selection.

WS-E4 progress (ADR-017, "Implementation notes (WS-E4)"; ADR-008 and ADR-014 M3 notes, 2026-10-18):
the `Transcript` service (`TranscriptService`: a bounded buffer, subscribers that are actors or
`SharedQueue`s, the device) spawned at boot and saved idle, `Transcript show:` a one-way message,
`flush` a request, the CLI draining it in `run`, after every test and after a clean stop, and the
default reporter of actor failures; the `SystemChangeNotifier` with immutable `SystemChange`
records from `addSelector:withMethod:`, `removeSelector:`, `Smalltalk at:put:` and `ValueClass
named:…`; the web listener as an actor (one serving slice per turn, a continuation message to
itself) with the clean stop — a `stop` line or the end of a watched standard input (terminal,
pipe or socket; never `/dev/null`) and the `server.stop` operation, exit 0; the actor inspector
(`diag.actors`, `diag.waitChains`, the Actors section of the processes tool with cycles
highlighted, `tools/browser_check.py --actor-cycle`); `transcriptTake` retired; `SharedDictionary`'s
single writer documented beside the actor-owned dictionary as the multi-writer pattern. 665 tests: 656 passed, 9 skipped.

Status: **done 2026-10-18.** Every stage-1 to stage-3 row (98) passes under both executors, and
the stage-3 gate (`--stage 3 --require-mode reference,parallel --require-soak 1000`) passed on
main after the merges of WS-A4, WS-D3, WS-K1 and WS-E4: the whole suite is 665 tests, 656
passing and 9 skipped, under each executor; the soak selection of 297 tests passed 1000 parallel
seeds in 51 minutes (1.25 GB peak; actor records live for the session, ADR-017 open question 4);
the fault-injection build's 65 tests passed 1000 seeds; `cargo test -p manytalk --test serve`
(7), the browser checks (single tab, two tabs, an actor cycle highlighted in the Actors section)
and the seed-7 scheduler trace are unchanged or green (`docs/conformance.md`, "At M3's close").
ADR-017 was accepted as built on 2026-10-18 (D17); its open questions and the streams' questions
are answered in the record ("Open questions", "Verification at M3's close").

Exit: "actor waits with active-turn exclusion" and the six "Actors" bullets; §34.1 isolation;
Companion §6 mailbox bullets.

### M4 Structured execution

Scope: §4.15–4.16 ordinary grants, §4.21–4.23 allocation leases and temporary footprints, §8.6,
§8.9–8.10, §10–12, §27.6 full ledger, Companion §2 (ordinary) and §4. Compound acceptance,
suspended authority through aliases, allocation-free mandatory return, task scopes, parallel
collections incl. `parallelCollectTransfer:`, reductions, bounded aggregates, fault-injection
governor, required corpus patterns, region/lease inspector.
Every structured operation takes its capture and authority plan with one `under:` keyword (`scope fork: aBlock under: aPlan`, `items parallelCollect: aBlock under: aPlan`; ADR-013).
Cheaper futures, moved from M2's exit (2026-10-18; ADR-011, "Owner decisions at M2's close"):
children created in bulk inside `parallelCollect:` and `parallelDo:`, and a cheaper `childCreate`
— its capture and boundary work (caching boundary verdicts, ADR-011), the per-child ledger
reservation, the authority tables' lock — so that bodies of about 10 µs scale with the worker
count.
First slice (D17; ADR-017 open question 4): freeing actor records — a terminated actor's record
slot is reused, references check a generation number, and `RuntimeDiagnostics actors` lists live
actors — so the soak stays linear in its seeds and needs no `--ledger-actors`, and a long-running
server keeps no terminated actor. M4's design round also adds an `#actorClosed` checkpoint after
the closing transition and considers per-turn roles for scripts (ADR-017, WS-D3); the next runtime
layout bump removes the unused `actor_reference::STATE` slot.

Slice 0 progress (WS-A5, 2026-10-18; ADR-017 "Amendment (M4 slice 0, D17)"): done. A terminated
actor's record is reclaimed when its last hold goes — every accepted message holds it until its
record has settled and its turn's process is gone — and its slot is reused under the next
generation: `ActorId` is a slot and a generation, carried whole by references, controls,
`Domain::Actor` and turn contexts, so a reclaimed actor's reference answers `#terminated`, keeps
its name and identity and refuses every send, and the actor that reuses the slot gains nothing of
the old regions. `--ledger-actors` bounds the actors that exist at once; `RuntimeDiagnostics
actors` lists them and `actorCounts` counts the reclaimed ones (`diag.actors` and the processes
tool show both). Runtime layout version 4: `ActorReference` lost its `STATE` slot, images carry
the idle accepting actors at their ids and the table's slot marks, and terminated actors no longer
travel. `manytalk test` closes the actors a test leaves idle, so the stage-3 soak runs at the
default capacity and in linear time: the actor suites took 11.9 s for 100 parallel seeds and 35.9 s
for 300 (22.9 s and 136.1 s before), and the 200-seed soak peaked at 183 MB instead of 321 MB; the
stage-3 gate passes at `--require-soak 200` (98 rows). 670 SUnit tests (661 passing, 9 skipped)
under each executor.

Progress (2026-10-18): started with a design round. ADR-018 (Proposed) fixes the runtime
interfaces: borrow and allocation requests as values (`BorrowRequest exclusive:`, `readOnly:`,
`exclusiveEach:`, `sequential:`; `AllocationRequest into:named:`, `fromLease:named:`) passed in
the one `under:` plan; a grant table in the authority tables beside lease records in the ledger,
accepted with the child under the tables' lock and the issuer's cache flush (a world stop only for
shared storage) and returned allocation-free without one; per-access range grants and
store validation for writes under a lease; fresh subdivisions per allocation lease, consolidated
by the lease's end, with bounded redelegation, a tree-wide quota and temporary footprints;
`TaskScope` with forks, joins that accept the owner's cancellation without abandoning settlement,
a scope boundary for body failures and scoped result handles; parallel collections, transfer
collections and the three reductions as compact operations whose invocations materialise lazily,
started by scheduler drivers; one aggregate with the K = 16 retention rule and §8.9's arbitration
for all of them; an owner that ends fatally settles its structured children first, and
exhaustion under a lease is a catchable `ResourceExhausted`; `Process` objects runtime-protected,
regions created lazily and retired with their process or reclaimed actor (WS-A5's finding); the
`#actorClosed` checkpoint and occurrence-qualified roles; a region and lease inspector; the
stage-4 gate. The record was revised the same day after an independent review (primitive fills
under a lease validated, results judged by lease ancestry, the build order); the review re-staged
F-34.3-142 to stage 8 and R-4.22.11-01 to stage 6, so stage 4 has 75 rows. A second review made
the 32-bit tag space the stated long-run limit of an image (its exhaustion a `ResourceExhausted`;
reissuing retired tags is an owner's question, by default in M7), kept 48-bit pids by moving the
minimal failure record's origin out of its packed form, and validated results written into fresh
result collections for their destination. Slice M4.0 (the
vocabulary, runtime layout version 5, the shared boundary signatures and table storage, 48-bit
pids) follows WS-A5; round 1: WS-A6 (grants and borrows), WS-A8 (allocation leases, from A6.2),
WS-F3 (scopes, collections, reductions), WS-A7 (cheaper children and drivers), WS-D4 (the harness
and the row skeletons); round 2: plans in structured operations, the exit measurement, the rows
green, WS-C5 (examples, kernel adoption, lint) and WS-E5 (the inspector); round 3: the soak and
the stage-4 gate (`--stage 4 --require-mode reference,parallel --require-soak 1000`). The record
proposes moving the in-image compiler's adoption of `parallelCollect:` to M7, where that compiler
appears.

WS-K2 (fix stream, 2026-10-18; ADR-017 "Fix notes (WS-K2, M4)"): the stage-3 soak still grew
quadratically with its seeds (76 s for 40, 540 s for 200), because
`TranscriptServiceTest >> testContentsKeepsTheRecentOutput` searched the `Transcript` service's
buffer — the session's output, up to 16384 characters — with a `String >> at:` and `size` that
copied and decoded the whole string at every call and an `indexOfSubstring:` that copied at every
position. Both primitives read in place now (the byte itself before any non-ASCII character),
the search compares in place and the test's marker is fresh at every run: 5.1 s, 20.6 s and
112.7 s for 10, 40 and 200 seeds. `OrderedCollection` no longer doubles a queue's Array without
bound, which made the service's buffer grow with every piece a long-running `manytalk serve`
wrote; JSON of long strings in the web tools is no longer quadratic; a pre-existing race in
`ActorMailboxTest` (C-6-009, one parallel seed in 1600) is closed. 676 SUnit tests (667 passing,
9 skipped) under each executor, in 12.5 s instead of 88 s.

Slice M4.0 progress (integrator, 2026-10-18; ADR-018 "Implementation notes (M4.0)"): done. The
shared vocabulary of the streams is in place — 48-bit pids (`mt_core::Pid`), `LeaseIdx` and
`ScopeIdx`, runtime layout version 5 (the well-known classes 60–73, the structured layouts, an
`ORIGIN` slot beside every outcome slot that can hold a packed minimal failure, whose packed form
is 24 bits), the fault operations of structured execution, `WaitReason::Scope`, sticky
cancellation words and the structured frames; the ledger's lease and scope record types with the
inline aggregate and the capacities `--ledger-leases` and `--ledger-aggregates`; the authority
tables held by id in maps with retired tags, kind and validity bits and the tag budget;
`Recipient::Owner`, `validate_result` and `validate_structured` with interim verdicts; the
fallible allocation path with its `home_tag` hook and lease branch and the `return_all` stub that
settlement already calls; the 19 primitive rows of ADR-018 J failing into their bodies; the
`Kernel-Structured` package and the new `Kernel-Ownership` classes as skeletons; `STAGES[4]` with
an empty stage-4 plan. Nothing structured runs yet. Collector stress over the fault-injection
build found a stale reference in `Future >> awaitOutcome` that predates the slice; it is fixed.
676 SUnit tests (667 passing, 9 skipped) under each executor, the seed-7 scheduler trace
unchanged, and the stage-3 gate at `--require-soak 100` (98 rows). Round 1 (WS-A6, WS-A8 from
A6.2, WS-F3, WS-A7, WS-D4) starts from here.

WS-A6 progress (grants and borrows; ADR-018 "Implementation notes (WS-A6)"): slice A6.1 done
(2026-10-18) — the ledger's lease slab with indices pre-assigned at reservation, holder chains,
the lease tree and allocation-free returns; the grant table and the barrier's slow path with
subtree grants (owners suspended, holders admitted, sub-leases suspending their lender, writes
under a lease validated and never cached); the acceptance and return API WS-F3 consumes, and
`Interpreter::return_all` filled. Rust tests and an executor test over the kernel image (also
under collector stress) cover it; no corpus operation grants before WS-F3's round 2. Slice A6.2
done (2026-10-18): range grants decided per object and slot and confirmed by identity,
range-aware resolution in every primitive that resolves before a bulk access, the structural
refusals of C.8 (`BorrowConflict` for resizes, completion, registration, unregistration and
transfer-unit definition of lent storage), and the borrow and plan coverage of `validate_result`
and `validate_structured`; WS-A8 starts from this slice. Slice A6.3 done (2026-10-18):
shared-storage borrows — the manager's `#sharedStorage` footprint and the owner's `#region`
footprint, grants over shared cells accepted inside a world stop and returned without one, the
shared primitives refusing what a grant suspends — and `BorrowTest`. Slice A6.4 done
(2026-10-18): plans resolved for their operation and validated whole (disjoint plans), sequential
lending through one reused record, delegation end to end, `BorrowLease` handles with the explicit
return's masked wait, the grants inspection and the lease diagnostics, and plans holding equal
requests equal. Slice A6.5 done (2026-10-18): H3 under the parallel executor (eight holders in a
pool of four workers, also under collector stress), borrowed bindings `InvalidCapture` (B.9),
requests as one-element plans, and the ADR-002 and ADR-015 notes; WS-A6's round 1 is complete,
its acceptance and return API waiting for WS-F3's structured operations.

WS-A8 progress (allocation leases; ADR-018 "Implementation notes (WS-A8)"): slice A8.1 done
(2026-10-18) — allocation leases as fresh subdivisions with their grants and records, accepted
with a plan's borrows all or none (`install_plan`), the slow path's fresh arm (the holder alone,
its writes validated for the destination), selection by `allocateDuring:`, the objects the
runtime creates kept in the home region under any selection, and the fill audit of C.3
(`shallowCopy` and the array copies validated, a refused fill signalled as `BoundaryViolation`).
Rust tests and an executor test over the kernel image (also under collector stress) cover it;
`AllocationLeaseTest` the request values. Slice A8.2 done (2026-10-18): redelegation bounded by
the source's depth and holder, consolidation into the issuing lease and, at the outermost return,
into the region, `validate_result` admitting a descendant's nodes for the builder, and the
explicit return of an allocation lease, waiting for its descendants with cancellation masked.
Slice A8.3 done (2026-10-18): a quota per lease tree charged at every allocation under any of its
leases, and exhaustion under a lease — quota or heap — signalled as `ResourceExhausted` in the
allocating process, with a reserved instance for the heap's refusal. Slice A8.4 done
(2026-10-18): temporary footprints over ranges and named slots of a lease's fresh storage,
established all or none, lent by the builder through the borrow plans, released while unused and
invalidated with their lease; row 5's probe with its Rust companion. WS-A8's round 1 is complete;
its acceptance API waits for WS-F3.6's plans in structured operations. Round 2, slice A8.5
(2026-10-18): a borrow of a dead temporary descriptor is `InvalidFootprint` for every issuer,
checked before the issuer's authority, so F-34.3-137's test runs (866 tests, 839 passing and 27
skipped under each executor, every one passing in the fault-injection build).

WS-D4 progress (round 1, 2026-10-18; ADR-018 "Implementation notes (WS-D4)"):
`TestCase >> assert:equals:` builds its failure description only when it fails (ADR-017 WS-K2
owner question 2), and printing large operands had been most of the suite's time: the suite runs
in 1.6 s instead of 12.6 s under each executor. Schedule scripts bind occurrences
(`ScheduleScript >> checkpoint:for:occurrence:`, ADR-018 I): the *n*-th arrival of a role at a
checkpoint — of any process with a `nil` role — while the role's other arrivals pass, so a script
can hold one turn of an actor or one callback of a collection. `close` arrives at the new
runtime-internal checkpoint `#actorClosed` right after the closing transition, and C-6-009's
script releases its woken sender there (D17). `conformance/stage4-plan.toml` plans the 75 stage-4
rows (`stage_plan.py --stage 4 --check` passes) and the conformance packages hold the tests of
their 62 rows — `Conformance-Borrowing`, `Conformance-Allocation` and `Conformance-Structured`
(new), `Conformance-Exhaustion` and `Conformance-Closures` — and F-34.3-146's and F-34.3-033's M4
legs: 84 tests written as the specification demands, each skipping with the slices it waits for
until round 2 removes the skip. The rows are `planned`; the 13 examples and patterns are WS-C5's.
767 SUnit tests (674 passing, 93 skipped) under each executor.

WS-A7 slice A7.1 progress (2026-10-18; ADR-018 "Implementation notes (WS-A7, slice A7.1)"): done.
Every `Process` object is runtime-protected, and a child's region is created at its first
allocation from the tag credit its admission secured, so a child that only computes never touches
the authority tables' write lock and leaves no region behind. Run-time creation is counted
against the tag budget (`ResourceExhausted` before any effect; an actor's home tag is reserved
with its record). The regions of forgotten processes and reclaimed actors retire in batches
without changing a verdict or a descriptor's answer, so a long run keeps only its live regions.
ADR-011's futures demo, re-measured (ADR-018 Evidence), keeps its per-future overhead (4.0 µs on
one worker) and its scaling, and ends every run with the session's nine regions instead of one
more per future; the stage-3 soak selection over 100 seeds holds about 4000 live regions — units
left sealed and managed discards, which G.3 keeps — where e26a62b held 144 709. Slice A7.2
(drivers) builds on WS-F3's collections (F3.3).

WS-A7 slice A7.2 progress (2026-10-18; ADR-018 "Implementation notes (WS-A7, slice A7.2)"): done.
A collection's or reduction's invocations are started by drivers, scheduler entries in the bands
that are not processes: as many as the pool has workers, each claiming up to 16 ready positions a
step (one under the reference executor, so a seed decides the interleaving) and materialising
them at once on its worker, where thieves may take them; the owner's join helps them. A spinning
or parked invocation cannot keep a later one from starting. G.5's exit measurement and the levers
of G.4 are slice A7.3's (round 2).

WS-A7 slice A7.3 progress (2026-10-18; ADR-018 "Implementation notes (WS-A7, slice A7.3)" and
Evidence "G.5, the exit measurement"): done. G.5's criterion is met on the M4 Max at a load of
1.6–3.8: 10 µs callbacks of `(1 to: 100000) parallelCollect:` reach 10.3× on 15 workers (2.9×
before) and an invocation costs 0.54 µs on one parallel worker (1.96 µs before); `parallelDo:`
10.3× and 0.89 µs, a read-only plan 9.9× and 0.99 µs (its admission was quadratic before). Each
worker caches the operations it serves, successes settle without the scope slab's lock, a settled
invocation's native process is re-armed, a driver runs what it claims on its own worker, the
admission enumerates an `Interval` itself, and the scheduler's per-invocation shared state is kept
per worker. The owner re-measures on a quiet machine in round 3.

WS-A7 slice A7.4 progress (2026-10-18; ADR-018 G.3 as amended, "Implementation notes (WS-A7, slice
A7.4)"): done. The units a gone owner left sealed and every managed discard retire too, each tag
keeping its region's kind and whether it was sealed, so no verdict or descriptor answer changes;
a soak keeps only escrowed units and its live programs' regions. The whole suite over 100
parallel seeds ends with 5 live regions instead of 8 010, and 300 rounds of transfers left
sealed, discarded and claimed keep at most 429 (453 on 15 workers) where they reached 19 774.

WS-F3 progress (round 1, 2026-10-18; ADR-018 "Implementation notes (WS-F3)"). F3.1–F3.2, task
scopes: done. `TaskScope run:`, `fork:`, `forkAll:`, `join`, `state`, `ScopedResult >> value` and
`outcome` run over the ledger's scope records: forks poll their scope's cancellation word, joins
accept the owner's cancellation without abandoning the wait, the aggregate keeps 16 failures by
position, every delivery follows §8.9, the exit protocol of §10.8 turns a body's `Error` into a
`ScopeFailure` below the scope's boundary, rows 1, 2 and 7 of §27.6.10 hold, and a process that
ends fatally settles its structured children first (D.6). Children inherit the admissible dynamic
bindings (E.9, independent children too) and admissions secure tag credits (D.2). `TaskScopeTest`
(28 tests) passes in both executors, over 1000 parallel seeds and under collector stress. Plans
with requests wait for WS-F3.6.
F3.3, parallel collections: done. `parallelCollect:` and `parallelDo:` admit every position at
once and materialise each invocation as a process of its own when it is claimed — the interface
WS-A7's drivers take over (`Ledger::claim_positions`, `Interpreter::materialise_invocation`) —,
deliver the results in input order, a `CollectionFailure` by position or cancellation without a
partial result, and treat an invocation that cannot start as an operation-level failure
(`ParallelCollectionTest`, 18 tests).
F3.4, reductions: done. `parallelFold:initial:`, `parallelReduceFixed:initial:` and
`parallelReduce:initial:` (over the fixed tree) start each combining node when its operands are
there, judge intermediates for the node that consumes them, and leave the dependents of a failed or
cancelled node unrun (`ReductionTest`, 9 tests). The fold was withdrawn in slice A12 (D26).
F3.5, transfer collections: done. `parallelCollectTransfer:` hands every unit to the invoker
in one world stop once every callback succeeded, and otherwise — row 4 of §27.6.10 included —
discards every escrowed unit before the outcome is delivered (five more `ParallelCollectionTest`
tests). WS-F3's round 1 is complete: 60 new SUnit tests (54 passing, 6 needing the
fault-injection build, where all 60 pass); 736 tests (721 passing, 15 skipped) under each
executor. Round 2 (WS-F3.6) brings plans with requests, `ChildAuthority`'s leases, sequential
lending and structured work in turns. After the round WS-F3 answered WS-D4's questions —
failure positions are 1-based, a scope's exit is a cancellation point, a request held at a
transfer collection's handoff is accepted by the join — and 25 of WS-D4's skeleton tests run
(827 tests, 749 passing and 78 skipped). With WS-A6 merged, `ledgerCounts` counts the live scope
records, three more skeleton tests run (C-6-013, C-6-014, X-27.6.10-04) and reductions and transfer
collections start on WS-A7's drivers; the suite counts 839 tests (761 passing, 78 skipped).

WS-E5 progress (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-E5)", ADR-008 notes "M4,
the region and lease inspector"): done, its lease leg waiting for WS-F3.6. The web tools gain the
region and lease inspector: a **Regions** item in the main menu with `<mt-regions>`, over
`lifecycle.regions` — the regions the session's evaluations created and kept, with their
registrations and the ordinary grants lent from them, as their owner inspects them (§4.16.7) —
and `diag.grants` — every live lease, task scope, collection and reduction of the image with
holders, owners and the ledger's counts, labelled diagnostics, bounded, read generically so
WS-A8's allocation leases appear without a change. `tools/browser_check.py --regions` checks the
lifecycle part, the generic rendering and, from a second tab, the scope a tab's evaluation holds
open; its lease leg (a lent subregion seen with its holder, then returned) runs once WS-F3.6 is
merged. 844 tests (766 passing, 78 skipped) under each executor.

WS-F3 progress (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-F3, round 2)"). F3.6,
plans of structured operations: done. `fork:under:`, `forkAll:under:` and the parallel collections
and reductions take borrow and allocation requests, accepted with the children or the admission
all or none and handed to each child's `ChildAuthority` as lease handles; a read-only footprint
lent to a whole collection is one grant of the operation, so wide collections borrow; sequential
lending grants each invocation in input order; shared storage borrowed through a plan suspends
every other writer; a sealed destination is `RegionSealed`; under a selected lease a collection's
results are judged for the destination (F.4) and the plans are made in the home region, so a
builder redelegates as §4.22.11 shows; turns run structured work (H). 55 of WS-D4's skeletons run
(one waits for an owner decision), with `StructuredPlanTest` and `StructuredTurnTest` (14 tests).
The soak's growth came from reconstructed exceptions held for the session (now a weak record) and
from regions G.3 never retires (an owner question); scope records stay bounded. 866 tests (838
passing, 28 skipped) under each executor.

WS-K3 (fix stream, 2026-10-18; ADR-011 "Fix notes (WS-K3, M4)"): `SystemClock sleepMillis:` under
`manytalk serve` lasted until the server stopped — found by WS-E5. The reference executor ended a
sleep on its virtual clock, which advances only while no service operation is pending, and a
served image always has one, the listener's accept. Under `manytalk run` a sleep returned at
once. The clock is now the command's: `manytalk test` and the boot phase keep the virtual clock,
a test device whose sleeps replay with the seed; `run` and `serve` sleep on the monotonic clock,
as the parallel executor always has, and the reference executor's idle wait ends at the earliest
deadline. `manytalk test`'s output is unchanged byte for byte (the seed-7 checkpoint trace
included); 852 tests (774 passing, 78 skipped) under each executor.

WS-D4 progress (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-D4, round 2)"): WS-F3's
five changes of the skeletons are reviewed and kept; every skeleton but F-34.3-137's (WS-A8's
A8.5) passes over 1000 reference and 300 parallel seeds, in the fault-injection build over 300 of
each, and under `MANYTALK_GC_STRESS` — after closing one race of a test (F-34.3-022's second
order cancelled the owner before it joined at reference seed 265). X-27.6.10-05's Rust companion
is linked (`companions` in the stage-4 plan). The stage-4 gate over 100 seeds passes 159 of 173
rows, the 14 left being WS-C5's 13 examples and patterns and F-34.3-137; its soak gate passes,
and the matrix records the 61 rows `passing`. 866 tests (838 passing, 28 skipped) under each
executor.

WS-C5 progress (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-C5)"): the 13 example and
pattern rows have their tests — `Example01…` to `Example29…` in `Examples-ProgrammingModel`
(examples 1–3, 8, 12–14, 23, 27–29 of §33.6, with `TreeBuilder` for R-4.22.12.5-01 and §4.23.9's
required example for R-4.23.9-01) and their narratives in `docs/programming-model/`, linked by
`conformance_sync` (missing → planned); every one passes over 100 reference and 100 parallel
seeds, example 29 in the fault-injection build. Kernel adoption: `Array >> asReadOnlyCopy`,
`SequenceableCollection >> parallelSort:`, `TestRunner isolated` over task scopes (a `Task` owns
each test's scope, so a cancelled test is recorded and the run goes on) with `TestCase >> runCase`
reporting a failure or skip inside a scope as such, and `DynamicBinding`'s comment on inheritable
bindings. `manytalk lint` reports and rewrites the specification's M4 plan selectors. Plans are
composed under a selected lease (made in the process's own region, read-only facets; a container
the program allocates under the lease is still refused, now saying to assemble the plan outside
the lease selection — the integrator's `under:` reading was unsound, the refusal being at the
container's store). `docs/getting-started.md` gains a structured-concurrency section. 892 tests
(864 passing, 28 skipped) under each executor, every one passing in the fault-injection build.

Round 3 (integrator, 2026-10-18 and 19; ADR-018 "Implementation notes (integrator, round 3)" and
"(integrator, M4 close)"): WS-C5 and WS-A7's round 2 merged; an empty parallel operation checks
what its plan declares (§11.2). The 1000-seed gate run on a machine loaded by two concurrent
reproductions failed one test outside the matrix, and the reproductions found four more problems,
all fixed: `manytalk test` cancels what a test that did not settle leaves running, the safepoint
handshake's waits yield after spinning (ADR-011 amended), a second retirement batch may run beside
one whose worker was descheduled (G.3 amended), and a mailbox test raced its own message.
`RuntimeTablesTest >> testDefinitionsAndInterningInterleave`'s failure (3 of 1000 seeds on the
loaded machine) is unexplained; it passed every seed of the closing soak.

Status: **done 2026-10-19.** Every stage-1 to stage-4 row (173) passes under both executors, and
the stage-4 gate (`--stage 4 --require-mode reference,parallel --require-soak 1000`) passed on
main 49d9a9a: the whole suite is 897 tests, 869 passing and 28 skipped, under each executor, all
897 passing in the fault-injection build; the soak selection of 500 tests passed 1000 parallel
seeds in 818 s (233 MB peak); the fault-injection build's 78 tests passed 1000 seeds in 47 s; the
Rust rows and companions passed with `MT_SOAK_SEEDS=1000`. G.5's exit measurement on a quiet
machine: 10 µs callbacks of one `parallelCollect:` reach 10.2× on 15 workers (`parallelDo:`
10.3×), with 0.60 µs (0.67 µs) of overhead per invocation on one worker. The browser checks — one
tab, two tabs (the second answering in 22 ms while the first evaluated for 3.4 s), an actor
cycle, the region and lease inspector — pass, and the seed-7 scheduler trace is unchanged
(`docs/conformance.md`, "At M4's close"). ADR-018 was accepted as built on 2026-10-19 (D18); its
open questions and the streams' questions are answered in the record ("Open questions",
"Verification at M4's close"). After the close, the specification's editorial revision of
2026-10-19 added eleven required tests to §34.3 (F-34.3-189 to F-34.3-199, no other identifier
moved): the four of stages 1–4 have tests that pass under both executors over 1000 seeds, so the
stage-4 gate passes with all 177 rows of stages 1 to 4; the others wait for stages 5, 6, 7 and 9.

Follow-up slice A9 (integrator, 2026-10-19; D20, ADR-018 amendment A9, accepted as built): after the
owner's review of the ownership facilities, the Foundation and Companion revision of 2026-10-19
makes a structured child allocate under a default allocation lease in its invoker's selected
domain, which the invoker reaches once the child settles; private allocation becomes the request
`AllocationRequest private`; redelegation loses its depth bound, and a lease may be
`nondelegable`. Built without a ledger record or a grant (a `Default` subdivision created at the
child's first allocation, counted on its region and on an explicit parent lease), with the
execution objects in the default domain and checks at use for another process's blocks and
contexts; runtime layout version 6. Rows: F-34.3-202 to F-34.3-209 and E-33.6-30 new at stage 4,
R-4.22.11-02 at stage 6; nine stage-4 rows and R-4.22.11-01 withdrawn; examples 13, 27 and 28 and
the local-fallback pattern removed, example 30 added. 903 tests (875 passing, 28 skipped) under
each executor; the stage-4 gate passes with all 179 rows of stages 1 to 4 over the 1000-seed soak.
G.5 is unchanged for compute-only callbacks (seven interleaved runs: 0.64 µs per invocation on one
worker, 10.4× on 15 workers); callbacks that allocate pay for the tables' lock — 163 ms against
146 ms before the revision on 15 workers, after two contention fixes — which M7's §34.4 baseline
takes up with the creation of fresh subdivisions outside the global write lock.

Follow-up slice A10 (integrator, 2026-10-19; D21, ADR-018 amendment of E.7, accepted as built):
after the owner's question about observing a scoped result before `join`, the Foundation
revision of the same day makes a fork's result readable once that fork has settled; before,
`value` and `outcome` wait for the fork as a future's observer waits, a cancellation point that
leaves the scope open, and `state` and `isSettled` tell without waiting. F-34.3-210 to
F-34.3-212 are new at stage 4; F-34.3-193's and F-34.3-166's tests expect the wait. 906 tests
(878 passing, 28 skipped) under each executor; the stage-4 gate passes with all 182 rows of
stages 1 to 4 over the 1000-seed soak.

Follow-up slice A11 (integrator, 2026-10-19; D22, ADR-011 amendment, accepted as built): after the
owner's review of cancellation contagion through `value` and `join`, the Foundation revision of
the same day makes observing a cancelled independent producer signal `ProducerCancelled`, an
ordinary failure of the observer, instead of cancelling it; structured joins and
cancellation-only settlement keep outcome-mediated cancellation. F-34.3-213 and F-34.3-214 are
new at stage 2; the cancellation-only tests of stage 4 cancel the invoker itself. 909 tests (881
passing, 28 skipped) under each executor; the stage-4 gate passes with all 184 rows of stages 1
to 4 over the 1000-seed soak.

Follow-up slice A12 (integrator, 2026-10-19; D26, ADR-018 amendment, accepted as built): after the
owner's review of `parallelFold:`, the Foundation revision of the same day withdraws the
sequential fold from §12 — its invocations ran one at a time, each in a logical process of its
own, so it cost a child per element and gained nothing over `inject:into:`, which Level 0 is to
speculate on instead. `parallelFold:initial:` and its `under:` form, the reduction structure
`#fold` and the ledger's fold topology are removed; the fold's tests that were about reductions
in general use the fixed tree. No row changed. 907 tests (879 passing, 28 skipped) under each
executor; the stage-4 gate passes with all 184 rows of stages 1 to 4 over the 1000-seed soak.

Follow-up slice A13 (integrator, 2026-10-19; D27, ADR-013 amendment, accepted as built): after the
owner's review of lexical `self` and futures — `[ self compute ] future` fails for nearly every
receiver —, the compiler warns about a block literal sent to a boundary operation (declared in the
corpus with `<boundaryBlock:kind:>`) that captures a `var` cell without a snapshot or a
process-owned `self`, in `manytalk build`, `run --eval`, `lint` (now a `check.sh` gate) and the web
workspace; the run-time refusals name the capture and the fix; `ExampleWorkOverAReceiver` shows
the idioms. No row changed. 912 tests (884 passing, 28 skipped) under each executor.

Follow-up slice A14 (integrator, 2026-10-19; D30, ADR-017 amendment, accepted as built): after the
owner's review of mailbox admission, an actor spawned without a capacity declaration has the
published default capacity, 1024, and rejects beyond it; `#unbounded` is declared; runtime
admission exhaustion at a send is `ResourceExhausted`, never a wait. C-6-017 to C-6-019 and
X-27.6.10-08 are new at stage 3. 915 tests (885 passing, 30 skipped) under each executor; the
stage-4 gate passes with all 188 rows of stages 1 to 4 over the 1000-seed soak.

Follow-up slice A15 (integrator, 2026-10-20; D31, ADR-011 note): the admission ledger's slabs keep a
live bitmap, so sweeps, snapshots and the collector's root trace touch only live records: after a
burst of 65 536 children with three live, the root trace takes 0.42 µs instead of 34.5 µs, a full
slab unchanged. No row changed; 915 tests (885 passing, 30 skipped) under each executor.

Follow-up slice A16 (integrator, 2026-10-20, after a review of A15): the slab walks step over set
bits only (one step per live record; scattered survivors of a burst are walked in 1.5 µs instead
of 40 µs, a full slab as before), and the endpoint records count their recipients so that a
settling process that receives no endpoint skips the abandonment sweep — a transfer collection of
16 384 members runs in 0.19 s instead of 0.49 s (A15) and 0.39 s (before A15). The roots that still
follow a peak are recorded in ADR-011's note for M7's collection baseline. No row changed.

Exit: every stage-4 matrix row green — §34.3 borrow/lease, delegated-allocation,
recursive-delegation, structured-outcome and transfer-collection bullets; §27.6.10 rows 4, 5 and 7;
Companion §6 structured-admission bullets; §33.6 examples 1–3, 8, 12–14, 23, 27–29;
`parallelCollect:` scales on 16 cores, down to bodies of about 10 µs (the granularity that M2's
futures created by one process did not reach).

### M5 Transactions

Scope: §3.3–3.4, §4.11.5–4.11.6, §4.16.5–4.16.7, §4.21.10, §8.7, §16.1–16.6, §17–19, §28.3, §30. One
TM in both executors (D32), so M5a and M5b split by facility rather than by TM: M5a attempts,
rollback coverage, TL2 over `SharedStorage` cells, the effect gate, failure export and D23; M5b the
striped orecs (globals and class-side state fully transactional), shared regions, §4.16.6's
coordination mechanism and the measurements. M5's design round decides what the ADR acceptance
review left to it (2026-10-18): ADR-006's transaction design and its four open questions (the
§4.16.6 conflict default, whole-outer-attempt retry, transactional `var` class variables, the commit
clock), the reserved failure pool (ADR-011), and the region-0 orecs and handler interception of
ADR-006's hooks 1 and 3, and (D19) how the first store of a `once` binding and the fills of a
`SharedCache` behave inside a transaction. M5 also builds the waiting shared-storage access and
`AccessSuspended` (D23; F-34.3-215 to F-34.3-218) with the same wait queue on a grant that §4.16.6's
transparent suspension needs, and shared regions of ordinary objects (D25; F-34.3-224 to
F-34.3-228), whose every slot is a versioned shared location like a `SharedStorage` cell.

Exit: every stage-5 matrix row green — §17.2 example; §34.3 transactional-state group and F-34.3-090
of the transaction-local-grant group (the rest of that group and the "Required illustrative outcome"
are stage 6's since the owner's decision of 2026-10-20); the remaining escape-schema bullets;
§18.1's warning and notification rows (F-34.3-229, F-34.3-230); §27.6.10 row 3; §33.6 examples
16–19; strong-isolation stress, SC litmus and opacity tests; reference and production agree.

Progress (2026-10-20): started with a design round. ADR-019 (Proposed, revised the same day after an
independent review; the owner decided its questions 1 to 8 the same day as recommended — D32 — and
question 9 through a revision of the Foundation's §18.1 — D33 —) proposes the runtime interfaces:
`Transaction atomic:` (the receiver a corpus choice, confirmed by the owner), flattened nesting, an
attempt record in the process with an entry checkpoint that is no stack copy, a boundary frame that
commits on normal exit and on every valid transfer out, retries internally without `ensure:` blocks
and aborts through tentative in-scope unwinding; mode-specialised dispatch (`Plain` and `InAttempt`,
the switch at an attempt's entry and end), so ordinary execution carries no attempt test, with an
undo log for owner-only storage and TL2 for shared storage, per-attempt chunks attached to whichever
worker runs the attempt; one TM in both executors, with a lazy clock sampled before each
revalidation, a lock-free read-only commit, older-wins commits and orecs from a striped table for
region-0 objects, class-side `var` slots and shared regions of ordinary objects, with an inline orec
in `var` bindings (region 0 fully transactional), as the stripe measurement before the first slice
decided — a striped read costs 1.24–1.26 ns against a 1 ns budget and 2.5 ns per thread with 16
readers against 2 ns, so `var` bindings take the fallback; one effect gate per primitive with
`afterCommit:` as the only deferred effect (the `Transcript`); `AccessSuspended`, `awaitAt:` with a
FIFO queue that passes the turn on every exit, and §4.16.6's wait on transaction-local grants;
failure export through the abort boundary — every exception unhandled inside crossing it but a
`Warning` or `Notification`, which stays inside unless a handler there forwards it (D33) — with
references validated against the discarded chunks, `TransactionFailure`, `TransactionBoundaryError`
and a reserved failure per boundary. The owner re-staged the twelve transaction-local-grant rows
that need closed children (F-34.3-080 to F-34.3-089, F-34.3-091, R-34.3-01) to stage 6, keeping 37
rows at stage 5, to which the revision of §18.1 added two (F-34.3-229, F-34.3-230); M5 still builds
the coordination mechanism they exercise and tests it in the Rust harness. The stripe measurement
(WS-T2.0) is done; slice M5.0 follows (the vocabulary, runtime layout version 7 with the bindings'
orec); round 1 (M5a): WS-T1 (attempts over owner-only state; TL2 inside attempts, paired with
WS-T2.1's TL2 over cells; the effect gate with the boundary's interception and `afterCommit:`; the
trusted-accessor audit), WS-X1.1 (failure export), WS-A9.1–A9.2 (`AccessSuspended`, `awaitAt:`) and
WS-D5 (the harness and the row skeletons); round 2 (M5b): region 0 under stripes and the
commit-clock and §34.4 measurements (WS-T2.2–T2.3), §4.16.6's mechanism and shared regions
(WS-A9.3–A9.4), projections in the attempt's view (WS-X1.2), WS-C6 (examples and kernel adoption)
and WS-E6 (the provisional-attempts view); round 3: the soak and the stage-5 gate (`--stage 5
--require-mode reference,parallel --require-soak 1000`).

Slice M5.0 progress (integrator, 2026-10-20; ADR-019 "Implementation notes (M5.0)"): done. The
shared vocabulary of the streams is in place — the attempt ids with a session counter from 1,
runtime layout version 7 (every global binding's inline `OREC`, `Unlocked(0)`; the
`transaction_failure` and `shared_region` layouts; the well-known classes `TransactionFailure`,
`AccessSuspended` and `SharedRegion`), the fault operations `AttemptEntry`, `FailureReconstruct`
and `SharedRegionCreate`; `AllocRequest::outside_attempt`; the access modes with `Plain`, the
barrier generic over them and `sharedAt`/`sharedAtPut` routed through them; the `tm` types, the
session's striped orec table (`--orec-stripes`, default 2¹⁸), `AccessFault::Suspended`,
`Resolution::Shared`, `cache_sh` and `Recipient::AbortBoundary`; the attempt record, the
boundary and access-wait frames, `WaitReason::Access`; `Step::ModeSwitch` absorbed by the run
loop; every primitive's transaction class with H.2's 28 exceptions and an empty `fun_in_attempt`
slot; `TxHooks`, the `transactions` stubs, `retry_attempt`'s signature, `mt-tx`'s registration
table and `install`; `Kernel-Transactions`, `AccessSuspended`, `SharedRegion` and the waiting
forms of `SharedReference` as skeletons whose primitives fail into their bodies; `STAGES[5]` with
an empty stage-5 plan. Nothing transactional runs yet. 915 SUnit tests (885 passing, 30 skipped)
under each executor, unchanged, all 915 passing in the fault-injection build; the 91 tests of
the changed paths pass under collector stress; the image rebuilt at layout version 7; the `Plain`
path within noise of the base (a dispatch-bound loop, medians 3177 ms against 3200 ms). Round 1
(WS-T1, WS-T2.1, WS-X1.1, WS-A9.1–A9.2, WS-D5) starts from here. Slice WS-T2.1 (2026-10-20) built
TL2 over `SharedStorage` cells — reads with the lazy clock and the sample-first extension, the redo
buffer, commits with older wins released above both versions, commits' holds waited for, a grant's
return above the clock — with the Rust isolation, opacity, grant and litmus tests under both
executors' disciplines, for WS-T1.2 to join to the attempts. WS-D5's round 1 (2026-10-20) planned
the 39 stage-5 rows (`conformance/stage5-plan.toml`, docs/conformance.md "Stage 5 plan") and wrote
every row's test as the specification demands — 51 SUnit tests in the new `Conformance-Transactions`
and `Conformance-SharedAccess` and in five existing packages, and the Rust row
`mt-conformance/tests/tx_rows.rs` — each skipping with the slices of ADR-019 R it waits for, so that
35 rows are `planned` and the four examples wait for WS-C6 (966 tests, 885 passing and 81 skipped,
under each executor). Slice WS-T1.1 (2026-10-20): `Transaction atomic:` runs over owner-only state —
entry and flattened nesting, the step generic over the access mode, the undo log with its filter and
the attempt's own allocations told by its chunks, the entry checkpoint, the commit of a normal
return and of every valid transfer out, the abort of an `Error` (through `mt-tx`'s interim hooks)
and of a cancellation, a fatal end rolled back by its settlement, an allocation-free rollback, the
chunks attached per quantum — while writes to region 0 and to `SharedStorage` cells inside an
attempt are refused before effect until WS-T2.2 and WS-T1.2. WS-A9.1 (2026-10-20): an access whose
authority a live ordinary grant suspends signals `AccessSuspended`, the `OwnershipError` refinement,
while missing authority stays `OwnershipError` (ADR-019 I.1), and the stage-4 tests that observe a
suspended access compare with it, the stage-4 counts unchanged. WS-A9.2 (2026-10-20): `awaitAt:` and
`awaitAt:put:` wait in the storage's FIFO queue for the suspending borrow's return, the turn passing
on at every exit, and the diagnostics follow the wait to the borrower (ADR-019 I.2, I.4); their
in-attempt form (I.3) follows WS-T1.2. Slice WS-T1.2 (2026-10-20): inside an attempt
`SharedStorage` cells go through TL2 — reads in the attempt's view, writes published by its
commit — and a failed commit or a read that cannot be made consistent retries the attempt
internally, its frames dropped without their cleanups, at a retry point that is a cancellation
point and backs off (ADR-019 B.6, B.9, D.3–D.5), so that the retry rows of stage 5 run. Slice
WS-X1.1 (2026-10-20) replaced WS-T1.1's interim hooks with the failure export of ADR-019 L.3–L.7:
the trusted encoder with `Recipient::AbortBoundary` refuses every identity object the aborted
attempt allocated, also embedded in a value, copies out the values it built and allocates the
description outside its chunks; a typed description is reconstructed fresh, anything else arrives
as a `TransactionFailure` with its tag, reason and origin, whose default action ends the process
only for an `Error`; resuming either signals `TransactionBoundaryError`; and when reporting cannot
allocate, the `TransactionFailure` reserved at the entry is delivered, filled without allocating
(F-34.3-055 to F-34.3-057, F-34.3-156, F-34.3-180, F-34.3-181, F-34.3-184, F-34.3-196 and
X-27.6.10-03 pass; F-34.3-187 waits for WS-T1.3's gate). Slice WS-A9.2b (2026-10-20): inside an
attempt `awaitAt:` and `awaitAt:put:` under a borrow roll the attempt back to wait at its retry
point, outside the storage's FIFO, and re-execute it at the borrow's return (ADR-019 I.3). Slice
WS-T1.3 (2026-10-20) completes round 1's transactions core: the effect gate refuses every effect
without a transactional variant before effect, a `Warning` or `Notification` that no handler
inside forwards stays inside while every other exception crosses, `afterCommit:` defers the
`Transcript` to the commit, a code change retries every open attempt before it runs new code, and
`RuntimeDiagnostics attempts` lists the live transactions (ADR-019 H, L.1, B.10, N; F-34.3-111,
F-34.3-154, F-34.3-187, F-34.3-229 and F-34.3-230 pass). Slice WS-E6.1 (2026-10-21) shows them in
the web tools: the Processes view's *Provisional attempts* over `diag.attempts`, labelled
diagnostics, with the processes inside a transaction marked and waiting shared-storage accesses
and their cycles in the wait chains, nothing of an attempt under `lifecycle.*`, and
`tools/browser_check.py --attempts` (ADR-019 N, I.4; shared regions under `lifecycle.regions`
follow as WS-E6.2). Slice WS-C6.1 (2026-10-21) adds the failure-export examples 16–19 over
`Transaction atomic:` — typed reconstruction of a domain exception, an explicit omission, a value
payload refused for the discarded identity it embeds, a descriptive domain tag — and the kernel's
first adoption of transactions: `SharedDictionary`'s updates and enumerations and the many-producer
and many-consumer modes of `SharedQueue` (`AtomicSharedQueue`) run as transactions (ADR-019 H.3,
Q.1; E-33.6-16 to E-33.6-19 run, none waiting for WS-X1.2). Slice WS-T1.4 (2026-10-21) closes round
1 with C.11's trusted-accessor audit: inside an attempt the runtime's trusted stores write only the
attempt's own objects or declared bookkeeping, its stores on the program's behalf — an exception's
`signalContext`, older contexts, the string builder's buffer — and every read of a shared location
go through the mode in both modes, and debug builds panic on any other trusted store, so round 2's
slices are held to the rule. Slice WS-T2.2 (2026-10-21) opens round 2 by bringing region 0 under its
orecs — `var` class variables under their bindings' own orecs, class-side `var` slots and region-0
objects' slots and units under the session's stripes, versioned outside transactions and TL2 inside
them — so globals and class-side state are fully transactional and round 1's refusal of region-0
writes inside a transaction is gone (ADR-019 D.1, D.2, D.7; F-34.3-017's region-0 leg runs). Slice
WS-A9.3 (2026-10-21; ADR-019 F.3, A.5) builds §4.16.6's mechanism for transaction-local grants,
given to a live attempt through the grant API for the Rust harness until M6's closed children
establish them: an external access, primitive, borrow establishment, registration or unregistration
that only another attempt's such grant excludes waits for its return without an error — a bytecode
under a `ReExecute` frame (`Denied::Wait`), a `SharedStorage` access in the storage's FIFO — and
executes again from its start, another attempt retries and waits at its retry point, every end of
the holding attempt returns the grant, and `pending_external` stops a conflicting re-grant while an
external waiter waits (`mt-conformance/tests/tx_grants.rs` under both executors; the rows stay stage
6's). Slice WS-A9.4 (2026-10-21; ADR-019 J) builds shared regions of ordinary objects: `SharedRegion
create` makes an empty region its creator manages, any holder allocates into it under
`allocateDuring:`, every execution reads and writes its objects through the barrier's third cache set
and its mode — versioned outside transactions, TL2 inside them, every store validated for repeated
sharing —, the manager registers and lends through its `RegionControl` with every registration and
grant over the region installed inside one quiescence round that flushes every cache, and a save
refuses while one is live (F-34.3-224 to F-34.3-228, R-3.4.1-01 and F-34.3-017's shared-region leg
run).
Slice WS-X1.2 (2026-10-21; ADR-019 L.3) puts the failure export's reads in the attempt's view: a
projection of region-0 or shared-region storage, and the fields of such an exception or cause,
report the attempt's own tentative writes and join its read set, a read that cannot be made
consistent retrying the transaction instead of exporting, and a reference read out of shared
storage is validated against the discarded attempt like any other (E-33.6-16 to E-33.6-19, which
read no projection, unchanged).
Slice WS-E6.2 (2026-10-21; ADR-019 J.9) shows shared regions in the Regions view:
`lifecycle.regions` keeps a `SharedRegion` an evaluation answers beside the owned regions and
describes it as the session's task sees it — as its manager, with its registrations and the ordinary
grants lent from it, or as any holder —, `diag.grants` lists leases over shared regions among the
rest, and `tools/browser_check.py --regions` gains a shared-region leg.
WS-D5's round 2 (2026-10-21; ADR-019 Q.6) ran every stage-5 row under both executors, under
`MANYTALK_GC_STRESS` 1 and 7 and over 100 parallel seeds — the gate's 227 rows of stages 1 to 5
passing, the stage-4 gate's 188 unchanged —, reviewed the plan's ambiguities against what the
slices built (five stay open for M6 and M7), and wrote the gate as one command for round 3's
1000-seed run (`scripts/stage5-gate.sh --seeds 1000`; docs/conformance.md "The stage-5 gate").
Fix slice WS-K4 (2026-10-21; ADR-011 "Fix notes (WS-K4, M5)") ends the server exit that WS-E6.2
saw once: a blocking-service completion dropped its operation from the pending ones before its
process was queued (§27.1), so a reference executor asking in that window reported an
evaluation's actor cycle as a deadlock while the listener served. The operation now stays pending
through its handover, and the report reads the services first. The same slice makes WS-A7's
executor test wait for its last driver to retire, the load-only failure of WS-D5's round 2.
Slice WS-T2.3 (2026-10-21; ADR-019 D.8, D.9) makes the commit clock a switch — `tm::Tick`, the
default, and `tm::NoTick`, which does not tick at commit — and takes D.8's and D.9's §34.4
measurements on M5's merged tree (`mt-conformance`'s benches,
`crates/mt-conformance/benches/RESULTS.md`): by D.8's rule the tick stays, since without it
disjoint commits at 15 workers run 2.1 times as fast but aborts plus read-version extensions per
commit rise by half on the 1 024-location mix; the `Plain` path stays within noise of e4b4bfb.

Status: **done 2026-10-21.** Every stage-1 to stage-5 row (227) passes under both executors, and
the stage-5 gate (`scripts/stage5-gate.sh --seeds 1000`; ADR-019 Q.6) passed on main cd3eea2 in
38 minutes. The whole suite is 1117 tests, 1081 passing and 36 skipped, under each executor
(`manytalk test --parallel --timeout 120` with the counts of `manytalk test`), all 1117 passing in
the fault-injection build. The soak selection, 729 tests with the 5 Rust rows' soak beside them,
passed 1000 parallel seeds in 1459 s (302 MB peak); the fault-injection build's 163 tests passed
1000 seeds in 101 s; the interleaving packages' 53 tests passed 300 reference seeds. No row changed
status, every row having passed since WS-A9.4's merge. The browser checks pass against a server of
their own: one tab, two tabs (the second answering in 5 ms while the first evaluated for 3.6 s), the
actor cycle (the server serving on after it), the region and lease inspector, and the provisional
attempts. D.1's, D.8's and D.9's measurements are in ADR-019's Evidence: one commit clock ticked by
writing commits stays. ADR-019 was accepted as built on 2026-10-21 (D34; "Verification at M5's
close"), and fix slice WS-K5 closes the reference executor's theoretical lost wake that WS-K4
found.

Follow-up fix slice WS-K5 (2026-10-21; ADR-011 "Fix notes (WS-K5, M5)") closes that lost wake: a
completion's wake from the blocking-service pool (§27.1) leaves the remembered-wake flag for its
process's next park under either executor, as the parallel executor's wakes do, while the
reference worker's own wakes keep their clear, so seeded runs replay as before.

Follow-up fix slice WS-K6 (2026-10-21; ADR-011 "Fix notes (WS-K6, M5)") makes the synchronous
blocking-service operations bypass the pool's completion waker, so they no longer leave their ids
among the scheduler's early completions for the session's lifetime, three per connection that
`manytalk serve` served.

### M6 Closed parallel transactions

Scope: §12.5, §16.3–16.4, §16.7, §20 incl. §20.11 and §20.13, Companion §2.3–2.6 and §4.6.
M6a serial children (ordered establishment, witnesses, aggregation, parent recovery, derived
cancellation, whole-outer-attempt retry) and their synchronous single-child form `atomicNested:`
(D24, §20.14; F-34.3-219 to F-34.3-223); M6b parallel children under forced schedules.

Exit: every stage-6 matrix row green — §20.13.2 counterexample verbatim; §20.11 under a forced
C1-before-C0 schedule; the §34.3 witness-model group; transactional delegated-allocation and
recursive-delegation bullets; Companion §6 callback-identity bullets; §33.6 examples 4, 15, 24–26;
and, re-staged from 5 by the owner's decision on ADR-019 (2026-10-20), the §34.3
transaction-local-grant rows but F-34.3-090 and the "Required illustrative outcome" (R-34.3-01).
Plus two exit tests that are not rows, which ADR-020 R.4 proposes: a model check of the TL2-hybrid
with closed children and ordinary writers, and the opacity of a family — no "zombie" read by a
parallel child.

Progress (2026-10-21): started with a design round. ADR-020 (Proposed; revised the same day after an
independent review; its ten questions decided by the owner, D35) proposes the runtime interfaces of
closed children and completes ADR-006's "Closed children (§20)". A closed child is a layer of its
process's attempt record for `Transaction atomicNested:` (the receiver a corpus choice) or, for each
invocation of a transaction-compatible `parallelCollect:`, `parallelDo:` or reduction, a member with
an attempt record of its own; the members of one operation form a family that shares one base view,
the parent's frozen tentative state and, for the member that runs after its predecessors are
established, their delta. The owner's join establishes outcomes in logical order, validating base
reads by version and — for members run ahead — reads by datum against the predecessors' writes, and
checking the authority verdicts recorded in each member's witness against its actual entry state
(D35, question 10; a verdict of external authority holds as recorded); an invalid member is
re-executed with the same `Process`, and an established outcome that loses its justification
retries the whole outer attempt (ADR-006's open question 2, decided yes, D35). Children's
failures are encoded in their own view and delivered in the parent's aggregate, `atomicNested:`
reconstructs its child's failure in the enclosing attempt with a reservation per nested boundary,
and transaction-local grants know their family: a sibling's access is `OwnershipError`, an external
one waits, and an older waiting transaction keeps younger ones from re-granting. The record adds two
exit tests that are not rows — a `stateright` model check of the TL2-hybrid with children and
ordinary writers, and the opacity of a family — and proposes no re-staging: all 50 live stage-6 rows
stay, 41 of them M6a's (serial members, every one running after its predecessors) and 9 M6b's
(members run ahead under a window, forced by scripts). Streams: slice M6.0 (the vocabulary; no
layout change), then round 1 (M6a) — WS-T4 (the family TM and the model check), WS-T3
(`atomicNested:`), WS-F4 (transaction-compatible operations and the acceptor), WS-A10
(transaction-local grants for families), WS-X2 (failure across child boundaries), WS-C7 (examples 4,
15 and 26) and WS-D6 (the plan and the row skeletons) —, round 2 (M6b) — WS-T4.2, WS-F4.2 and F4.3
(the §34.4 measurements), WS-C7.2 (examples 24 and 25), WS-E7 (families in the provisional-attempts
view), WS-D6.2 (every row green and `scripts/stage6-gate.sh`) —, and round 3, the 1000-seed gate
(`--stage 6 --require-mode reference,parallel --require-soak 1000`). Round 1 is mostly serial: its
critical path is M6.0 → T4.1 → T3.1 → F4.1 → A10.2 → C7.1 and WS-D6's rows. Slice WS-T4.0
(2026-10-22) model-checked the family protocol as recorded with `stateright`
(`mt-conformance/tests/family_model.rs`): C.8's properties hold in 77 478 states within `cargo
test` and in 16 354 478 at the full bound, (V) and (L) included, each of 16 seeded defects is
found, and the record needed no change of design, only three clarifications (ADR-020 C.5, C.8,
D.2).

Slice M6.0 (2026-10-22) put ADR-020 A's vocabulary in the tree, with nothing that behaves
differently: the attempt record's layers, member link, operation, root and witness log; the family's
types (`mt_process::family`); the layers' and members' boundary frames, the turn wait (`#turn`) and
`ReExecute`'s turn wait, `NativeKind` still 48 bytes; the layered redo's and the family view's
signatures in `tm`, bodies left to WS-T4; every authority verdict answered with its decider (`Own`
or `External` until WS-A10.1), never consulted, and `AuthorityContext.family` `None` everywhere; the
pending count per footprint, empty; the scope record's transactional fields, unset; `#nestedEntry`;
the `families` stubs and the declared second functions of `collectionRun` and `reductionRun`, still
refused at the effect gate; the hooks' reservation per boundary in their signatures;
`--speculation-window`; `Transaction atomicNested:`, which answers `atomic:` outside a transaction
and is refused inside one until WS-T3.1; `STAGES[6]` with an empty stage-6 plan; and R-4.22.11-02
`planned` with its four legs linked, E-33.6-15's skipping skeleton among them. Built in `mt-heap`
(A.5): a chunk list per label, the relabel stamp, a 128-word first chunk for a nested label, and the
debug assertion that a label is open on one worker at a time. 1118 SUnit tests (1081 passing, 37
skipped) under each executor — the base's 1117 and the one skipping skeleton —, with every other
outcome unchanged, and all but the skeleton passing in the fault-injection build; the changed paths'
suites under collector stress and the interleaving packages over reference seeds 1..300 unchanged;
layout version 7; the `Plain` loop at the base's speed (medians 3246 ms against 3244 ms), and
`tx_costs`' empty transaction and retry rows within the builds' code-placement noise. The rest of
round 1 (WS-T4.1, WS-T3.1, WS-A10.1, WS-D6, then WS-F4.1, WS-A10.2, WS-X2.1 and WS-C7.1) starts
from here; WS-T4.0, which needs no code, merged first. Slice WS-T4.1's first part (2026-10-22)
built ADR-020 B.2's layered redo in `tm` — a layer's shared write shadows the enclosing layers'
entry, a discard drops the layer's entries without allocating and a merge folds them into the
enclosing layer, whose mark `fold_above` takes beside the layer's own because one mark cannot tell
the two kinds of shadow apart —, held to a stack of maps over 400 seeded runs, with the commit's
order and a transaction without layers unchanged, for WS-T3.1 to build on. WS-D6's round 1
(2026-10-22) planned the 51 stage-6 rows (`conformance/stage6-plan.toml`, J.5's nine flagged `m6b`)
and wrote every row's test — 61 SUnit tests, the new packages `Conformance-ClosedChildren` and
`Conformance-TransactionLocal` among them, and F-34.3-059's Rust companion — each skipping with the
slices of ADR-020 S it waits for, so that 46 of the 50 live rows are `planned` and every stream
removes one line per test when it merges. Slice WS-T4.1's second part (2026-10-22) built the
family's views and validation — the parent's view frozen into the family, a member's reads through
it with extensions that revalidate the family's retained reads, the acceptor's family extension and
validation, the establishment into the delta and the deduplicated, bounded retained reads, and the
fold —, which `mt-conformance/tests/tx_families.rs` holds to WS-T4.0's model on threads and over 100
seeded interleavings per layout in release, with no member seeing an inconsistent view and no
ordinary reader a family in part.
Slice WS-A10.1 (2026-10-22) made transaction-local grants
know their family — a sibling meets `OwnershipError`, an external execution coordinates, every
verdict answers its decider in D.3's order and a closed child's record records it in its witness, a
storage's exclusive grant leaves its orecs `Unlocked`, and a pending count per footprint, released
by the re-executed access and ordered by age for doomed transactions, keeps re-grants from starving
a waiter (ADR-020 I.1, I.3, I.5, I.7, D.3) —, with both executors' suite counts and the cache-hit
path's cost unchanged; its rows wait for WS-F4.1 and WS-A10.2, which build on it.
Slice WS-T3.1 (2026-10-22) built `atomicNested:`'s layers over WS-T4.1's layered redo — a layer
of the attempt with its own label, marks, checkpoint and reservation, merged on every valid exit,
discarded allocation-free with its failure reconstructed in the enclosing attempt, the two
ownership predicates and the quota marks of B.2 — and removed the skips of F-34.3-219 to 223, which
pass under both executors but for 222's placement leg (WS-X2.1).
Slice WS-F4.1 (2026-10-22) made `parallelCollect:`, `parallelDo:` and the reductions
transaction-compatible (ADR-020 B.3–B.5, C.6, D, E, F.1, F.3, H, K.3–K.5; M6a). Inside a
transaction their invocations are members of a family: they run one at a time, and the owner's
acceptor establishes them in logical order. A success is merged, a failure or a cancellation
discarded, an invalid member re-executed, and a doom retries the whole transaction. Nested
operations work. `parallelCollectTransfer:` and task scopes are refused with §11.9.6's and
§10.6's messages, and plans that install grants until WS-A10.2. The slice removed the skips of
F-34.3-004, 043, 059 to 063, 065, 066, 168, 169, 194 and C-6-005, which pass under both executors;
F-34.3-102's test, whose plan lends slots and an allocation lease, waits for WS-A10.2.
Slice WS-X2.1 (2026-10-22) placed the failures of closed children (ADR-020 F.2, F.5, F.6, G.4):
a layer's reservation, description and reconstruction in the enclosing layer's chunks, a member's
description under a report label of its own that the failure's establishment relabels into the
parent's, and the reserved `TransactionFailure` armed only when it is delivered, so an export that
retries leaves it unarmed; `outer` and `pass` below a layer's boundary are refused as below a
transaction's. It removed WS-T3.1's interim workarounds and the skips of F-34.3-103, C-6-006,
F-34.3-222's placement leg and the layer legs of F-34.3-181, F-34.3-184 and X-27.6.10-03, which
pass under both executors (the exhaustion legs in the fault-injection build); the member's
exhaustion leg waits for WS-A10.2, whose plan grants it needs.
Slice WS-A10.2 (2026-10-22) gave those operations' plans their grants inside a transaction
(ADR-020 H.2, H.3, H.5, H.7, I.5, I.6, I.8): transaction-local borrows and allocation leases held by
the invocations, default leases excluding transaction-locally, the grants returned by the owner at
each member's establishment, the operation's end or after an abandonment, sequential regrants
meeting the pending counts, a member's explicit return deferred to its establishment, temporary
footprints over the transaction's leases, and `RuntimeDiagnostics leases` naming the class and the
transaction; it removed the skips of the transaction-local-grant rows, F-34.3-102, 105 and 135,
F-34.3-090's grant leg and the member's exhaustion leg of F-34.3-184 and X-27.6.10-03, which pass
under both executors (the exhaustion leg in the fault-injection build) — F-34.3-084 and 105
asserting the error their constructions meet, as the owner decided (ADR-020 R.2).
Slice WS-C7.1 (2026-10-22), round 1's last, wrote the programming-model examples 4, 15 and 26
over those collections, corpus and documentation only: example 3's insertion rolled back with its
failed child, whether the failure aborts the transaction or the parent recovers
(`Example04TransactionDiscardsInsertedNode`); `TreeBuilder`'s construction discarded with a
descendant's unhandled failure, under default leases and into another region through explicit
leases, filling M6.0's skeleton (`Example15TransactionalRollback`); and §20.13's counterexample,
its scheduling qualification and the remedy of sequential lending over a fixture of its own
(`Example26TransactionOrderIsNotAuthority`, `ExampleTwoSlotStorage`). E-33.6-04, 15, 26 and
R-4.22.11-02 pass under both executors, ingested from the examples' runs. It rewrote
`Transaction`'s class comment and getting-started's transactions section, added the parallel
protocol's staging and §20.12.3's latency consequence to `Collection`'s, and corrected
`Example29MinimalFailureUnderExhaustion`'s.
Round 2 (M6b) began with slices WS-T4.2 and WS-E7.1, built side by side. WS-E7.1 (2026-10-22) built
the families in the provisional-attempts view (ADR-020 N.1, N.2, I.8). `RuntimeDiagnostics attempts`
now lists a family's members as well as the transactions. Each member gives its parent, position,
mode, state, candidate outcome and re-executions, and the parent's record carries the family's
counts. Every record also counts the process's transaction-local grants and open layers.
`diag.attempts` and the Processes view show the families as a tree under their parents' attempts. A
member is marked head or candidate, and a complete member's outcome is marked *provisional* until it
is established. Nothing of this appears under `lifecycle.*`. `diag.grants` names a lease's
transaction. `browser_check.py --attempts` gained its family leg, a transaction held with a member
waiting for its turn. The slice also made both diagnostics answer a copy of a process's name: a
member's name set inside its attempt had left a snapshot holding a reference into discarded chunks.
A live candidate's marking waits for WS-F4.2 and round 3's browser checks.
Slice WS-T4.2 (2026-10-22) built the candidate's half of the family TM (ADR-020 C.3, D.2–D.3,
J.3, F.6): a member run ahead of its predecessors reads without their delta and records the word
every read of its frozen parent view, its parent's chain or the base answered; the datum
validation compares those words with the delta at the candidate's establishment, and at its turn,
where `tm::validate_promotion` lets it continue as the head or makes it re-execute; and the
witness bound answers a witness exhaustion. `tx_families.rs` drives candidates through all of
it, D.2's item 3 failing with J.3's parking rule off, on threads and over 100 seeded interleavings
per layout in release, with every establishment checked against its entry state, and
`family_model.rs` holds the datum validation to the model's. The members still run one at a time:
WS-F4.2 opens the window in the interpreter and calls the promotion at a safepoint.
Slice WS-F4.2 (2026-10-22) opened the window (ADR-020 J.2–J.5, C.3, D.2, E.3, H.6, K): inside a
transaction a family's positions up to `--speculation-window` past the frontier (16 by default,
0 M6a's serial readiness, chained operations serial) are ready, and a member started before its
predecessors are established runs as a candidate through WS-T4.2's view. At its turn the owner
sets its flag; the candidate validates at its next quantum's poll — which is also every member's
doom poll, so heads and outer attempts pay nothing for it — and continues as the head or
re-executes. A candidate's nested admission and an access a preceding position's grant decides
park on `#turn` and run again after its promotion. The nine M6b rows' tests run (F-34.3-003, 058,
064, 078, 138, 139 and R-20.11-01), skipping under a window too small for their order; the tests
that asserted serial readiness read the window (`RuntimeDiagnostics speculationWindow`), and
`tx_families`' executor legs run under windows 0 and 16.
Slice WS-C7.2 (2026-10-22) wrote the programming-model examples 24 and 25 over those candidates,
corpus and documentation only, each order forced by a schedule script and skipping under a window
too small for it: a later invocation's failure detected at once — provisional in
`RuntimeDiagnostics attempts` while an earlier, long-running invocation still computes —,
established and answered only after that invocation's outcome, beside the same invocations
outside a transaction, answered at once (`Example24FailureAwaitsPredecessor`, §20.12.1–20.12.3);
and one batch reporting two different sets of failures under two schedules, each in position
order (`Example25ScheduleDependentFailures`, §20.12.4). E-33.6-24 and E-33.6-25 pass under both
executors, ingested from the examples' runs, so every stage-6 row has its tests. WS-F4.3's
measurements and WS-D6.2's gate remain for round 2.
Slice WS-F4.3 (2026-10-22) fixed the window's cost and measured M6 (ADR-020 Q, A.5; §34.4). Part 1,
an integrator-approved change to `mt-heap`: each establishment relabelled the member's chunks into
the parent's label by sorting the parent's whole list under the chunk table's mutex, which the
window made a full sort per member; the relabel now merges the member's sorted run into the
parent's list. G.5's 10 µs bodies inside a transaction went from 2 649 to 1 254 ms on one worker
and from 5 873 to 590 ms on 15 under the default window, which is no longer slower than serial
readiness. Part 2 measured ADR-020 Q with a new bench, `family_costs`: with the default window,
G.5's program inside one transaction reaches 0.58× the inline loop with 1 µs bodies, 2.44× with 10
µs bodies (both at 4 workers, less on more) and 7.95× with 100 µs bodies on 15 workers; serial
readiness never beats the loop, and under full conflict the window is no faster than serial. The
bound is the operation's owner establishing in order, slowed past 4 workers by locks its members
take too. The owner sets M6's scaling target from these numbers (D35, question 7); Q.2's levers
wait for it.
WS-D6's round 2 (WS-D6.2, 2026-10-23; ADR-020 R.6) closed round 2: every stage-6 row passes under
both executors, under `MANYTALK_GC_STRESS` and over reference seeds 1..300, and the gate is one
command, `scripts/stage6-gate.sh`, whose run over 100 seeds recorded the 44 stage-6 rows still
`planned` as `passing` — all 277 rows of stages 1 to 6 under both executors, the stage-5 gate's 227
unchanged. The plan's ambiguities are reviewed against the slices' notes (one stays open:
F-34.3-083's exemption of establishments beneath the transaction's own grant, WS-A10.2's departure
7), R.4's `FamilyLitmusTest` — the family's opacity in the image, which no slice had written — is
in the soak, and F-34.3-065's test waits for the derived cancellation that members run ahead could
otherwise outrun. Round 3 runs the gate over 1000 seeds (`scripts/stage6-gate.sh --seeds 1000`;
docs/conformance.md "The stage-6 gate"), the browser checks and M6's close.
Round 3 (the integrator, 2026-10-23) closed M6. The owner set its scaling target from WS-F4.3's
numbers (D35, question 7): G.5's 100 µs bodies inside one transaction at least 7× on 15 workers, met
at 7.95×, with Q.2's levers, WS-F4.3's bottlenecks and M4's quadratic footprint registration moved
to M7's §34.4 baseline. `tools/browser_check.py --attempts`' family leg now follows the server's
speculation window and checks a live candidate's marking — a complete candidate with its provisional
success, another awaiting its turn at its nested admission. On main 653e49e the gate passed over
1000 seeds in 53 minutes, every row of stages 1 to 6 under both executors; `manytalk test --parallel
--timeout 120` gives the counts of `manytalk test`; every browser check passes (ADR-020
"Verification at M6's close"). ADR-020 was accepted as built on 2026-10-23 (D36).

### M7 First outcome: ManyTalk 0.1 for macOS

All §33.6 examples except #20; §34.4 performance baseline; web core tools complete (transcript,
workspace, class browser with edit classification, inspectors); staged-conformance statement;
in-image compiler at the bootstrap fixpoint; packaging; release documentation (README quickstart
verified on a clean machine, CHANGELOG 0.1.0, getting-started walkthrough, web-tools guide). The
§34.4 baseline also decides the access barrier's cache placement and a per-method home-tag flag
(ADR-002, assigned at the ADR acceptance review), and constant-time indexing of long strings
(D18). With the main corpus work (D19): the `local`, `dynamic` and `once` class-side markers and
`SharedCache` (ADR-014 amendment; Foundation §4.9.1); shared allocation for class-side objects
(§4.9.2) only after M5 and a measurement. From M4 (D18): reissuing retired tags that a full collection proves absent (ADR-018 G.3,
open question 6), the in-image compiler's `parallelCollect:` (F.7), and a look at the report a
callback's unhandled error prints, with the debugger. From slice A9 (D20): fresh subdivisions — a
child's default storage, its home region — created without the authority tables' global write
lock, so that allocating callbacks scale like compute-only ones (ADR-018 A9.6's measurement). From
M5 (D34): `#[inline]` on the heap accessors that shared reads cross crates for, measured against a
thin-LTO release profile (ADR-019 Evidence, D.9 "Inlining"), before either is adopted. From M6
(D35, 2026-10-23): the scaling levers of ADR-020 Q.2 and the bottlenecks WS-F4.3 measured — the
owner's establishments contending with its members for the chunk table's, the open-label map's,
the ledger's, the family map's and the scheduler's locks, a head's delta lock at every view read,
the pass trace's clock read at every unscripted checkpoint, the verdict filter's SipHash, members'
mostly empty first chunks, window 0's cross-worker hand-offs —, and M4's quadratic footprint
registration (`RegionControl >> registerRangeOf:from:length:`, 3.5 s for 2 000 footprints).

Progress (2026-10-23): started with a design round. ADR-021 (Proposed; its sixteen questions
decided by the owner the same day, D37) fixes what ManyTalk 0.1 contains and leaves out, and settles
every hand-over of the earlier records (its section L: 38 items, 31 in a slice, 1 already built, 6
deferred with their reason), the last one the owner's finding of 2026-10-23 that 42 corpus classes
are direct subclasses of `Object` beside §1's two roots: slice C8.0 re-parents them (Appendix A
gives each class's home, two of them value classes), the boot planner, the run-time class definition
and the classifier refuse a third root, and the row `R-1-01` keeps it. What 0.1 is: the reference
language — stages 1 to 6 under both executors, Level 0 disabled (§21.1) — with a staged-conformance
statement in `docs/conformance.md`, in `README.md` and in the image (`StagedConformance current`)
that names every facility left out (Level 0, replay, public `become:`, unrestricted native
integration, describers, persisted non-quiescent images, parcels, a debugger, other platforms), each
rejected before effect with a test (`Conformance-Statement`, rows R-21.1-01 to -08); the 11 rows of
stages 7 to 9 stay `missing`. The in-image compiler (`Kernel-Compiler`, mirroring `mt-syntax`,
`mt-compiler` and `mt-bytecode`) reaches the bootstrap fixpoint as `manytalk verify --fixpoint`:
every method recompiled in the image — the methods of a package as the callbacks of one plain
`parallelCollect:` (ADR-018 F.7) — and compared slot by slot with the installed one (header,
bytecodes, temps, literals, manifests, pragmas), the headers round tripping through the in-image
Tonel header reader; the Rust compiler stays the boot's phase 1 (a self-hosted build is the owner's
question 14) and assembles nothing the Rust verifier has not accepted. Code modification by tools
has one writer, the `PackageManager` actor (ADR-014 §5), whose turn is ADR-011's structured-op lock:
method saves through `addSelector:withMethod:` (the epoch, `SystemChangeNotifier`), class definition
at run time through new primitives (`classDefine`, `classSeal`, `classUpdate`), the §28.6.1
classifier over the header's properties, and the new-version workflow — a fresh class, descriptor
and domain, the name rebound, the old class retired and its values untouched (§28.6.2, §28.6.6,
§1.10). The web tools complete: the browser's editing half over the rest of `code.*` with
`code.changed` events, an object inspector (`inspect.*`: class, fields, definitive hash, the numeric
ID on request, the descriptor version; `diag.owner`), `lifecycle.actors`, `diag.workers`,
`diag.collections`, the cancellation of a connection's evaluation as a server control (0.1 ships no
debug authority), an error-report viewer instead of a debugger, a textarea editor, three new
browser-check legs; `manytalk serve --open`, and `--sources-dir` as the owner's question. The §34.4
baseline measures every category with `tx_costs`, `tm_costs`, `commit_clock`, `family_costs` and the
new `sched_costs` and `gc_costs`, under the method of `RESULTS.md`, and decides by rules the
barrier's cache placement and home-tag flag (ADR-002), constant-time ASCII string indexing (D18),
`#[inline]` against thin LTO and the release profile (D34), fresh subdivisions without the global
write lock (A9.6), the peak-following collection roots (D31), three of WS-F4.3's local bottlenecks;
the quadratic footprint registration is fixed as a defect; the tag budget's horizon is measured and
the reissue of retired tags deferred by default (the owner's). The class-side forms `local`,
`dynamic` and `once` land as markers desugaring to constants holding `ProcessLocal`,
`DynamicBinding` and a `WriteOnce` facility realising ADR-019 K.1 (runtime layout version 8: the
declarations record's pairs), with `SharedCache` (K.2). Packaging: `manytalk` 0.1.0,
`kernel.mtimage` and `corpus/` for macOS arm64, the README quickstart executed by
`scripts/quickstart-check.sh` on a fresh clone, CHANGELOG 0.1.0, and `scripts/release-gate.sh` as
M7's exit around the stage-6 gate (the fixpoint, the statement, the browser checks, the baseline
present, the quickstart). Streams: slice M7.0 (the vocabulary, layout version 8), then round 1 —
WS-B6 (the in-image compiler), WS-B7 (the forms' compiler side), WS-A11 (the runtime's primitives
and fixes), WS-C8 (`PackageManager`, `SharedCache`, comments), WS-E8 (the editing browser), WS-P1
(the baseline), WS-D7 (the statement and the gates), WS-H1 (the documents and the release) —, round
2 (the fixpoint complete, the classifier and new versions, the inspector, the experiments decided),
and round 3, the release gate over 1000 seeds on the release candidate and the tag `v0.1.0`.

Decided (2026-10-23, D37): the owner answered the sixteen questions — the decisions table above and
ADR-021's "Owner decisions" —; what differs from the record's defaults: a §34.4 target of M4 parity
for 10 µs bodies inside one transaction (ADR-020 Q.2's structural levers come into 0.1), the three
least-loss cuts (`diag.workers` and `lifecycle.actors` to a 0.1.x, `inspect.elements` paging, the
`--cancel` leg), the repository private past 0.1, `--sources-dir` built, and `docs/history.md` added
by the owner. Appendix A's homes are accepted as tabled. Next: slice M7.0, then round 1.

Slice M7.0 (2026-10-23) put ADR-021's vocabulary in the tree, with nothing that behaves
differently: the workspace at version `0.1.0`, `manytalk version` printing the image format,
bytecode and runtime layout versions beside it (G.2); runtime layout version 8, the metaclass's
declarations record as `{ name. form }` pairs, every entry `{ name. #var }`, read by the class-side
store path and by `bindingsSeal` as before (F.1); the sixteen placeholder primitives of B.2, C.3,
D.3, E.1 and E.4 (h) registered as always-failing rows for WS-B6 and WS-A11, marked in
`corpus/PRIMITIVES.md`; one primitive built, `compilerCompile` — `Compiler compile: aString in:
aBehavior classified: aSymbol`, the method twin of `evaluate:` over
`mt_boot::compile_method_into_image`, which compiles a method's source in a class's or
metaclass's scope through the boot's own lowering and installs nothing, equal slot by slot to the
method `build` installed (`crates/manytalk/tests/compile.rs`), so that WS-E8.1 starts here —;
`SystemChange`'s six new kinds (C.7), published by nothing yet; `ToolSession`'s eighteen new
operation names answering `unavailable` until their slices (D.1, D.3, D.5, D.7; `diag.workers`,
`lifecycle.actors` and `lifecycle.closeActor` cut, D37 question 6); the amendments of ADR-001,
-002, -004, -005, -008, -009, -011, -012, -013, -014, -015, -016, -017, -018, -019 and -020 and a
note in ADR-006. 1271 SUnit tests (1227 passing, 44 skipped) under each executor — the base's 1266
plus `CompilerTest`'s four and `ToolSessionTest`'s one —, every other outcome unchanged, and all
1271 passing in the fault-injection build; the interleaving packages over reference seeds 1..100
unchanged under both executors; `manytalk inspect` showing layout 8 with one more class, nine more
methods, one more global and one more primitive in use; the `Plain` loop within noise (medians
3161–3200 ms base against 3206–3224 ms slice over three passes), `tx_costs`' class-side `var`
slot read within noise and its store about 19 ns (+4.5 %) dearer — the record's pairs make the
store path's scan a chain of dependent loads; no kernel class has such a slot — (ADR-021
"Implementation notes (M7.0)"). Round 1 — WS-C8.0 first, then WS-B6.1,
WS-B7.1's compiler half, WS-A11.1, WS-C8.1, WS-E8.1, WS-P1.1, WS-D7.1 and WS-H1.1 — starts from
here.

Slice WS-C8.0 (2026-10-23), the two roots of `Object` (ADR-021 F.7 and Appendix A; Foundation §1):
the 42 direct subclasses of `Object` re-parented exactly as tabled — 34 under `IdentityObject` by a
header change, 6 class-side-only pure helpers as abstract value classes (`Base64`, `Hex`, `WebText`,
`ExampleCardGateway`, `ExampleFault`, and `WebAssets` through `web/embed.py`'s template),
`SessionToken` and `WebSocketFrame` as value classes built by one factory over `basicNew` and
`complete`, reference-free so they cross boundaries as data, no caller changed —, so `Object
subclasses` answers exactly the two roots under both executors; row `R-1-01` with
`Conformance-Execution.ObjectBranchesTest` (the first leg passing, the second skipping until
WS-A11.1 builds `classDefine`; the row `planned` until then); the rule stated in `CONTRIBUTING.md`,
`docs/development.md`, `corpus/README.md` and as a dated note on ADR-009's Decision 3; the D27
boundary-capture warning of `manytalk lint` now reaches the moved identity classes and reports
nothing on the corpus (shown live on scratch probes). 1275 SUnit tests (1230 passing, 45 skipped)
under each executor — the base's 1271 plus the four new tests, every other outcome identical to the
base's image per test —, the fault-injection build passing 1274 with the one skip; the web packages
and `System` under GC stress; the interleaving packages over reference seeds 1..100 unchanged under
both executors; the browser checks green but the `--attempts` leg's family check, which failed in
the slice's runs on the base's image too and passed twice at the merge — intermittent, recorded for
WS-E8 (ADR-021 "Implementation notes of slice C8.0"). Next in round 1: WS-B7.1's planner refusal of
a third root on the now conforming corpus.

Round 1, WS-D7.1 (2026-10-23): the staged-conformance statement is real in three places — the
section "The staged-conformance statement of ManyTalk 0.1" of `docs/conformance.md` (A.2's table
with each refusal before effect and its test, the three things it also says, the 11 rows of stages 7
to 9 and the 10 withdrawn rows by identifier), the image's value `StagedConformance current`
(`System`, built at boot and sealed), and the package `Conformance-Statement`, whose ten tests prove
the refusals under both executors beside `crates/manytalk/tests/statement.rs` for the command line
—; the rows `R-21.1-01..08` are `passing` at stage 1 (the reference language is §34.2's reference
core), `R-1-01` is C8.0's (`planned`, both legs of `ObjectBranchesTest` linked, the second skipping
until WS-A11.1 builds `classDefine`), `spec_matrix.py --check` compares the statement's lists with
the matrix, `scripts/check.sh` runs `tools/docs_check.py` (every relative link in `*.md` resolves;
the owner's `docs/history.md` link allowed, D37 question 11) and `web/embed.py --check`, and
`scripts/release-gate.sh` lays down J.1's frame — steps 0 to 3 and 7 to 9 built, 4 to 6 stubs until
D7.2, the fixpoint and the archive "not built yet" until WS-B6.3 and WS-H1.1. Two departures from
A.2, recorded in ADR-021's "Implementation notes of slice D7.1": the Tonel reader refuses the header
key `#exportDescriber` rather than keeping it as data (the row's test proves the `#described` field
kind exports through the projection, the describer never sent), and no primitive answers the
binary's version in the image, so the record states it and the cargo test checks it against
`manytalk --version`.
Slice WS-H1.1 (2026-10-24), the release's first leg (ADR-021 G.1, G.5, H, J.1 step 9):
`scripts/package.sh` builds the release binary, reads the version from `manytalk --version`,
builds a fresh image with sources and packs `manytalk-0.1.0-macos-arm64.tar.gz` — `manytalk`,
`kernel.mtimage`, `corpus/`, `README.md`, `CHANGELOG.md`, `SECURITY.md`, `LICENSE`, `docs/` under
one directory, the checkout's tracked files and nothing else (5.8 MiB, 564 files), its SHA-256
beside it — and smoke-tests it in a scratch directory (unpack, `./manytalk --version`, `./manytalk
run --eval '3 + 4'` with the image found next to the executable, `./manytalk verify corpus
kernel.mtimage`), with `tools/tests/test_package.py` over a stub repository; `manytalk run`, `test`
and `serve` find their image in G.1's order — `--image`, `$MANYTALK_IMAGE`, `build/kernel.mtimage`
in the working directory, `kernel.mtimage` next to the executable — and build it from `corpus/` in
the working directory or next to the executable when none exists (`crates/manytalk/tests/lookup.rs`
over scratch layouts, in debug and release); the README's `## Quickstart` is one `sh` block the
quickstart check of G.5 will extract and run line by line, each line's expected effect beside it,
with a section for the archive's user and the Gatekeeper note (D37, question 15);
`CONTRIBUTING.md` states the release process (the gate, the documents, `package.sh`, the tag in the
private repository, D37 question 7), `SECURITY.md` its supported versions (0.1.x on `main`) and the
trust statement of the lookup order; `docs/development.md` carries the `package.sh` row, the lookup
order and M7's stream ownership; the plan of every release document of H, with D37's consequences
and the CHANGELOG 0.1.0 section's structure (G.6), is ADR-021's "Implementation notes of slice
H1.1" for WS-H1.2 to execute in round 2. Suite counts unchanged (1275 SUnit tests, 1230 passing,
45 skipped, under each executor).

Slice WS-E8.1 (2026-10-24), the browser's method editing (ADR-021 D.1, D.4, D.6, D.9): the `code.*`
operations `code.save`, `code.removeMethod`, `code.export`, `code.subscribe` and `code.unsubscribe`
with the `code.changed` event, built on M7.0's `compilerCompile` and the §28.3 code-modification
path — a method compiled and installed, the optimistic staleness check by the code-modification
epoch, the protected selectors and the inside-a-transaction refusals before effect, the Tonel export
of a class or a package (read back by the Rust Tonel reader), and the change events of
`SystemChangeNotifier` pushed to every subscribed tab so one tab's save refreshes another's lists;
`<mt-browser>`'s editing UI (a textarea editor with Save, Revert, a Protocol field, the compile
error marked at its line, New method…, Remove method… and Export as Tonel); `manytalk serve --open`
(off by default). Class and package editing, the inspector and `--sources-dir` are round 2's
(E8.2–E8.4). The direct install path is used until WS-C8.1's `PackageManager` merges (the seam is
documented). 1368 SUnit tests (1323 passing, 45 skipped) under each executor — the base's 1359 plus
8 `ToolSessionTest` and 1 `JsonTest` —; the slice met a pre-existing defect of the frame decoder — a
client message of exactly 127 bytes ended its connection — which it took for a runtime defect; fixed
at the merge (main 4293e1b), so the real-socket round trip runs (ADR-021's "Implementation notes of
slice E8.1").

Slice WS-B7.1 (2026-10-24), the compiler side of the class-side forms (ADR-021 F.1; D37 question 4),
the planner's two-root check (F.7) and the package records (C.1): the Tonel reader's grammar `[ form
] name [ := rule ]` for `#classVars`, `#classInstVars` and the classic definition string — a form
word `var`, `local`, `dynamic` or `once`, the rule a block, a literal or a parenthesised expression,
the ambiguous and the meaningless combinations refused with the entry's position —; the Rust
compiler's desugaring of a declared name to its facility's protocol (a read followed by `value`, a
store compiled as `value:`, a `dynamic` store a compile error, `value:during:` reaching the
facility), so that the shortcut and the standard form compile to the same bytecode (the golden
cases, `tests/forms.rs`); the generated class-side `initializeDeclaredBindings`, planned with its
source text from the header (`Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable`, the
block rules safe callables because they run in the accessing process — the one departure from F.1's
table, found when the boot refused an ordinary block) and run by `Smalltalk bootstrapClasses` before
the class-side `initialize`; the record's pairs with the real forms; reflection respecting them;
`manytalk inspect corpus` listing them; the boot planner's refusal of a third direct subclass of
`Object` (`BootErrorKind::Branch`); and `Smalltalk packages`, a read-only Array of `Package` values
lowered from the manifests and sealed with `SystemDictionary`'s class side, from which
`compile:in:classified:` takes a class's temporaries policy. 1381 SUnit tests (1333 passing, 48
skipped) under each executor — main's 1369 plus the twelve new tests, the three `once` legs skipping
until WS-C8.1's `WriteOnce` —, the fault-injection build passing 1377 with four skips under each;
`ClassSideStateTest` and `PackageTest` over parallel seeds 1..100; `Kernel-Tests` under GC stress
with both executors (one slow test exceeding the 120 s limit inside the whole-package parallel run,
passing alone); `manytalk inspect` showing 503 classes, 5064 methods and `packages: 43`; the `Plain`
loop within noise (medians 3268–3305 ms base against 3248–3279 ms slice over four passes of five
runs, the slice slightly faster each time) (ADR-021 "Implementation notes of slice B7.1").

Slice WS-B6.2 (2026-10-24), the in-image compiler's back end (ADR-021 B.1, B.2, B.4):
`ScopeAnalyser`, `BindingRules`, `CodeGenerator` with `ManifestBuilder`, `BytecodeVerifier`,
`BoundaryRules` and the façade `MethodCompiler` in `Kernel-Compiler`, mirroring `mt-compiler` and
`mt-bytecode`'s verifier; the assembly primitive `compiledMethodAssemble` — a model re-verified by
the Rust verifier and lowered through the boot's live lowering, installed nowhere — and five
immutable reads of compiled code; the per-package fixpoint `Recompiler fixpointReportFor:` behind
`manytalk verify --fixpoint --package P`, run by `scripts/check.sh` over `Kernel-Objects` with the
debug binary. `Kernel-Objects`, `Kernel-Collections` and `System` reach the fixpoint with 0
differences (642 methods and 125 blocks, 2.8 s in release), each package under the temporaries
policy of its WS-B7.1 record; 52 of `mt-compiler`'s 57 golden cases, the Rust verifier's fixtures
and the lint's boundary fixture agree in the image. 1452 SUnit tests (1404 passing, 48 skipped)
under each executor — main's 1381 plus 71 in `Kernel-Compiler-Tests` —, the fault-injection build
passing 1448 with its four skips (ADR-021's "Implementation notes of slice B6.2"). Next for the
compiler: WS-B6.3, the whole-corpus fixpoint over `parallelCollect:`, the class-side forms'
desugaring and the switch of `Compiler compile:in:classified:` to the in-image compiler.

Round 1, WS-C8.1 (2026-10-24): code modification by tools has its one writer — `PackageManager`
(`System`), ADR-014 §5's third service actor, spawned in the boot phase and carried idle by the
image (`manytalk inspect`: 4 actors), whose turn is ADR-011's structured-op lock: `PackageManager
apply: aCodeChange` over the value hierarchy `CodeChange` (`MethodSave`, `MethodRemoval`,
`PackageDefinition`, `PackageRemoval` applied; `ClassSave`, `ClassUpdate`, `ClassRemoval`
declared and answered `unavailable` until WS-C8.2) — C.2's save end to end (compile through
`Compiler compile:in:classified:`, the staleness check against the method's last change, which
`SystemChangeNotifier` now remembers for every announced writer, the protected selectors refused by
the install primitive, `addSelector:withMethod:`, the reply `CodeChangeResult` with selector,
category, epoch and warnings), the removal — the browser's `code.save` and `code.removeMethod`
switched to one `apply:` each, WS-E8.1's seam closed —, the package
registry (the manifests' names until `Smalltalk packages` lands with WS-B7.1) publishing
`#packageDefined` and `#packageRemoved`, every refusal a `CodeChangeRefusal` value (`compileFailed`,
`stale`, `refused`, `unavailable`, `notFound`) signalled as `CodeChangeRefused` or handed to
`apply:ifRefused:`'s block, a request inside a transaction refused before effect. D19's facilities
in `Kernel-Shared`: `WriteOnce` (ADR-019 K.1 realised in the facility: one cell, the rule in the
reading process inside the attempt when there is one, one `Transaction atomic:` of read-check-store
so the first store wins, `ImmutableError` on a later store, a private region-0 marker so `nil` is
bindable) and `SharedCache` with `SharedCacheEntry` (K.2: one linearizable write per bucket, a lost
fill allowed, never an inconsistent bucket, the deferred fill through `afterCommit:`). `Object`'s
class comment states §28.5's refusal of public `become:` (the method itself is WS-D7.1's, merged
first). `PackageManagerTest` (12 tests, the scripted one-writer interleaving among them),
`WriteOnceTest` (10), `SharedCacheTest` (9) and one `SystemChangeNotifierTest` test in
`Kernel-Tests`, and `ClassSideStateTest`'s three `once` legs, which skipped since WS-B7.1, running
over four `once` bindings of `ClassSideFormsFixture`; the registry starts from `Smalltalk
packages`; 1484 SUnit tests (1439 passing, 45 skipped) under each executor on the tree merged with
main 9826a9f — main's 1452 (1404, 48) plus the 32 new tests and the three `once` legs passing —,
every other outcome unchanged, the new suites green over 100 seeds under each executor (ADR-021
"Implementation notes of slice C8.1"). The class-definition
change is named `ClassSave`, B6.1's `Kernel-Compiler` having taken `ClassDefinition` for the header
model.

Slice WS-B6.3 (2026-10-24), the in-image compiler complete (ADR-021 B.1, B.4, B.5, F.1): the
bootstrap fixpoint over the whole corpus — every method of every class, each package's methods
compiled in the image as the callbacks of one `parallelCollect:` and compared serially — with 0
differences, about 20 s under the parallel executor on 15 workers against B.4's 60 s budget and 80 s
under the reference executor in release (`manytalk verify <corpus> <image> --fixpoint [--parallel]`,
so the release gate's step 2 runs); the class-side forms `local`, `dynamic` and `once` desugared in
the image (the forms read from the declarations record through the new immutable read
`classSideDeclarations`; the four F.1 golden cases reproduced, `tests/forms.rs` ported);
`ClassDefinitionReader` on WS-B7.1's declaration grammar with `tonel.rs`'s refusals; the headers leg
over every class with forms, rules and export projections in the browser's header; `Compiler
compile:in:classified:` — the browser's save — compiled in the image, its Rust twin kept as
`primCompile:in:classified:`. 1499 SUnit tests (1454 passing, 45 skipped) under each executor —
main's 1484, with C8.1, plus 15 in `Kernel-Compiler-Tests` — (ADR-021's "Implementation notes of
slice B6.3"). Next on the critical path: the gate's fixpoint step without its guard (WS-D7.2) and
round 3.

Slice WS-A11.1 (2026-10-24), the runtime's primitives for class definition, the registration fix and
the diagnostics (ADR-021 C.3, C.8, E.4 e, L.12, D.3, D.7, E.1, E.4 h): `Behavior primDefine:`
defines a class of any kind from an Array of header pairs, validated completely before effect —
`Object` as the superclass refused (row `R-1-01` complete and `passing`), a privileged-domain
superclass, a bound non-class name, shadowing names, the schema and the projection under the boot's
validators —, allocates the class objects runtime-protected with fresh unsealed region-0 bindings,
gives the class side the generated `initializeDeclaredBindings` the boot would generate from the
same header, character for character (B7.1's text; a subclass's for its inherited slots too), builds
the facilities that method would bind into region 0 from the rules — a literal, or a block as the
safe callable `asSafeCallable` makes; an expression rule refused — so the method never runs at run
time (C.8, a′), and answers the class unbound and unsealed; `privateSealDefined`, `primBind` (the
subclasses links and the sealed name in one publication, a new version rebinding), `primUpdate:` (an
added `local`, `dynamic` or `once` class variable regenerating the method),
`bindingAt:`/`classVariableBindingAt:` and `primRemoveKey:` complete C.3's set, every one refused
inside a transaction; M4's quadratic footprint registration is fixed as a defect (a sorted range
index per region, O(log n): 10 000 registrations in 81–82 ms through the primitive, 1.7 ms at the
tables, where main took 101.6 s; `family_costs`' `parks` back at 10 000 members); `methodDictionary`
and `subclasses` read one published version (L.12), proved by a writer-against-readers test under
both executors; `objectId`, `ownerOf:`, `collections` and `tagBudget` serve the inspector and the
baseline, and the lease records name their region (D.7). 1524 SUnit tests (1480 passing, 44 skipped)
under each executor — main's 1499 plus the 25 new tests and the one skip turned passing —, all 1524
passing in the fault-injection build; the whole-corpus fixpoint with 0 differences;
`ClassDefinitionTest`, `BehaviorSnapshotTest` and `InspectorPrimitivesTest` over parallel seeds
1..100; `Kernel-Tests` under GC stress 17 in a debug build under both executors; the interleaving
packages over reference seeds 1..100 unchanged; `family_costs --only scaling` with both ratified
regression checks holding (10.35× and 7.97×) and its absolute times about 5 % above main's with the
slice's binary over either image — code placement, the inline loop running none of the slice's code
—, the `Plain` loop +1.3 %, `tm_costs` and `tx_costs` within noise (ADR-021 "Implementation notes of
slice A11.1"). Next: WS-C8.2 builds `PackageManager`'s class definition, the classifier and the
new-version workflow on these primitives.

Round 2, WS-E8.3 (2026-10-26): the web tools' object inspector (ADR-021 D.3, D.4, D.9) over A11.1's
`objectId` and `ownerOf:` — `eval.evaluate`'s handle for a value with state, the session's table of
at most 64 inspected objects (a root of its task, the least recently handed out released beyond
the bound, handles never reused), `inspect.object`, `inspect.fields`, `inspect.id` (on request only,
`refused` for a value), `inspect.release` and the diagnostic `diag.owner`, every read under the
connection's task's own authority, an object it may not read answering `notReadable` and never its
contents; the **Inspector** menu item and the workspace's **Inspect it** (Ctrl/Cmd-I); the
`--inspect` browser leg, which the release gate's step 4 runs once WS-D7.2 wires it. Row
`R-21.1-08`'s test asserts the inspector's answers for another principal's object.
`inspect.elements` paging stays cut (D37, question 6). The `--attempts` leg's family check, which
failed under load on B6.3's machine, raced on the second member's mode; its doit now forces ADR-020
K.2's order (4 of 12 runs passed before, 18 of 18 after). 1536 SUnit tests (1492 passing, 44
skipped) under each executor — main's 1524 plus 12 `ToolSessionTest` tests —, all 1536 passing in
the fault-injection build (ADR-021 "Implementation notes of slice E8.3").

Slice WS-D7.2 (2026-10-27), the release gate complete (ADR-021 J.1, G.5 as amended, E.1, E.3, E.6,
I, A.2): `scripts/release-gate.sh` runs all ten steps with their real commands — the whole-corpus
fixpoint without its guard; the browser checks through `tools/browser_legs.py`, every leg of
`tools/browser_check.py` but the cut `--cancel`, each against a throw-away server of its own, the
session token kept out of every log and each leg judged by its summary, a leg the check does not
offer "not built yet"; the baseline through `tools/baseline_check.py`, whose contract for
`RESULTS.md`'s §34.4 section (the last section naming the baseline, its commit an ancestor of `HEAD`
with nothing measured changed since, every category of E.1 filled, the two ratified numbers and the
owner's target as checks) P1.1 and P1.3 write to, `--with-benches` rerunning the regression rows
under the measuring lock; the clean-machine quickstart through `scripts/quickstart-check.sh`,
README.md's block run line by line in a fresh clone with the developer's cargo home read-only and
offline, the serve line's round trips over a standard-library WebSocket client; the archive through
`scripts/package.sh --no-build`. F-34.3-187 gains M7's declaration route (a run-time exception
class's schema validated completely before the class exists, refused inside a transaction,
immutable afterwards) and F-34.3-186 its layout-change leg over `PackageManager`'s new versions,
skipping until WS-C8.2; the stage-6 soak selects C8.1's three suites; the statement states
`fileWrite` under `--sources-dir` as a fact. 1539 SUnit tests (1493 passing, 46 skipped) under each
executor, main's 1536 plus the three legs. The gate's rehearsal over 100 seeds (23 minutes) passed
every step but the three the round's state fails: `--edit`'s class-header half (WS-E8.2), the
baseline (P1.1, P1.3) and the CHANGELOG's `## [0.1.0]` (round 3) (ADR-021's "Implementation notes
of slice D7.2").

Slice WS-E8.4 (2026-10-27), the processes tool's last diagnostics, the server's cancel, the
error-report viewer and the sources directory (ADR-021 D.5–D.8; D37 questions 2, 6 and 9):
`diag.collections` (the collector's counters, a Collections section) and the lease records' named
`regionKind` and `regionId` (a Region column); `server.cancelConnection { pid }`, the listener
cancelling another tab's connection task through its table's capability — **Cancel…** on the other
connections' rows, the tab's own refused `ownConnection` —, the cancelled tab's evaluation ending
and the tab reconnecting; the failing evaluation's logical stack under the workspace's status line,
and under `serve` the unhandled-error reports of callbacks on the Transcript instead of standard
error; `manytalk serve --sources-dir <dir>` with `mt-net`'s `fileWrite`, confined to the Tonel files
of package directories one level under the granted directory, and the `SourcesWriter` actor
rewriting a class's file in place after every browser save and removal, so that `build` and `verify`
from the directory see the edit — the development loop closed (checked in Chrome on a scratch copy
of `corpus/`: one save rewrote one chunk, the copy built and verified, the rebuilt image ran the
saved method); the export leaving out the generated `initializeDeclaredBindings` and rendering
`#type` through the new primitive `behaviorInstanceShape`; `Json`'s string rendering over bytes (a
package export from beyond its step budget to 3 s). 1549 SUnit tests (1505 passing, 44 skipped)
under each executor on the tree merged with main 2fbb428 (WS-E8.3) — main's 1536 plus 13 —, all
passing in the fault-injection build (ADR-021 "Implementation notes of slice E8.4"). The cut
operations (`diag.workers`, `lifecycle.actors`, the `--cancel` leg) are known limits in
`docs/web-tools.md`; class and package editing (E8.2, which calls the writer's hooks) remains.

Round 2, WS-C8.2 (2026-10-27): class definition, the classifier and new versions in `PackageManager`
(ADR-021 C.2–C.6, C.8, F.3, F.5, F.6) — the one writer now applies `ClassSave`, `ClassUpdate` and
`ClassRemoval` over A11.1's primitives. A class of any kind — identity, value, abstract value,
exception — is defined into a package of the registry (never a kernel package): every method
compiled first, in the image, against the class that does not exist yet (`ScopeAnalyser
forDefinition:superclass:meta:`; by `parallelCollect:` from eight methods on), any failure refusing
the whole change before effect with every failure listed, then `primDefine:`, the methods, the
class-side `initialize`, the seal, `primBind`, `#classDefined`; a class-side `initialize` storing a
fresh identity object is refused with C.8's text. `PackageManager classify:against:` compares a
header with the class row by row as C.4's table reads and answers a `Classification` (no change,
ordinary, descriptor-changing, refused; the deciding properties, whether a new version is possible,
the subclasses that prevent it) — every corpus class's own header is no change, its `#type`
compared with WS-E8.4's `Behavior >> instanceShape`. Ordinary header changes apply in place
(`#classChanged`); a new version recompiles the class's methods from their sources against the new
definition, rebinds the name and retires the old class with its descriptor, values and hash
(`#classVersioned`; refused for a class with subclasses, D37 question 12); a removal goes through
the new `Smalltalk removeKey:` (`#classRemoved`). `manytalk lint` checks every class and package
comment and that only `Behavior`, `Class`, `ValueClass` and `SystemDictionary` declare the
code-modification primitives (the corpus already complied). WS-D7.2's two F-34.3-186 legs pass
over the manager. 1585 SUnit tests (1541 passing, 44 skipped) under each executor — main's 1552
plus 33, the two legs passing where they skipped —, all 1585 passing in the fault-injection build;
the whole-corpus fixpoint with 0 differences; both classes over parallel seeds 1..100 and
reference seeds 1..20 and under `MANYTALK_GC_STRESS=17` under each executor (ADR-021's
"Implementation notes of slice C8.2"). Next: WS-E8.2 builds the browser's class and package
editing on these changes.

Round 2, WS-E8.2 (2026-10-27): the browser's class and package editing — the editing half complete
(ADR-021 D.1, D.2, D.6, D.9, C.3–C.7). `ToolSession` answers `code.classify` (the dry run Save makes
first: no change, ordinary, descriptor-changing or refused, the deciding properties, whether a new
version is possible, the subclasses that prevent one), `code.defineClass` (a class of any kind
defined with its methods, a header change in place or refused with its classification, a new version
with the old class retired), `code.removeClass`, `code.definePackage` and `code.removePackage`, each
one `PackageManager apply:`, every refusal before effect on D.1's tags; retired classes are listed
with their version and reached read-only by their identity hash, the run-time packages listed
without a class, the generated `initializeDeclaredBindings` derived and refused, `code.save`'s
boundary-capture warnings filled. `<mt-browser>` edits a class's header and comment in its class
pane — Save classifies first, an ordinary change applies in place, a descriptor-changing one offers
Create new version or says why there is none, naming the subclasses —, with New class…, New package…
and Remove… in the lists' tool bars, retired classes marked and read-only, Ctrl/Cmd-I in the editor.
Under `--sources-dir` every class and package change rewrites its Tonel files. `--edit` is D.9's
whole leg (`edit.complete` true), which the release gate's step 4 needed. 1597 SUnit tests (1553
passing, 44 skipped) under each executor — main's 1585 plus the 12 new `ToolSessionTest` tests —,
all 1597 passing in the fault-injection build (ADR-021's "Implementation notes of slice E8.2").

Round 2, WS-H1.2 (2026-10-27): the release documentation brought up to what is built on main
c69f0da (ADR-021 H, the plan of H1.1's notes): the README's pointer to the staged-conformance
statement and, after the Quickstart block, `serve --open` and the browser's editing; `SECURITY.md`'s
code modification through the tools, `server.cancelConnection` and the collection diagnostics;
`CONTRIBUTING.md`'s gates and the release gate's flags; `docs/development.md`'s repository map,
crates and conventions; `docs/architecture.md`'s phase 3 reached as a mechanism and a fixpoint and
its new §9, the web tools and the code-modification path; `docs/getting-started.md` for 0.1 — the
archive, the lookup order, the class-side forms in standard Smalltalk first, the inspector, "Edit
in the browser", what 0.1 leaves out —; `docs/glossary.md`'s M7 terms; the decision queue's items
11 and 12 read as decided; `manytalk`'s command table; nine Markdown lines that began with `>>`
rejoined and `tools/docs_check.py`'s rule against them. The CHANGELOG's 0.1.0 section is drafted
for round 3, which also writes what waits for the baseline (WS-P1) and WS-A11.2: the README's
baseline pointer, the tag budget's horizon, the closed milestone. Documentation only: the suite
counts are unchanged (1597 SUnit tests, 1553 passing and 44 skipped, under each executor).

Round 2, WS-A11.2 (2026-10-27): closed children toward M4 parity (ADR-021 E.4 d, D37 question 3;
ADR-020 D.1, C.2, J.3, K.4 and Q.2 as amended at the end of that record). E.4 (d)'s three local
bottlenecks first — no clock read at an unscripted pass unless a trace is recorded, the verdict
filter's cheap mix in place of SipHash, a member's first chunk of 32 words —; the family model
extended with the acceptor's role and the owner's sleep and checked at its full bound (179 193 347
states, three new seeded defects); then Q.2's first lever: under the parallel executor with no
script a member's hand-in takes the family's acceptor's role and establishes its own and its
successors' successes, the owner woken only for failures, invalidations, dooms and what touches the
parent's record, the reference executor and scripts unchanged. The profile then asked for
contention fixes, kept one at a time when the target moved: the slots striped, a member's mode from
the frontier, a transactional driver claiming one position at a time, the family through the
worker's operation cache, the hot shared locks trying before they block (macOS's mutex convoyed),
and a member waiting up to 30 µs for its establishment before it parks (after a short body, on a
pool that fills half the window). A larger window, a delta snapshot and moving the relabel off the
establishments' path were measured and not kept. G.5's 10 µs bodies inside one transaction reach
6.02× the inline loop on 15 workers (1.90× on main 5f857e2) — below the owner's 8×; the bound left
is the acceptor's holder, one member establishing a position at a time in about 1.5 µs, and the
next lever takes each shared lock once per run of establishments —; the ratified checks hold
(10.39× outside a transaction, 8.91× for 100 µs bodies inside one). 1597 SUnit tests (1553 passing,
44 skipped) under each executor, as on main, all 1597 in the fault-injection build; the transaction
selection over parallel seeds 1..100 and under `MANYTALK_GC_STRESS=17` under each executor; the
family model at its full bound (ADR-021's "Implementation notes of slice A11.2").

Slice WS-P1.1 (2026-10-24 to 2026-10-27), the §34.4 baseline's first pass (ADR-021 E.1–E.5, E.4 h):
every category of E.1 has a number on the M7.0 base, in `crates/mt-conformance/benches/RESULTS.md`'s
section "The §34.4 baseline, pass 1". The benches of M5 and M6 rerun against their records — the
`Plain` loop 9.4 % slower than e4b4bfb's, which the same binary over C8.0's smaller corpus recovers
(the image's growth, M7.0's method-cache finding), a transactional read 2–3 ns dearer since M6, an
exported failure 2–3 µs, the rest within noise and D.8's rule unchanged —; two new benches,
`sched_costs` (a future's overhead 4.1 µs, `childCreate` 1.7 µs, an `under:` plan 14–263 µs to build
in Smalltalk at every establishment) and `gc_costs` (0.35 ms of pause per MB live, nearly flat in
the workers; live obligations and the roots that follow a peak small against it). The two ratified
checks hold (10.17× and 7.86×); the owner's target of 8× for 10 µs bodies inside one transaction
stands at 1.79× on this pass's tree, the gap WS-A11.2 narrowed to 6.02× (its notes; D38). The tag
budget's horizon (E.4 h): a child spends a tag when it allocates and none is reissued before M8, so
G.5's program with allocating callbacks exhausts a lineage in 1.9 hours on 15 workers, the stage-6
soak in 282 hours, a browser session in decades. Pass 2, after WS-A11.1's merge and macOS 27.2,
measured the rows that read its counters, `parks` with 10 000 members (80–101 µs a park, growing
with the family), the checks and the `Plain` loop with 4ff745d's binary beside the merged tree's.
Nothing decided: E.4's experiments and rules are slice P1.2's; P1.3 measures the release candidate.

Round 2, WS-A11.4 (2026-10-27): D38's one more lever, built and measured, not kept (ADR-021 D38, E.4
d; ADR-020's amendment, "As built by slice A11.4"). The runs of establishments were built as D38
names them — a holder of the acceptor's role recording up to *b* successes with each shared lock
taken once for the run — and as a variant that publishes each position first; neither moves G.5's 10
µs bodies inside one transaction on 15 workers, so by E.4 (d)'s rule the runtime stays main's. D38's
number is **6.04×** the inline loop, below the owner's 8×: the measured value becomes 0.1's check
for the row (`tools/baseline_check.py` checks it at at least 5×, the margin the ratified checks
keep) and the remaining levers go to M8. The bound is no longer the holder, whose runs average 1.7
to 2.7 positions as it catches up with the frontier's running candidate, but the operation's supply
of drivers — about 11 live for 15 workers while about 8 ready positions wait some 15 µs for one, the
row flat from 11 to 15 workers — and the cost of members waiting for their turn (ADR-021's notes of
slice A11.4). The ratified checks hold (10.45× and 8.97×). A11.2's slower rows over six environment
sizes: noise but `parks`' window-16 row on one worker, 1.0 % slower. 1597 SUnit tests (1553 passing,
44 skipped) under each executor, as on main.

Round 2, WS-P1.2 (2026-10-27): the §34.4 baseline's experiments decided by their rules, and the
release profile written out (ADR-021 E.4 a, b, c, f, g and F.4; RESULTS.md, "E.4's experiments and
the release profile"). Built: `#[inline]` on the heap accessors a shared read crosses crates for —
it recovers 109 % of thin LTO's gain on the shared reads, so E.4 (c) adopts it and not thin LTO;
C.1's `Plain` loop 14.2 % faster on main as it stands, round 1's in-attempt cost gone —, the release
profile in `Cargo.toml` (`lto = false`, Cargo's defaults made explicit, and `[profile.profiling]`)
and the `barrier-stats` measuring build. Decided: the barrier's caches stay direct-mapped
(collisions at most 0.000 49 % of the probes, against 0.5 %); the home-tag flag is dropped (2.3 % on
`Plain` on the merged tree, 0.9 % before, but G.5 2 % slower); the ASCII mark (18.3 % at 16 K, over
10 %) and the worker-local subdivision batch (69.5 % of the compute-only speed-up on 15 workers,
under 90 %) go to slice A11.3; no peak-following root reaches 5 % of a pause; F.4 adopts nothing;
`parks`' growth with the family is every access walking all the family's grants, named for M8. 1600
SUnit tests (1556 passing, 44 skipped) under each executor, as on main.

Round 3, WS-K7 (2026-10-27): the five small defects rounds 1 and 2 recorded in other slices' files,
fixed with a test each before the release candidate is cut (ADR-021's notes of slice K7). A reader
of the CLI's output that closes early ends the command quietly, with exit status 141, instead of a
panic; `PackageManager`'s method changes refuse a name bound to no class — a removed class, a name
whose versions were all unbound — as a missing class, and the classes of a package come from the
global table instead of the class hierarchy (a package removal 7.5 → 3.4 ms in release, 11.6 →
1.0 s under the collector stress); `MethodCompiler warningsFor:in:` reads the declarations of the
method's own sends, the browser's table moved into Kernel-Compiler (0.13 s → 9.5 ms in release,
282 → 5.6 s under the stress); the release archive carries `spec/` and `CONTRIBUTING.md`, and
`scripts/package.sh` fails on a link of the staged Markdown the archive cannot resolve. 1600 SUnit
tests (1556 passing, 44 skipped) under each executor, main's 1597 and three new ones; all 1600 in
the fault-injection build; the whole-corpus fixpoint at 0 differences.

Round 3, WS-A11.3 (2026-10-27): the ASCII kind, E.4 (b)'s remedy, built and measured again
(ADR-021's notes of slice A11.3; ADR-001's amendment, ADR-005's notes "runtime layout version 9").
Completion records in the header's format kind that a byte value's bytes are all ASCII — the sixth
kind of FORMAT bits 8–13, `variableByteAscii`, written once and read as `Bytes` by everything but
`String >> at:` and `size`, which answer such a String in constant time. E.4 (b)'s measure, the
prefix check's share of the ASCII loop at 16 K, falls from 19.3 % to none (at most 10 % asked):
an ASCII `at:` at 16 384 characters costs what one at 16 does, 177 ns; non-ASCII strings,
`tx_costs` and `family_costs` unchanged within the noise, the ratified checks holding. The kind is
33, the bytes kind with FORMAT bit 13 set, so that the runtime decodes formats with the old code (a
first build with kind 5 cost every slot access 3 % on `Plain`). Runtime layout version 9 (an older
binary would read the kind as a corrupt header); the whole-corpus fixpoint compares the kind
between the two compilers' literals, 0 differences. 1605 SUnit tests (1561 passing, 44 skipped)
under each executor, main's 1600 and `AsciiKindTest`'s five; all 1605 in the fault-injection
build.

Round 3, WS-A11.5 (2026-10-27): fresh subdivisions without the authority tables' write lock (ADR-021
E.4 f, kept by its rule; ADR-002's amendment). A structured child's first allocation under its
default allocation lease takes its fresh subdivision's record from its worker's batch of reserved
subdivision records — 64 tags reserved at a time under one write lock, the batch held by the
worker's thread — and the tables answer the record by its tag as one of their map; a record moves
into the map before anything would change it, and ends and retires in its slot under the read lock.
Callbacks that allocate one small object reach 100.0 % of compute-only callbacks' speed-up on 15
workers (70.2 % before; batches of 16 reached 92.6 %, of 256 103.3 %), D38's row and the ratified
checks hold (5.61×, 9.66×, 8.45×), and no `tx_costs` or `family_costs` row is slower beyond its
spread over environment sizes or on code the slice leaves alone, once the batch was held by the
worker's thread (in the interpreter it cost the dispatch-bound loop up to 9 % at one environment
size, as an unused field of its size did) and `AuthorityTables::subdivision` stayed a call (inlined,
it slowed `family_costs`' `parks` rows by 1.3–1.8 %; as a call they run 2.4–5 % faster). The tag
budget stays exact, its remaining fewer by the batches' unused tags (at most the workers times 64).
1606 SUnit tests (1562 passing, 44 skipped) under each executor, main's 1605 and one new one; all
1606 in the fault-injection build.

Round 3, WS-P1.3 (2026-10-28): the §34.4 baseline ManyTalk 0.1 publishes, measured on the release
candidate 554287f (ADR-021 E.3, E.6; `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.1: the
§34.4 baseline (release candidate 554287f)", the section the release gate's step 5 reads). Every
category of E.1 rerun on the candidate with main 32e8193 alternating beside it where a build
comparison tells code from session, and read against pass 1 through P1.2's tables of builds: every
image-level row where `#[inline]` put it (C.1's `Plain` loop 12.8 % below ADR-019's base, where pass
1 stood 9.4 % above), the closed children where round 2 left them (a member 0.80 µs on one worker),
A11.3's ASCII kind and A11.5's batch measured again (the prefix check's share −5.9 %; allocating
callbacks at 95–99 % of compute-only callbacks' speed-up on 15 workers), E.4 (a)'s counts on the
candidate (collisions at most 0.000 70 % of the probes). The release gate's three checks hold:
10.17×, 8.79× and, for D38's row, 5.68× and 5.82× in two sessions against its 5×;
`baseline_check.py` passes with and without `--with-benches`. The tag budget's horizon moved with
A11.5's faster allocating callbacks: 1.3 hours on 15 workers (1.9 in pass 1), the statement's known
limits updated. Documents only (the suite counts are the candidate's: 1606 SUnit tests, 1562 passing
and 44 skipped, under each executor).

Round 3, WS-K8 (2026-10-28): the release gate's first 1000-seed soak stayed 74 minutes in
`PackageManagerTest>>testTwoProcessesClassDefinitionsNeverInterleaveInTheManager` (ADR-021's notes
of slice K8). No turn was wedged: with the soak's classes reproduced, every seed passed, in about
four seconds, because the test's check that one class bears the name sorted every linked class by
name (`Smalltalk allClasses`), and a class removed or replaced stays linked (§28.6.6), some 29 000
of them after the earlier tests' 1000 seeds. The check counts the name among `IdentityObject`'s
subclasses, where both definitions put a class: 40 ms a seed at 28 000 classes, 3.8 s before. One
assertion of one test changed; the runner's question — noticing a leftover that outlives its
grace — answered with a recommendation, nothing built.

Round 3, WS-K9 (2026-10-28): the browser's panes, after the owner's finding that the class
definition's and the comment's grips did not resize them (ADR-021's notes of slice K9). Every text
area of the tools had a grip, and a pane that grows with the window takes its share of the space
whatever height a grip sets. The class pane's definition and comment now share its height through a
divider, the *Comment* row between them — a focusable separator the pointer drags and Up, Down,
Home, End and Enter move (the WAI-ARIA window splitter) —, the tool bar under them fixed; the method
editor, the export's text and the workspace's text, each the one pane at its tool bar, fill their
space without a grip. `tools/browser_check.py --edit` checks the divider's drag and keys, both
panes' minimums and the fixed bars.

Round 3, WS-P1.4 (2026-10-28): the §34.4 baseline re-checked on the release tree 9b2c121 (ADR-021
E.3, J.1 step 5; `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.1: the §34.4 baseline,
re-checked on the release tree (9b2c121)", now the section the release gate's step 5 reads), after
K8 and K9 had made `baseline_check.py` ask for a re-measure. A targeted re-check, by the
integrator's decision: the release binaries are the candidate's byte for byte, so what the image's
two changes can move — the checks, the soak's composition and the horizon, the collector over 21 KB
more heap, E.4 (a)'s counts over the suite and the soak — was measured again, the candidate
alternating beside the release tree, and every other row carried over with its reason. The three
checks hold: 10.26×, 8.81× and, for D38's row, 5.72× against its 5×. K8's fix runs the stage-6 soak
17.6 % faster (1.95 s a seed against the candidate's 2.37 beside it), so its tags come faster: its
horizon is 276 hours, eleven and a half days of soaking instead of two weeks, and the statement's
known limits say so. Nothing else moved beyond its spread. Documents only (the suite counts are
main's: 1606 SUnit tests, 1562 passing and 44 skipped, under each executor).

Round 3, WS-P1.5 (2026-10-28): ManyTalk 0.1 on a second machine, the owner's request before the tag
(ADR-021's notes of slice P1.5; `crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.1 on a
second machine: §34.4's categories on an Apple M3 Ultra (studio1, 36770fa)", which is not the
baseline). On studio1, an Apple M3 Ultra with 32 cores that had never built ManyTalk, a clone of the
release tree from GitHub ran the README's Quickstart as written, every line passing in 78 s, and the
release gate at 1000 seeds passed every step but one: step 5's rerun of the regression rows read
D38's row at 4.50× on 15 workers, under its 5×, the ratified rows at 11.10× and 11.35×. The
measuring there — the six benches as P1.3 ran them, on 15 workers and on studio1's own 23 and 31 —
finds one core 10 to 21 % slower than the release machine's, what is parallel scaling further (G.5's
10 µs bodies 17.05× on 31 workers), and D38's row at 4.2 to 4.8× from 15 workers to 31: a family's
serial establishment, about 2.5 µs a member on the M3 Ultra's two dies, bounds it from 8 workers on.
The browser legs ran from the release machine's Chrome against servers on studio1 through an SSH
tunnel, all seven passing. Documents only; no code changed (the suite on studio1: 1606 SUnit tests,
1562 passing and 44 skipped, under each executor).

Round 3, WS-A11.6 (2026-10-28): an A/B experiment on the parallel workers' idle wait, the owner's
approved experiment — its switches on the slice's branch only, nothing adopted (ADR-021's notes of
slice A11.6; `crates/mt-conformance/benches/RESULTS.md`, "The workers' idle wait on macOS: an A/B
experiment (slice WS-A11.6)"). Neither the owner's jitter of each worker's park and polls nor hot
workers nor `QOS_CLASS_USER_INTERACTIVE` brings D38's row to its 5× on studio1 (at most 4.89× on 15
workers, in one of two sessions), and polling slows it on both machines; no wake is late or lost and
no efficiency core runs it. The operation keeps about twelve workers busy on either machine, which
macOS fits onto one die, bounded by the family's serial establishment; studio1 spends about 25 %
more CPU on it, and the gap in D38's row also depends on the doit — the release machine runs the
check's top-level operation a quarter faster than one inside `collect:`, and on studio1 a process's
first operation pays 5 to 18 % over its later ones.

Round 3 (the integrator, 2026-10-28) closed M7. The CHANGELOG's 0.1.0 section is cut (ADR-021
G.6): M0 to M7 condensed, with the known limits of 0.1. The release gate's first run over 1000
seeds (4f3c8d6) failed two steps, each a finding fixed since — the soak's slow seeds in one test
(WS-K8) and the archive's links to `RESULTS.md` (1d87455) —; WS-K9 fixed the browser's panes after
the owner's finding, and WS-P1.4 re-checked the baseline on the release tree. On main 36770fa,
pushed, the gate passed every step in 1 h 44 min (`scripts/release-gate.sh --seeds 1000
--with-benches`; docs/conformance.md "At M7's close"): the stage-6 gate over 1000 seeds with all
286 rows of stages 1 to 6 under both executors, the fixpoint at 0 differences, the statement, the
seven browser legs, the baseline with its three checks rerun, the quickstart on a fresh clone,
`scripts/check.sh`, the version and the archive. On a second machine, a clean installation from
GitHub on an Apple M3 Ultra (WS-P1.5), every step passed but step 5's bench rerun of D38's row
(4.50×), which the A/B experiment of slice WS-A11.6 traced to the family's serial establishment,
not to the workers' idle wait (ADR-021 "Verification at M7's close"). ADR-021 was accepted as built
on 2026-10-28 (D39), the three regression checks binding the release machine; ManyTalk 0.1 is
tagged `v0.1.0`.

### M8 Restricted Level 0 as a flagged experiment

Specification stage 7 (§34: "pure or otherwise readily validated computations and deferred
references"), built as a flagged experiment (D3): `--level0`, a session switch off by default, under
which a send whose checked effect summary is pure or immutable-read with resolved operands runs on a
helper worker as a speculative attempt, its result a deferred reference the continuation observes
at the first use or barrier, a dropped attempt re-executed inline; kept only with a measured §34.4
win, or the flag goes and the branch stays. From M7 (ADR-021 "Verification at M7's close", D38,
D39): the owner's target row's levers — the operation's supply of drivers, the members' wait for
their turn, lock-free claims — and the family's serial establishment that binds it, under its check
on a two-die M3 Ultra (WS-P1.5, WS-A11.6); the checks measured warm, over several operations of one
process; a literal `under:` plan built once; `parks`' range grants indexed by slot; the tag census
and the reissue of retired tags (D37, question 10); `inspect`'s rebuilt registry, the test runner's
soak line and per-test budget, the cuts to 0.1.x (D37, question 6), step 5's machine rule.

Progress (2026-10-28): started with a design round. ADR-022 (Proposed; its open questions the
owner's, defaults applying until decided) fixes the flag and the statement's change (its section A),
the summary as runtime guards in the helper's mode with a static candidacy summary computed at the
method cache (B), the attempt as a scheduler entry run by a helper in a `Speculative` mode over a
reused `Attempt` record, accepted at observation after an epoch check and otherwise rewound to the
send and re-executed inline there (C), the deferred reference on the issuing frame's stack and
temporaries only (D), the barriers as resolve-first operations enforced in a `Level0` continuation
mode (E), the differential oracle as program-level digests against `--reference` without the flag,
with a deterministic form under `--reference --level0` for the two stage-7 rows (F), the §34.4
measurement and the proposed rule — the flag kept, off by default, when the 4-way kernel of 100 µs
bodies reaches 2× on 15 workers with the flag-off rows holding (G) —, scheduling and progress (H),
collection and the epoch (I), the fourteen hand-overs decided (J: nine in a slice, one folded, three
recorded, one the record itself), the stage-7 plan and gate (K), the streams and rounds (L: a
vocabulary slice M8.0, then WS-L — Level 0, the critical path —, WS-A12, WS-B8, WS-D8, WS-E9, WS-P2
and WS-H2 in two rounds, and an integrator's round 3 with the owner's go/no-go), the release as
0.2.0 if the flag is kept and 0.1.1 otherwise (M); size L. Merged Proposed on 2026-10-29 (f5e4d39)
after an independent review (eight findings, all accepted) and its re-check; the owner decided its
twelve questions the same day, every one as proposed (D40). Slice M8.0 (2026-10-29) built the
vocabulary, nothing of which speculates: `--level0` parsed and read (`RuntimeDiagnostics
levelZeroMode` answers `#restricted` under it), the skeleton modes and `run_for`'s dispatch, the
attempt table and the helper entry's functions called by nothing, the deferred oop's encoding, the
candidacy summary, the stage-7 vocabulary with an empty plan and the statement's split lists
(ADR-022 "Implementation notes (M8.0)"). Merged on 2026-10-29 (9e0b819); round 1 launched the same
day with the seven slices of L.4 and, by the owner's decision D42, an eighth, WS-E9.0: durable tool
sessions in the browser.
Slice WS-H2.1 (2026-10-29) wrote M8's documents ahead of the code — the development guide's stream
table, the architecture's section 7, the glossary's Level 0 terms, the reference mode's
deterministic form, each part marked in progress until its slice merges — and the documents' plan
for round 2 and the release (ADR-022 "Implementation notes of slice H2.1").
Slice WS-D8.1 (2026-10-29) changed the statement's Level 0 row (off by default, one entry point,
the session flag) with `R-21.1-01`'s text and tests, planned both stage-7 rows with 43 skeleton
tests in `Conformance-LevelZero`, gave the soak's lines each test's wall time, a per-test budget
and a report of leftover turns, and put D39's machine rule in `baseline_check.py` (ADR-022
"Implementation notes of slice D8.1"). Slice WS-E9.0
(2026-10-29) built the durable sessions: a session id the tab keeps reattaches a reload to its
session, two processes per session — a front process serving the socket and every tool, an
evaluator actor running the evaluations and holding the inspector's objects —, a detached session
living a minute and while its evaluation runs, a newer tab taking the session over, the workspace
busy with a busy cursor during an evaluation, which the Processes view cancels, and the workspace's
text and the browser's selection kept (ADR-022 "Implementation notes of slice E9.0").
ADR-023 (Proposed, 2026-10-29, revised after its independent review), written in a design round
during round 1 by the owner's decision D44, designs weak references in two steps: W1, the corpus
concept — `WeakArray`, `WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary`, their
contract final while every entry is still held strongly —, opening round 2 as slice WS-W1.1; and
W2, the runtime that makes it weak — the collector's weak policy at runtime layout version 10,
ephemerons, the weak symbol table and the reclamation of unreachable idle actors —, as slices
WS-W2.1 to WS-W2.3 in round 2 after WS-A12.3, gating only P2.3's baseline and the release gate.
In round 1, slice WS-L1.1 built the mechanism behind the flag — candidacy, the attempt on a
helper worker, acceptance and the rewind, the barriers, the guards, the predictor, the counts —
every answer the flag-off one (ADR-022 "Implementation notes of slice L1.1").

Slice WS-B8.1 (2026-10-29) builds a literal `under:` plan once: written as a literal Symbol array
it compiles in both compilers to a capture-plan literal, the plan `CapturePlan snapshotting: #(…)`
answers, held in the literal frame (no opcode, verifier, image-format or layout change; the
fixpoint 0 differences over the whole corpus), a future under an empty plan 2.50 µs against 13.50
(`childCreate` 1.50), eight names 3.75 against 199; `manytalk inspect` prints
`speculable methods: 5607 of 6573` (ADR-022 "Implementation notes of slice B8.1").

Slice WS-A12.2 (2026-10-29) indexes the grant table by slot: range grants apart from a region's
subtree grants, an object's range parts ordered by first slot, the admission's pairwise check a
sweep over sorted ranges. `parks`' cost a member at 10 000 members stays within the 2 000
members' (a park 1.3 µs against 1.0 on one worker, where main 698a839's grows from 16.0 to 81.3),
and the rows that must not move hold within their spread (ADR-022 "Implementation notes of slice
A12.2").

Slice WS-A12.1 (2026-10-30) built D38's three levers for the owner's target row — drivers waiting
on their operation with the supply raised, members settled by their establisher, a lock-free claim
word — and keeps none: none moves the row beyond its spread (5.74× on 15 workers, its check at
least 5×), and starting every position as it becomes ready makes the family's serial establishment
dearer (ADR-022 "Implementation notes of slice A12.1").

Slice WS-P2.1 (2026-10-29 and 2026-10-30) built M8's two instruments — `level0_costs`, G.1's seven
sections of restricted Level 0's costs and gains, the flag on against the flag off, and the checks
measured warm (`family_costs --only scaling --warm`, which `baseline_check.py` reports beside the
cold numbers) — and measured the flag-off §34.4 baseline's pass 1 on M8.0's base 9e0b819, the
baseline the gate reads from now on: the checks 9.99×, 8.41× and 5.76× (warm 10.73×, 8.57×, 5.76×),
every category within its noise of the release tree's but G.5's inline loops, 2 to 7 % faster on
M8.0, and a member inside a transaction, 0.05 µs dearer; and the flag's idle cost, +0.69 % on C.1's
loop (ADR-022 "Implementation notes of slice P2.1").

Round 1 closed on 2026-10-30 (main c75a80c). The owner then decided D38's row (D46: the check stays
at least 5× cold, the 8× target closed for 0.2) and ADR-023's eleven questions (D47: nine as
proposed; a weak structure refuses values at the store; the test runner relies on weak references,
W2.3 ending its close of idle actors; 0.2.0 whether or not the flag is kept), and gave the word for
round 2. It started from the commit recording them with WS-L1.2, WS-A12.3, WS-D8.2, WS-E9.1,
WS-E9.2, WS-W1.1 and WS-B8.2 (the in-image parser's quadratic `unquote:`, which round 1 handed
over); WS-P2.2 follows L1.2, WS-W2.1 to WS-W2.3 follow A12.3, and WS-H2.2 the slices whose documents
it writes.

Slice WS-B8.2 (2026-10-30) makes the in-image compiler's literals cost time linear in their length
whatever their characters: a string's and a symbol's value is decoded once from the scanner's UTF-8
bytes and a literal frame's sharing key written into a `StringBuilder`, where unquoting the decoded
text and concatenating with `,` indexed a non-ASCII `String`, quadratic in its length. The values
are unchanged and the fixpoint finds 0 differences; `WebAssets` parses in 0.25 s where it took
1.8 s, and `CorpusParseTest`'s last group in 0.6 s where it took 2.2 s (ADR-022 "Implementation
notes of slice B8.2").

Slice WS-W1.1 (2026-10-30) built weak references' corpus concept, W1: `WeakArray`,
`WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary` in `Kernel-Collections`, their
contract final in their class comments while every entry is still held strongly, identity only,
values refused at the store (D47), the derived collections strong snapshots, open addressing with
a sealed empty marker and tombstones; every reader — the Tonel reader, the boot planner,
`ClassDefinitionReader` and the run-time definition — refuses `#weak` and `#ephemeron` until
WS-W2.1 and WS-W2.2 and a subclass of `WeakArray` or `Ephemeron` in M8; 88 tests, simulated clears
through every probe path among them, none asserting that an unheld entry survives; layout 9 kept
(ADR-023 "Implementation notes of slice W1.1").

Slice WS-E9.1 (2026-10-30) gave the browser a method menu: Implementors and Senders of a method's
selector open a list above the source pane that browses each method, over the tool operations
`code.implementors` and `code.senders` and a selector index `PackageManager` builds at a session's
first query and maintains at every change it applies — built again after any other modification, so
that every answer is exact —; and `manytalk inspect` takes 0.3 s in a debug build instead of 12, the
primitive names read with each method dictionary once and the registry built once (ADR-022
"Implementation notes of slice E9.1").

Slice WS-L1.2 (2026-10-30), round 2's critical path, completes restricted Level 0's policy and its
deterministic form: the predictor credits an attempt's overlap for what it ran while its owner was
busy — a wait shared with a later attempt, or after a run of 30 µs beside the owner, is no zero
overlap, so an n-way kernel's first observation no longer suppresses its method, while the thrash
workload stays suppressed —; a suppressed method carries a suppression bit in its method cache
byte, counted down without the predictor's lookup, and none at all once suppressed until the code
changes; `RuntimeDiagnostics withoutLevelZeroDo:` turns candidacy off for a block's extent;
`RuntimeDiagnostics attempts` lists the live Level 0 attempts; and a script's hold at a Level 0
checkpoint holds — a helper's attempt by its entry in the hold list, which the release re-offers
(F.4's reading, model-checked first) —, so every test of `Conformance-LevelZero` runs under the
flag but the three that wait for WS-D8.2; a held attempt never outlives its owner (GC stress's
finding, model-checked as property (O)). Its hold: on 15 workers the 100 µs four- and eight-way
kernels run 3.09–3.26× and 3.11–3.14× faster with the flag (main 1.06–1.08× and 1.47–1.61×), the
thrash rows within 1.01×, and the idle `Plain` loop costs 2.08 % under the flag (main 0.81 %):
G.5 (ii)'s 2 % at risk, a layout reading with its lever named for WS-P2.2's table (ADR-022
"Implementation notes of slice L1.2").

Slice WS-L1.3 (2026-10-30), L1.2's follow-up, measured two levers for that idle row against main
4af8938 in two quiet windows. The first took the hold's arms out of Level 0's hot loop; the second
made a send fail fast on a full attempt table, WS-P2.2's finding. Both were reverted by their keep
rules, so the slice changes no code. On a quiet machine L1.2's code costs 0.00 % on the idle
`Plain` loop (0.26 % in the second window), so the 2.08 % of L1.2's hold was that session's
layout and noise. The fail-fast cut the full-table path by a third (55–60 against 80–90 ns a send)
but moved the `Plain` loop's times about 0.5 %, a layout difference between the binaries (ADR-022
"Implementation notes of slice L1.3").

Slice WS-L1.4 (2026-10-30) adopted that second lever, the fail-fast on a full attempt table, once
WS-P2.2's Hold 2 had measured it at a same-length source path. The full-table idle row went to
+1.37 % under the flag from +3.03 % (about 60 against 86 ns a send), every other idle row within
−0.6 to +0.3 % of main's; L1.3's +16 ms was the path length. On P2.2's Holds 6 and 7 it also set
the predictor's floor to 15 µs (30 before): the eight-way 10 µs kernel runs 1.86× on 15 workers
where it ran 1.01×. A back-off cap of 2 was tried and not kept (10 stays): its corpus gain was not
confirmed beside the floor, and it cut the kernel to 1.67×. Round 3 keeps four WS-L questions:
- the floor measured on the attempt's own run, not from issue to completion;
- one back-off cap serving guard drops and zero-overlap lessons alike;
- a candidate whose receiver is never admissible, which the predictor never learns of
  (`OrderedCollection >> roomFor:` in the `Plain` loop);
- a slot held by a long-lived frame (D.5).

(ADR-022 "Implementation notes of slice L1.4").

Slice WS-A12.3 (2026-10-30) issues retired tags again by proof: a full collection notes the tag of
every object it keeps in a census over the issued range, and inside its round the authority tables
free the retired tags no live object carries, with every authority cache flushed; a free tag goes to
the next creation — a worker's batch takes a run of them — before the high-water mark grows, while a
retained alias's tag stays retired and the alias keeps failing. The tag budget bounds the tags held
at once, and 0.1.0's horizon becomes the longest interval between two collections an allocating
workload may run; A11.5's batches keep their retirement scan (ADR-022 "Implementation notes of slice
A12.3").

Slice WS-E9.2 (2026-10-30) ships the web tools' cuts to 0.1.x and the Workers column (D43): each
worker publishes the process it runs, a relaxed word read by the diagnostics only, so that the
Processes view counts for each process the workers running it, its speculative attempts and its
structured operations' members — an evaluation's `parallelCollect:` over fourteen members on
fifteen workers reads 14, "15 of 15 busy" above the table —, and lists a process another worker
runs with its name and steps; `diag.workers` (counts only); `lifecycle.actors` with
`lifecycle.closeActor` (the session's evaluator, the listener and the actors its evaluations
answered, one row each with its current turn's pid); `inspect.elements`' pages; `diag.levelZero`
and restricted Level 0's attempts under *Provisional attempts* with the badge *Level 0* (N.3); the
browser checks `--cancel`, `--workers` and `--attempts`' Level 0 steps (`attempts.level0` under
`serve --level0`; ADR-022 "Implementation notes of slice E9.2").

Slice WS-D8.2 (2026-10-30) built the stage-7 gate's half of conformance: F.3's seeded pure
workloads — `Level0Workload`'s run through a driver whose every method runs inline, sending eight
families of kernels as candidate sends (numeric kernels two- to eight-way, sequence pipelines with
admissible and inadmissible block manifests, strings, hashed structures, signals, guarded sends
before a long prefix, the thrash workload, the corpus's own methods) — with four more of
`Level0WorkloadTest`'s differential tests, so that with WS-L1.2's `withoutLevelZeroDo:` every
one of the package's 47 tests runs under the flag;
`tools/level0_diff.py`, the differential check across sessions (outcomes, the workload tests, the
pass traces of 65 scripted tests whose scripts fix every arrival, flag on against off, and the
workloads' digests under `manytalk run`); `scripts/stage7-gate.sh` (K.4) and the release gate's
step 1b, step 3's legs with the flag, E9.0's four browser legs and step 8's 0.2.0 (D47); and the
runner's pass trace of a passing scripted test (ADR-022 "Implementation notes of slice D8.2").

Slice WS-W2.1 (2026-10-30) made weak references weak, W2's first part, at runtime layout version
10: the collector decides each weak object's treatment at every collection by its own tag — the
runtime's tables allocation-weak, region 0 and the shared regions strong, a private region's
application-weak (an unreached identity referent cleared, a value kept) unless a grant lends it or
its owner is inside a transaction attempt, which the processes report as the collection traces
them —, so `WeakArray`, now `#type : #weak`, and the `WeakIdentitySet` over it clear;
`basicAt:put:` refuses a value by its branch (D47); `#weak` is definable at run time without named
instance variables; `RuntimeDiagnostics weakReferences` counts the clears; §28.4's rows `R-28.4-01`
to `R-28.4-03` pass; ephemerons follow with WS-W2.2 (ADR-023 "Implementation notes of slice W2.1").

Slice WS-W2.2 (2026-10-31) gave the heap ephemerons, W2's second part, sharing layout 10: format
kind 5, every body word an oop, the first the key; the collector decides each ephemeron by its tag
as it decides a weak object and runs an indexed fixpoint over the others — an ephemeron whose key
the copy has not reached waits, its key's from-space header marked and its waiters threaded through
the key's H1, released when the copy reaches the key, each at most once, the ones still waiting
when the scan drains cleared, key and value part together —, so `Ephemeron`, now `#type
#ephemeron`, and the `WeakIdentityKeyDictionary` over it clear; an ephemeron's key refuses a value
by its branch (D47); `#ephemeron` is definable at run time; `weakReferences` counts the cleared
ephemerons; `inspect` lists kinds 4 and 5; §28.4's `R-28.4-04` passes; and the **ephemeron roots'
interface** — a root holder names pairs while a collection traces it and learns after the fixpoint
which keys were not reached — waits for WS-W2.3's idle actors (ADR-023 "Implementation notes of
slice W2.2").

Slice WS-P2.2 (2026-10-30 and 2026-10-31) measured every row of G.1 with the flag on against the
flag off on the tree that speculates (c28a66e, main c4cf6df's runtime), in seven holds of the
measuring lock with every run bracketed by CPU readings, and gives the owner G.5's go/no-go table
for round 3: on 15 workers the 4-way kernel of 100 µs bodies runs 3.15–3.45× and the 8-way
5.10–5.53× faster with the flag (G.5 asks 2× and 3×), the candidacy test's idle cost is −0.22 %
and −0.65 % of C.1's `Plain` loop (2 % allowed), the thrash workload runs within 1.02× (1.5×), and
the flag-off checks read 10.19×, 9.10× and 5.81×. With the stream defaults 10 µs bodies, loops and
collections gain nothing, and the corpus's own tests run 10 to 12 % longer under the flag, from
guard drops and their rewinds in compiler-like code. A predictor floor of 15 µs brings the 8-way
kernel of 10 µs bodies to 1.6–1.9×; a back-off cap of 2, tried for the corpus's cost, was not
confirmed beside WS-L1.3's try 2 and the floor and takes part of the floor's gain — slice WS-L1.4
ships them as the integrator decides (`crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.2:
restricted Level 0 behind `--level0` (pass 2)"; ADR-022 "Implementation notes of slice P2.2").

Slice WS-W2.3 (2026-10-31) made the runtime's own structures weak, W2's last part (ADR-023 D.3,
D.4; the owner's decision D47, question 6): the symbol table keeps a Symbol only while something
else reaches it, every collection — the save's and the load's included — compacting it in its
order, and a full table grows by a copy made and installed under the symbol lock; the twelve
non-creating lookups were audited, one of them moved into a traced root; the actor table traces an
idle, unheld record as an ephemeron root over WS-W2.2's interface, so a collection reclaims an
idle actor nothing reaches, and a spawn that finds the table full collects once first; `manytalk
test` no longer closes each test's idle actors, ending D18's clean-up (ADR-017's amendment of
2026-10-31); `RuntimeDiagnostics weakReferences` counts the Symbols dropped and the actors
collected (ADR-023 "Implementation notes of slice W2.3").

Slice WS-H2.2 (2026-10-31) wrote the documents of the release from round 2's reports, ADR-022's
plan of slice H2.1 row by row: the staged-conformance statement of ManyTalk 0.2, the README's
pointer with G.3's honest expectation and the archive of 0.2.0 at runtime layout 10,
getting-started's "Restricted Level 0" and "What 0.2 leaves out", `SECURITY.md`'s 0.2.x alone
(D45), the stage-7 gate and the measuring rules in `CONTRIBUTING.md`, weak references in the
architecture and the glossary, and the development guide's and the web tools' rows; the CHANGELOG's
section of 0.2.0, the version and the ADR index's acceptance lines are drafted for round 3.

Two more items for 0.2.0 (the owner's decision D48, 2026-10-31): a review of the corpus with
regard to restricted Level 0, with two targets — the corpus making use of Level 0 where it gains,
and the flag's penalties where it does not lowered —, both measured as the code's efficiency, and
one question: whether hints to speculation (a pragma) or a compiler with data-flow analysis would
gain more; and a Windows version of `manytalk`, designed in a record of its own (ADR-024) before it
is built, shipped for x86_64 and verified on a machine the owner provides, kept compiling for ARM64
without binaries there. The cut of 0.2.0, P2.3's baseline on the candidate and the release gate
over 1000 seeds follow them.

The owner's go/no-go (D49, 2026-10-31): the flag is kept, off by default — all four of G.5's
criteria met on WS-P2.2's table —; ADR-022 and ADR-023 are accepted as built at M8's close.
WS-E9.2's question (D50): ADR-017 E.2's rule stays, an actor an earlier evaluation spawned closed
by that evaluation or by its own turns.

ADR-024 (Proposed, 2026-10-31; revised the same day after its independent review), written in a
design round of round 3 by the owner's decision D48, designs the Windows version:
`x86_64-pc-windows-msvc` shipped as a second archive of 0.2.0 and verified on the owner's machine,
`aarch64-pc-windows-msvc` kept compiling by a step of `scripts/check.sh`, without binaries, its
atomics pinned to the ARMv8.1 instructions the macOS suites run and the default ones run on the Mac;
the platform layer — the entropy source and standard input's kind through one Windows-only module
of `mt-net`, the browser launch, the host's path separator, the heap's reservation committed ahead
of use, a socket's timeouts —; the gates under Git Bash with Windows arms; slices WS-N1.1 to
WS-N1.3 on the Mac and WS-N2.1 on the owner's machine before the candidate; five questions for the
owner.

Slice WS-L1.5 (2026-10-31) answered L1.4's four WS-L questions with four levers on restricted
Level 0's own penalties, each measured alone and together in two holds, and all four kept:
- a refusal of a candidate's receiver or argument teaches the method's predictor record, as a drop
  does — the suite's refusals −88 %;
- an accepted slot is freed at its acceptance (D.5 amended), so a loop in a long-lived frame keeps
  speculating — a doit's own loop of four independent sends ran 1.01× and now runs 2.34×;
- drops and refusals back off to a cap of 2, zero-overlap lessons to 10;
- the predictor's floor measures an attempt's own run against 5 µs, its wake left out — the
  four-way kernel of 10 µs bodies, 1.00× before, runs 1.46–1.51× on 15 workers.

The 100 µs kernels, the idle rows, thrash and the flag-off checks hold. The corpus's tests under
the flag cost what they cost before (0.999×), so their 10–12 % does not sit in refusals: in attempts
that overlap nothing, the dropped ones above all, WS-C9.1's starting point. The slice also built
that review's tool, restricted Level 0's per-method attribution: a measuring build, never shipped,
whose default binary's machine code is unchanged (ADR-022 "Implementation notes of slice L1.5").

Slice WS-C9.1 (2026-10-31) reviewed the corpus for restricted Level 0 (D48), ranking its methods by
the work the flag threw away, which new step columns of the attribution count, rather than by
counts. Two thirds of it came from walks that sorted every class of the image and then met a guard;
those walks now sort only the classes they keep, with the same answers, which three tests compare
with the old computation. The corpus's tests run 4.2 % faster without the flag and 6.4 % faster
with it, and the flag's cost on them falls from 10.6 % to 7.9 %. G.3's shape is absent from the
corpus: 3 % of its accepted attempts overlapped anything. For the owner's question, prototypes
measured a hint pragma (1.7 % of the suite under the flag), a summary that counts sends to `self`
as receiver reads (3.0 %), a predictor that keeps its lessons across code modifications and shares
them among workers (4.1 %) and three primitive columns (nothing). The recommendation is the
runtime's levers, not a language mechanism, with a question for the owner (ADR-022
"Implementation notes of slice C9.1").

The owner took that recommendation (D51, 2026-11-01): no hint and no compiler analysis. The
summary's rule for sends to `self` is slice WS-L1.6 in round 3, before P2.3. The predictor's lessons
kept and shared and the constant-time ownership test are slice WS-L1.7, after 0.2.0.

The owner decided ADR-024's five questions the same day (D52). Windows' foreign calls go behind
safe wrappers in a small crate of their own, `mt-platform`, and the archive stays unsigned.
"Verified" means a `git clone` and the full release gate on the owner's x86_64 machine, reached
through the owner's own SSH access, and the baseline on Windows is information. Slices WS-N1.1 and
WS-N1.2 start, WS-N1.3 follows N1.1, and WS-N2.1 visits the machine after the three.

Slice WS-L1.6 (2026-11-01) built the summary's rule for sends to `self` (D51, C9.1's row 5). A push
of `self` clears `NO_RECEIVER_READ`, except the method's own `^ self`, which the slice measured both
ways and left out. So a method that sends to `self`, passes `self` on or answers it from a block
speculates only on an immediate, a value or other read-only object, or a class. An ordinary receiver
is refused at candidacy, cheaply, where an attempt was dropped or ran its body guarded while the
caller waited. Under the flag the corpus's tests run 3.4 % faster with the parallel executor and
0.7 % with the reference one, and the soak's selection 7.0 %. The kernels, the idle rows, thrash,
the long loop and the flag-off checks hold. C9.1's prototype had read 3.1 % under the reference
executor; 2 points of it were one test method that main's image never tries (ADR-022 "Implementation
notes of slice L1.6").

Slice WS-N1.2 (2026-11-01) made the gates, the archive's script and the quickstart check run under
Git Bash on Windows, macOS's commands unchanged. Every step runs as a Job Object, which holds what
it starts (`tools/proctree.py`); the stage gates bound their test threads by the machine's memory,
47 on the owner's machine (`tools/machine.py`); the Windows archive is a zip whose executable
imports no C runtime; the quickstart's lines run through PowerShell. On the owner's machine the
tools' tests pass and the dry runs list what they should. The machine taught three things the
record had not foreseen: `GetSystemTimes` counts one processor group of two, `python3` there is an
alias whose interpreter escapes the job that starts it, and a native program's arguments reach an
MSYS program globbed unless quoted its way (ADR-024 "Implementation notes of slice N1.2").

Slices WS-N1.1 and WS-N1.3 (2026-11-01) built the Windows version's platform layer on the Mac. A
new crate, `mt-platform`, holds Windows' six foreign calls behind four safe wrappers and is empty
off Windows. The arms that call it — the entropy, standard input's kind, a socket's waits and
writes, the heap's semispaces reserved and committed ahead of use — and the browser launch, the
host's separator, `.cargo/config.toml` and `.gitattributes` change nothing on macOS, whose suites'
counts and image stay as they were. `scripts/check.sh` lints both Windows targets at every run.
On the owner's machine the slices' crates and the CLI's tests pass, and the release links for
x86_64 and ARM64 name their machines; the one surprise was the flood test, whose 32 MiB Windows'
loopback took in one send (ADR-024 "Implementation notes of slices N1.1 and N1.3").

Slice WS-K10 (2026-11-01), round 3's fix before P2.3, closed WS-C9.1's row for WS-B. The boot
planner refused a third direct subclass of `Object` but let a class declare `#superclass : nil`, a
second root beside `Object` that no walk from `Object` reaches. In a corpus that defines `Object`
it now refuses that too, with the same remedy, and keeps the class planned so that its other
problems are reported. `Behavior primDefine:` and `PackageManager` already refused such a class
before effect; a new test of `manytalk run` guards both. The image is byte for byte main's
(ADR-022 "Implementation notes of slice K10").

Slice WS-N2.1 (2026-11-01) made the first visit to the owner's x86_64 machine. From a clean clone,
`check.sh`, both suites with and without the flag and the fault-injection build passed with macOS's
counts at 63 workers, the image was the Mac's byte for byte, and the ARM64 build linked. The release
gate's rehearsal over 100 seeds with the benches ran detached through WMI in 1 h 14 min: every step
passed but the version, which comes with the cut, and the baseline, which waits for WS-P2.3's; its
three other failures were Windows findings in the tools — a covered tab's screenshot under headless
Edge, a missing program looked up in the wrong directory — and are fixed and confirmed there. A
heap's commit charge fell from 4.2 GB to 118 MB, a short sleep lasts the system's 15.6 ms tick, a
close does not wake a blocked Windows send — so the pool's shutdown keeps its 30 s worst case —, and
Windows runs the 63 workers in one processor group after a few seconds, a row for after 0.2.0. The
candidate's 1000-seed run should take about 4 to 4.5 hours, run the same way (ADR-024
"Implementation notes of slice N2.1").

Slice WS-P2.3 (2026-11-01), the last slice before round 3's release gate, re-established the §34.4
baseline on 0.2.0's release candidate (09ca93fc), measured restricted Level 0 beside it, and
re-checked both on the release tree (d2be1fdf, with WS-N2.1 and the version 0.2.0, and 8336b21f
after WS-K11). With the flag off the three checks hold — on the release tree 10.07×, 9.20× and 5.73×
cold against 8×, 7× and 5×, 10.83×, 8.88× and 5.62× warm — and every category reads M8.0's within
its noise but where a slice
moved it: a future under a literal plan costs 2.50 µs (WS-B8.1), a park no longer grows with the
family (WS-A12.2), the tag budget bounds the tags held at once (WS-A12.3), the collector's base
pause is 0.5 ms longer with the grown image, and an attempt's begin and commit 0.8 ns dearer at the
TM's level, not located; the release tree's `Plain` loop runs 2 % slower than the candidate's on the
same code, a layout's, for the integrator to accept (G.4). With the flag on, on 15 workers, four
independent sends of 100 µs bodies run 3.1× and eight 5.1× faster, four of 10 µs 1.5× and eight 2.0×
(WS-L1.5); P2.2's 3.45× and 5.53× were a flag-off loop in a slower layout group. An attempt costs
0.89 µs on one worker and 1.36 µs on 15; with nothing taken the flag costs nothing measurable, a
thrashing workload runs at 0.97–1.00× its flag-off time, and the corpus's own tests run 4.7 % longer
under the flag, the soak's selection 9.3 %, measured where the documents had derived about 4 %
(ADR-022 "Implementation notes of slice P2.3"; `RESULTS.md`, the sections of P2.3).

Slice WS-K11 (2026-11-01), a fix before the tag, took up the release gate's finding on the owner's
machine: at 63 workers both soaks failed two `ParallelCollectionTest` tests on endpoint records
that an earlier test had left `Abandoned` for good. A transfer endpoint's producer kept its `Ready`
record at its endpoint step and only then settled its own record; a recipient terminating in
between abandoned the endpoint and kept the record for a late offer that could no longer come. The
producer's step is now the ledger's and marks a record it keeps, so whichever side comes last frees
it. Before the fix, 10,000 seeds of the four tests whose recipient ends as its producer publishes
left records on both machines, and a build that widens the window made every seed leak; after it
none did. Two ledger tests force the window and hold the invariant over every interleaving of a
producer with its recipient; the image is byte for byte the base's (ADR-024 "Implementation notes
of slice K11"; ADR-011 "Fix notes (WS-K11, M8)").

Round 3 (the integrator, 2026-11-02) closed M8. The CHANGELOG's 0.2.0 section is cut (WS-H2.3). The
release gate's first runs over 1000 seeds, on the candidate 4fe50c8b, failed on both machines, each
a finding fixed since: on the release machine step 7 alone, on two tool tests that pinned the
stage-7 rows the gate had just recorded (36c8d8e2), and on the owner's machine the two soaks at 63
workers, on endpoint records a terminating recipient left for good (WS-K11); WS-P2.3 re-checked the
baseline after the fix. On main 32857e12, pushed, the gate passed every step on the release machine
in 3 h 22 min (`scripts/release-gate.sh --seeds 1000 --with-benches`; docs/conformance.md "At M8's
close"): the stage-6 gate over 1000 seeds with all 290 rows of stages 1 to 6 under both executors,
the stage-7 gate with the differential check and all 292 rows of stages 1 to 7, the fixpoint at 0
differences, the statement with and without `--level0`, the thirteen browser legs, the baseline with
its three checks rerun, the quickstart on a fresh clone, `scripts/check.sh`, the version and the
archive; and on the owner's x86_64 Windows machine a `git clone` and the same command passed every
step but step 4 in 5 h 47 min, step 4 passing when rerun alone after one console error (ADR-024
"Verification on the owner's machine"), which the owner counts as D52's "verified". ADR-022, ADR-023
and ADR-024 were accepted as built on 2026-11-02 (D49, D53); ManyTalk 0.2 is tagged `v0.2.0`.

### M9 Broader Level 0 as a flagged experiment

Specification stage 8 (§34: "mutable continuations, conditional predecessor views, adaptive
tracking, and effective fallback"), built as stage 7 was, as a flagged experiment (D3): its rows
`F-34.3-127` to `F-34.3-130`, `F-34.3-142`, `X-27.6.10-06`, `E-33.6-20` and `R-23.7.5-01`, behind a
session flag off by default, nothing of it changing the reference language with the flag off, the
flag-off rows and D39's checks holding. From M8's close and the levers' rounds (ADR-022
"Verification at M8's close", ADR-026 and ADR-027 "Verification at the release"): every follow-up
placed in a slice of M9 or deferred with its reason; two of them, the termination sweep's lock order
and `ActorDiagnosticsTest` run twice in one image, a fix slice in the first round (D73).

Progress (2026-11-07): started with a design round, on the owner's word (D73). ADR-028 (Proposed;
its ten open questions decided as recommended on 2026-11-08, D74) proposes one form behind
`--level0=broad`, beside `restricted`, off by default (its section A): while a process has live
speculative attempts its continuation runs on as a chain of segments, one per attempt (B), owned
stores in place under the undo log and its layers, shared reads recorded and shared writes buffered
as the TM records them (C); at resolution the chain is validated whole, then each segment is
released in issue order under segment-wide coordination or recovered to its issue's rewind point, so
that a released segment is never retracted or repeated (D, E, F); §24 in its conservative form (G),
deferred references stack-only (H), borrowed storage and speculation inside transactions out (I),
fallback by inline execution with per-site lessons (J), a trace check of the projection beside the
differential oracle (K), the go/no-go with conformance and no harm binding and the win published
(L), thirty hand-overs decided (M), the stage-8 plan and gate (N), the streams and rounds (O: a
vocabulary slice M9.0, then WS-L2 — Level 0, the critical path —, WS-D9, WS-P6, WS-H5 and the fix
slice WS-K12 in two rounds, and an integrator's round 3 with the owner's go/no-go), ManyTalk 0.3.0
at the close (P); size L. Slice M9.0 (2026-11-08, ADR-028 O.3) laid down the vocabulary every
round-1 stream branches from: `--level0=broad` accepted and answered as `#broad`, every send under
it running as under `--level0` until WS-L2.1; the chain's declarations, checkpoints, counters and
the placeholder `level0ResetPredictor`; the stage-8 vocabulary with an empty plan and the
statement's lists split; the flag off and `--level0` unchanged.

Done (2026-11-10). Rounds 1 and 2 built the chain (WS-L2.1), its resources and the injection point
(WS-L2.4), the predictor's sites and the shared lessons (WS-L2.3), the eight stage-8 rows, the
workloads, the recorder and the stage-8 gate (WS-D9.1 to WS-D9.3), the fix slice (WS-K12), the
documents (WS-H5.1, WS-H5.2) and the measuring (WS-P6.1, WS-P6.2). Round 3 was the integrator's
and the owner's: the go/no-go in two answers (D75 with WS-P6.4's bounded look, D76), the release
candidate 9cf29e97 with the version 0.3.0 (WS-H5.3), its §34.4 baseline (WS-P6.3; D39's checks
9.40×, 8.43× and 5.35× cold), and the release gate over 1000 seeds on both machines. ADR-028 was
accepted as built on 2026-11-09 (D77) and ManyTalk 0.3.0 released on 2026-11-10, its archives
replacing 0.2.2's (D45). The follow-ups stand in ADR-028's section M and "Verification at the
release".

### After the first outcome

- **M8 Restricted Level 0** (stage 7), as a flagged experiment: the section above; ADR-022. Done
  (2026-11-02). For after 0.2.0 (ADR-022 "Verification at M8's close"): WS-L1.7, D51's runtime
  levers; on Windows the workers spread over the processor groups and the default worker count from
  one group; `run --eval`'s step budget, which counts a helper's steps; WS-K11's rows; the browser
  check naming a failed resource's path.
- **The platform study** (between M8 and M9; measuring only, the owner's decision D54): one
  measurement set on the release machine, the owner's Linux machine and the owner's Windows machine,
  the same processor under Linux splitting each difference into the processor's share and the
  system's, the memories apart; the kit (WS-P3.1, merged 2026-11-02, with the owner's addition
  D56: hyper-threads against real cores), the three machines' runs (the release machine's,
  WS-P3.4, the Windows machine's with ProBalance off (D57), WS-P3.3, and the Linux machine's,
  WS-P3.2, all merged 2026-11-03) and the analysis (WS-P3.5, done 2026-11-03: the decomposition
  of every row into the processor's share and the system's in `RESULTS.md`'s section "…: the three
  machines compared", ADR-025's answers to S1–S6, the levers' measured effects for the owner's
  decision on builds, the first hints on the hypervisor's influence and the round's open findings
  in its notes) — the round is complete; a follow-up on placement and the clock (ADR-025's amendment
  "placement", Proposed 2026-11-03; the owner's decisions D58 and D59), its kit WS-P3.7 merged
  2026-11-03, the three machines' runs (WS-P3.10, WS-P3.8, WS-P3.9) merged 2026-11-04, and the
  analysis (WS-P3.11, done 2026-11-04: the placement ranges, the clocks and the stack band of the
  three machines side by side and the factors and variants against placement in `RESULTS.md`'s
  placement section, the re-reading at boost and P3.5's remainders against placement at the end of
  "…: the three machines compared", question 3's data for the owner and the follow-up's open
  findings in ADR-025's notes) — the follow-up is complete. ADR-025 (Proposed 2026-11-02; its two
  questions decided by D55) was accepted as built with its amendment on 2026-11-04 (D60): the next
  round carries forward the heap's zeroed semispaces on Windows (V4) and the interpreter compiled
  in one codegen unit, the stack band left out for now and these optimizations revisited when a
  JIT compiler arrives; the amendment's question 3 (pinned placement as the measuring rule) was
  decided (d) with the next round's scope (D61). The study's work directories on the two x86
  machines, the share's transfer folders and its slice worktrees were removed.
- **The platform levers** (done 2026-11-06, between M8 and M9; the owner's decisions D60 and D61):
  the platform study's levers carried into the builds, each change measured over two code layouts
  and every baseline row with a reshuffle's range beside it (ADR-025's question 3, (d)) — the heap
  on Windows committed as the allocator advances, for the zeroed semispaces' speed without their 4
  GiB of commit per process (ADR-024 B.6; zeroed semispaces for the `manytalk` binary alone
  otherwise), the interpreter in one codegen unit (the whole build or the interpreter's crate), the
  segment heap on Windows through the application manifest, a high-resolution timer for the
  runtime's own timed waits on Windows, a larger or two-way method cache, and the measuring kit's
  three findings fixed; `x86-64-v3` left to specific builds, not the released baseline; the stack
  band left out; these optimizations revisited when a JIT compiler arrives. Its design first, on the
  owner's word: ADR-026 (Proposed 2026-11-04), its five questions decided the same day as
  recommended (D62), with a run-time switch for the zeroed semispaces on Windows in place of D61's
  fallback; ManyTalk 0.2.1 at the round's end. Slices WS-P4.1 and WS-N3.1 to N3.3 first, WS-A13.1
  after P4.1's counts. The measuring kit merged (WS-P4.1, 2026-11-04; B.5's counts answer 1 024 sets
  × 2 ways, the selector's identity hash, the least recently used way); every lever is measured as
  its branch merged onto the kit's merge. The budget decided after the kit's smoke runs (D63),
  execution time over build time for the release build (D64); the levers measured on both machines
  (WS-P4.3 and WS-P4.2, merged 2026-11-05) and their verdicts (WS-P4.4): one codegen unit in the
  whole build and Windows' timer thread kept, the heap's access path not (D65; D62's switch with it,
  D66), nor the segment heap or the method cache; the release candidate 997a25b1, its session on the
  owner's Windows machine, WS-P4.5's baseline over two layouts (D39's checks 9.76×, 8.72× and 5.52×
  cold), ADR-024 D.4's run without the ARMv8.1 atomics and the release gate over 1000 seeds on both
  machines — the round is complete. ADR-026 was accepted as built on 2026-11-06 (D67) and ManyTalk
  0.2.1 released, its archives replacing 0.2.0's (D45). The round's worktrees and the work
  directories on the owner's machine were removed after the release.
- **The levers' follow-ups** (done 2026-11-07, between M8 and M9; the owner's decision D68): what
  the platform levers' release left (ADR-026, "Verification at the release") — on Windows, D62's
  run-time switch for the zeroed semispaces and a form of the heap's access path for Windows alone,
  the release machine's heap code unchanged (D65, D66; WS-N3.1's branches hold both); thin LTO for
  the release build, where execution time decides and the build's time is recorded (D64, item 3);
  and the measuring kit's findings of WS-P4.3 and WS-P4.5 fixed or answered. Its design first, on
  the owner's word: ADR-027 (Proposed 2026-11-06), its five questions decided as recommended the
  same day (D69). Measured on both machines (WS-P5.2, WS-P5.3) and decided by the rules (WS-P5.4,
  2026-11-07): the heap's access path for Windows alone kept, with D62's switch (Windows-only, off
  by default); neither LTO form, both slowing transactions' rows on the release machine; the release
  candidate 1fdd6443 (the version 0.2.2), WS-P5.5's baseline over two layouts (D39's checks 10.02×,
  8.75× and 5.51× cold) and the release gate over 1000 seeds on both machines — the round is
  complete. ADR-027 was accepted as built on 2026-11-07 (D72) and ManyTalk 0.2.2 released, its
  archives replacing 0.2.1's (D45); fat LTO for the Windows build alone is recorded for a later
  round. The round's worktrees and the work directories on the owner's machine were removed after
  the release.
- **M9 Broader Level 0** (stage 8; done 2026-11-10; the owner's decisions D73 and D77): segments
  and recovery (§23), conditional views (§24), irrevocable prefix (§23.7.5), progress and fallback
  (§26), as [ADR-028](adr/ADR-028-m9-broader-level0.md) built them behind `--level0=broad`, off by
  default, which also placed the follow-ups recorded at M8's close and in the levers' rounds; a fix
  slice in its first round for two of them (the termination sweep's lock order,
  `ActorDiagnosticsTest` run twice in one image) and six beside them (WS-K12); ManyTalk 0.3.0. The
  section above.
- **The Level 0 levers' round** (done 2026-11-10, not built; the owner's decisions D78 and D81;
  [ADR-029](adr/ADR-029-level0-levers.md), accepted with the study and "not built"): what would open the corpus's loops and collections to Level 0 (ADR-028 M
  rows 1a, 1c, 1f and 1h, with G.4 and C.3), whether that pays, and if so how much of it to
  build: a census first (WS-P7.1), an eager prototype only for levers it leaves open (WS-P7.4),
  then, only if confirmed, deferred references in owned heap slots with block-value candidates
  and a sliding window, and owned reads, for which a design amendment comes first.
  The census (WS-P7.1, 2026-11-10) closed no lever. The eager prototype (WS-P7.4) could not be
  calibrated (A.5's outcome (1)), so its numbers are information: on their own kernels the
  levers' model reads 2.6× to 4.6× over `broad`, on the suite and the soak about 1×. The owner
  closed the study (D81): no lever is built, nothing ships, and the levers stay deferred to a
  re-measurement on a larger corpus (D79), which begins by fixing the calibration; a JIT
  compiler is expected to shift these numbers.
- **The concurrent collector** (started 2026-11-10, the owner's decisions D82 and D83; work stream
  R; [the engine plan](engine-plan.md); design: [ADR-030](adr/ADR-030-concurrent-collector.md),
  parked by D84, and an alternative, [ADR-030A](adr/ADR-030A-concurrent-marking.md), to compare
  with it; [ADR-031](adr/ADR-031-collector-evidence.md), their synthesis and one shared evidence
  round, D85; its first reading of both sides, the barriers' cost and rung 1's pauses, D86; rung 2
  and the census's store and load counts, D87; rung 3, survivors over a sliding window, D88;
  rung 4, real blocks, D89; rung 11's first part,
  real code, D90; rung 10, churn over a large retained heap, D91;
  E step 1's numbers, 50 ms and 5 %, and the counted samples, D92; the outcome, parallel copying
  alone and the concurrent collector parked, D93; the build's design,
  [ADR-032](adr/ADR-032-parallel-copying.md), Proposed, its questions decided as recommended,
  D94; the count-up's order and size, D95; the count-up in the start-up path, D96; its budget
  of 100 ms, D97; Windows' copies placed around their leader, D98; zoning measured before the
  JIT, D99 and D100; the store barrier's contract before J1, D101;
  ADR-033's questions, D102 and D103;
  ADR-034's, D104; WS-P9.1's readings: the count-up's salt, D105, G.3's rows, D106,
  a busy start's override, D107; more threads tried on real collections, D108, the probe not
  shipped, D109; the release's gates after two test fixes, D110; 0.4.0 accepted and released,
  D111). Its design first, with pauses on realistic live heaps, candidate barriers priced as
  compiled code would pay them, and a go/no-go, since §29 does not require it; then the build
  (ADR-032), the reference executor's collection points kept per seed.
- **The JIT compiler** (not started; D82; work stream J; the same plan): after the collector,
  whose barrier, allocation path and frame scanning it compiles. Its design first, with a
  measurement of what a compiler could remove and a spike on the release machine; then `Plain`
  behind a flag, off by default, every other mode interpreted and the reference executor staying
  the interpreter and the oracle; then Windows, transactions and the Level 0 modes.
- **Tuning after both** (not started; D60, D79, D81, D82; the plan's section 4): the idle costs, D60's optimisations, the LTO rows and the Level 0 levers'
  re-measurement on a larger corpus, its calibration fixed first.
- **Level 0 inside transactions** (not started; after the JIT's first release, the plan's
  section 5; ADR-028 M rows 1d and 2): speculation inside
  transactions, with the finer recovery of closed children behind whole-outer-attempt retry.
- **A platform round** (not started; ADR-028 M rows 3b and 4a to 4c): on Windows the workers spread
  over the processor groups, which can go any time, and, after the collector and the JIT (the plan's section 4), fat
  LTO for the Windows build alone and what LTO did to the release machine's transaction rows.
- **M10 Extensions** (stage 9; after the JIT's first release, the plan's section 5): replay (§32, including deterministic service completions in
  reference mode, ADR-011), broader native integration, public `become:`, parcels, persisted
  non-quiescent images, Linux VM, debugger edit/restart.

## ManyTalk-native corpus (ADR-009)

Kernel protocols that adopt ManyTalk's own facilities, by milestone; work stream C delivers them
with the facilities of work streams A and F in the same milestone.

| Milestone | The corpus starts to use |
|---|---|
| M1 | `Smalltalk bootstrap`: `#globals` instances and class-side `initialize` run in the shared boot process during `manytalk build`; value classes for all immutable kernel data; escape schemas on every exception |
| M2 | `Future`/`Task` facilities; `TestRunner` runs each test in its own `Task` and records outcomes through `awaitOutcome` (safe descriptions, not exceptions); one task per web connection; `SharedStorage`-backed `SharedDictionary` for the web session table (single writer) and `SharedQueue` for transcript fan-out (ADR-011 H.5 — the listener registry in shared storage is dropped: a multi-writer registry cannot be built safely from M2's facilities); sort blocks and predicates offered to other processes as `SafeCallable`s — delivered 2026-10-17: `SharedQueue`/`SharedDictionary` (façades owned, only the `SharedReference` crosses; waits are `Processor yield` polling until a shared-cell wait primitive), `Generator` over a producer `Task`, `TestRunner isolated` (the CLI keeps its host driver), `TransferResult build:`; the web session table stayed process-owned (a `Task` is owner-bound and cannot enter shared storage) — the per-connection shared state is one `SharedQueue` and two control cells, fed by `transcriptTake` |
| M3 | `Transcript` as an actor (`show:` asynchronous, `flush` a request; subscribers are actors or `SharedQueue`s, `addListener:` stays a synchronous registry of `SafeCallable`s); `SystemChangeNotifier` announcing code modifications; the web server's listener as an actor (sessions stay tasks: a connection's work is not a mailbox's) — delivered 2026-10-18 by WS-E4; wait-chain diagnostics in `RuntimeDiagnostics` and the actor inspector of the processes tool |
| M4 | `Collection` parallel protocols (`parallelCollect:`, `parallelDo:`, `parallelFold:` — withdrawn in slice A12, D26 —, `parallelReduceFixed:`, `parallelCollectTransfer:`) with authority plans, used by the kernel (`parallelSort:` via safe callables); `TestRunner` under a `TaskScope`; allocation leases and temporary footprints in the graph-building examples as kernel patterns; the in-image compiler compiles packages with `parallelCollect:` — delivered 2026-10-18 by WS-C5 but the last (moved to M7, ADR-018 F.7, owner's question 5): `parallelSort:` over read-only slices (`Array >> asReadOnlyCopy`) sorted in `parallelCollect:` callbacks under the sort block as a safe callable, merged in the invoker, creating no region; `TestRunner isolated` runs each test as the single fork of a `TaskScope` a `Task` owns; `TreeBuilder` and the partitioned initialization of §4.23.9 in `Examples-ProgrammingModel`; plans of every kind composed under a selected lease, their facets read-only |
| M5–M6 | `atomic:` for compound updates of `SharedDictionary` and of data globals; transactional collection operations in the examples — in progress since WS-C6.1 (2026-10-21; ADR-019 H.3): every `SharedDictionary` update is a transaction that publishes its bucket's chain and the count together (any number of writers; the enumerations read one snapshot; the actor stays the pattern for writers that must not retry), `SharedQueue new:producers:consumers:` answers an `AtomicSharedQueue` whose sides of many run their operations inside `Transaction atomic:` (one producer and one consumer keep the plain protocol and its cost), and the examples 16–19 and the two classes' tests compose collection operations inside transactions; data globals since WS-T2.2 (2026-10-21), which lifted round 1's refusal of region-0 writes inside attempts: the corpus declares no `var` class variable outside its tests and fixtures, so their adoption is the compound update of `var` bindings inside `Transaction atomic:` in `TransactionTest` and `TransactionLitmusTest` and in the `var` paragraph of `Class`'s comment; transaction-compatible collections in the examples since WS-C7.1 (2026-10-22; ADR-020 H): examples 4, 15 and 26 run `parallelCollect:` inside `Transaction atomic:`, with plans that lend slots and issue allocation leases, `TreeBuilder`'s recursive construction and §20.13's counterexample, and `Collection`'s class comment states the latency a transaction-compatible collection costs (§20.12.3); since WS-C7.2 (2026-10-22; ADR-020 J.2) examples 24 and 25 show that latency and the schedule-dependent failure sets of collections whose invocations run ahead as candidates (§20.12) |
| M7 | Tools classify class-header edits through the §28.6 value-evolution workflow; `Smalltalk bootstrap` compiles the corpus with the in-image compiler (fixpoint) |
| M10 | Parcels loaded as transfer units (§4.17–4.20); the compatibility parcel (`docs/compatibility-plan.md`) |

Corpus rules from ADR-009 Decision 3: Level 0-friendly methods (pure or immutable-read wherever
possible, barrier-free hot paths, precise effect summaries), reconsidered class concepts under the
well-known names, modernisations recorded per protocol, and compatibility bridges deferred to the
parcel — `docs/compatibility-plan.md` is the running list.

## Decision queue (defaults apply until decided)

1. Immutable-binding conveniences beyond binding blocks: decided 2026-10-17 by ADR-012 — temporaries are immutable by default (`| x |`, `| x := expr |`), mutable cells are declared `| var y |`; `let`, `::=` and `<immutable:>` not adopted.
2. Literal policy: `String`/`Symbol`/`ByteArray` literals are values; `#(...)` literals are
   read-only identity `Array`s, nested ones included — decided 2026-10-18 (ADR-004 accepted).
3. Object IDs: 48-bit counter + 16 reserved bits (decided); lazy, bijection-scrambled, side-table
   assignment — decided 2026-10-18 (ADR-001 accepted).
4. Immediate set and `identityHash` width: 32 bits — decided 2026-10-18 (ADR-001 accepted).
5. Ledger capacities and aggregate retention `K` = 16 — decided 2026-10-18 (ADR-003 accepted; the
   lease and aggregate capacities are M4's targets); causal depth and the reserved failure pool
   go to M5 — decided 2026-10-20 (D32): one `TransactionFailure` reserved per abort boundary at
   entry (ADR-019 L.7) and the schema's `causalLimit` (default 16) as built.
6. §4.16.6 external-conflict default: wait on the grant (default) vs invalidate the attempt —
   M5's design round (ADR-006) — decided 2026-10-20 (D32): waiting, with `pending_external`
   blocking re-grants (ADR-019 F.3).
7. Whole-outer-attempt retry as the sole v1 invalidation recovery (default yes) — M5's design
   round (ADR-006); ADR-019 B.6 notes that M5, without closed children, has no other recovery, so
   the question is M6's — decided 2026-10-21 (D35): yes for established outcomes (ADR-020 E.3),
   members not yet established being re-executed alone.
8. Globals and class-side state fully transactional (default yes); since ADR-014 this concerns `var` class variables — sealed bindings are immutable and need no tracking, and rebinding one is code modification, refused inside transactions. The specification's revision answers it: §3.4.1 and §4.9.1 make mutable global and class-side bindings shared storage with conflict detection and validation (ADR-019 D.7). How their orecs are laid out was ADR-019's open question 7, decided 2026-10-20 (D32): a striped table, subject to the measurement WS-T2.0 runs before M5.0, with an inline orec for `var` bindings as the fallback. WS-T2.0 took the fallback the same day: `var` bindings carry an inline orec; region-0 objects, class-side `var` slots and shared regions use the table.
9. Vocabulary flavour where the spec leaves a choice: the spec's illustrative selectors,
   VisualWorks flavour for packaging and parcels — decided 2026-10-18 (ADR-004 accepted).
10. Rust dependency policy: std-only in the runtime crates — decided 2026-10-18 (ADR-007
    accepted).
11. Browser editor: textarea first (default) vs vendored CodeMirror 5 — decided 2026-10-23 (D37,
    question 1; ADR-021 D.4): the textarea, no third-party file in `web/` or the image; built by
    WS-E8.1 (methods, 2026-10-24) and WS-E8.2 (class headers and comments, 2026-10-27).
12. License: MIT (decided 2026-10-17; LICENSE confirmed by the owner). Repository: private on GitHub
    (2026-10-17) — decided 2026-10-23 (D37, question 7; ADR-021 G.7): it stays private past 0.1,
    the release being the tag `v0.1.0` and the archive in the private repository. The security
    contact, `incident@hyper-go.com`, is named in `SECURITY.md` — decided 2026-10-29 (D41) while
    the repository stays private.
13. Quiescent-only image saves through stage 6 — decided 2026-10-18 (ADR-005 accepted).
