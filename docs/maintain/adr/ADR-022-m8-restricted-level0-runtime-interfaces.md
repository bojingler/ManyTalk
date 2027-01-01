# ADR-022: M8 — restricted Level 0 (stage 7) as a flagged experiment: speculative pure prefetch on helper workers, deferred references, the barriers, the differential oracle, the §34.4 go/no-go, and M7's hand-overs

Status: Accepted (2026-11-02) as built, with the departures in its implementation notes and the
amendments made at the merges (D49, D53), and closed with M8 on 2026-11-02 ("Verification at M8's
close" at the end); its twelve questions decided by the administrator on 2026-10-29 (D40), every one
as the record proposed or recommended, the stream defaults 13 to 16 standing ("The administrator's
decisions" at the end); the go/no-go taken on 2026-10-31 (D49): the flag is kept, off by default,
and the record is accepted as built at M8's close ("The administrator's decisions (D49, D50,
2026-10-31)"); the corpus review's question decided on 2026-11-01 (D51): no hint and no compiler
analysis, the runtime's levers instead ("The administrator's decisions (D51, 2026-11-01)"). Written
as the design round of milestone M8, as ADR-021 was M7's, ADR-020 M6's, ADR-019 M5's,
ADR-018 M4's, ADR-017 M3's and ADR-011 M2's. M8 is specification stage 7, **restricted Level 0**
(§34: "pure or otherwise readily validated computations and deferred references"), built **as a
flagged experiment** (roadmap "After the first outcome", decision D3): a session switch, off by
default, under which a send whose checked effect summary is pure or immutable-read (§30.1) with
resolved operands may run on a helper worker, its result a deferred reference (§25) that the
continuation observes later (§22.4), a failed speculation dropped and its send re-executed inline at
its own position (§23.2, §23.7.3). Its gate is a **measured §34.4 win, or the flag stays off**, and
nothing of it changes the reference language's behaviour with the flag off (the administrator's
standing rule). This record fixes the interfaces, layouts, protocols, tests, measurements and work
streams so that M8's streams can build in parallel worktrees, and it decides every hand-over M7 left
to M8 (section J), none of which is Level 0. It completes ADR-006's "Level 0 staging", the last
Proposed section of the accepted records, and leaves M9 (broader Level 0, stage 8) and M10
(extensions, stage
9) open. Revised on 2026-10-29 after the independent review, whose eight findings the integrator
accepted, and after its re-check's six minor items ("Review and revision" at the end). Date:
2026-10-28, revised 2026-10-29 Spec: Part VI entirely — §21.1 (the reference language), §21.2–21.3
(traces, the committed projection), §21.4 (the safety requirement: refinement; values, identity
relationships, observed IDs and hashes, effects and control outcomes preserved), §21.5 (schedule
freedom), §21.6 (the diagnostic qualification), §22.1 (an attempt belongs to one process and at most
one transaction), §22.2 (publication events), §22.3–22.6 (the barriers), §23.6 (recovery), §23.7.3
(the irrevocable prefix; pure re-execution permitted), §23.7.7 (the frontier's bookkeeping a
mandatory resource), §24 (conditional views: stage 8's, not used), §25 entirely (deferred
references), §26 (progress) —; §16.7.14 and §16.7.5–16.7.6 (the witness vocabulary; "a legal
reference prefix"); §30 (effect categories, uncertainty, specialised interfaces, randomness), §28.1
and §28.3 (reflection settles speculation first; code modification and its epoch), §2.2 and §2.5
(hashes definitive at allocation; IDs by reservation, which an attempt must not reserve), §3.4.1
(its last paragraph: general Level 0 tracks private storage; the restricted form reads none),
§5.2–5.4 (processes and workers), §6.8.3 (capture manifests), §7 (boundary validation), §8.1–8.4
(cancellation points and masking), §9.3 (explicit observation), §13.1 and §14.1 (turn exclusion and
turn authority), §27.1, §27.3–27.6 (helping, adaptive scheduling, admission resources), §29 and
§29.1 (roots; deferred references and speculative state among them), §31 (diagnostics), §33.6 item
20 (stage 8's), §34.2 (the reference executor has Level 0 disabled), §34.3's two stage-7 bullets
(`F-34.3-191`, `F-34.3-192`), §34.4 ("speculative bookkeeping", "fallback progress"; "No conformance
requirement promises that Level 0 improves performance"); Companion §2.2 (identity stable through
Level 0 recovery) and §5.6; ADR-001 to ADR-021 with their amendments; roadmap decisions D1–D39.

## Context

**The state of main (3a47400, 2026-10-28), verified in the code.** M7 is closed and ADR-021 is
accepted as built (D39): ManyTalk 0.1 is the tag `v0.1.0` with its archive. The conformance matrix
(`conformance/matrix.toml`) has 307 rows: 286 `passing` — every row of stages 1 to 6 under both
executors, the stage-6 gate over 1000 seeds inside the release gate —, 10 `withdrawn` (the
Foundation revision of 2026-10-19) and 11 `missing`, every one of a later stage: stage 7
`F-34.3-191` and `F-34.3-192` (`tests = []`, their sources the two bullets at
`spec/foundation_specification.md:8376` and `:8377`); stage 8 `F-34.3-127` to `F-34.3-130`,
`F-34.3-142`, `X-27.6.10-06`, `E-33.6-20` and `R-23.7.5-01`; stage 9 `F-34.3-199`. The suite is 1606
SUnit tests, 1562 passing and 44 skipped without the cargo feature `fault-injection`, the same
counts under `manytalk test --parallel`; the image has 547 classes and 6 322 methods; `manytalk
--version` prints `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)`. ADR-001 to
ADR-021 are accepted with their amendments; one section is still Proposed, ADR-006's "Level 0
staging", which this record completes. Roadmap decisions D1–D39 are in place; specification
revisions up to D33 (2026-10-20) are consumed. The release gate's three regression checks read
10.26×, 8.81× and 5.72× on the release tree (ADR-021 E.3, D38, D39), and they bind the release
machine (`docs/maintain/conformance.md`, "Which machine the checks bind").

**The staged-conformance statement names Level 0 as disabled** (ADR-021 A.2; `docs/maintain/conformance.md`
"The staged-conformance statement of ManyTalk 0.1"): "no entry point exists: no CLI option, no
primitive, no class"; `R-21.1-01` is tested by `StagedConformanceTest >>
testLevelZeroHasNoEntryPoint` (`corpus/Conformance-Statement/StagedConformanceTest.class.st:76–88`:
the globals `DeferredReference`, `Segment`, `ConditionalView`, `IrrevocablePrefix`, `LevelZero`,
`Speculation` and `Fallback` absent, no selector of `RuntimeDiagnostics class` containing
`levelZero` or `deferred`, `Processor` not responding to `levelZero`, `Transaction` not to
`speculate:`, `StagedConformance current levelZero` answering `#disabled`), by
`testTheImageCarriesTheStatement` (`:50`) and by `crates/manytalk/tests/statement.rs:79–130`
(`level0_replay_and_record_have_no_option`: `manytalk run --level0`, `test --level0`, `serve
--level0` and a global `--level0` each a usage error — ``manytalk: unknown run option `--level0` ``,
the `test`, `serve` and global forms naming their own command, followed by the USAGE text, exit
status 2 —, and `help run|test|serve` naming no such option) and
`:132–161` (the record against `manytalk --version`: `levelZero` `#disabled`, `stages` `#(1 2 3 4 5
6)`). `tools/spec_matrix.py --check` enforces the statement with `STATEMENT_STAGE = 7` (`:150–156`,
`check_statement` `:354–388`): the section "The rows of stages 7 to 9" must name exactly the rows of
stage 7 or higher, none of them `passing` — a stage-7 row that turns `passing` fails the check
whether it stays listed or leaves the list (`tools/tests/test_spec_matrix.py: 85–93` pins it).
`tools/stage_plan.py` knows `STAGES` 2 to 6 only (`Vocabulary(stage, facilities, packages, streams,
checkpoints, flags)`; `tools/tests/test_stage_plan.py:51` and `test_stage6_gate.py:151–155` pin the
list); its `INJECTION_POINTS` already carry `afterLevel0EffectPublished`, mirrored by
`mt_core::categories::InjectionPoint:: AfterLevel0EffectPublished` (`X-27.6.10-06`, stage 8's).
`tools/baseline_check.py` reads the last level-2 heading of
`crates/mt-conformance/benches/RESULTS.md` whose text contains "§34.4 baseline" (today `:2902`,
`**Commit:** 9b2c121`), demands every category row filled with the `fallback progress` row saying
`not applicable`, applies `CHECKS` of 8.0, 7.0 and 5.0, and answers "re-measure" when the diff
against the commit (`git diff`) touches `**/*.rs`, `**/Cargo.*`, `corpus/` or `web/` — so the
first code change of M8 makes the release gate's step 5 ask for a re-measure, and the step's
machine rule (D39) lives in documents only.

**Level 0's day-one hooks exist and are unspent** (ADR-006 hooks 2, 3, 8, 9, 11; ADR-015 §4). What
exists and is reused, verified in the code:

- *The deferred tag.* `mt_core::Oop::TAG_DEFERRED = 0b110` (`crates/mt-core/src/oop.rs:52`,
  "reserved tag of an internal deferred reference (§25, ADR-006 hook 2)"), `Oop::is_deferred`
  (`:183–188`: "nothing produces one before stage 7; a baseline that meets one has a bug") and
  `OopKind::Deferred` (`:208`); there is no payload accessor — `from_raw` is the only way to build
  one, and the crate's invariant says nothing in it can (`lib.rs:31–33`). A deferred word is refused
  today by the heap's debug assertions in `SharedHeap::set_slot`, `set_slot_seqcst` and
  `compare_exchange_slot` (`crates/mt-heap/src/lib.rs:828–831`, `:852`, `:867`), by the image loader
  (`image.rs:583–591`, `ImageError::Corrupt("deferred reference in image")`) and by value completion
  (`crates/mt-values/src/complete.rs:79–81`, `CompletionError::DeferredReference`); the collector's
  `fwd` passes every non-reference word through untouched (`gc.rs:186–189`), so a deferred word is
  neither traced nor relocated. H0's bits 6–7 stay reserved and unused (`header.rs:231–232`,
  `RESERVED_MASK`; `reserved_bits`, `with_reserved_bits`, touched by tests only).
- *Effect categories.* `mt_bytecode::EffectCategory` has the eleven variants `Pure`,
  `ImmutableRead`, `ManagedReadWrite`, `ProcessState`, `Authority`, `Suspension`,
  `IndependentCreation`, `External`, `ReflectiveModification`, `Diagnostics` and `Unclassified`
  (`crates/mt-bytecode/src/model.rs:26–52`); `PrimitiveDecl { name, module, effect, error_variable
  }` carries one per declaration (hook 9). `CompiledMethod { selector, class_name, num_args,
  num_temps, max_stack, temps, literals, bytecodes, primitive, pragmas, source_span }` has **no
  effect-summary field**, nor has `CompiledBlock`; the heap layout of a method has no spare slot
  (slots 0–10: `NUM_ARGS`, `NUM_TEMPS`, `MAX_STACK`, `SELECTOR`, `CLASS`, `PRIMITIVE`, `BYTECODES`,
  `TEMPS`, `PRAGMAS`, `SOURCE`, `CATEGORY`; literals from 11; `layout.rs:31–95`), only blocks have
  `RESERVED = 10`. `BYTECODE_VERSION = 2` (`layout.rs:28`). The opcodes a summary must know: `Send`
  0x20, `SuperSend` 0x21, `SendSpecial` 0x22 (14 special selectors of arity 1), `JumpBackward` 0x33,
  the temporary stores `StoreTemporary` 0x11, `PopStoreTemporary` 0x19 and `PopBindTemporary` 0x1C
  (which initialises binding slots only), the outer-temporary stores 0x12 and 0x1A, the
  instance-variable stores 0x10 and 0x18, the binding stores `StoreGlobal` 0x13 and `PopStoreGlobal`
  0x1B (`PushGlobal` 0x04 the read), `PushThisContext` 0x09, `CreateBlock` 0x50 and `ReturnNonLocal`
  0x42 (`opcode.rs:28–98`); `Instruction::is_safepoint` is `Send | SuperSend | SendSpecial |
  JumpBackward` (`:536–544`). The verifier (`verify_method`, `verifier.rs:115`, and
  `verify_method_with` with its one option, the instance-variable count; 17 error kinds) checks
  headers, operands, jumps, stack depth, immutable-slot stores and manifests and **never inspects
  effects**; its callers, `mt-compiler/src/codegen.rs:413` and `mt-boot/src/live.rs:1027`, both go
  through `verify_method_with`, and none is in `mt-interp`. Neither `mt-compiler` nor
  `Kernel-Compiler` computes any per-method effect information: the only effect logic is the
  primitive pragma's declared category checked against the registry (`codegen.rs:474–529`;
  `PrimitiveModel #effect`, `ScopeAnalyser >> primitiveEffectOf:`). Blocks carry `CaptureManifest {
  entries, home_descriptor }` with `CaptureKind { ImmutableBinding, MutableCell, SelfReference }`
  and `HomeDescriptor { class_name, selector, depth, has_non_local_return }` (`model.rs:334–425`);
  methods have none.
- *The interpreter's modes.* `exec::step<M: Mode>` and `exec::exec<M: Mode>`
  (`crates/mt-interp/src/exec.rs:94–141`, `:174–180`) are instantiated per mode; `Mode`
  (`transactions.rs:487–496`) is `{ const IN_ATTEMPT: bool; type Access<'a>: AccessMode; fn
  access(attempt: &mut Option<Box<Attempt>>) -> Self::Access<'_> }`, implemented by `Plain`
  (`:498–506`) and `InAttempt` (`:510–523`, whose access wraps `&mut Attempt`);
  `Interpreter::run_for(heap, process, budget)` (`lib.rs:1420–1445`) reads `process.txn` and loops
  `run_mode::<InAttempt>` or `run_mode::<Plain>`, re-dispatching on `Step::ModeSwitch`, which only
  `switched()` (`transactions.rs:787–792`) produces. At a send or a backward jump the loop first
  reads the worker's attention word (`attention(heap)`, one relaxed load, `exec.rs:145–148`;
  `ATTN_SAFEPOINT = 1`, `ATTN_STOP = 2`) and then `safepoint` (`:151–164`), which delivers
  cancellation; `JumpBackward` also compares the code epoch when `M::IN_ATTEMPT` (`:611–617`).
  `special_fast_path` (`:687–728`) handles SmallInteger arithmetic and immediate identity without an
  epoch check and falls back to `send_in::<M>`. `Interpreter::send_in<M>(heap, process, selector,
  arity, lookup_class)` (`send.rs:267–387`) looks the method up in the worker's direct-mapped cache
  of 1024 entries (`CacheEntry { class, selector, method, resolved, epoch }`; a hit needs class,
  selector and epoch equal; cleared at every collection, on `set_registry` and by `bump_code_epoch`
  for the calling worker), applies the effect gate (`:304–309`: `M::IN_ATTEMPT && matches!(entry.tx,
  Forbidden | Staged) && process.attempt.is_some()` → `refuse_effect`, `TransactionEffectError`
  before effect) and calls `fun_in_attempt` or `fun`. In `exec.rs` the stores go through the barrier
  — `write_slot` (`:334`), class-side slots through `M::access(..).write_shared` (`:395`), outer
  temporaries `rt_set_owned_slot` (`:443`), globals `write_binding` (`:479`) —, a frame's own
  temporaries through `write_temp`, not through it. `World { code_epoch: AtomicU64, next_attempt,
  speculation_window: AtomicU32, families, … }` (`lib.rs:415–482`) holds the session's switches;
  `Interpreter` (`lib.rs:858`; 31 fields, `world`, `registry`, `cache: MethodCache`, `operations`,
  `worker`, `yield_requested`, `tx_hooks` and `retry_wait` among them) holds no attempt, mode or
  epoch — the attempt state is the process's (`Process.txn`, `attempt`, `epoch`). `PrimitiveEntry {
  name,
  effect, tx: TxClass, fun, fun_in_attempt }` (`primitives/mod.rs:200–216`) with `TxClass {
  Transactional, Forbidden, Staged, Diagnostic }` and `TxClass::of(effect)` (`:173–187`); 249
  primitives — 178 kernel, 65 facilities, 6 of `mt-tx` —: by effect `Pure` 22, `ImmutableRead` 45,
  `ManagedReadWrite` 37, `ProcessState` 46, `Authority` 21, `Suspension` 18, `IndependentCreation`
  3, `External` 13, `ReflectiveModification` 13, `Diagnostics` 23, `Unclassified` 8; by transaction
  class 150 transactional, 74 forbidden, 25 diagnostic. `corpus/PRIMITIVES.md` has 236 rows in its
  `Effect` column (the 13 Web-* host primitives are in `corpus/Web-Server/PRIMITIVES.md`): `pure`
  22, `immutable read` 45, `managed read` 15, `managed write` 21, `process state` 46, `authority`
  21, `suspension` 15, `diagnostics` 23, `reflective modification` 12, the rest external, creation
  and "that of the body" rows. Three `Pure` rows allocate or intern (`floatPrintString`,
  `stringAsSymbol`, `primitiveEffect`). `session.rs:266–272`'s `primitive_registry()` rebuilds the
  registry on every call, and `inspect` calls it once per primitive name (`cli.rs:850–853`; WS-K7's
  hand-over). The executor (`executor.rs`) runs `RUN_ON_QUANTA = 64` quanta per pick, idles for
  `IDLE_SLICE` 20 ms in reference mode and `PARALLEL_IDLE_SLICE` 2 ms in parallel mode, runs drivers
  with `DRIVER_CHUNK = 16` (one in reference mode; `run_family_driver` claims one position at a
  time), and `families.rs` holds the closed children's admission, drivers, acceptor (`run_acceptor`,
  `establish_member`) and window — §16.7's speculation, whose vocabulary ("candidate", "window",
  "head", "promotion") this record keeps apart from Level 0's.
- *Process, attempt and frames.* `mt_process::Process` (`crates/mt-process/src/lib.rs:405–508`):
  `pid`, `object`, `state`, `frames: Vec<Frame>`, `stack: Vec<Oop>` (a flat stack: temporaries from
  `Frame.base`, the receiver at `base − 1`, until a frame is materialised into a heap `Context`),
  `authority: AuthorityContext`, `alloc_authorities`, `cancel: Cancellation { requested:
  Arc<AtomicBool>, mask_depth, sticky, accepted }`, `dyn_bindings`, `proc_local`, `handlers`, `txn:
  Option<AttemptId>` (the one-load test), `attempt: Option<Box<Attempt>>`, `reserved_failure`,
  `epoch`, `steps`, `priority`, `wait_edge`, `last_wait`, `child`, `hosted`, `turn`, `invocation`,
  `tag_credit`, `access_exit`, `pending`. `Attempt` (`attempt.rs:735–823`): `id`, `age`, `retries`,
  `epoch`, `boundary`, `rv`, `code_epoch`, `undo`, `reads`, `redo`, `checkpoint: EntryCheckpoint`,
  `chunks: ChunkRanges`, `quota`, `after_commit`, `local_grants`, `parent`, `marks: LayerMarks`,
  `layers`, `member`, `operation`, `root`, `witness`, `nested_spare`, `report`, `accepted_request`,
  `deferred_returns`, `temporaries` — **no `kind`**; `Attempt::new(id, boundary, epoch, rv,
  code_epoch, checkpoint)` (`:828`); `AttemptId(pub u64)` with `FIRST = 1` and `LIMIT = 1 << 60`
  (`mt-core/src/ids.rs:87–115`), issued by `World::next_attempt_id`. `Frame { kind, marker, code,
  bytecodes, pc, base, num_temps, receiver, closure, outer, home, context, generation, epoch }`
  (`frame.rs:439–470`; `push_frame` stamps `epoch` from `Process.epoch`, hook 3); `Marker { None,
  Unwind, Handler, RuntimeCleanup, AbortBoundary, ScopeBoundary }`; `NativeKind` (48 bytes,
  asserted) with `AtomicBoundary`, `NestedBoundary`, `ChildBoundary`, `ReExecute`, `AccessWait` and
  `Resend`. Cancellation is delivered at `exec::safepoint`, at `unwind.rs:303`, at every park, at
  the retry point and at joins. There is **no event trace** in `mt-process`: the only trace is the
  scheduler's checkpoint pass trace (`PassLog`, `TRACE_LIMIT = 4096`; `RuntimeDiagnostics
  checkpointTrace`).
- *The scheduler.* `mt_sched::Scheduler` has no `Worker` struct: per-worker `WorkDeque { queue:
  RunQueue, pool, ticks, forgotten }` (`scheduler.rs:566–578`) over mutex deques, the `IdleWorkers`
  bitset, `enter_worker`; `pick_parallel` (`:1388`) tries the own deque, the injector every eighth
  pick, then a batch steal of half a victim's deque; `prefer(pid)` (`:1863–1905`, helping: a
  runnable pid moved to the front of this worker's deque, in parallel mode only when the worker
  serves its pool), called by `end_run` on `Step::Parked` with `helper_hint` (a Future's producer, a
  Scope's runnable driver, nothing for `Turn`); drivers as `SlotKind::Driver(ScopeIdx)` with ids
  counted up from `Pid::LIMIT`, `request_drivers(scope, want, band, pool)` (`:1975`; the callers
  compute `want`: `pool_workers` for an ordinary operation in
  `mt-interp/src/structured.rs:3214–3220`, `min(window + 1, pool_workers)` for a family in
  `families.rs:1248` and `:1883`), `requeue_driver`, `retire_driver`; `idle_parallel` (`:2283–2333`:
  at most `SPINNERS_MAX = 4` spinners polling `IDLE_SPINS = 512` rounds, then `park_timeout`;
  `wake_one` wakes nobody while a worker spins; `spawn_parallel` pushes into a spinning worker's
  deque); the seeded decisions of reference mode (the band, the quantum when another process is
  runnable, the order of simultaneous wakes, the yield at an unscripted checkpoint — `rng:
  Mutex<Xorshift64Star>`); `reach(pid, name, process_name, context) -> Reach { Proceed, Yield, Hold,
  Error }`, `install_script`, `records_trace`; `Quiescer::quiesce` flushing the parked processes'
  caches (`:3197–3207`). The branch `a11.6-idle-switches` (09d483f;
  `crates/mt-sched/src/idle_switches.rs`, 1 183 lines, 245 in `scheduler.rs`) carries
  `MT_SCHED_STATS` — per worker its idle waits, polls, parks, each push wake's latency and the CPU
  of each quantum's start —, an unmerged tool M8's measurements may use.
- *Authority.* `barrier::dispatch<M: AccessMode>(mode, tables, ctx, tag, op, at)`
  (`crates/mt-authority/src/barrier.rs:283–316`): `Tag::VALUE` (1) → reads admitted as owned, writes
  an `Immutable` fault; `Tag::RUNTIME` (0) → an ownership fault; `IMAGE_SHARED_TAG` (2) → shared; a
  hit of `ctx.permits` → owned; else `dispatch_miss` (`#[cold]`, `:322`) → `barrier_miss` (`:476`,
  `tables.verdict_at`, `mode.awaits_turn`, `mode.record_verdict`). The per-operation cache is **per
  process**, inside `AuthorityContext` (`context.rs:107–162`: `cache_rd`, `cache_wr`, `cache_sh:
  [u32; 16]`, direct-mapped by `tag & 15`, an empty entry `u32::MAX`), flushed at `Scheduler::park`,
  at the executor's safepoint (`executor.rs:644–648`), by `Interpreter::quiesce` and at the grant
  sites. `AccessMode` (`mode.rs:86–166`): `write_owned`, `read_shared`, `write_shared`,
  `read_shared_unit`, `write_shared_unit`, `record_verdict` (default a no-op), `awaits_turn`
  (default false); `Plain` is `mt_authority::mode::Plain`, and the `InAttempt` mode's access type,
  `AttemptAccess` (`mt-interp/src/transactions.rs:539`, its impl `:641`), implements it in
  `mt-interp`.
  `Quiescer { fn quiesce(&self, affected: &[Domain]) }` (`quiesce.rs:14–18`); `Interpreter::quiesce`
  (`mt-interp/src/lib.rs:1564–1576`) flushes the caller's caches, runs `heap.quiesce` — a `lead
  (Quiesce)` round that every other worker acknowledges at a send or backward jump, flushing its
  running process's caches and lending its roots — and then the scheduler's `quiesce`. `tm.rs` (one
  file) has `Conflict { ReadInvalidated, OlderHolder, ValidationFailed, AuthorityChanged,
  CodeChanged, Doomed, Exhausted }`.
- *The heap.* `Chunk { start, end, top, attempt: Option<AttemptId>, discarded }` and `ChunkTable`
  with a list of positions per label (`crates/mt-heap/src/space.rs:51–63`, `:100–161`; `relabel`,
  `discard`); chunk sizes `CHUNK_WORDS` 2¹⁶, `ATTEMPT_CHUNK_WORDS` 2¹⁰, `NESTED_` 2⁷, `MEMBER_` 2⁵;
  `AllocRequest { class, format, branch, tag, len, alloc_class, runtime, outside_attempt }`
  (`alloc.rs:40–66`; the committed frame 0); the label functions `begin_attempt(worker, attempt)`
  (`:599`), `begin_nested_attempt` (`:610`), `begin_member_attempt` (`:620`), `end_attempt`
  (`:645`), `attempt_chunk_ranges` (`:693`), `commit_attempt(attempt, into: Option<AttemptId>)`
  (`:714`, the relabel) and `discard_attempt` (`:734`); `open_attempts: Mutex<HashMap<AttemptId,
  WorkerId>>` — a label open on one worker at a time (ADR-020 A.5; `lib.rs:209`). `Roots { fn
  trace(&mut self, visitor) }` (`gc.rs:20–23`), `Heap::collect(roots)` (`lib.rs:1324`), `GcStats`;
  **no census over the issued tags exists** (`tagBudget`'s comment: "the census and the reissue are
  M8's", `mt-interp/src/primitives/system.rs:2753`). The handshake (`handshake.rs`): attention bits,
  slot states `RUNNING`, `PARKED` (the acknowledgement), `IDLE`, `HELD`, `DETACHED`, lent roots;
  `Heap` the per-worker handle over the `Arc<SharedHeap>`. `mt-ledger`'s `ScopeRecord.window` is the
  family's window (§16.7's), set by `make_transactional`.
- *The CLI and the session.* `parse_runtime_flag` (`crates/manytalk/src/cli.rs:348–442`) parses
  `--reference`, `--parallel`, `--workers`, `--seed`, `--seeds`, `--timeout`, the ledger capacities,
  `--mailbox-capacity`, `--secondary-pool`, `--orec-stripes` and `--speculation-window` for the
  global position and for `verify`, `run`, `test` and `serve` (`build` takes none); an unknown
  option answers `Ok(false)` and the command reports it with the USAGE text and exit status 2.
  `RuntimeOptions` (`session.rs:127–166`) carries them to `Session::over_with` (`:418–518`), which
  builds the scheduler, the ledger, the stripe table, sets `World::set_speculation_window`
  (`:467–470`) and spawns the workers; the results file records `run.mode` and the seeds, no other
  flag (`test.rs:540–566`).
- *The corpus and the tools.* `corpus/System/StagedConformance.class.st`: a value class whose
  class-side `initialize` states the record (`Current := self basicNew setVersion: '0.1.0' stages:
  #(1 2 3 4 5 6) levelZero: #disabled …; complete`, `:62–80`), `current ^ Current`, `printOn:`
  "ManyTalk 0.1.0 (the reference language, stages 1 to 6, Level 0 disabled)".
  `corpus/System/RuntimeDiagnostics.class.st` answers `processes`, `actors`, `actorCounts`,
  `waitChains`, `speculationWindow` (the family window), `ledgerCounts`, `classTableIncludes:`,
  `isReferenceFree:`, `isAscii:`, `collectGarbage`, `codeModificationEpoch`, `isSealed:`,
  `checkpointTrace`, `leases`, `scopes`, `attempts`, `attempts:`, `ownerOf:`, `collections` and
  `tagBudget`; its class comment states §21.6 ("outside the Level 0 refinement guarantee … must not
  be used to make application decisions that are meant to have reference semantics"). The web tools'
  provisional-attempts view is `diag.attempts { limit }`
  (`corpus/Web-Tools/ToolSession.class.st:297`,
  `:1353–1387`) rendered by `web/mt-processes.js` (`#renderAttempts`, `:612–686`) and checked by
  `tools/browser_check.py --attempts` (`:1833`; the flags `--two-tabs`, `--actor-cycle`,
  `--regions`,
  `--attempts`, `--edit`, `--inspect`). The gates: `scripts/stage6-gate.sh` (six numbered steps over
  sixteen labelled commands, the soak over seeds with its `--filter` selection),
  `scripts/release-gate.sh` (ten steps; `--with-benches`
  reruns `family_costs --only scaling --runs 3`), `scripts/check.sh` (eleven gates; no time limit of
  its own). The benches: `commit_clock`, `tm_costs`, `tx_costs`, `family_costs`, `sched_costs`,
  `gc_costs` (`harness = false`); `RESULTS.md`'s "Speculative bookkeeping" rows are the closed
  children's (`:2449`, `:3523`) and "Fallback progress" says `not applicable` (`:2561–2564`). The
  corpus has 413 `Checkpoint reach:` sends in 71 files, 191 `runSchedule:…during:` sends and 419
  `<conforms:>` pragmas; none claims `F-34.3-191` or `F-34.3-192`.

**What the specification asks of stage 7, and what this record builds of it.** Stage 7 is "pure or
otherwise readily validated computations and deferred references" (§34); stage 8 adds "mutable
continuations, conditional predecessor views, adaptive tracking, and effective fallback". The
restricted form therefore has no segment state beyond the attempt itself (§23.1), no continuation
checkpoint beyond the frame that issued the send (C.2, C.7), no tracking of private storage
(§3.4.1's last paragraph speaks of general Level 0; ADR-015 §4 fixes that the restricted form reads
only the plain-load row), no conditional views (§24.6: "an implementation may avoid hypothetical
execution entirely … use immutable inputs only"), no irrevocable prefix to preserve (§23.7.3: a pure
attempt publishes nothing; re-executing pure computation is permitted) and no fallback beyond
suppression (§26.3). What it must have: the barriers of §22.3–22.6 and §25.4 enforced in the
continuation, every observation of §25.2 resolving, resolution that forwards and never exchanges
identities (§25.3), hashes definitive and IDs never reserved inside an attempt (§2.2, §2.5), one
process and no transaction per attempt (§22.1), progress (§26), roots proportional to live
attempts (§29.1), diagnostics declared outside the guarantee (§21.6, §31), the reference executor
with Level 0 off (§34.2), and the committed projection a permitted reference trace (§21.4), which
the differential oracle checks (F).

**The hand-overs M7 left to M8** (ADR-021 "Verification at M7's close"; the roadmap's "After the
first outcome"), none of them Level 0, decided one by one in J: D38's levers for the administrator's
target row (the drivers' supply, the members' wait for their turn, lock-free claims — the family's
serial establishment that binds the row at about 12 busy workers), the checks measured warm over
several operations of one process (D39), a literal `under:` plan built once (D39, question 3),
`parks`' growth with the family (range grants indexed by slot), the tag census and the reissue of
retired tags (D37, question 10), A11.5's retirement batches, `inspect`'s rebuilt registry and a
selector→implementors index (K7), the test runner's soak line, per-test budget and leftover-turn
check (K8), the cuts to 0.1.x (D37, question 6), step 5's machine rule, and three items to record
only (WS-A10.2's departures 1 and 7, `F-34.3-194`'s reference, the security contact and the public
repository).

**Two vocabularies, kept apart.** ManyTalk 0.1 already speculates: a closed-child family's later
members run ahead of their turn as *candidates* within the *speculation window*
(`--speculation-window`, `RuntimeDiagnostics speculationWindow`, `MemberMode::Candidate`,
`#childPromoted`; ADR-020 J) — §16.7's and §20's speculation, inside transactions, which the
statement distinguishes from Level 0 (ADR-021 A.2). This record uses the specification's Level 0
words and no other: a **speculative attempt** or **Level 0 attempt** (§22.1, §34.3), a **helper**
(§5.3, §27.3), a **candidate send** (the send considered for an attempt — never "a candidate" alone,
which is a family member's mode), a **deferred reference** (§25), **observation** and
**resolution** (§25.2–25.3), a **barrier** (§22.3–22.6), **accepted** and **dropped** (§22.2's
speculative acceptance; a drop is §23.6's discard), the **predictor** (§26.3's suppression). Every
flag, selector, field, checkpoint and diagnostic of M8 says `level0`, never `speculation`;
`--speculation-window` keeps its 0.1 name (renaming a shipped option is not M8's), and
`docs/use/glossary.md` carries the distinction.

## Decision

### A. The flag, the executors and the statement (§21.1, §34.2; ADR-021 A.2)

**A.1 The flag is `--level0`**, a session switch of `manytalk run`, `test` and `serve` (and of
`verify --fixpoint`, which runs Smalltalk; `build` refuses it as it refuses every runtime flag),
parsed by `parse_runtime_flag` beside `--speculation-window`, carried as `RuntimeOptions.level0:
bool` and set into `World.level0: AtomicBool` by `Session::over_with`; **off by default**. The name
is the one 0.1's statement tests refuse (`statement.rs`), so the statement's test changes with the
flag (A.3), and no other spelling is accepted: `--level0=restricted` is its explicit form, any other
value (`broad`, M9's) is a usage error ("not built"), and `--level-0` stays a usage error. The flag
is the only entry point: no class, no selector of `Processor` or `Transaction`, no primitive an
application can send turns speculation on or off — the `levelZero` diagnostic (N.3) reads it. A
served image inherits the session's flag; `serve --level0` speculates in every connection's doit.

**A.2 Both executors accept it, and the reference executor without it stays the oracle.** Under the
parallel executor attempts run on helper workers (C.3–C.4). Under the reference executor — the
default — `--level0` is the **deterministic form**: the one worker runs attempts as scheduler
entries whose interleaving with the continuation the seed decides, helping at observation (C.5,
H.1), so a stage-7 row replays from its seed and a script can hold an attempt in flight (F.4).
§34.2 is kept as the statement reads it: `--reference` without the flag is "the reference executor
with Level 0 disabled", the oracle of §21.4 against which F compares; the deterministic form is a
test form, never the oracle, and `docs/maintain/conformance.md` "Reference mode" says so. The two
alternatives the brief names are rejected: *refusing* `--reference --level0` would leave the two
stage-7 rows to the parallel executor alone, over seeds, without a forced order — `Checkpoint
reach:` cannot stand inside pure code (it is a `Suspension` primitive, a guard), so only the
runtime-internal checkpoints of N.2 can order an attempt against its continuation, and the matrix's
rule that a `passing` row passes under both executors (`--require-mode reference,parallel`) could
not be met; *ignoring* it would hide a misconfigured run behind a silent no-op.

**A.3 The statement of 0.2** (`docs/maintain/conformance.md`, "The staged-conformance statement"; ADR-021
A.2's table, its Level 0 row rewritten; `R-21.1-01`'s text and tests): "ManyTalk 0.2 is a
conforming implementation of the reference language; every execution without `--level0` is a
reference execution, as 0.1's were. With `--level0` it runs **restricted Level 0** (stage 7):
speculative pure prefetch with deferred references, off by default, under which the committed
projection of an execution refines the reference language (§21.4), checked by the differential
oracle over seeds (F) and by the stage-7 rows. Broader Level 0 (stage 8) is left out: segments,
conditional views, the irrevocable prefix, fallback — the stage-8 rows stay `missing`." The row's
"rejected before effect" cell becomes "off by default; one entry point, the session flag; no class,
no application primitive" and its test cell names `StagedConformanceTest` and `statement.rs`. The
three places that state the fact change together (slice D8.1):

- `StagedConformance current levelZero` answers `#disabled` without the flag and `#restricted` with
  it. The record stays a sealed value stated at boot for every other field; `current` answers the
  boot-time record with its `levelZero` field replaced by the session's mode, read through the
  `Diagnostic` primitive `level0Mode` (N.3) — the one fact of the statement that is the session's,
  not the image's —, and `printOn:` says "Level 0 disabled" or "restricted Level 0 (--level0)".
  `stages` stays `#(1 2 3 4 5 6)`: stage 7 is behind a flag, not part of what every execution is.
- `testLevelZeroHasNoEntryPoint` becomes `testLevelZeroIsOffByDefaultAndHasOneEntryPoint`: the
  seven globals stay absent (a deferred reference is never an object and Level 0 has no class),
  `Processor respondsTo: #levelZero` and `Transaction respondsTo: #speculate:` stay false,
  `RuntimeDiagnostics levelZero` exists and answers the mode (`#disabled` or `#restricted`), and
  the record agrees with it; `statement.rs` asserts that `--level0` is accepted by `run`, `test`
  and `serve` under both executors, refused by `build` and with any value but `restricted`, that
  `help run|test|serve` names it, and that `--replay` and `--record` stay usage errors.
- `tools/spec_matrix.py`: `STATEMENT_STAGE = 8`; the statement's list "The rows of stages 7 to 9"
  splits into "The rows of stage 7, passing behind the flag" (exactly the stage-7 rows, each
  `passing` or `planned` — `planned` until the stage-7 gate ingests them) and "The rows of stages 8
  and 9" (exactly the rows of stage 8 or higher, none `passing`); `test_spec_matrix.py` follows.

**A.4 What the gate records when the flag is off.** Nothing changes: every row of stages 1 to 6
passes with the flag off, as the release gate's step 1 runs them; the §34.4 baseline (step 5) is
measured with the flag off and must hold (G.4); the stage-7 rows and the Level 0 suite run with the
flag on in the stage-7 gate (K.4), both executors, and are `passing` in the matrix because they pass
there — the statement names them as passing behind the flag. Should G.5's rule remove the flag, the
statement is 0.1's again with one added sentence (the experiment and its numbers), the two rows
return to `missing` with their tests deleted from the tree (kept on the branch), and
`STATEMENT_STAGE` returns to 7.

**A.5 Names** are the Context's: `level0` in every flag, field, selector, checkpoint and diagnostic;
"speculative attempt", "helper", "candidate send", "deferred reference", "barrier", "accepted",
"dropped", "predictor" in the documents; never "candidate" alone, "window" or "promotion", which
are the closed children's. **Level 0 adds no syntax** (D6): no selector an application sends, no
pragma, no annotation — a standard Smalltalk program is unchanged, speculation being an execution
strategy under a session flag, so there is nothing to show in a standard form and nothing to
desugar.

### B. The checked effect summary (§30.1–30.2; ADR-009 P8; ADR-015 §1 and §4)

**B.1 Two mechanisms, one meaning: guards for soundness, a static summary for candidacy.** A send's
effect summary is *checked* in §30.1's third sense, "runtime guards": the helper runs the attempt in
the `Speculative` mode (C.4), whose every access and every primitive call is one of pure
computation, an immutable read or a write into the attempt's own fresh allocation — anything else
is a **guard**, which ends the attempt as dropped, and nothing of a dropped attempt is ever
observable (C.7). Soundness therefore never depends on an analysis. A **static candidacy summary**,
computed by the runtime from the method's bytecode, decides only whether a send is worth *trying*
(C.1); it is advisory, and §30.2's safe choice for what it cannot see — the callees of dynamic
dispatch, the receiver's mutability — is the guard. The three other routes are rejected: *the
compilers* would both have to compute one identical summary (two implementations, the fixpoint
comparing them) and store it in the method object, which has no spare slot (Context: slots 0–10
taken; a twelfth slot is a layout change and an in-image mirror); *installation* has the same slot
problem and cannot see callees either; *guards alone* would try every send and learn only by
dropping, which the predictor can do but at the cost of a hand-off per lesson. The summary is
computed **at first candidacy, in the worker's method cache entry**: `CacheEntry` gains `summary:
u8` (`UNKNOWN` at fill in every mode; the `Level0` mode computes it on the first `Send` that reaches
the entry and stores it), so a `Plain` fill computes nothing and the flag-off path is untouched; the
entry's growth from 32 to 40 bytes is measured on the `Plain` loop before it is kept (E.2's lesson
of A11.5, where an unused field cost up to 9 % at one environment size), the fallback a parallel
`[u8; 1024]` beside the cache. The code-modification epoch invalidates the summary with the entry.

*Amended by ADR-026 B.5 as amended for 0.7.0 (the administrator's decision D153; slice WS-SC1,
2026-11-27):* the method cache is **1 024 sets of two ways** — 2 048 entries of 32 bytes, 64 KiB a
worker, each set one aligned 64-byte line — where it was 1 024 direct-mapped entries (the fallback
above, a parallel byte array, is what shipped from slice WS-L1.1 on); a set is chosen by the
receiver's class index and the selector's **identity hash** (a Symbol's semantic hash; ADR-001's
note of slice WS-SC1) where it was chosen by the selector's address, and a fill takes the set's
first empty way, else its least recently used (one bit per set, written on a hit only when it
changes). The arrays per entry are **per slot**, sets × ways, and follow the entry the slot holds:
the summary byte (`level0`, 2 048 bytes), the record index (`level0_record`, 2 048 `u16`s) and,
in the measuring build `level0-bound`, `level0_no_record` (2 048 flags) — 6 KiB a worker beside
the entries' 64 KiB, allocated at the worker's first consideration as before, a slot's entries reset
at its fill and all of them at every clear and at the predictor's reset (ADR-028 R.1).
`lookup_cached_at` answers the slot of the hit or of the fill. The issue record's `cache_index`
names the entry's **set**: the lesson is learnt on the observing worker (slice L1.2's notes),
whose cache may hold the method in the other way of that set, so `MethodCache::level0_follow`
finds the method's way by its entry — its class, method and epoch — and leaves every byte alone
when no way holds it (the predictor's lessons, WS-L1.2, find the byte through it). The send's one
test of its byte is unchanged (C.1). 0.2.1's slice WS-A13.1 built the same once and it was not kept
(ADR-026's outcome, finding 5).

**B.2 What "pure" and "immutable read" mean for the restricted form** — against the plain-load row
of ADR-015 §1, which ADR-015 §4 already fixes as the restricted form's reach. Inside an attempt the
helper may:

- execute bytecodes over the attempt's own frames — pushes, pops, jumps, the temporary stores
  `StoreTemporary`, `PopStoreTemporary` and `PopBindTemporary` into its frames' slots, returns, and
  a `ReturnNonLocal` whose home is one of the attempt's frames;
- read literals and immediates; read the slots, bytes and words of objects whose H1 tag is
  `Tag::VALUE` (1) — completed values, read-only identity objects: literal arrays, the Arrays
  `asReadOnlyCopy` answers, descriptors, manifests —; read sealed class-side and global bindings
  (`PushGlobal` on a tag-1 binding) and a bound `WriteOnce` (an acquire load, ADR-019 K.1; an
  unbound one is a guard: its rule is an application callback);
- send messages — dynamic dispatch through the helper's method cache (per worker, keyed by the
  epoch), the callee running in the same mode — and call primitives of category `Pure`,
  `ImmutableRead` or `ManagedReadWrite` that have a `Speculative` instantiation (C.4): the
  storage-free ones as they are, the storage-touching ones through the guarded barrier, so that
  allocation, `at:put:` and `instVarAt:put:` into the attempt's own allocations and `at:` and `size`
  of tag-1 objects are admitted and every other target is a guard;
- allocate identity objects and values into the attempt's chunk, under the process's home tag
  (C.2), write them in place and complete values; create blocks whose home is an attempt frame and
  evaluate them; intern symbols (the symbol table is runtime metadata under its own lock; a symbol
  a dropped attempt interned is a value nothing can tell from one interned later).

Everything else is a guard: a read of a slot, byte or word of an object that is neither tag 1 nor
inside the attempt's chunks — **owned mutable storage** the continuation can write, **borrowed
read-only storage**, actor-owned storage, objects of shared regions, `var` bindings and
`SharedStorage` cells are all **out** (the brief's four cases): the restricted attempt keeps no
read set and tracks no private storage, which is stage 8's (§3.4.1's last paragraph; "in under
validation" is M9's, Open questions) —; a store into any such object; a primitive of category
`ProcessState` (`Processor activeProcess`, `DynamicBinding value`, `ProcessLocal value`,
exceptions' `signal`, process control), `Authority`, `Suspension`, `IndependentCreation`,
`External`, `ReflectiveModification`, `Diagnostics` or `Unclassified`; `objectId`, an explicit deny
whatever its category — observing an ID reserves it, and §2.5 forbids an attempt to reserve one;
`PushThisContext`; a non-local return whose home lies outside the attempt (`CannotReturn`'s case);
`doesNotUnderstand:` and every signal (a guard before any handler search, so **no handler ever runs
inside an attempt**, §25.4); a code epoch that moved (polled at the attempt's safepoints, as
`InAttempt` polls it at backward jumps); a drop requested by the continuation (C.8). There is no
step budget: a pure send that does not terminate does not terminate inline either (§26.4), and the
continuation waits for it as the reference execution would run it.

What the summary says of the brief's cases: **block arguments** — a candidate send may take a block
whose `CaptureManifest` holds only `ImmutableBinding` entries and whose `HomeDescriptor` has no
non-local return (a `MutableCell` capture would be owned storage; a non-local return would target
the continuation's frame); a `SelfReference` is admitted when the block's receiver passes the
operand test (C.1). An immutable binding may still name a mutable object (`| arr | arr := Array new:
3`), which the guard catches at the first slot read and the predictor remembers. **`thisContext`**,
**dynamic bindings** and **process-local state**: guards (ADR-009 P8 keeps them out of computational
methods, and the summary marks `PushThisContext` statically). **Allocation inside a pure send**:
into the attempt's chunk; a value result acquires no allocation identity (§25.3: representation
identity, §1.8.4); an identity result keeps its allocation, its hash and the process's tag when the
chunks join the committed state at acceptance (C.5) — its **hash** was drawn at allocation from the
helper worker's xorshift stream (ADR-001, M2's notes: per-worker streams, address-independent) and
is definitive (§2.2) before anything inside the attempt observes it; a dropped attempt's objects die
with its chunks, and the inline re-execution's objects are different objects with hashes of their
own (§2.3). **Exceptions**: a signal inside the attempt is a guard; the attempt is dropped and, as
after every drop, the send runs again inline **at its logical position** — the issuing frame rewound
to the send (C.7) —, where the exception, if it recurs, is signalled into the continuation's
handlers exactly as the
reference execution signals it; nothing is stored in the deferred reference and raised later
(§25.4).

**B.3 The static candidacy summary.** `mt_bytecode::summary::candidacy(method: &CompiledMethod) ->
Candidacy` (a new module of `mt-bytecode`, a pure function over the method's bytecode and its
blocks', unit-tested against literal expectations as the verifier is; stored nowhere in the image,
so `Kernel-Compiler` mirrors nothing and the fixpoint is untouched). Its bits: `NO_MANAGED_STORE`
(no `StoreReceiverVariable` 0x10, `PopStoreReceiverVariable` 0x18, `StoreOuterTemporary` 0x12,
`PopStoreOuterTemporary` 0x1A, `StoreGlobal` 0x13 or `PopStoreGlobal` 0x1B in the method or any of
its blocks; the temporary stores 0x11, 0x19 and 0x1C are the attempt's own), `NO_THIS_CONTEXT` (no
`PushThisContext` 0x09), `NO_RECEIVER_READ` (no `PushReceiverVariable`, `StoreReceiverVariable` 0x10
or `PopStoreReceiverVariable` 0x18 in the method or its blocks, and since slice WS-L1.6 (D51) no
`PushSelf` 0x05 but one a `ReturnMethod` 0x40 follows directly: the method's own code neither
touches the receiver's slots nor hands the receiver on — a send to `self`, `self` passed on, `self`
a block answers or returns non-locally —, which admits an ordinary receiver in C.1; the method's
own `^ self` reads nothing of it), `PRIMITIVE_OK` (the method's own `<primitive:>` is `Pure`,
`ImmutableRead`, `ManagedReadWrite` or absent, and not `objectId`), `HAS_LOOP` (a `JumpBackward`
0x33: the cost hint), `SENDS` (the `Send`/`SuperSend` count, saturating at 15: the other hint).
`MAY_SPECULATE` is `NO_MANAGED_STORE && NO_THIS_CONTEXT && PRIMITIVE_OK`; the predictor (H.2)
refines it with the hints and the site's history. Callees are not analysed — dispatch is dynamic —
and need not be: the guards are the summary's check.

**B.4 ADR-009 P8 becomes measurable.** `manytalk inspect <image>` prints `speculable methods: N of M
(by their bytecode, ADR-022 B.3)` from the same function over the image's methods (slice B8.1), and
`RuntimeDiagnostics levelZero` (N.3) answers the session's counters of candidates, attempts, accepts
and drops by cause, so the corpus stream can find the computational methods that a store or a
`thisContext` keeps from speculating.

### C. The candidate send and the speculative attempt (§22.1, §23.7.3, §23.7.7, §27.3)

**C.1 When a send becomes a candidate.** In the `Level0` mode — the continuation's mode with the
flag on (C.3) — at a `Send` or `SuperSend` (never a `SendSpecial`: the special selectors are
arithmetic and comparison, far under the floor) whose cache lookup resolved to a compiled method (a
`Resolved::Primitive` entry is never a candidate):

1. the entry's summary says `MAY_SPECULATE` (computed on this first consideration, B.1);
2. the operands are **resolved and admissible**: a deferred operand is observed first (D.3). The
   **receiver** is an immediate, `nil`, `true` or `false`; or a heap object with H1 tag `Tag::VALUE`
   — a completed value or a read-only identity object —; or a **class** (a region-0 object,
   `IMAGE_SHARED_TAG`: its slots are reached only by reflection, a guard, its class-side bindings
   are tag 1 or shared cells, a guard, and a change of its methods moves the epoch); or **any other
   object when the summary has `NO_RECEIVER_READ`** (B.3: the method's own code never reads `self`'s
   slots; since slice WS-L1.6 neither does it send to `self` or pass `self` on, which the guard
   used to catch at the first read and the predictor then remembered) — so the kernel's
   `self f: 1` on an ordinary object, `f:` sending nothing to its receiver, and
   `Foo gcd: a with: b` are candidates, which the tag-1 rule alone would never admit. An
   **argument** is an immediate, a value, a tag-1 object, a class, a block admitted by B.2's
   manifest rule, or any other object, whose slots the method reaches only through sends (`at:`,
   `size`, …): a read of mutable storage there is a guard, and the predictor suppresses the method
   after it (H.2);
3. the process is outside a transaction (`txn` is `None`; the `InAttempt` mode issues nothing, C.9),
   `mask_depth == 0`, its home region exists (`AuthorityContext.home` bound: a first allocation on a
   helper and on the continuation at once would create it twice) and no allocation lease is
   selected (`alloc_stack` empty: quota charges are the lease's state);
4. the predictor says yes (H.2): the method is not suppressed and its cost hint or history clears
   the floor;
5. a slot of the process's attempt table is free and the frame snapshot is taken (C.2, C.7).

Otherwise the send runs inline, exactly as today. With the flag on and no attempt live, candidacy
costs one bit test per `Send` on the cache entry's `summary` (most methods fail it, and the rest is
skipped), measured in G.2.

**C.2 The record and the table.** `Process` gains `level0: Option<Box<Level0Table>>`, allocated at
the process's first candidate (native memory; a failed allocation makes the send inline):

```rust
pub const LEVEL0_SLOTS: usize = 8;          // a stream default; sized by P2.2
pub struct Level0Table {
    slots: [Level0Slot; LEVEL0_SLOTS],
    generation: u64,                        // the next slot generation
    live: u8,                               // slots neither Free nor Resolved (D.6's one load)
    next_order: u32,
}
pub struct Level0Slot {
    state: AtomicU8,  // Free | Issued | Running | Preempted | Held | Done | Dropped | Resolved
    generation: u64,                        // in the deferred oop's payload (D.1)
    order: u32,                             // issue order: resolution runs in it (C.6)
    shell: Mutex<Option<Box<Process>>>,     // the execution shell; None only while a helper runs it
    waiting: AtomicBool,                    // the owner parks on this slot (C.5's protocol)
    result: AtomicU64,                      // release-stored by the helper, acquire-loaded (C.5)
    cause: AtomicU8,                        // Guard | Exception | Epoch | Cancelled | Pressure
    frame: FrameRef, pc: u32, operand_height: u32,  // the rewind point (C.7)
    temps: SmallVec<[Oop; 8]>,              // the issuing frame's temporaries at the send (C.7)
    method: Oop, issued_ns: u64,            // the predictor's record (H.2)
}
```

The **shell** is an `mt_process::Process` without logical identity: `pid` the owner's, `object`
`Oop::NULL`, `kind: ProcessKind::Shell { owner }` (a new field read by `run_for`, C.3), `frames`
and `stack` reused across attempts (kept in the slot), `authority` an `AuthorityContext` whose
`home` is the owner's home tag and whose caches are empty and never filled — the guarded barrier
never reaches the probe or the slow path that fills them (C.4) —, `attempt: Some(Box<Attempt>)`
with `kind: AttemptKind::Level0` (M8.0's
new field: `Transaction | Level0`), a fresh `AttemptId` from `World::next_attempt_id`, the
`code_epoch` at issue, `chunks: ChunkRanges`, every log empty — reusing `Attempt` lets
`Heap::begin_attempt`, `end_attempt`, `commit_attempt` and `discard_attempt`, the chunk ranges and
their refresh after a collection serve unchanged —, `txn: None`. Beneath the method's frame sits a
native `Level0Boundary { slot }` frame (`NativeKind`, 48 bytes kept; marker `RuntimeCleanup`), where
the method's return lands and whose phase records the attempt's checkpoints (N.2).

§23.7.7's **mandatory resource**: the restricted attempt publishes no ordinary effect, so the only
continuation to preserve is the issuing frame and its rewind snapshot, both secured *before* the
attempt is issued; a full table, a failed `Box` or a frame whose temporaries exceed the snapshot's
capacity (`SmallVec` spills to the heap; a spill failure is a refusal) make the send **inline, never
a failure and never a wait**. The table is bounded, so the roots it adds are proportional to live
attempts (§29.1, I.1).

**C.3 Issuing: the hand-off out.** At a candidate send the continuation (a) takes a free slot —
`generation += 1`, `order = next_order++`, `live += 1`, the frame reference, `pc`, the operand
height below the receiver, the temporaries copied into `temps` —; (b) prepares the shell: the
receiver and arguments moved into the shell's stack (they are immutable: copying the oops is the
whole hand-over), the `Level0Boundary` frame pushed, the method activated above it by the code
`send_in`'s `activate_method` uses, the `Attempt` record set with the current `code_epoch`; (c)
publishes the attempt as a scheduler entry — `Scheduler::offer_level0(Level0Ref { pid, slot,
generation }, band, pool) -> bool`, a `SlotKind::Helper(Level0Ref)` entry (ids counted beside the
drivers' from `Pid::LIMIT`, invisible to logical reflection and absent from `RuntimeDiagnostics
processes`, listed by `attempts`, N.3) pushed to the **issuing worker's own deque**, in the
process's band, and one idle worker woken (`wake_one`, a no-op while a worker spins: spinners find
it by stealing, as spawns are found) — the continuation keeps its worker; (d) pushes
`Oop::deferred(slot, generation)` (D.1) as the send's result, arrives at `#level0Issued` and
continues. The reference executor's one worker pushes the entry into its one queue, where the seed
interleaves it with the continuation (K.1 of ADR-020 names the mechanism). The cost — the snapshot's
copy, the shell's frames, the deque's mutex, the wake — is G.2's "the attempt's cost"; the wake's
latency, 7–13 µs a push wake on both machines (A11.6), is the floor of a send worth speculating on
(H.2).

**Hand-over H10** (ADR-015 §2's table gains a row, Amendments) is the slot protocol, every movement
of the shell between threads one release-acquire pair and never per access: (1) the **offer** — the
deque entry is a *token* for `Level0Ref`, pushed under the deque's mutex after the continuation
wrote the shell's words, popped under it by whichever worker takes it; (2) the **claim** — the taker
performs CAS `Issued → Running` or `Preempted → Running` on the slot's state — or `Held → Running`,
a transition only the token a released hold re-offers may make (F.4), since the owner parks on
`Held` and never claims it — and moves the shell out of the slot under that CAS; a token whose CAS
fails — the owner claimed first (C.5), a stale generation — is dropped on the floor; (3)
**preemption and a hold** — at a quantum's end, or at a
held checkpoint (F.4), the helper detaches the label, moves the shell back under CAS `Running →
Preempted` or `Running → Held` and requeues the token (a held one goes to the checkpoint's hold
list), so the shell is always either a worker's running process or in its slot; (4) **completion**
— the result release-stored into `Level0Slot.result`, the shell moved back, CAS `Running → Done`
or `→ Dropped`, then the owner woken when `waiting` is set; (5) the **owner's claim** — the same CAS
as (2) without a token (helping, C.5); (6) the **drop request** — `cause` stored by the owner and
read by the helper at every safepoint with its attention poll (a sequentially consistent pair); (7)
the **relabel** of the attempt's chunks under the chunk table's lock at acceptance. The helper reads
only data every thread may read plainly (tag 1, immediates, its own chunks). The quiescence
handshake and a world stop reach the helper because it is a worker polling its attention word at
every send and backward jump of the shell's `exec` loop, lending the shell as its running process's
roots; a shell in its slot is the owner's root (D.7). The protocol — states, generations, token,
thief, owner and drop request — has a model check (K.3), as ADR-015 §6 asks of a new hand-over.

**C.4 The helper's run.** A worker that pops a token — its own, stolen, or the continuation itself
(C.5) — claims the slot (H10's CAS, the shell out), attaches the attempt's label
(`Heap::begin_level0_attempt(worker, id)`, chunks of `LEVEL0_CHUNK_WORDS = 2⁸`, a stream default
P2.2 sizes), arrives at `#level0Started` (a first run) and runs `run_for(shell, budget)` in the
**`Speculative` mode** (`run_for`'s dispatch gains the shell's branch: `Shell → Speculative`, then
`txn → InAttempt`, then `World.level0 → Level0`, else `Plain`; one test per quantum). The attempt is
preemptible: at a quantum's end the label is detached (`end_attempt`, per quantum as ADR-019 B.8),
the shell goes back into its slot as `Preempted` and the token is requeued (H10 step 3); a hold at a
helper checkpoint is the same with `Held` (F.4).

The `Speculative` mode has `IN_ATTEMPT = true` for the epoch poll and **`GUARDED = true`**: a new
`const GUARDED: bool` of `AccessMode`, false for `Plain` and `InAttempt`, which `barrier::dispatch`
tests **first** — before the region-0 branch and the cache probe — and which the compiler removes
from the two unguarded instantiations (the `Plain` loop is measured, M8.0 and L1.1). In a guarded
mode `dispatch` admits `Tag::VALUE` for reads (a write an `Immutable` fault, as today), admits any
object inside `Attempt.chunks` for reads and writes (the range test), and answers the new
`ModeFault::Guard` for every other tag — `Tag::RUNTIME`, `IMAGE_SHARED_TAG` and every subdivision
tag, the owner's own included —; the probe, `dispatch_miss`, `barrier_miss`, `verdict_at` and
`ctx.admit` are never reached, so the shell's caches stay empty and no verdict is ever recorded.
Two paths reach the mode without `dispatch`: `read_binding` and `write_binding` hand a `var`
binding straight to the mode's `read_shared` and `write_shared` (`barrier.rs:862–896`), and the
shared-unit paths likewise — so the `Speculative` mode's `read_shared`, `write_shared`,
`read_shared_unit` and `write_shared_unit` hooks **answer `Guard` themselves** (B.2 excludes `var`
bindings and every shared cell), and its `write_owned` answers `Guard` too, though no owned write
outside the chunks ever reaches it: every hook of the mode is closed. Primitives: `PrimitiveEntry`
gains a third column, `fun_speculative: Option<PrimFn>`, beside
`fun_in_attempt`; the effect gate in `send_in::<Speculative>` runs a primitive **only through it** —
the storage-free rows of `Pure` and `ImmutableRead` (immediate arithmetic and comparison, `class`,
`identityHash`, `==`, the Float and LargeInteger constructors over immediates) declare `fun` as it,
the storage-touching rows of the three categories get a mode-generic instantiation whose heap
accesses go through the guarded barrier (as `fun_in_attempt` does for `InAttempt`), and
`L0Class::of(effect)` admits only the three categories — and answers `Guard` for every other
category, for `objectId`, and for a row of the three categories without the column. The 104 rows of
the three categories are classified one by one in L1.1, which its size reflects (L.1); a row left
without the column is merely never speculated through. The attempt ends at the `Level0Boundary`
frame: a normal return → the result release-stored, the label detached, the shell back and the slot
`Done` (H10 step 4), `#level0Completed` arrived at, the owner woken when it waits; a `Guard`, a
signal, a moved epoch or a drop request → the frames dropped without cleanups (no `ensure:` block
of an attempt ever runs: nothing was established), the label detached and `discard_attempt(id)`
run, the shell back and the slot `Dropped(cause)`, the owner woken. The helper never delivers
cancellation, never parks (a `Suspension` primitive is a guard before it registers a waiter), never
runs a handler and never issues an attempt of its own (depth one in M8).

**C.5 Acceptance and the outcomes at observation** (D.3 says what observes; §22.2's "speculative
acceptance"). The continuation resolving slot *s* finds it:

- **`Done`**: it validates — the attempt's `code_epoch` equals `World.code_epoch` (hook 8; a
  modification published since makes the result stale: the attempt is treated as dropped) — and
  nothing else: no read of mutable storage was made and no grant was used, so there is no read set,
  no datum and no verdict to check (the restricted form's whole point); then `Heap::commit_attempt
  (id, None)` relabels the chunks into committed state, the result is acquire-loaded and substituted
  (D.4), the slot becomes `Resolved` until the issuing frame returns (D.5) — since slice L1.5 it
  is freed at its acceptance (its notes) —, `#level0Accepted` is arrived at and the counters move;
- **`Dropped(cause)`**: the continuation rewinds the frame to the send and re-executes it inline
  there (C.7), `#level0Dropped` arrived at;
- **`Issued` or `Preempted`** (no worker runs it now): the continuation **helps** — it performs the
  claim's CAS itself (H10 step 5; the token, wherever it lies, later fails its CAS and is dropped),
  takes the shell and runs it on its own worker in the `Speculative` mode to its end, then proceeds
  as `Done` or `Dropped`; §27.3's "the waiting worker runs the attempt itself", and the reference
  executor's only way;
- **`Running` or `Held`**: it parks on `WaitReason::Level0(slot)` (kind `#level0`) — a managed wait
  and a cancellation point (§22.4: "a wait suspends the logical continuation rather than retaining
  an executing speculative attempt"; a request pending here is delivered after C.8's rewind) —
  **under the slot's protocol**: it sets `Level0Slot.waiting`, re-reads the state — a slot that has
  moved on meanwhile is handled as above, after the owner **clears `waiting`** and proceeds without
  parking —, and only then parks; the helper publishes its outcome first and reads `waiting`
  afterwards, waking the owner when it is set (`Scheduler::wake` is idempotent, and a wake that
  arrives before the park is recorded answers `WokenMeanwhile`, ADR-011 A.1), so no wake is lost. A
  wake the helper sends after the owner proceeded is **stale** and completes no other wait: a
  wake of a process that is not waiting is a no-op, and a process it finds parked on something else
  re-executes that wait's primitive and re-parks (ADR-011 B.2's spurious wakes); `waiting` is reset
  at slot reuse, and K.3's model checks the property. The owner is woken at `Done` or `Dropped`, or
  when a hold is released and the attempt completes.

**C.6 Order and multiplicity.** An observation or a barrier resolves **every live slot of the
process in issue order** before the observing operation proceeds: a `Done` slot is accepted and its
result substituted; the first `Dropped` slot **rewinds** the frame to its send (C.7), which discards
every later slot — the replay issues them again, or not — and ends the resolution, the observing
operation being reached again by the replay if at all. The order keeps every re-execution at its
own position in program order (§23.7.2 asks for one legal ordered history of the individual
accesses), and an earlier slot accepted in the same resolution stands in the restored frame (its
slot stays `Resolved`, D.5; since slice L1.5 its result alone stands there, the slot freed at the
acceptance). Live slots are at most eight (C.2).

**C.7 The drop and the rewind: every drop re-executes the send at its own position.** A drop is the
proof that the prefix's assumption — "the send was pure" — was wrong: a guard drop says the callee
touched mutable storage, an epoch drop that its code is now unknown (§30.2), a signal that the
reference execution never ran the prefix at all (§25.4). §23.2 names the case: when the continuation
depends on an invalid assumption about the callee it "must be discarded or repaired; discarding only
the callee is insufficient". Nothing in a drop's cause bounds what the inline re-execution will do —
it may write owned storage the prefix read and read shared cells the prefix read, and no single
ordered history could then explain the prefix's reads and the re-execution's accesses together
(§23.7.2's "each read at its justified position … the process's program order"; §3.3–3.4's
per-location coherence). So **every drop rewinds the issuing frame to the send**, and the send runs
inline **at its own position**: every frame above the issuing one is dropped (the prefix's inline
sends, pure so far: nothing to clean up, and an `ensure:` the prefix established was never sent in
the execution that now follows), `pc` is set to the send, the operand stack is cut to the recorded
height (the operands beneath the send's receiver are still in place), the temporaries are restored
from `temps` (a binding the prefix assigned is unassigned again), every later live slot is dropped
and freed (the replay issues them again, or not), the slot is freed, `#level0Rewound` is arrived
at, and the send executes from its beginning — binding its result, or signalling into the
continuation's handlers, exactly where the reference execution would. The prefix's reads were
provisional observations that nothing incorporated — incorporating one is a barrier (E) —, and the
rewind discards them with the frames before the replay reads again (§23.7.4: "recovery must
distinguish invalidated provisional observations from established earlier observations"). Objects
the prefix allocated are garbage; the prefix stored into nothing (E). The refinement that re-runs a
guard-dropped send inline *under the guards* first and binds its result late when it completes pure
is M9's at best: it needs the guards on the continuation's path. A drop therefore costs the prefix's
work once, which the predictor answers by suppressing the method after its first drop (H.2) and
which `thrash`'s long-prefix row measures (G.1). Every drop counts in the diagnostics (N.3).

**C.8 Cancellation, masking and termination.** A request against the process is recorded as today
(`Process.cancel.requested`, shared with the ledger's child record) and delivered at the process's
cancellation points — every park, `WaitReason::Level0` included, the safepoint with `mask_depth ==
0`, joins, the retry point. Accepting it with live slots, the continuation first marks every live
slot dropped (`Level0Slot.cause = Cancelled`; a running helper reads the slot's state with its
attention poll at its next safepoint and stops, discarding its chunks), arriving at
`#level0Dropped` for each slot so dropped (N.2: the arrival F-34.3-192's leg (a) reads), then
**rewinds the issuing frame to the earliest live send** (C.7), arriving at `#level0Rewound`, and
delivers the cancellation **at that send's safepoint** — a `Send` is a safepoint (ADR-011 B.4) —,
so that the unwind runs only the `ensure:` blocks the
execution had established before the send and none the prefix established, which no reference
execution with an undone send contains; a request that arrives at a `WaitReason::Level0` park is
delivered the same way, the park's `Resend` frame belonging to the observing operation above the
send and going with the prefix. It does not wait for the helper to stop (the helper touches only
immutable data and its own chunks) — the slot's generation protects the shell from reuse until the
helper has handed it back. `mask_depth > 0` issues no
attempt (C.1) and defers delivery as today (§8.4). A process that terminates with live slots drops
them the same way; its `Level0Table` is freed with it after the last helper's hand-back. A fatal
**error** of the continuation takes the same rewind first (the amendment "an error beside a live
attempt").

**C.9 Inside transactions: off in M8.** §22.1 allows an attempt inside a transaction that accepts
into the transaction-local frontier (§16.7.14, §22.5's last line). M8 does not build it: the
`InAttempt` mode issues nothing, closed-child members run in `InAttempt`, and `atomicRun` and
`atomicNestedRun` are barriers (E) that resolve the live slots before the attempt begins (§22.5:
outer transaction entry is a hard boundary). The alternative — an attempt whose chunks join the
transaction's label and whose acceptance advances the transaction-local frontier — needs the
attempt's result to enter the transaction's undo and redo bookkeeping and the family's witness, and
is M9's (Open questions). Under the flag a program that spends its time inside `Transaction atomic:`
therefore gains nothing, which G says.

### D. The deferred reference (§25; ADR-001)

**D.1 The oop.** `mt_core::Oop::deferred(slot: u8, generation: u64) -> Oop` encodes the word
`(generation << 11) | (slot << 3) | TAG_DEFERRED` — the generation's low 53 bits, the slot's 8 —,
with `deferred_slot()` and `deferred_generation()` beside today's `is_deferred` and
`OopKind::Deferred`.
The payload is **never an address**: it names a slot of the issuing process's table and the
generation that slot had, which only that process can resolve, and a stale generation resolves to
nothing (a defect the debug build reports). `mt-core`'s invariant "nothing in this crate can
produce a deferred reference" becomes "only `mt-interp`'s `Level0` mode produces one, through this
constructor"; the heap's debug assertions against a deferred word in a slot, the image loader's
`ImageError::Corrupt` and completion's `CompletionError::DeferredReference` stay exactly as they are
and become the proof of D.2. A deferred oop is not an object: it has no class, no ID, no allocation
identity and no protocol (§25.1); `class_index_of` answers `None` as today, and a send to it is an
observation (D.3), never a dispatch.

**D.2 Where it may live: the operand stack and the temporary slots of the frame that issued the
send, in its own process — nowhere else.** Not in a heap slot (the assertions), a captured cell or a
block's copied values (D.3 resolves at `CreateBlock`), a materialised `Context` (`thisContext` is a
barrier), another frame (an argument is observed, a return resolves, D.5), a message, a boundary
crossing or an image (I.2). This is the brief's "simplest" and the recommendation. The alternative
— deferred references in **heap slots of the continuation's fresh owned storage**, so that a pure
`collect:` could fill an Array with deferred elements observed late — costs: a tag test in every
slot read of the `Level0` mode (`read_slot`, `at:`, every primitive that reads slots, byte and word
reads excluded), the collector skipping deferred words in heap slots (it does already), boundary
validation, value completion, `asReadOnlyCopy` and the inspector resolving before they walk, a
`Resolved` slot kept alive by heap references instead of a frame, and above all a rewind (C.7) that
must undo the prefix's stores — an undo log of the continuation, which is stage 8's "mutable
continuations". It is the first lever of M9 and an open question; stack-only costs nothing in
`Plain` and only D.6's compares in `Level0`.

**D.3 Every operation that resolves** (§25.2: "receivers, arguments, identity comparisons, primitive
operands, collection elements, and reflection"; "receiver interception alone is insufficient"), in
the `Level0` mode:

- the **receiver and every argument** of a `Send`, `SuperSend` or `SendSpecial`: `send_in::<Level0>`
  tests the operands' tags before the lookup (`SendSpecial`'s fast path rejects a non-SmallInteger
  operand already, so its slow path tests); a primitive's operands are thereby covered — every
  primitive is reached by a send —, `==` and `identityHash` among them;
- a **store into a heap slot or binding** — `write_slot`, `write_binding`, the shared paths,
  `rt_set_owned_slot` for an outer temporary, the write paths of `ManagedReadWrite` primitives —:
  the stored value is resolved first (and the store is a barrier that resolves every live slot, E);
- a **`CreateBlock`** whose copied values include a deferred oop: those slots resolve before the
  block exists (a block may be stored or escape);
- a **return** of the issuing frame — method return, block return, `ReturnNonLocal` out of it — and
  an **unwind** through it: every live slot of the frame resolves first (D.5), or, when the unwind
  is a cancellation, is dropped after C.8's rewind;
- **`PushThisContext`** and every reflective operation (`instVarAt:`, `printOn:`, the inspector,
  `RuntimeDiagnostics processes`): barriers that resolve all (E), so a materialised context never
  holds one and a tool reads only values; the diagnostics list a process's live attempts as counts
  (N.3), never a value.

Pushes, pops, duplicates, jumps and the issuing frame's own temporary stores (`StoreTemporary`,
`PopStoreTemporary`, `PopBindTemporary`) move the oop without observing it; a conditional jump on a
deferred oop is a `jumpIfTrue/False` operand — a read of a boolean — and observes (the `exec` arm
tests the tag beside its `true`/`false` test, which it fails as a non-boolean today).

**D.4 Resolution forwards and exchanges nothing** (§25.3). When slot *s* resolves to the result *r*,
the continuation replaces `deferred(s, gen)` by *r* in every stack and temporary slot of the issuing
frame that holds it (a scan of at most `max_stack + num_temps` words) and keeps `Resolved(r)` in the
slot until the frame returns (D.5), so a copy that the scan could miss cannot exist. (Amended by
slice L1.5: the slot is freed at the acceptance, the scan of the frame's region to the stack's top
and of the later live slots' snapshots covering every place the reference can stand; see its
notes.) No replacement
identity is created, no identities are exchanged, nothing is copied into a placeholder, nothing is
published, nothing is rewritten heap-wide, and `become:` is not involved (§28.5): *r* is the object
the attempt produced. A value result has representation identity (`==` by representation, §1.8.4)
and acquires no allocation identity; an identity result keeps its allocation, its definitive hash
and the process's home tag (B.2, C.5).

**D.5 The issuing frame's return resolves its live slots first**, and so do a non-local return out
of it, an exception unwinding through it and a cancellation (a drop after C.8's rewind). A deferred
reference therefore
never outlives its frame, and a speculation's window is the issuing frame's remaining
straight-line code. The M8 shapes are `a := self f: 1. b := self g: 2. ^ a + b` and their n-way kin
inside one method; a loop over a `var` cell (a store, a barrier), an `inject:into:` or a `collect:`
whose block frame issues the send and returns the oop at once gain nothing in M8 — G.3 measures the
`collect:` shape and says so, and D.2's alternative is where the gain would come from.

**D.6 What a deferred reference costs where the tag must be checked** — only in the `Level0` mode:
per `Send`, `arity + 1` compares of operands already loaded for the lookup, skipped when the table's
`live` count is zero (one load); per barrier operation (a store, a `CreateBlock`, a return, a
primitive outside the three categories), one load of `live`, and only then the resolution; in
`Plain` nothing, in `InAttempt` nothing. The risk register's "Level 0 pays nothing in an
interpreter" (its item 7) is measured in G.2 as the `Level0` loop against the `Plain` loop with the
flag on and no candidate taken — the bit test of C.1 and the `live` loads are the whole cost.

**D.7 Collection.** A deferred oop is not an object: the collector's `fwd` passes it through, as it
passes a Character. The attempt's roots are traced with the process: `Level0Table`'s `temps`
snapshots, `result` words and the shells of slots that hold one — `Issued`, `Preempted`, `Held`,
`Done`, `Dropped` —, so a preempted or held attempt is rooted by its owner; a shell a helper is
**running** is that worker's running process, lent to the handshake with its frames and stack, and
the slot's `shell` is `None` only then (moved out at the claim, moved back under the state CAS at
preemption, at a hold and at completion, C.3's H10). The attempt's chunks are reached through the
shell's frames; their ranges in `Attempt.chunks` are refreshed after a collection as ADR-019 C.2
does (`attempt_chunk_ranges`).

### E. Barriers (§22.3–22.6, §25.4; ADR-018 J's note: creation and grants are barriers)

**E.1 The rule.** A barrier is an operation of the continuation that **resolves first, then
proceeds**: every live slot of the process in issue order (C.6) — accepted, or rewound to its send
and re-executed there (C.7) — before the operation's first effect. Inside an attempt the same
operations are
**guards** (B.2, C.4). A send whose own bytecode contains a barrier the summary can see — a store,
`thisContext`, a forbidden primitive of its own — is a **non-candidate** (B.3); one whose callees
reach a barrier is caught by the guard and remembered by the predictor (H.2). Every barrier's
enforcement point sits in code the `Level0` mode instantiates, so `Plain` carries none of it.

| # | Barrier | Specification | Operations | Enforcement point | Effect on live attempts |
|---|---|---|---|---|---|
| 1 | independent spawning and actor publication | §22.3, §22.4 | `childCreate`, `actorSpawn`, `actorSend`, `actorRequest`, `scopeRun`, `scopeFork`, `collectionRun`, `reductionRun`, `transferResultCreate`, `TransferResult build:`'s primitives | the `Level0` effect gate in `send_in::<Level0>`: a primitive whose category is not `Pure`, `ImmutableRead` or `ManagedReadWrite` calls `resolve_all` before it runs (`IndependentCreation`, `Authority`, `Suspension` here) | resolve first |
| 2 | future, task and lifecycle observation | §22.4 | `futureValue`, `futureState`, `futureException`, `futureAwaitOutcome`, `taskObservation`, `scopeJoin`, `scopeNextSettled` (D246), `scopedResultValue`, `scopedResultOutcome`, `scopeState`, `leaseState`, `transferState`, `transferClaim`, `actorState`, `processIsTerminated`, `cancellationIsActive` (`ProcessState`, `Suspension`) | the same gate | resolve first |
| 3 | cancellation requests and process control | §22.4, §25.4 | `taskCancel`, `cancellationCancel`, `taskSetPriority`, `processName:`, `processYield` (`ProcessState`), since 0.10.0 `scopeCancel` (`Authority`) | the same gate | resolve first |
| 4 | synchronisation | §22.4 | `checkpointReach`, `checkpointAwait`, `sharedAwaitAt`, `sharedAwaitAtPut`, `clockSleepMillis`, the service operations, `actorSend`'s waiting admission (`Suspension`) | the same gate | resolve first |
| 5 | ownership transfer and authority operations | §22.4, §4.15.6 | every `Authority` primitive: `regionCreate`, registrations, `transferUnitDefine`, `transferPublish`, `transferClaim`, `transferAbandon`, `sharedStorageCreate`, `sharedRegionCreate`, grants and `leaseReturn`, `leaseTemporaryFootprints`, `allocationDomainSelect`, `taskCancellation` | the same gate | resolve first; the quiescence handshake these run reaches the helpers (C.3), which hold no cache to flush |
| 6 | transaction entry | §22.5 | `atomicRun`, `atomicNestedRun` (`ProcessState`) | the same gate | resolve first; the attempt's `InAttempt` mode issues nothing (C.9), so there is no exit case |
| 7 | irrevocable effects | §22.6, §30.4 | `External`: `mt-net`'s sockets, files, the clock, entropy, `unhandledException`; the `Transcript`'s service write | the same gate | resolve first |
| 8 | reflective control and modification | §25.4, §28.1, §28.3 | `PushThisContext`; `ReflectiveModification`: `behaviorInstallMethod`, `behaviorRemoveSelector`, `globalAtPut`, `globalRemove`, `classDefine`, `classUpdate`, `valueClassDeclare`, `compilerEvaluate`; `instVarAt:put:` (a store, 10) | `exec`'s `PushThisContext` arm (`live != 0 → resolve_all`); the gate | resolve first |
| 9 | signals, non-local returns, unwinding | §25.4 | `exceptionSignal` and its kin (`ProcessState`); `ReturnNonLocal` out of the issuing frame; the frame's method or block return; an unwind through the frame | the gate; `exec`'s return arms (`live != 0 → resolve the frame's`); `Interpreter::unwind` when it pops a frame with live slots | resolve first; a cancellation's unwind drops (13) |
| 10 | managed stores | C.7's soundness | `StoreReceiverVariable`, `PopStoreReceiverVariable`, `StoreOuterTemporary`, `PopStoreOuterTemporary`, `StoreGlobal`, `PopStoreGlobal`; the write paths of `ManagedReadWrite` primitives (`at:put:`, `instVarAt:put:`, `sharedAtPut`, byte and word stores, `basicResize:`) | `write_slot`, `rt_set_owned_slot`, `write_binding`, `write_shared` and the primitives' store accessors in the `Level0` mode: `live != 0 → resolve_all` before the store | resolve first |
| 11 | a block's capture of a deferred binding | §25.2 | `CreateBlock` whose copied values include a deferred oop | `exec`'s `CreateBlock` arm | resolve those slots |
| 12 | diagnostics | §21.6, §31 | every `Diagnostics` primitive (`RuntimeDiagnostics`, `Checkpoint`'s script installation, `RuntimeFaultInjection`) | the gate | resolve first in the issuing process (a watcher process sees live attempts, N.3) |
| 13 | cancellation delivery | §8.3 | a request accepted at a cancellation point | `exec::safepoint`, the `Resend` frame's safepoint, every park, the joins | drop all, rewind to the earliest live send, deliver at its safepoint, then unwind (C.8) |
| 14 | turn end | §13.1, §14.1 | the turn process's return from its entry | row 9's return arm | resolve first: an attempt belongs to the turn's process and ends with the turn |
| 15 | ID reservation | §2.5 | `objectId` (`ImmutableRead` by category) | the gate's deny: `objectId` resolves first as a primitive outside the three categories does | resolve first: a reservation the prefix made would be repeated by a rewind, and §2.5 forbids abandoned reservations; inside an attempt it is a guard (B.2) |

**E.2 Which barriers end a live attempt.** None to save time: a barrier waits for a running attempt
(or helps, C.5) and accepts or re-executes it — the helper's work is the process's own progress
(§26.1, H.1). Attempts are **dropped** by cancellation acceptance and termination (13; C.8), by a
moved code epoch (I.3: at acceptance, and eagerly by the helper's poll), and by the guards inside
the attempt (B.2). Rows 1–12 make a send a **non-candidate** when its own bytecode shows them (B.3's
`NO_MANAGED_STORE`, `NO_THIS_CONTEXT`, `PRIMITIVE_OK`); a candidate whose callee reaches one is
dropped by the guard once and suppressed afterwards (H.2).

**E.3 Reads are not barriers — because of the rewind.** The continuation may read owned, borrowed,
actor-owned and shared storage while attempts live. While an attempt is live such a read is a
provisional observation: should the attempt drop, the rewind (C.7) discards the prefix — the read
with it — before anything incorporates its value, every incorporation (a store, a send with an
effect, the frame's return, an observation of a future, …) being a barrier that resolves first, and
the replay reads again after the dropped send's inline run, in program order (§23.7.4). The
soundness rests on the rewind, not on a placement of the first read. The alternative — every read
of a non-tag-1 slot a barrier, one `live` load per `read_slot` in the `Level0` mode — is recorded
and not recommended: it would resolve every attempt at the prefix's first instance-variable read
and leave nothing to overlap. Allocation by the continuation is not a barrier either; a rewind
leaves the prefix's objects as garbage.

### F. Correctness: the differential oracle and the trace (§21.2–21.4, §34.2)

**F.1 The committed projection's trace for the restricted form, and no recorder in the VM.** §21.2's
trace records language-level events; §21.3's projection removes discarded provisional events,
validation and rollback, worker migration and deferred-reference maintenance, and diagnostics, and
"retains every effect and observation that becomes application-visible". For a pure attempt the
application-visible content of an execution is what the program itself can tell: its results — the
values, and the identity relationships among them (`==`, the consistency of `identityHash` with `=`)
—, its `Transcript` output (text and order), its exceptions (class and message, and which handler
ran), its control outcomes (a test's pass, failure or skip; a process's termination kind; a
cancellation) and, for a scripted test, its checkpoint pass trace. `mt-process` has no event trace
(Context) and **none is added**: the oracle compares *program-level digests*, which are the
committed projection's visible content, and a recorder of managed accesses (§21.2's first bullet)
would add nothing a pure attempt could violate — an attempt makes no managed access to mutable
storage. A recorder is M9's, should segments need it.

**F.2 The comparison, at two levels.** *In one process:* `Conformance-LevelZero`'s
`Level0WorkloadTest` (K.2) runs a seeded workload twice — once under the session's flag, once inside
`RuntimeDiagnostics withoutLevelZeroDo: [ … ]` (a `Diagnostic` primitive, N.3, that turns candidacy
off for the block's extent in this process; both runs are reference-equivalent, so the primitive
changes no reference semantics and is declared as every diagnostic is) — and asserts the two digests
equal, in both executors, over seeds, under `MANYTALK_GC_STRESS`, and asserts through the counters
that the flagged run attempted at least once (`levelZero accepted + dropped > 0`), so the test is
never vacuous. *Across sessions:* `tools/level0_diff.py` (K.4) runs the suite's selection under
`--reference` (the oracle), `--reference --level0` and `--parallel --level0` over seeds A..B with
`--coverage` and compares every test's outcome (pass, failure, skip, the failure's message) between
the oracle and the flagged runs — the stage-7 gate's differential step. Pass traces are compared
flag on against off only for **single-process scripted tests**, whose scripts fix the order —
`level0_diff.py` recognises one by the results file's `schedules` entry for the test: a script that
binds at most one role (every `checkpoint:for:` and `thread:` naming the same role, or none) and a
`checkpoints` trace naming one process; D8.2 may name more in an explicit list,
`conformance/level0-trace-tests.toml`, when a multi-process script fixes every arrival —: under
the flag the attempt entry is one more thing the seed interleaves (A.2), so the quantum, band and
wake draws shift and a multi-process test's unscripted arrivals may reorder — a legal difference
(§21.5: Level 0 need not preserve "the result of a particular execution with speculation
disabled"), not a defect. A disagreement in an outcome or a digest is a defect of Level 0 by
definition (§21.4), never of the oracle.

**F.3 The random pure workloads** (`Conformance-LevelZero`, the value class `Level0Workload seed:`,
`run → digest`, whose kernels run both as class-side sends and as instance-side sends of an
identity fixture class whose methods carry `NO_RECEIVER_READ` — the shapes the corpus has, which
C.1 admits —; WS-D8.2 writes them, the kernels of G.3 reuse the shapes): numeric kernels
(`Integer` and `LargeInteger` arithmetic, `gcd:`, `Fraction` reduction, `Float` loops) in 2- to
8-way independent sends of 10 to 1 000 µs; value-sequence pipelines (`ValueSequence collect:`,
`select:`, `inject:into:` with pure blocks over immutable sequences; the read-only Arrays of
`asReadOnlyCopy`); string building (`,`, `format:`, `asSymbol`, `printString`); hash-dependent
structures built inside a pure send from fresh identity keys (F-34.3-191's shape); sends that signal
(`ZeroDivide`, `SubscriptOutOfBounds`, a `doesNotUnderstand:`) handled in the issuing frame, and
sends a guard drops after a long prefix that read owned slots and shared cells (C.7's scenario), so
the rewind is exercised in both forms; sends with block arguments of both admissible and
inadmissible manifests; and
the corpus's own pure methods — `inspect`'s census (B.4) lists them, and the generator samples the
numeric, string and sequence protocols by their selectors. Every digest is a String of the results'
`printString`s, the hash facts (`(x hash = y hash) = (x = y)` for the pairs it compares, never a
hash value, which the oracle and the flagged run draw differently: §21.4 preserves observed hashes
*within* an execution, not across executions) and the exceptions' class names.

**F.4 The deterministic form for scripted rows.** Under `--reference --level0` (A.2) the one worker
runs the attempt entry when the seed picks it (the band, the quantum, an unscripted checkpoint's
yield — `#level0Issued` is one), so the attempt may be complete, half run or untouched when the
continuation observes, and a script orders the two through the runtime-internal checkpoints of N.2:
`#level0Issued` (the continuation, after the hand-off), `#level0Started` (the helper, before the
attempt's first instruction), `#level0Completed` (the helper, the result computed, before the slot
publishes it — a hold here keeps the attempt "in flight" while the continuation observes and waits),
`#level0Resolving` (the continuation at an observation or barrier, before resolving),
`#level0Accepted` and `#level0Dropped` (after the slot's outcome, before the substitution or the
inline send), `#level0Rewound` (after a rewind, before the inline send). A hold of the continuation
outlasts a wake that is not its release, a helper's of its owner among them (ADR-011's fix notes
"WS-WK"). A hold on a helper's
checkpoint parks the **entry**, not a process: the `Level0Boundary` frame's phase records the
arrival (`frame_checkpoint`'s pattern, ADR-019 P), the entry goes to the checkpoint's hold list as
`Held(Level0Ref)` and is re-offered when released, resuming the shell from its frames. Under the
parallel executor the same script forces the same order (ADR-011 A.1: both executors honour an
installed script), and the row's `sunit` legs run over seeds. §34.2 is kept: the oracle is the
executor without the flag, and `docs/maintain/conformance.md` "Reference mode" says it (A.2).

**F.5 The two stage-7 rows.**

- **`F-34.3-191`**, "identity hash observed inside a speculative attempt, then validated at
  acceptance" → `Conformance-LevelZero.LevelZeroHashTest`, four legs. (a) `sunit`, both executors,
  seeds: a pure method allocates identity objects, builds an `IdentitySet` and an
  `IdentityDictionary` keyed by them (bucket selection by `identityHash`, §2.4) and answers the
  structures, the keys and the hashes it observed; after observation every key is found in both,
  each key's `identityHash` equals the hash observed inside, and the structures answer the same
  elements — the hash observed inside the attempt is the hash after acceptance, and every
  hash-dependent decision stands (§2.2, §2.4); the counters show the attempt accepted in at least
  one seed. (b) `interleaving` (`hashSurvivesAcceptance`): the attempt held at `#level0Completed`
  while a watcher forces a collection (`RuntimeDiagnostics collectGarbage`: the objects move), then
  released and accepted: the hashes are unchanged (address-independent, ADR-001). (c) `interleaving`
  (`droppedHashIsGone`): the method reads an instance variable after allocating — a guard —; the
  attempt is dropped, the frame rewound and the send re-executed inline at its position: the key
  observed is the re-execution's object,
  the counters count one guard drop, and nothing the dropped attempt allocated is reachable (§2.3).
  (d) `interleaving` (`codeChangeDropsAtAcceptance`): a method installed through `PackageManager
  apply:` while the attempt holds at `#level0Completed`; at observation the epoch differs, the
  result is dropped (`#level0Dropped`, cause `Epoch`) and the inline re-execution answers the new
  code's result — the one validation acceptance makes (C.5).
- **`F-34.3-192`**, "borrow revocation racing an in-flight speculative access" → `Conformance-
  LevelZero.LevelZeroRevocationTest`, three legs, with the **stance** (K.2's ambiguity entry): the
  restricted form reads no borrowed storage (B.2; ADR-015 §4), so a revocation can meet a
  speculative access only as a send with a lent operand — refused at candidacy — or as an attempt of
  the holder in flight while its grant is revoked, and the row tests those boundaries. (a)
  `interleaving` (`revocationDuringAttempt`): a `TaskScope` fork under `BorrowRequest readOnly:` of
  the owner's Array; the child's pure send on values is held at `#level0Completed`; the owner
  cancels the scope; the child accepts the request at its observation (a cancellation point): the
  attempt is dropped — `#level0Dropped` with cause `Cancelled` — **before** `#leaseReturned`, the
  lease returns at settlement, and the owner's write after the return finds its Array as the
  reference execution leaves it. (b) `sunit`, both executors: a pure method taking the lent Array as
  its argument is never a candidate (the counters count no attempt for it) and reads the datum
  inline under the grant. (c) `interleaving` (`grantAfterInFlightAttempt`): the owner's attempt on
  values is in flight while the owner's continuation establishes an exclusive borrow for a fork — an
  `Authority` barrier —: `#level0Resolving` precedes `#leaseGranted` in the trace, so no speculative
  work of the owner is live when the grant takes effect (§4.15.6: "such work must not publish
  conflicting effects after a grant takes effect"). The alternative stance — borrowed read-only
  storage *in*, with the grants read under validated at acceptance — is M9's, with private-storage
  tracking.

**F.6 The rows that are not rows** (the stage-7 gate's checks beside the matrix, K.3): §25.2's
**operand coverage**, one test per operand kind — a receiver, an argument, a primitive operand,
`==`, `identityHash`, a store, an outer-temporary store, a block capture, a return, a non-local
return, `thisContext`, `printOn:`, a conditional jump —, each asserting `#level0Resolving` before
the operation's effect and the resolved value where it stands; the **barriers**, one test per row of
E.1's table (`#level0Resolving` before `#childAccepted`, before `#atomicEntered`, before a service
write, before `#leaseGranted`, before a future's observation, before `thisContext`'s
materialisation, …); **progress** (§26): a thrashing workload whose every attempt is dropped by a
guard completes within G.4's bound with `levelZero suppressed > 0`, a workload that observes at once
never waits for an entry nobody runs (the helping path, H.1), and `Level0Workload` under `--workers
1` (one worker, every attempt helped) answers the oracle's digest; **the whole suite under the
flag** on both executors over seeds, every outcome equal to the oracle's (F.2's second level); **the
flag off unchanged**: a flag-off session never considers a candidate — `RuntimeDiagnostics levelZero
candidates` is 0 after the whole suite, which `StagedConformanceTest` asserts —, the `Plain` and
`InAttempt` modes' code is the release's (the two new modes are instantiations beside them, the only
shared change `run_for`'s dispatch, reviewed at every merge of WS-L), `manytalk test` under either
executor without the flag answers 0.1's outcomes, and the baseline's rows hold (G.4), the `Plain`
loop's number among them; the flag-off path consumes no seeded draw, so the scripted tests' pass
traces under `--reference` without the flag are the release tree's — the invariance K.4's step 4
checks flag off against the release's binary (the `v0.1.0` archive's, or a checkout at the tag
built once) over the tests whose source is unchanged; flag on against off only single-process
scripted tests are compared (F.2).

### G. The §34.4 measurement and the go/no-go (§34.4; ADR-021 E; D38, D39)

**G.1 The categories that gain content.** The §34.4 baseline M8 closes with is measured **with the
flag off** — it is the reference language's baseline, as 0.1's is, and `tools/baseline_check.py`
reads it (its "fallback progress" row still `not applicable`: the flag off has no fallback) —, and
the flag's numbers go into a **sibling section** of `RESULTS.md`, "ManyTalk 0.2: restricted Level 0
behind `--level0`", whose heading does not say "§34.4 baseline" (the rule WS-A11.6's section used,
so the check keeps reading the baseline). The sibling section fills the two categories 0.1 left
thin: *speculative bookkeeping* (the attempt's cost, the hand-off, the flag on with no candidate
taken) and *fallback progress* (a workload where speculation thrashes; the predictor's suppression),
and adds *the win*. One new bench measures them, `crates/mt-conformance/benches/level0_costs.rs`
(`harness = false`, compiled by `scripts/check.sh` and never run by it; `--only
attempt,handoff,idle,thrash, kernels,collect,corpus`, `--workers 1,4,8,15`, `--runs 5`, `--build
NAME=MANYTALK,IMAGE`, the CPU bracketing of the others; WS-P2):

| Section | Program | Reports |
|---|---|---|
| `attempt` | a pure send of about 1 µs issued and observed at once, on one worker (helped by the continuation) and on 15 (handed off and waited for), against the same send inline | µs per attempt: the snapshot, the shell, the deque push, the wake, the acceptance and the relabel; the inline send beside it |
| `handoff` | a send of 0 µs observed at once on 15 workers: the round trip issue → wake → run → publish → wake back | µs per round trip; the share of attempts the continuation ran itself (`levelZero helped`) |
| `idle` | the flag on and no candidate taken: C.1's dispatch-bound `Plain` loop (`tx_costs`' loop) under `--level0` with a method the summary rejects, and the same loop over a `MAY_SPECULATE` method under the predictor's floor, against the flag off | the candidacy test's cost as a percentage of the `Plain` loop (two rows): the brief's "tag checks with the flag on and no candidate taken", the risk register's item 7 |
| `thrash` | fallback progress: a workload whose every attempt a guard drops (a method reading an instance variable after 50 µs of pure work) with a short prefix and with a long one (500 µs of pure work between the send and the barrier, all of it replayed by the rewind, C.7), and one whose attempts are observed at once (no overlap) | the time with the flag on over the flag off; `levelZero suppressed` and the attempts tried per method before suppression (one, H.2) |
| `kernels` | the win: the n-way kernel `a := self f: 1. b := self g: 2. ^ a + b` for n = 2, 4 and 8 and bodies of 10, 100 and 1 000 µs (pure Integer and Float loops shaped as G.5's bodies, inside one method), `f:` and `g:` both as class-side methods of the bench's class — a class receiver — and as instance-side methods of an ordinary object, which `NO_RECEIVER_READ` admits (C.1), on 1, 4, 8 and 15 workers and under `--reference --level0` (1.0× expected), the flag on against the flag off, the same binary alternating run by run | speed-up = flag-off time / flag-on time, medians of 5, per n × body × workers × receiver shape |
| `collect` | a pure `collect:` over a `ValueSequence` of 1 000 elements with 100 µs bodies | the speed-up (none expected in M8, D.5: measured to say so, and as M9's baseline) |
| `corpus` | the corpus's own work under the flag: `manytalk test` wall time under both executors, `verify corpus --fixpoint --parallel` (the compiler mutates: no gain expected, no loss beyond spread allowed), the stage-6 soak's selection over 20 parallel seeds | the flag on over the flag off; `levelZero`'s counters per run (how much the corpus speculates at all) |

**G.2 The method** is E.2's, unchanged: a quiet machine before every section (total CPU below 5 %,
the second sample of `top -l 2 -n 0 -s 2`, read by the bench and marked for a repeat), medians of 5,
the measuring lock, the same binary with the flag on and off **alternating run by run** (two builds
alternate the same way where a build comparison is needed), rows that move on identical code
measured over several environment sizes, every table naming the commit, the binary, the command and
the conditions. A second machine when the second Mac is available (the administrator's): its numbers
published beside the release machine's and binding nothing (D39). The idle-wait stats of the branch
`a11.6-idle-switches` (`MT_SCHED_STATS`) may be rebuilt as a scratch measuring aid to see where the
helpers run; nothing of it merges.

**G.3 The numbers to publish**: µs per attempt on 1 and 15 workers and µs per round trip; the idle
cost in percent of the `Plain` loop (two rows); the thrash factor and the tries per method before
suppression; the kernels table (n × body × workers → speed-up) with the `collect:` row and the
corpus rows; the flag-off baseline's nine categories and the three checks; the machine. The
expectation to be honest about in `README.md` and the CHANGELOG: M8's win, if any, is on multi-way
independent pure sends of 100 µs and more inside one method; loops, collections and
transaction-heavy code gain nothing in M8 (D.5, C.9).

**G.4 The flag-off rows must hold.** Every row of the flag-off baseline within its recorded spread
(the ranges `RESULTS.md` gives over sessions and environment sizes; a row beyond it is a regression
to fix or to explain before the gate) and the three regression checks at or above their criteria on
the release machine (D39), which `baseline_check.py` enforces; the suite's outcomes and the scripted
tests' pass traces under `--reference` without the flag equal to the release tree's (F.6).

**G.5 The rule** (proposed; the administrator decides it, and the flag's default if kept). **The
flag is kept, off by default, when all of these hold on the release machine: (i) the 4-way kernel
with 100 µs bodies reaches at least 2× and the 8-way at least 3× on 15 workers (medians of 5, the
flag on against the flag off); (ii) the idle cost of the candidacy test is at most 2 % of the
`Plain` loop; (iii) the thrash workload, its long-prefix row included, runs within 1.5× of the
flag-off time, with suppression visible; (iv) the flag-off rows hold (G.4) and the suite's flag-off
outcomes and traces are unchanged (F.6).** Otherwise the
branch `m8-level0` keeps every slice of WS-L, and slice L1.3 removes the flag from main — the
`--level0` option, the `Level0` and `Speculative` modes' dispatch and their modules,
`Conformance-LevelZero`, the stage-7 plan and gate step —, the statement returning to 0.1's with one
sentence on the experiment and its numbers (A.4); the hand-over slices (J) stay in main whatever the
outcome. Why 2×: four independent 100 µs sends have an ideal of about 3.7× (the continuation waits
for the last; four hand-offs of 7–13 µs each are paid), and half of the ideal is where the mechanism
beats its own overhead by more than the rows' spread (5–10 %); below it the explicit form —
`parallelCollect:`'s 100 µs bodies at 10.26×, M4's futures at 10–12× — does so much better that a
flag nobody would turn on is not worth its code. 10 µs bodies are not in the rule — a 10 µs body
cannot repay a 7–13 µs wake — and 1 000 µs bodies are expected near the ideal and reported. The
alternative rule, relative to the explicit form (at least half of what `{ [ f ] future. [ g ] future
}` reaches on the same bodies), is recorded and not proposed: it moves with M4's numbers. A default
of **on** — every execution speculative — is the administrator's to choose should the win be large
and every oracle hold; it is not recommended for 0.2, since the statement would then say that the
default execution is a refinement rather than a reference execution.

**G.6 What the baseline's re-establishment costs.** Every `*.rs` change makes `baseline_check.py`
ask for a re-measure, so M8's close re-measures every category with the flag off on the release
candidate — slice **P2.3** (size M; a quiet day: the six benches as P1.3 ran them, `level0_costs`'
sibling section beside them, about six to eight hours of holds), before the gate's step 5 —, a kept
flag adding nothing to the baseline's definition and a removed flag changing nothing of it. P2.3 is
the last slice before round 3's gate (L).

### H. Scheduling and progress (§26, §27; ADR-003, ADR-011 B.5, ADR-018 G.1, ADR-020 K)

**H.1 Helpers against the process's own progress.** An attempt is a deque entry in its process's
band and pool (C.3), ordinary runnable work; a process never waits for a worker it cannot have: at
observation an `Issued` or `Preempted` entry is **run by the continuation itself** (C.5; the claim
is the slot's CAS, the token wherever it lies failing its own afterwards, and the shell runs on this
worker), and a `Running` or `Held` one is waited for with a managed wait that releases the worker.
The
helper runs the attempt within its quanta, preemptible and requeued, so an attempt never monopolises
a worker (§27.4: "speculative successors monopolizing resources"). `waitChains` shows the owner's
`#level0` wait as a known edge to its own attempt (an entry, named by its method), never a cycle.
Under the reference executor the one worker runs the entry when the seed picks it and otherwise at
observation (helping), deterministically.

**H.2 The predictor** (§26.3's suppression; §27.5 "disable unsuccessful speculation"). Per method,
in the worker's method cache entry beside `summary` (a `score: u8`, per worker, reset with the entry
and the epoch): tries, drops, consecutive zero-overlap observations (the continuation waited, or
the attempt's duration was under the floor), and an EWMA of the attempt's duration (`issued_ns` to
`Done`). The policy, stream defaults P2.2 may re-set by its numbers: a method is eligible at first
when its summary has `HAS_LOOP` or `SENDS ≥ 4` (a short straight-line method cannot repay a wake);
after its **first drop of any cause** — a drop costs the prefix's replay (C.7), so one lesson is
enough, as E.2 says — or after four consecutive zero-overlap observations it is **suppressed** for
the next 2^k candidacies, k growing from 1 to 10 and then until the epoch moves; a completed
attempt shorter than `LEVEL0_FLOOR_NS` — three times the measured wake, 30 µs by
default (A11.6's 7–13 µs) — counts as zero overlap. Per-site records (method and pc) are M9's,
should a method's sites behave differently. The predictor's say costs the eligible path one byte's
test. (Slice L1.5's notes: a refusal of the operands is a lesson too; drops and refusals back off
to 2, zero-overlap runs to 10; the floor measures an attempt's own run against 5 µs, and from its
issue against `LEVEL0_FLOOR_NS` only when no start was recorded.) (Slice WS-K69's amendment at
the end: a method that may be a candidate and whose two-way set holds two other methods'
histories is placed all the same, in the way of a record unused since the set's last eviction,
else of the one that keeps least that nothing else keeps; until then it got no record and was no
candidate, "a method the predictor cannot follow is not tried".)

**H.3 Fallback is inline execution, never displaced** (§26.3). A dropped send is re-executed inline
after the rewind (C.7), a suppressed method runs inline, a full table runs inline (C.2), and
attempts never preempt the continuation; §26.2's insufficient behaviours — replacement attempts,
successors starving predecessors, one worker's retry loop — have no mechanism here: no attempt is
ever re-issued after a drop, and the continuation is the only predecessor of its attempts. A
continuation that never observes its attempts resolves them within a bound of its steps (the
amendment "the bound of a live attempt").

**H.4 The drivers of closed children, actor turns, pools and bands, cancellation, one worker.**
Drivers (ADR-018 G.1; ADR-021's A11.2 amendment) and helpers draw on the same idle workers — both
are deque entries, and a worker runs whichever it pops —; inside a transaction no attempt exists
(C.9), so a family's members never compete with helpers of their own operation, and across
operations the bands decide. A helper entry carries its process's band and pool, so §27.3's pool
constraints hold (a secondary-pool process's attempts run on the secondary pool). An attempt inside
an **actor turn** belongs to the turn's process (§22.1); the turn's exclusion (§13.1) is untouched
because the attempt reads no actor-owned storage (B.2), the helper never starts a turn — it runs an
entry, not a message —, and the turn's end resolves (E row 14); the turn's `#level0` wait appears in
`waitChains` like any wait of a turn. **Cancellation** is C.8's. The **reference executor** keeps
its one worker and its `IDLE_SLICE`; the entry is one more seeded interleaving.

**H.5 What A11.6 measured sets the floor.** A push wake costs 7–13 µs on both machines and a cache
line's round trip between a die's clusters 240–370 ns; the predictor's floor (H.2) and the rule's
bodies (G.5) are set by them. Where the helpers run is macOS's placement (the entry is pushed to the
issuing worker's deque and taken by whichever idle worker steals it); P2.2 looks at the placement
with the branch's stats should the kernels' numbers disappoint, and a cluster-aware steal is M9's.

### I. Garbage collection, images and the code epoch (§29, §29.1, §28.3; assumption A7)

- **Roots** (D.7): the process's `Level0Table` — the `temps` snapshots, the `result` words and the
  shells in their slots (`Issued`, `Preempted`, `Held`, `Done`, `Dropped`: a preempted or held
  attempt is the owner's root) — traced with the process; a running shell traced by its worker as
  its running process, its roots lent at the handshake; the attempt's chunks reached through the
  shell's frames. Proportional to live attempts (§29.1): at most eight per process, a slot's
  snapshot and shell freed at resolution or drop, the table freed with the process.
- **A collection during an attempt**: the helper is a worker and acknowledges `ATTN_SAFEPOINT` at
  the shell's next send or backward jump, lends the shell and parks; the attempt's chunks move as
  a member's do, and `Attempt.chunks` is refreshed from `attempt_chunk_ranges` after the stop (the
  `Speculative` barrier's range test reads the refreshed ranges). Chunks are relabelled at
  acceptance (`commit_attempt(id, None)`: into committed state) or discarded (`discard_attempt`),
  always after the helper detached the label (`end_attempt`), never while it is open on a worker
  (ADR-020 A.5's assertion holds).
- **Images**: no save at run time (A7); `Heap::save` refuses while an attempt is attached (the
  shell's attempt is attached while it runs) and `build` takes no `--level0`, so the boot phase
  never speculates; no deferred oop reaches a heap slot (D.2), so none reaches an image, and the
  loader's refusal stays. The image format and the runtime layout are unchanged (M.2).
- **Code modification during an attempt** (hook 8; §28.3): the attempt records `code_epoch` at
  issue; the modification's world stop (H7) reaches the helper, which acknowledges at its
  safepoint; afterwards the `Speculative` mode polls the epoch at its safepoints — as `InAttempt`
  polls it at sends and backward jumps — and abandons the attempt (`Dropped(Epoch)`); acceptance
  validates the epoch once more (C.5), so no result computed across a modification is accepted. The
  continuation itself needs no barrier: its next send misses the cache on the epoch and runs the
  new code, as it does today, and the attempt's result is validated at observation.

### J. The hand-over inventory

Every item M7 left to M8 (ADR-021 "Verification at M7's close"; the roadmap's "After the first
outcome"), verified at its source and decided here (**slice** or **deferred**, with the reason;
none dropped):

| # | Hand-over | Source | Decision |
|---|---|---|---|
| 1 | D38's levers for the administrator's target row — the operation's supply of drivers (about 11 live of 15), the members' wait for their turn (an established member that need not run again to settle), lock-free claims: the family's serial establishment, which binds the row at about 12 busy workers whatever the pool and under its check on the two-die M3 Ultra | ADR-021 "The administrator's decision D38", A11.4's notes (~6453), A11.6's notes (~8272), RESULTS.md "What binds" | **slice WS-A12.1** (round 1, size L): three measured levers, each kept by the rule "D38's row moves on 15 workers and no row of `family_costs`, `tx_costs` or `sched_costs` is slower" — (a) the drivers' supply: `request_drivers` for a family raised from `min(window + 1, pool_workers)` toward the pool's workers, and a driver that finds no ready position waiting briefly on the family instead of retiring; (b) an established member settled in the owner's establishment step without running again (its process retired by the owner, `Slot::Established` consumed there): fewer cross-core crossings per member; (c) lock-free claims: `Ledger::claim_positions` over an atomic claim word per operation instead of the scope slab's lock. Round 1, beside L1.1: its functions (`request_drivers`, `requeue_driver`, `retire_driver`, the drivers' arms, the ledger's claims, `establish_member`) are disjoint from L1.1's helper entry, which M8.0 lands as code called by nothing (L.3); the kernels are read on the final scheduler by P2.2, whose concern that is. The target stays the administrator's 8× by the number (D38): the check stays at 5× unless the administrator re-sets it on A12.1's numbers (Open questions) |
| 2 | the checks measured warm, over several operations of one process: the doit's shape moves the row by 10–20 % on both machines, a process's first operation is the slowest | D39; A11.6's notes; RESULTS.md "Beside the experiment" | **slice WS-P2.1** (round 1, size S): `family_costs --only scaling` gains `--warm` (three operations in one process, the first discarded, medians of the rest), and `baseline_check.py` reports the warm number beside the cold one; the check's criterion stays the cold shape's recorded number until the administrator decides whether the warm measurement redefines the check (Open questions) |
| 3 | a literal `under:` plan built once: the plan built in Smalltalk at every establishment, 14 to 263 µs against `childCreate`'s 1.7 µs | D39 question 3; ADR-021's P1.1 notes (~6254) | **slice WS-B8.1** (round 1, size M): a literal plan (`#()`, `#(total)`) compiles to a `CapturePlan` **literal** built once — the standard form `under: (CapturePlan names: #(total))` unchanged in meaning, the literal array its shortcut (D6) — in both compilers, the fixpoint proving them equal, and `asCapturePlan` on a `CapturePlan` answering itself so the `under:` façades skip the 343–8 432 bytecodes; verified by `sched_costs --only contexts` (a fork under an empty plan within 2 µs of `childCreate`) and the golden tests; ADR-013 amended (Amendments) |
| 4 | `parks`' growth with the family: every access walks the family's grants and the admission validates them in pairs | ADR-021's P1.2 notes (~6763) | **slice WS-A12.2** (round 1, size M): `crates/mt-authority/src/grants.rs` — range grants kept apart from a region's subtree grants, an object's range grants ordered by first slot (O(log n), as A11.1 made the registrations), `validate_grants` and `coverages_overlap` over the same index; measured by `family_costs --only parks --parks-members 2000,10000`: the cost a member at 10 000 within the 2 000 members' |
| 5 | the tag census and the reissue of retired tags: the census in `Heap::collect` over the issued range, the tables reissuing the tags it proves absent at the stop with every per-worker cache flushed, never before such a proof; the horizon 1.3 h of allocating callbacks on 15 workers | D37 question 10; ADR-018 G.3 / open question 6; ADR-021 E.4 (h), ~958–966 | **slice WS-A12.3** (round 2, size M): a bitmap over the issued range filled as the full collection visits every live object's H1 tag, handed to the authority tables at the stop; the tables reissue the retired tags the census proves absent, with fresh records, every per-worker cache flushed inside the round (`flush_every_cache_in_round`); `tagBudget` gains `reissued`; `tx_grants`' alias tests extended to a reissued tag (a retained alias must still fail); the statement's known limit becomes the collection interval's, measured by `sched_costs --only horizon` |
| 6 | A11.5's batches: a retirement batch scans the taken slots of every batch that still answers for a record (long-lived children pin their batches; an index by holder if a workload shows it); unused batch tags come back only at an image save | ADR-021's A11.5 notes (~7339) | **folded into A12.3**: the census makes a retired slot's tag reissuable by proof instead of by scan, so A12.3 decides whether the scan and its index are still needed; otherwise **recorded** — no workload shows it |
| 7 | `inspect` rebuilds the primitive registry for every primitive name it prints; a selector→implementors index would serve the browser's senders and implementors | ADR-021's K7 notes (~6600) | **slice WS-E9.1** (round 2, size M): `cli.rs`'s `primitive_is_implemented` over one registry built once per `inspect` (a small change to the integrator's file, sent by E9); the index — a selector→implementors map of the image maintained by `PackageManager` at every install and removal, the one writer — behind the tool operations `code.implementors` and `code.senders` (senders by the methods' literal selectors) and a browser menu; the index may be cut to M10 by the administrator (Open questions) |
| 8 | the test runner: a test's wall time on its soak line, a per-test budget in a soak, a check for leftover actor turns | ADR-021's K8 notes (~7660) | **slice WS-D8.1** (round 1, size S): the soak's line and the results file's entry carry the test's wall time; `--seeds` takes a per-test budget — the remaining seeds stopped and the test failed once its seeds have used `k` times the per-test limit, `k` a policy with the default 20 —; the leftover-turn check **built as a report** (counted and named in the runner's summary), not a failure, until the administrator decides what a turn outliving a passing test means (Open questions); since slice WS-K79 a turn still queued counts as well (the amendment of the slice, below) |
| 9 | the cuts to 0.1.x: `diag.workers`, `lifecycle.actors` with `lifecycle.closeActor`, `inspect.elements`' paging (`unavailable` today), the browser check's `--cancel` leg | D37 question 6 | **slice WS-E9.2** (round 2, size M) ships them with M8's release; whether a 0.1.1 goes out before M8's close is the administrator's (M.3; default: no) |
| 10 | step 5's machine rule — "the checks bind the release machine" (D39) — lives in `docs/maintain/conformance.md` only; `baseline_check.py --with-benches` on another machine reports a failure | D39 | **slice WS-D8.1**: the baseline section gains a `**Machine:**` line (the model and core count the bench reads from `sysctl`), which `baseline_check.py` compares with the machine it runs on: elsewhere the rerun's numbers are reported as data and the step passes with the note "not the release machine", as D39 decided; `test_baseline_check.py` covers both |
| 11 | WS-A10.2's departures 1 and 7 | D36 | **recorded**: kept as built; A12.1 measures departure 1 while it is in the family's path, and a row asks for the rest |
| 12 | `F-34.3-194`'s broken reference ("§3.1 item 3") | D35, D36 | **recorded**: the administrator's, with the next Foundation revision |
| 13 | the security contact and the public repository | D37 question 7; decision queue item 12 | **recorded**: the repository stays private past 0.2 unless the administrator decides otherwise (M.4); the security contact named by the administrator on 2026-10-29 (D41) |
| 14 | ADR-006's "Level 0 staging", Proposed, and the hooks it names | ADR-006 | **this record** (A–I; Amendments) |

Fourteen items: nine in a slice (1, 2, 3, 4, 5, 7, 8, 9, 10), one folded into a slice (6), three
recorded (11, 12, 13), one this record (14); none deferred without a slice or a reason, none
dropped. The scheduler items (1, 4) run in round 1 beside the Level 0 slices, in disjoint functions
and files (L.7); helpers and drivers draw on the same supply of idle workers (H.4), so P2.2 reads
the kernels' numbers (G.1) on the final scheduler; the census (5) is round 2's, after A12.1's
collector-adjacent changes; the tool and runner items (7, 8, 9, 10) are independent of Level 0 and
run beside it.

### K. Tests and the stage-7 gate

**K.1 Stage 7 in `tools/stage_plan.py`'s vocabulary** (`STAGES[7]`, slice M8.0; the pins in
`test_stage_plan.py` and `test_stage6_gate.py` follow, the latter keeping the stage-6 gate's loop
6..2 while the stage-7 gate loops 7..2): facilities `speculative-attempts` (§22.1, §23.7.3; C),
`deferred-references` (§25; D), `level0-barriers` (§22.3–22.6, §25.4; E), `level0-oracle`
(§21.2–21.4, §34.2; F), `level0-progress` (§26; H), `level0-hashes` (§2.2–2.5; B.2, F.5) and
`level0-statement` (§21.1; A); packages `Conformance-LevelZero` (new), `Conformance-Statement` and
the Rust package (`mt-conformance::level0_rows`); streams `WS-L`, `WS-D8`, `WS-P2`; checkpoints
`level0Issued`, `level0Started`, `level0Completed`, `level0Resolving`, `level0Accepted`,
`level0Dropped`, `level0Rewound` and the reused `childAccepted`, `leaseGranted`, `leaseReturned`,
`atomicEntered`, `scopeJoinParked`, `awaitOutcomeParked`, `sharedWriteBeforeAcceptance`; flags
`level0` (the row runs only under the flag) and `deterministic` (an interleaving leg needs
`--reference --level0`); forms `sunit`, `interleaving`, `rust-harness` and the new `differential`
(a test that runs its workload with and without Level 0 and compares, F.2).

**K.2 `conformance/stage7-plan.toml`**: one `[[row]]` per stage-7 row — two — with F.5's assertion
sketches, `blocked_by` naming the slices (`WS-L1.1`, `WS-L1.2`, `WS-D8.2`), `orders`, `checkpoints`,
`level0 = true`, `deterministic = true` for the interleaving legs, and the `ambiguity` field with
F.5's stances: `F-34.3-191`'s "validated at acceptance" is the code epoch — a hash needs no
validation, being definitive at allocation by ADR-001's construction, which the legs show —, and
`F-34.3-192`'s race is tested at the boundaries the restricted form draws (borrowed storage out).
**Skeletons first** (D8.1, round 1; ADR-020 S's and ADR-021's practice): every test written with
its assertions and `self skip: 'needs WS-L1.1 (ADR-022 L)'` as its first line, the rows `planned`
and linked by `conformance_sync.py --sync`; the slice that merges the last mechanism removes the
line without touching the test.

**K.3 The rows that are not rows** (F.6) are ordinary tests of `Conformance-LevelZero`:
`Level0OperandTest` (§25.2's kinds), `Level0BarrierTest` (one test per row of E.1's table),
`Level0ProgressTest` (thrash, the helping path, one worker), `Level0WorkloadTest` (the
`differential` form over seeds), `Level0DiagnosticsTest` (`levelZero`'s counters, a Level 0 attempt
listed by `attempts`, `withoutLevelZeroDo:`); the Rust harness `mt-conformance/tests/level0_rows.rs`
(the attempt table and the shell's hand-back under `MANYTALK_GC_STRESS` and a world stop, a
preempted and a held shell traced and collected, the deferred oop's encoding, a helper stopped by a
drop request mid-attempt) and `level0_model.rs`, a `stateright` model of H10's slot protocol — the
states `Free`, `Issued`, `Running`, `Preempted`, `Held`, `Done`, `Dropped` and `Resolved` with
generations, a token, a thief, the owner's claim and park, the drop request — checking that no
wake is lost, that a stale wake completes no other wait (C.5), that no stale token claims, that
only a released hold's token claims from `Held`, that a shell is always rooted by exactly one party
and that a dropped attempt's shell returns (ADR-015 §6 asks a model check of every new hand-over
primitive; `stateright` is `mt-conformance`'s dev-dependency since ADR-020 C.8), with seeded
defects (a park without the re-read, a token without the generation) as `family_model` has them;
and `mt-bytecode`'s `summary` unit tests over literal methods; the statement's changed tests (A.3).

**K.4 The gate as one command**, `scripts/stage7-gate.sh [--seeds N] [--out DIR] [--dry-run]
[--no-build] [--skip-stage6]`, derived from `stage6-gate.sh` (D8.2; `build/stage7-gate` by default;
each step in its own process group under a wall-clock limit, its log, wall time and peak resident
size; exit 1 when any step failed):

```sh
# 0. the release binaries (plain, and fault-injection in target/fi) and a fresh image
# 1. the flag off: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build
#    (every row of stages 1 to 6 under both executors; skipped with --skip-stage6, which the
#    release gate passes because its own step 1 ran it)
# 2. the flag on, reference: manytalk test --reference --level0 --coverage (the whole suite),
#    and Conformance-LevelZero's interleaving tests over reference seeds 1..300
# 3. the flag on, parallel: the stage-6 soak's selection plus Conformance-LevelZero under
#    --parallel --level0 --seeds 1..N, and the fault-injection build's selection
# 4. the differential check: tools/level0_diff.py over the results files of 1, 2 and 3 — every
#    test's outcome and failure message equal across the oracle and the flagged runs (a test
#    flagged level0 may skip in the oracle's run), every Level0WorkloadTest passing (its digests
#    are compared inside it); with --traces: the scripted tests' pass traces under --reference
#    without the flag equal to the release's binary's over the tests whose source is unchanged
#    (the invariance F.6 means), and flag on against off for single-process scripted tests only
#    (a script binding at most one role and a trace naming one process, read from the results
#    file's schedules entry, or a test named in conformance/level0-trace-tests.toml; F.2)
# 5. the exit tests: cargo test --release -p mt-conformance --test level0_rows --test level0_model
#    --test tx_grants (tx_grants on reissued tags once A12.3 merged), under MANYTALK_GC_STRESS
# 6. the plans and the matrix: stage_plan.py --stage 7 --check, spec_matrix.py --check (the
#    statement's two lists), conformance_results.py --stage 7 --require-mode reference,parallel
#    --require-soak N over steps 1 to 3's files (a dry run below 1000 seeds)
```

The release gate (`scripts/release-gate.sh`) gains **step 1b**, `scripts/stage7-gate.sh --seeds N
--out DIR/stage7 --no-build --skip-stage6`, its step 3 runs the statement's tests with and without
the flag, its step 5 stays the flag-off baseline with `--with-benches`, and its step 8 reads the
release's version (M); `tools/tests/test_stage7_gate.py` and `test_release_gate.py` check the
scripts' steps, filters and limits as `test_stage6_gate.py` does. Should G.5 remove the flag, the
stage-7 gate and step 1b go with it (A.4). *Amended on 2026-10-30 (D47):* step 8 expects `0.2.0`
whether or not the flag is kept.

**K.5 What runs in `scripts/check.sh`** (every slice, every merge): what runs today, plus — as cargo
tests — `mt-bytecode`'s summary tests, `mt-interp`'s Level 0 unit tests and
`crates/manytalk/tests/level0.rs` (a doit speculating under `--level0` under both executors, its
answer the inline one, seconds), the statement's changed `statement.rs`; one new line, `manytalk
test --level0 --filter Conformance-LevelZero` under both executors (seconds: every test of the
package runs under the flag, the `differential` ones over one seed); `stage_plan.py --stage 7
--check` through the tools' tests; `spec_matrix.py --check` with its new rule. The soaks, the
differential check over seeds, the benches and the browser legs stay in the gates. Every slice keeps
`check.sh` green and both executors' suite counts equal, runs its new tests under
`MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it merges, runs
the suite under `--level0` on both executors once WS-L1.1 is in, and carries its documentation.

### L. Streams, rounds and slices

**L.1 Size.** M8 is **size L**: WS-L1.1 alone is L — the larger L: two interpreter modes, the
barrier's `GUARDED` test and the `Speculative` instantiations of the 104 primitives of the three
categories (C.4), the attempt table, the shell and the slot protocol with its model check (H10,
K.3), the hand-off and the claim, acceptance, the rewind, fifteen barrier rows —, WS-A12.1 is L
(three measured levers in the family's path), the rest M and S. Larger if heap-slot deferred
references, speculation inside transactions or borrowed storage under validation are pulled in
(each M to L, and each M9's); smaller if the administrator cuts A12.1's levers (the row already has
its check), E9.1's index or E9.2's cuts.

**L.2 The stream letter is `WS-L` — Level 0.** It owns `mt-interp`'s `Level0` and `Speculative`
modes (`exec.rs`, `send.rs`, `lib.rs`'s `run_for`, `transactions.rs`'s `Mode` impls, a new
`level0.rs`), the attempt table, the shell and `ProcessKind` in `mt-process` (`lib.rs`,
`attempt.rs`'s `kind`), the deferred oop in `mt-core/src/oop.rs`, the barrier's `GUARDED` test and
`ModeFault::Guard` in `mt-authority/src/barrier.rs` and `mode.rs`, the helper entry's offer, claim,
pick arms and wait in `mt-sched` (the functions M8.0 lands), `mt-bytecode/src/summary.rs`,
`corpus/System/RuntimeDiagnostics .class.st`'s `levelZero` façades, the checkpoints of N.2 and the
mechanisms `Conformance-LevelZero`'s tests need. Not G (transactions; `mt-tx` and the day-one
hooks): Level 0 is not transactional and spends the hooks rather than owning them; not A: A owns the
scheduler hand-overs of the same milestone, and two streams in `mt-sched` need a named interface
either way. The other streams: **WS-A12** (the scheduler and the tables: A12.1 D38's levers, A12.2
`parks`, A12.3 the census), **WS-B8** (the compilers: B8.1 the plan literal in both, `inspect`'s
census line), **WS-D8** (conformance and gates: D8.1 the statement's change, the stage-7 plan with
skeletons, the runner, `baseline_check.py`'s machine line; D8.2 the rows' tests, the workloads,
`level0_diff.py`, `stage7-gate.sh`, the release gate's step), **WS-E9** (tools: E9.1 `inspect`'s
registry and the implementors index; E9.2 the 0.1.x cuts and Level 0 attempts in the
provisional-attempts view), **WS-P2** (P2.1 the warm checks, `level0_costs`' skeleton and its
flag-off rows on the M8.0 base; P2.2 the win and the flag-on rows; P2.3 the baseline on the
candidate), **WS-H2** (H2.1 the documents' plan, `docs/maintain/development.md`'s rows and stream table, the
glossary; H2.2 the documents for the release). `docs/maintain/development.md`'s table gains the `L` row with
slice H2.1 — M8.0 adds the one line.

**L.3 Slice M8.0, the vocabulary** (integrator, size M), nothing of which speculates:

- `--level0` parsed by `parse_runtime_flag` for the global position, `verify`, `run`, `test` and
  `serve` (`--level0=restricted` its explicit form, any other value and `build` a usage error), the
  `help` texts, `RuntimeOptions.level0`, `World.level0: AtomicBool` set by `Session::over_with`,
  read by `run_for`'s new dispatch — the `Level0` and `Speculative` modes as **skeletons** (`Mode`
  impls whose access is `Plain`'s, `IN_ATTEMPT` false and true), so that with the flag off the
  dispatch is the release's; the `Plain` loop measured within noise;
- `AttemptKind { Transaction, Level0 }` on `Attempt` (every constructor `Transaction`);
  `Oop::deferred`, `deferred_slot`, `deferred_generation` in `mt-core` with their tests (produced by
  nothing); `ProcessKind::Shell { owner }` declared; `Level0Table` and `Level0Slot` in `mt-process`
  with `Process.level0: None`, traced; `WaitReason::Level0(slot)` (kind `#level0`);
  `SlotKind::Helper(Level0Ref)` with its token, `Scheduler::offer_level0`, `claim_level0`, the
  `Helper` arms of `pick` and `pick_parallel` and the `Level0` wait's park and wake as **real code
  called by nothing** (small, tested in isolation), so that L1.1 and A12.1 own disjoint functions
  of `scheduler.rs` (L.7); `AccessMode::GUARDED` declared false on both modes and `ModeFault::Guard`
  declared, `dispatch`'s test of the const added and measured on the `Plain` loop;
  `PrimitiveEntry.fun_speculative: None` on every row; `mt_bytecode::summary::candidacy` with its
  tests (called by nothing); `L0Class::of` beside `TxClass::of`; `LEVEL0_CHUNK_WORDS` and
  `Heap::begin_level0_attempt` in `mt-heap` (L's one change there, L.7);
- the primitives `level0Mode`, `level0Stats` and `level0WithoutDo` registered as always-failing
  placeholders with their `corpus/PRIMITIVES.md` rows (effect `diagnostics`); `RuntimeDiagnostics
  levelZero`, `levelZeroMode` and `withoutLevelZeroDo:` as façades; `StagedConformance current`
  reading `levelZeroMode` (`#disabled`, since nothing speculates yet; `#restricted` once the flag is
  on and L1.1 is in); `statement.rs` adjusted to A.3 (`--level0` accepted, its value forms refused);
- `tools/spec_matrix.py`'s `STATEMENT_STAGE = 8` with the two lists and `docs/maintain/conformance.md`'s
  section split (the two stage-7 rows `missing` under their new heading until D8.1's skeletons make
  them `planned`); `tools/stage_plan.py`'s `STAGES[7]` with an empty `conformance/stage7-plan.toml`
  (as M6.0 committed the stage-6 plan empty) and the tests' pins; the checkpoint names of N.2
  registered, arrived at by nothing;
- the Amendments below applied; `docs/maintain/development.md`'s stream row and the streams' command rows;
  the glossary's two vocabularies (the Context's last paragraph); the CHANGELOG's Unreleased line
  extended. *Verifies*: `scripts/check.sh` green; both suites' counts equal (the new tests
  counted); `manytalk --version` unchanged (the version is round 3's, M.1); runtime layout 9;
  `manytalk run --level0 --eval '3 + 4'` answering 7 and `RuntimeDiagnostics levelZeroMode`
  answering `#restricted` under it, `#disabled` without; the `Plain` loop within noise.

**L.4 Round 1** (parallel after M8.0): **WS-L1.1** — the critical path — the `Speculative` mode's
guards (the barrier's `GUARDED` test, the primitives' instantiations) and gate, the `Level0` mode's
candidacy, barriers and resolution, the table, the shell and the slot protocol, acceptance, the drop
and the rewind, the helping path, the checkpoints, `levelZero`'s counters, the summary at the cache,
on M8.0's helper-entry functions; verified by the skeleton tests it can un-skip, the suite under
`--level0` on both executors, `MANYTALK_GC_STRESS`, `level0_model` and `level0_costs --only kernels`
showing *a* speed-up on 15 workers; **WS-A12.1** beside it (J row 1: `mt-sched`'s driver functions,
`mt-ledger`'s claims, `families.rs`'s establishment — disjoint from L1.1's functions, whichever
merges second rebasing); **WS-A12.2** (`parks`);
**WS-B8.1** (the plan literal in both compilers, the fixpoint, `inspect`'s census line);
**WS-D8.1** (the statement's change with its tests, the stage-7 plan and skeletons, the runner's
soak line and budget, `baseline_check.py`'s machine line, the tool tests); **WS-P2.1** (`--warm`,
`level0_costs`' skeleton with its `idle` row runnable on M8.0 — the dispatch's cost —, the flag-off
baseline rows re-measured on the M8.0 base as M8's pass 1); **WS-H2.1** (the documents' plan,
`development.md`'s rows, the glossary).

*Added 2026-10-29 (D42):* **WS-E9.0** joins round 1 beside the seven: durable tool sessions, size M.
The administrator reported that a long evaluation in the workspace leaves the tab's tools
unresponsive while its menu still switches views, that a reload starts a new session and leaves the
old one unreachable, and that the `web server` row's pid keeps changing; they decided, in their
words: "I follow your proposals regarding the Browser changes with one change: the workspace should
not get the cancel button, but stay unreactive with a cursor icon indicating this. The cancel button
should appear in the process tab, similar to ending another connection." The slice gives a session
an id the tab keeps in its session storage, so that a reload reattaches to its session and only a
missing or unknown id starts a new one, a detached session living for a grace period and while an
evaluation runs, and a newer tab presenting the same id taking the session over while the older one
says so; it splits a session into two processes, one serving the socket and the tools, the other the
evaluations and the inspector's objects; it keeps the workspace text and the browser's selection
across a reload; during an evaluation the workspace and the inspector stay unresponsive with a busy
cursor, and the evaluation is cancelled from the Processes tab, as another connection is ended. It
amends ADR-008's "A reconnection is a new session" and "during which its session answers nothing",
owns `corpus/Web-Server`'s connection table and upgrade, `corpus/Web-Tools`' `ToolSession`, `web/`,
`docs/use/web-tools.md`'s protocol and process model and `SECURITY.md`'s paragraph on the session id,
and touches no file of the other round-1 slices. Slice WS-E9.2 builds on its rows: the listener
shown as one actor row with its current turn's pid, part of `lifecycle.actors`, and the `--cancel`
leg for another connection's task.

**L.5 Round 2**: **WS-L1.2** (the predictor's policy and suppression, `withoutLevelZeroDo:`, Level 0
attempts in `attempts`, the deterministic form's holds on helper checkpoints, the operand and
barrier mechanisms the tests still need, the work P2.1's `attempt` and `handoff` rows ask for; size
M); **WS-A12.3** (the census and the reissue; M); **WS-D8.2** (the rows' tests filled, the workloads
and `Level0WorkloadTest`, `level0_diff.py`, `stage7-gate.sh`, the release gate's step 1b and step
8's version, `test_stage7_gate.py`; M); **WS-E9.1** (`inspect`'s registry once; the implementors
index with `code.implementors` and `code.senders`; M); **WS-E9.2** (the cuts — `diag.workers`,
`lifecycle.actors` with `lifecycle.closeActor`, `inspect.elements`' paging, `--cancel` —, Level 0
attempts in the provisional-attempts view with the badge *Level 0* and `browser_check.py
--attempts`'s leg `attempts.level0`; M); **WS-P2.2** (the win: every row of G.1 with the flag on,
the predictor's defaults set by the numbers, the go/no-go table for the administrator; M);
**WS-H2.2** (the documents for the release: `README.md`, the CHANGELOG's section,
`docs/learn/getting-started.md`'s Level 0 paragraph, `docs/use/web-tools.md`, the statement's final text; M).

*Added 2026-10-29 (D43):* WS-E9.2 also builds the processes tool's **Workers** column, at the
administrator's request that "Processes of the scheduler" show the number of workers active for each
process, decided as the integrator recommended: for each process, the workers running it, its
speculative attempts and the members of its structured operations, so that a workspace evaluation
running a `parallelCollect:` over 15 workers shows 15; a line above the table with the busy workers
of the total; and a running process listed with its name and steps under the parallel executor,
where today its worker holds the record and the row shows neither. It needs a small scheduler
change, each worker publishing the process it runs, and WS-L1.1's attempts; §31 allows diagnostics
to expose physical workers, and `ProcessInfo` keeps no worker identity, only the count.

*Added 2026-10-29 (D44):* **weak references** join M8, in the administrator's words "still for M8
(not necessarily in round 2 - I'll leave that to you)", possibly "in two steps (full corpus concept,
but still not weak in the first step)", with the corpus using the concept "where necessary or useful
right now to avoid major revisions of the corpus". ADR-023 designs them in a design round during
round 1: W1, the full corpus concept with its contracts final, and W2, the runtime that makes every
part of it weak — ephemerons, the symbol table, the reclamation of unreachable idle actors that
ADR-017's D17 amendment left waiting —, with the slices' rounds proposed there.

**L.6 Round 3** (integrator): the merges; **the administrator's go/no-go on P2.2's table** (G.5); if
the flag is kept: P2.3 (the flag-off baseline on the candidate), `scripts/release-gate.sh --seeds
1000 --with-benches` with step 1b, the version `0.2.0` and the CHANGELOG's section, the tag `v0.2.0`
after the administrator accepts this record as built; if not: L1.3 (the flag and its modes removed,
the branch `m8-level0` kept), P2.3, the gate, `0.1.1`. *Amended on 2026-10-30 (D47, ADR-023 question
11):* that branch ends in `0.2.0` as well — L1.3, P2.3, the gate, the version `0.2.0` and its
CHANGELOG section.

*Amended on 2026-10-31 (D48):* before P2.3 and the gate, round 3 takes two more items the
administrator earmarked for 0.2.0 — a review of the corpus with regard to restricted Level 0 and a
Windows version of `manytalk`, designed in ADR-024 before it is built —; the go/no-go on P2.2's
table needs neither and may come first (it came first: D49). The review has the administrator's two
targets — the corpus making use of Level 0 where it gains (the shape G.3 names: independent pure
sends of 100 µs or more inside one method), and the flag's penalties lowered where it does not (the
candidates the static summary admits and the guards drop or rewind again and again) —, both measured
as the code's efficiency with the flag on and off, and answers one question from its findings:
whether hints to speculation (a pragma, standard syntax by D6) or a compiler with data-flow analysis
would gain more.

*Amended on 2026-11-01 (D51):* round 3 also takes slice WS-L1.6 before P2.3 — the review's row 5,
the summary counting a push of `self` as a read of the receiver —; rows 3 and 2 (the predictor's
lessons kept until the method changes and shared by the workers; a constant-time `Attempt::owns`)
are slice WS-L1.7 of a 0.2.x release after the tag `v0.2.0` ("The administrator's decisions (D51,
2026-11-01)").

**L.7 Shared files and the order of integration.** `crates/manytalk/src/cli.rs` is the integrator's
(M8.0 the flag, D8.1 the help texts, E9.1 `inspect`'s registry, each sent as a small change);
`crates/mt-sched/src/scheduler.rs` is split by function: A12's for `request_drivers`,
`requeue_driver`, `retire_driver` and the drivers' arms, L's for `offer_level0`, `claim_level0`, the
`Helper` arms of the picks and the `Level0` wait (M8.0 lands them); `crates/mt-interp/src/exec.rs`,
`send.rs`, `lib.rs`, `transactions.rs` and `primitives/mod.rs` (the third column) are L's — A12
touches `families.rs`, `executor.rs` (the drivers) and `structured.rs` only;
`crates/mt-process/src/lib.rs` and `attempt.rs` L's; `crates/mt-heap` A12.3's (`collect`'s census) —
L's one change there, `LEVEL0_CHUNK_WORDS` and `Heap::begin_level0_attempt(worker, id)` sizing the
chunks by it (`space.rs`, `alloc.rs`), goes in with M8.0, and `Heap::save` needs no change — `build`
never speculates (it takes no `--level0`) and no save exists at run time (A7), so no shell's attempt
is ever attached, nor owns undecided chunks, at a save;
`crates/mt-authority/src/grants.rs` A12.2's, `tables.rs` A12.3's, `barrier.rs` and `mode.rs` L's;
`crates/mt-bytecode/src/summary.rs` L's, reviewed by B8; `mt-compiler` and
`corpus/Kernel-Compiler` B8's; `corpus/System/RuntimeDiagnostics.class.st` L's (A12.3 sends
`tagBudget`'s field); `StagedConformance.class.st`, `Conformance-Statement` and
`Conformance-LevelZero` D8's (L sends the selectors its mechanisms expose); `tools/*` D8's but
`browser_check.py` and `test_browser_check.py` E9's; `scripts/*` D8's; `crates/mt-conformance/
benches/*` P2's; `docs/*` H2's, every stream sending its rows; `Transaction.class.st` and `mt-tx`
untouched.

**L.8 The critical path**: M8.0 → L1.1 → L1.2 → D8.2 (the gate) → P2.2 (the win) → the
administrator's go/no-go → P2.3 → the release gate → the release. The other chains: M8.0 → A12.1 →
P2.2 (the kernels read on the final scheduler); M8.0 → D8.1 → D8.2; M8.0 → P2.1 → P2.2 → P2.3; M8.0
→ B8.1; M8.0 → A12.2; A12.1 → A12.3; M8.0 → E9.1; L1.2 → E9.2's view leg; H2.1 → H2.2. Round 1 is
wide — L1.1, A12.1, A12.2, B8.1, D8.1, P2.1 and H2.1 all start with M8.0 —, round 2 narrower.

**L.9 What each slice verifies**, beside its unit tests and `scripts/check.sh`:

| Slice | Verifies |
|---|---|
| M8.0 | suite counts equal; layout 9; `--level0` accepted and `levelZeroMode` answering it; the `Plain` loop within noise; `inspect` |
| A12.1 | D38's row on 15 workers before and after each lever (medians of 5, alternating builds); no row of `family_costs`, `tx_costs` or `sched_costs` slower; `family_model` at its full bound; the transaction selection over 100 parallel seeds and `MANYTALK_GC_STRESS` |
| A12.2 | `family_costs --only parks --parks-members 2000,10000`: the cost a member at 10 000 within the 2 000 members'; `tx_grants`, `tx_families` |
| A12.3 | `tagBudget reissued` counting after a full collection; `tx_grants`' alias tests on a reissued tag; the horizon's row; `family_model` and the exit tests |
| B8.1 | the golden tests (a literal plan a `CapturePlan` literal in both compilers); the fixpoint 0 differences; `sched_costs --only contexts`: a fork under an empty plan within 2 µs of `childCreate`; `inspect`'s census line |
| L1.1 | the suite under `--level0` on both executors (counts equal to the flag off); `Conformance-LevelZero`'s un-skipped tests; `MANYTALK_GC_STRESS` with attempts live, preempted and held; `level0_model`'s seeded defects caught; the `Plain` loop within noise with `GUARDED` in `dispatch`; `level0_costs --only attempt,handoff,kernels`; `levelZero candidates = 0` with the flag off |
| L1.2 | `Level0ProgressTest`, `Level0DiagnosticsTest`, the deterministic holds (`#level0Completed` held from a watcher); `--attempts`' Level 0 leg with E9.2 |
| D8.1 | `StagedConformanceTest` and `statement.rs` under both executors with and without the flag; `spec_matrix.py --check`'s two lists; `stage_plan.py --stage 7 --check` on the skeletons; the runner's soak line and budget in `test_test_runner.py`; `baseline_check.py`'s machine line |
| D8.2 | the stage-7 gate complete over 100 seeds as a rehearsal; `level0_diff.py` on a seeded disagreement it must catch (a fixture); `test_stage7_gate.py`, `test_release_gate.py` |
| E9.0 | a reload reattaching to its session while an evaluation runs, the result arriving after it; the browser and the processes view answering during an evaluation; the workspace unresponsive with its busy cursor; the evaluation cancelled from the Processes tab, the session going on; a duplicated tab taking the session over; `ToolSessionTest`'s legs and `browser_check.py`'s new legs |
| E9.1 | `inspect` within 10 ms per primitive name in debug; `code.implementors` and `code.senders` in `ToolSessionTest`; the browser menu in `--edit` |
| E9.2 | `--cancel`; `diag.workers` with counts only; `lifecycle.closeActor`; `inspect.elements` paging; `attempts.level0`; the processes tool's Workers column and the busy-of-total line, under `serve --parallel` (D43) |
| P2.1 | `--warm`'s numbers beside the cold checks; the `idle` row on M8.0; every flag-off category re-measured on the M8.0 base |
| P2.2 | every row of G.1 with the flag on; the go/no-go table; the predictor's defaults |
| P2.3 | the flag-off baseline on the candidate; `baseline_check.py` green with and without `--with-benches` |
| H2.1 | `docs_check.py` green; `development.md`'s table and rows |
| H2.2 | `docs_check.py` green; the quickstart under `quickstart-check.sh --warm`; the statement's text final |

**L.10 The session rules** (the administrator's, the local `CLAUDE.md`) apply to every slice: no
fixed `sleep` waits — a long command runs in the foreground under a time limit or in the background
until its completion is notified —; a machine is quiet for a measurement when total CPU usage (user
plus system in the second sample of `top -l 2 -n 0 -s 2`) is below 5 %, not by its load average;
measurements run under the measuring lock; the administrator's own server is never touched;
a throw-away server uses another port and is stopped by its exact pid; one worktree per slice.

### M. Versions and the release

**M.1 What M8 produces** (the administrator's; the recommendation): the flag in `main`, and at M8's
close **one release through the extended gate**: **ManyTalk 0.2.0** if the flag is kept — a new
facility behind a flag is a minor version, and the statement changes —, **0.1.1** if it is not — the
hand-overs (D38's levers, the plan literal, the `parks` index, the census, the cuts, the runner) are
worth a maintenance release, and it exercises the release process. No release without the gate.

*Amended on 2026-10-30 (D47, ADR-023 question 11):* the release is **0.2.0 whether or not the flag
is kept**. Weak references (ADR-023) are a new facility with runtime layout 10, a minor version by
this section's own reason; without the flag, 0.2.0 ships the hand-overs and weak references.

**M.2 Versions.** Image format 1 unchanged (no image change: the summary lives in the method cache,
no deferred reference reaches an image, no new segment); bytecode 2 unchanged (no opcode, no
verifier change); **runtime layout 9 unchanged**: a new *use* of an oop tag reserved since layout
1, which every reader already classifies as `OopKind::Deferred`, is not a layout change, no header
bit is taken (the attempt's allocations are told by chunk range, and H0 bits 6–7 stay reserved),
and `AttemptKind`, `Level0Table` and `ProcessKind` are runtime-internal. So `manytalk 0.2.0 (image
format 1, bytecode 2, runtime layout 9)`. A12.3's census reads H1's tag and needs no header mark.

*Amended on 2026-10-30 (ADR-023 D.2, the administrator's decision D47 on its question 3; slice
WS-W2.1):* the release's line is `manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)`.
Restricted Level 0 still changes no layout; the collector's weak policy does — it changes what the
weak format, kind 4, means in an image (ADR-005's notes "runtime layout version 10") —, so M8 makes
one layout change, with slice WS-W2.1; ephemerons' kind 5 shares it if WS-W2.2 merges before the
release. Images of layout 9 are rebuilt with `manytalk build`, and a server's binary is swapped only
with a fresh image (ADR-023 G.8). C.4 needs no new guard for weak objects: one is never tag 1, so
the `Speculative` mode's guard drops an attempt that touches a weak object it did not allocate
(ADR-023 C.4). One interplay the weak suites met: a resolved attempt's result stays in its owner's
table until the owner's next candidate send after the issuing frame returned (D.5, freed lazily by
`Interpreter::level0_sweep`), a root like any other (since slice L1.5 the slot is freed at the
acceptance, and the result is no root after it), so under `--level0` a referent only such a result
reaches survives a forced collection — which ADR-023 A.4 allows — and the suites' clearing legs
make what they drop with candidacy off (ADR-023's notes of slice W2.1, departure 7).

**M.3 The 0.1.x cuts** ship with M8's release (E9.2); no 0.1.1 before M8's close by default — the
administrator's question.

**M.4 The repository stays private** (D37, question 7). The administrator named the security contact
on 2026-10-29 while it stays private: `incident@hyper-go.com`, in `SECURITY.md` (D41).

*Added 2026-10-29 (D45):* only the current series is supported, as the administrator decided when
slice H2.1's documents' plan asked ("support only the current series"). When M8 ends with 0.2.0,
`SECURITY.md`'s "Supported versions" names 0.2.x alone and 0.1.x leaves support; if it ends with
0.1.1 (D40, question 3), 0.1.x stays the current series. H2.2 writes the table at the cut. *Amended
on 2026-10-30 (D47):* M8 ends with 0.2.0 either way, so 0.2.x alone is supported after the cut and
the case of a 0.1.1 no longer arises.

### N. Primitives, checkpoints and diagnostics

**N.1 Primitives** (new, in `mt-interp`'s kernel table, implemented beside `transactions.rs` in
`level0.rs`; registered as placeholders by M8.0; "signals" means before effect):

| Name | Corpus | Semantics | Signals | Effect | `TxClass` / `L0Class` |
|---|---|---|---|---|---|
| `level0Mode` | `RuntimeDiagnostics class >> levelZeroMode` | `#disabled` or `#restricted`: the session's flag (A.3) | never | diagnostics | Diagnostic / Guard |
| `level0Stats` | `RuntimeDiagnostics class >> levelZero` | the record `{ mode. candidates. attempts. accepted. dropped. droppedByGuard. droppedByException. droppedByEpoch. droppedByCancellation. droppedByPressure. helped. waited. rewinds. suppressed. liveAttempts }`: session-wide counters, Integers and a Symbol, never a value or a location (corpus choice) | never | diagnostics | Diagnostic / Guard |
| `level0WithoutDo` | `RuntimeDiagnostics class >> withoutLevelZeroDo: aBlock` | candidacy off for the block's extent in this process (a counter on `Process`, restored by a runtime cleanup frame); answers the block's value (F.2) | `InvalidArgument` (not a niladic block) | diagnostics | Diagnostic / Guard |

Changed: `attemptsSnapshot` lists Level 0 attempts beside transactions' — `kind #level0`, the
owner's pid, state (`#issued`, `#running`, `#done`, `#dropped`), the method's class and selector,
the slot —; `processesSnapshot` marks a process waiting on an attempt (`waitKind #level0`);
`waitChainsSnapshot` follows a `#level0` edge as a known edge (H.1); `tagBudget` gains `reissued`
(A12.3). No application primitive is added: every new one is `Diagnostics`, and no `Pure` or
`ImmutableRead` primitive changes its category — `objectId`'s deny is `L0Class`'s, not a
recategorisation.

**N.2 Runtime-internal checkpoints** (each before or after an effect, never inside one, ADR-011 A.1
rule 5; an attempt's arrivals are recorded and never rolled back): `#level0Issued` (the
continuation, after the hand-off, before it goes on; a hold parks it with the attempt offered),
`#level0Started` (the helper, before the attempt's first instruction, through the `Level0Boundary`
frame's phase), `#level0Completed` (the helper, the result computed, before the slot publishes it;
a hold keeps the attempt in flight), `#level0Resolving` (the continuation at an observation or a
barrier, before it resolves; a hold parks it with the attempt untouched), `#level0Accepted` and
`#level0Dropped` (after the slot's outcome, before the substitution or the rewind; the cancellation
path arrives at `#level0Dropped` once per slot it drops, before its rewind, C.8), `#level0Rewound`
(after the rewind, before the inline send or the cancellation's delivery, C.8). A helper's hold
parks the entry, not a process (F.4). Reused: `#childAccepted`, `#leaseGranted`, `#leaseReturned`,
`#atomicEntered`,
`#scopeJoinParked`, `#awaitOutcomeParked`, `#sharedWriteBeforeAcceptance` (ADR-011 A.1, ADR-018 I,
ADR-019 P).

**N.3 Diagnostics and the web tools** (§31, §21.6; ADR-008). `RuntimeDiagnostics levelZero`,
`levelZeroMode` and `withoutLevelZeroDo:` are implementation observations under the class comment's
standing sentence — an application that reads them, or turns candidacy off with the third, is
outside the whole-execution refinement guarantee (§21.6), which `docs/maintain/conformance.md`'s statement
repeats for them; `withoutLevelZeroDo:` changes no reference semantics (both runs are reference
executions) and is declared as every diagnostic is. The web tools: `diag.attempts` lists Level 0
attempts under *Provisional attempts* with the badge *Level 0* beside *diagnostics*, rendered
generically (E9.2); `diag.levelZero` answers the record, which the processes tool shows when the
mode is `#restricted`; `tools/browser_check.py --attempts` gains the leg `attempts.level0` (a doit
held at `#level0Completed` in one tab, the attempt listed from a second). `lifecycle.*` shows no
attempt (§4.16.7's second treatment, as ADR-019 N has it).

## Consequences

- With the flag off nothing changes: the `Plain` and `InAttempt` modes are the release's, the only
  shared change is `run_for`'s dispatch test once per quantum, and M8 does not close unless the
  baseline's rows and the three checks hold on the release machine (G.4).
- With the flag on a program gains on multi-way independent pure sends of 100 µs and more inside one
  method, and nothing on loops, collections or transaction-heavy code in M8 (D.5, C.9); the win
  decides the flag's fate by G.5, and the record says so before the measurement.
- Soundness rests on guards and barriers, not on an analysis: an attempt reads only data every
  thread may read plainly, publishes nothing, and is dropped at the first operation outside that;
  the continuation's prefix is pure by the barriers, so every drop rewinds to the send and
  re-executes it there, the prefix's provisional reads discarded with it.
- The oracle is cheap and complete for the restricted form: program-level digests and the suite's
  outcomes against the flag-off reference executor, and a deterministic form under which the two
  stage-7 rows are scripted and replay under both executors.
- M9 keeps every lever: heap-slot deferred references, an undo log of the prefix (stores allowed),
  borrowed storage under validation, speculation inside transactions, per-site prediction,
  cluster-aware helpers, segments and the irrevocable prefix.
- The hand-overs land whatever the flag's fate; D38's row may move by A12.1, and the administrator's
  8× stays its target by the number. *Decided on 2026-10-30 (D46): the target closed for 0.2, the
  check at least 5× cold.*
- The costs: four interpreter mode instantiations instead of two (code size; the `Plain` loop
  measured at M8.0 and at every merge of WS-L), one bench, one gate script and a longer release
  gate.

## Evidence

None new in this round. The record rests on ADR-021's measurements — a push wake 7–13 µs and a
cache line's round trip between a die's clusters 240–370 ns (A11.6), the `Plain` loop's sensitivity
to layout (P1.2, A11.5: an unused field up to 9 % at one environment size), the checks 10.26×, 8.81×
and 5.72× on the release tree (P1.4) — and on ADR-019's and ADR-020's attempt costs (an empty
transaction 0.84 µs; a member 0.81 µs on one worker; a relabel 26–40 ns), which bound what an
attempt's shell and relabel may cost. P2.1 measures the dispatch's and the cache entry's cost on the
M8.0 base before any attempt runs.

## Amendments to earlier ADRs (for the integrator, with slice M8.0)

- **ADR-006**: "Level 0 staging" is completed by this record (its note of 2026-10-28 points here);
  the hooks spent: 2 (the deferred tag gains its payload, D.1), 3 (the attempt's frames carry the
  epoch and its safepoints are the drop points), 8 (the code epoch recorded at issue, polled by the
  helper, validated at acceptance), 9 (the effect categories as `L0Class::of`, the helper's gate),
  11 (per-attempt chunks under a Level 0 label, relabelled at acceptance and discarded at a drop);
  hook 10 holds (no primitive exposes a worker or an address; a payload is a slot and a generation);
  H0 bits 6–7 stay reserved and unused.
- **ADR-001**: the deferred reference's payload (D.1) — the slot and generation of the issuing
  process's attempt table, never an address, never in a heap slot or an image —; hashes drawn by a
  helper worker's stream are definitive (B.2); `objectId` is a guard inside an attempt and a
  barrier in the continuation (§2.5; E row 15); no header change.
- **ADR-002**: the barrier changes in two places — `AccessMode` gains `const GUARDED: bool`, which
  `dispatch` tests before the region-0 branch and the cache probe (a guarded mode admits tag 1 for
  reads and the attempt's own chunks for reads and writes and faults on everything else; the
  compiler removes the branch from `Plain` and `InAttempt`, and the `Plain` loop is measured), and
  `ModeFault` gains `Guard` —; a helper's `AuthorityContext` holds the owner's home tag only, its
  caches empty and never consulted (the probe and the slow path are never reached); the quiescence
  handshake reaches helpers as workers and finds nothing to flush; the two new modes implement the
  trait in `mt-interp`.
- **ADR-003 and ADR-011**: a Level 0 attempt is a schedulable entry (`SlotKind::Helper(Level0Ref)`,
  a token with ids beside the drivers'), offered to the issuing worker's deque and taken by a thief
  or by the continuation itself (helping as a `prefer`-like claim, H.1); its slot protocol —
  `Issued`, `Running`, `Preempted`, `Held`, `Done`, `Dropped` with generations, the shell always
  rooted by one party — is a new hand-over primitive with a model check (H10, K.3);
  `WaitReason::Level0(slot)`, kind `#level0`, a managed wait and cancellation point whose park
  re-checks the slot; `run_for`'s dispatch gains the shell's and the flag's branches; the reference
  executor's seeded decisions interleave the entry (F.4); `Process` gains `level0` and `kind`;
  `futureState`'s "a Level 0 observation barrier" (ADR-011 ~548) is E row 2.
- **ADR-005**: no opcode, no verifier change, no image change; `mt_bytecode::summary::candidacy` is
  runtime-side and stored nowhere; bytecode 2, image format 1 and runtime layout 9 are unchanged
  (M.2).
- **ADR-009**: P8 becomes measurable (B.4): `inspect`'s census line and `levelZero`'s counters.
- **ADR-013**: a literal `under:` argument compiles to a `CapturePlan` literal built once (J row 3,
  slice B8.1): the standard form `under: (CapturePlan names: #(…))` unchanged in meaning, the
  literal array its shortcut; `asCapturePlan` on a `CapturePlan` answers itself.
- **ADR-014**: its "constant reads are pure for Level 0" (D9) is B.2's rule: sealed bindings are
  tag 1 and read plainly inside an attempt; a bound `once` binding likewise, an unbound one a guard.
- **ADR-015**: §1's table gains a row — a Level 0 attempt's shell reads completed values,
  read-only identity objects and sealed bindings plainly and its own chunks plainly and writes only
  the latter, every other tag a guard; the barrier's `dispatch` tests the mode's `GUARDED` const
  before the probe —; §2's table gains **H10**, the Level 0 hand-off (C.3: the token through the
  deque's mutex, the shell under the slot's CAS at claim, preemption, hold and completion, the
  result by release and acquire, the drop request as a sequentially consistent pair, the chunks
  under the chunk table's lock, each once per movement and never per access); §4 gains the `Level0`
  and `Speculative` modes beside `Plain` and `InAttempt`, the restricted form reading only §1's
  plain-load row and tracking nothing, as §4 wrote; §6 gains the slot protocol's model check (K.3).
- **ADR-016**: its note that describers would profit from purity checks (~206) gains its first
  tool, the summary census; no change to describers.
- **ADR-017**: an attempt inside an actor turn belongs to the turn's process and reads no
  actor-owned storage; a helper never starts a turn, the turn's end resolves the turn's live
  attempts (H.4, E row 14), and the turn's `#level0` wait is a wait of the turn in `waitChains`;
  turn authority (§14.1) is untouched.
- **ADR-008**: the diagnostics namespace gains `diag.levelZero`, the provisional-attempts view
  (`diag.attempts`) lists Level 0 attempts with the badge *Level 0*, and `tools/browser_check.py
  --attempts` gains the leg `attempts.level0` (N.3; slice E9.2); no operation grants anything new,
  and `lifecycle.*` is unchanged.
- **ADR-018**: G.1's drivers and Level 0's helpers share the idle workers (H.4); A12.1 amends K.4's
  driver supply for families (J row 1); G.3's census and reissue are built by A12.3 (J row 5).
- **ADR-019**: `Attempt` gains `kind: AttemptKind { Transaction, Level0 }`; the `Mode` trait gains
  two implementations; `TxClass` is unchanged, with `L0Class::of` beside it; no Level 0 attempt
  exists inside a transaction (C.9); the checkpoints of P gain N.2's seven.
- **ADR-020**: E.3's "leaves M8's finer recovery open" and D35 question 1's "M8 can still add
  partial recovery" are **deferred to M9**: the restricted form has no transaction attempt to
  recover, and whole-outer-attempt retry stays the only recovery of an established outcome; K.4's
  driver supply as amended by A12.1; the vocabulary rule (A.5) keeps "candidate", "window" and
  "promotion" the family's.
- **ADR-021**: A.2's statement becomes 0.2's (A.3), with `R-21.1-01`'s text and tests; E's three
  checks hold with the flag off (G.4), the warm number published beside (J row 2); J.1's gate gains
  step 1b and the statement's two legs (K.4); K's streams become L's; L's inventory is continued by
  J; the follow-ups of "Verification at M7's close" are J's rows 1–10.

## Open questions (defaults apply until decided)

The administrator's:

1. **The go/no-go rule's threshold, and the flag's default if kept** (G.5): default — the flag kept,
   off by default, when the 4-way kernel of 100 µs bodies reaches 2× and the 8-way 3× on 15 workers,
   the idle cost is at most 2 % of the `Plain` loop, the thrash workload within 1.5×, and the
   flag-off rows hold; alternatives: a threshold relative to the explicit form, or a default of on.
2. **`--reference --level0` as the deterministic test form** (A.2, F.4): default accepted — the
   flag-off reference executor stays the oracle; alternative: refused, the rows under the parallel
   executor only, over seeds and without a forced order.
3. **The release** (M.1, M.3): default 0.2.0 if the flag is kept, 0.1.1 if not, the 0.1.x cuts with
   it and no 0.1.1 before M8's close.
4. **D38's row** (J rows 1 and 2): default — the check stays 5× on the release machine in the cold
   shape, the administrator's 8× the target by the number; after A12.1's and P2.1's numbers the
   administrator may re-set the check, redefine it to the warm multi-operation shape, or close the
   target.
5. **The hand-overs' placement** (J): default as tabled — the scheduler slices first, the census in
   round 2, the tool and runner slices beside Level 0; the administrator may cut E9.1's index and
   E9.2's cuts to M10 or a 0.1.x.
6. **The stream letter** (L.2): default `WS-L`; alternatives `WS-Z` (level zero), or folding Level 0
   into `WS-A`.
7. **Tools in M8** (J rows 7 and 9): default E9.1 and E9.2 as tabled.
8. **The leftover-turn check** (J row 8): default a report in the runner's summary, not a failure,
   until a turn outliving a passing test has a meaning.

Questions 9 to 12 are the brief's questions for the administrator too: each stands below as a
proposed default the streams build on, and **the administrator overrules any of them by a word**,
before M8.0 at no cost and later at the slice's.

9. **The summary's route** (B.1): runtime guards with a static candidacy summary computed at the
   method cache; the compiler and installation routes recorded.
10. **Deferred references stack-only** (D.2); heap slots of fresh owned storage M9's first lever.
11. **Borrowed read-only storage out** (B.2, F.5); in under validation M9's.
12. **Speculation inside transactions off** (C.9); M9's.

Stream defaults, standing unless a slice's measurement or test says otherwise:

13. **The table of 8 slots, chunks of 2⁸ words, the floor of 30 µs, suppression after the first
    drop or 4 zero-overlap observations, back-off 2^k to 2^10** (C.2, C.4, H.2): P2.2 sets them by
    its numbers.
14. **`CacheEntry.summary` against a parallel array** (B.1): the `Plain` loop's number decides.
15. **A send with a block operand admitted by its manifest** (B.2, C.1): default admitted;
    refused wholesale if the guard drops dominate P2.2's `thrash` row.
16. **Class receivers and `NO_RECEIVER_READ` receivers admitted** (C.1): default admitted —
    without them no kernel or class-side send ever speculates —; narrowed to tag-1 receivers if
    their guard drops dominate P2.2's rows.

Corpus choices, marked where they appear and open to the administrator's taste without changing the
design: `RuntimeDiagnostics levelZero`, `levelZeroMode` and `withoutLevelZeroDo:` with the record's
fields, the checkpoint names `#level0…`, `Conformance-LevelZero`'s class names and `Level0Workload`,
the `attempts` listing's kind `#level0`, the badge *Level 0*, `code.implementors` and
`code.senders`.

## Review and revision (2026-10-29)

The independent review of the record as committed on 2026-10-28 (8960870) made eight findings,
every one accepted by the integrator and applied here; the reviewer's appreciations — the two
vocabularies, guards with an advisory summary and no compiler, image or layout change, stack-only
deferred references, the flag-off discipline, G.5's rule and M's release question, the inventory,
the deterministic form with the flag-off oracle, `objectId` as a guard, the reuse of `Attempt` —
stand as written.

1. *Blocking — the late binding of C.7 was unsound.* A guard drop proves the callee impure, so its
   inline re-execution may write what the prefix read and read what the prefix read, and no single
   ordered history explains both (§23.2, §23.7.2, §3.3–3.4). C.7 now rewinds to the send for
   **every** drop; C.6 and E.1 follow; E.3 keeps "reads are not barriers" but rests it on the
   rewind; C.8 rewinds to the earliest live send and delivers cancellation at that send's safepoint;
   `objectId` is a barrier in the continuation (E row 15); the predictor suppresses after the first
   drop (H.2, E.2 agree); `thrash` gains a long-prefix row (G.1) and rule (iii) covers it.
2. *Major — the `Speculative` guard was unreachable through unchanged interfaces.* `AccessMode`
   gains `const GUARDED: bool` tested by `dispatch` before the region-0 branch and the probe,
   `ModeFault` gains `Guard`, `PrimitiveEntry` a third column `fun_speculative` the gate admits
   through alone (C.4); `barrier.rs`, `mode.rs` and `primitives/mod.rs` are WS-L's (L.2, L.7); the
   ADR-002 and ADR-015 amendments say the barrier changes; L1.1's size says so (L.1).
3. *Major — C.1 excluded the kernel's receivers.* Class receivers and, under the summary's new
   `NO_RECEIVER_READ` bit, ordinary receivers are admitted, and arguments of any kind, the guard and
   the predictor catching a read of mutable storage (B.3, C.1); G.1's kernels and F.3's workloads
   name both receiver shapes; open question 16.
4. *Major — pass-trace equality flag on against off contradicted §21.5.* F.2, F.6 and K.4 compare
   outcomes, messages and digests; pass traces flag off against the release's binary, and flag on
   against off for single-process scripted tests only.
5. *Major — a preempted or held shell was traced by nobody.* The shell returns to its slot under
   the state CAS at preemption and at a hold (`Preempted`, `Held`), the owner roots it there and
   may help a preempted one; the park re-checks the slot under a `waiting` flag; H10 lists every
   movement; `level0_model.rs` checks the protocol (C.2–C.5, D.7, I, K.3).
6. *Major — round 1 serialised two slices in `scheduler.rs`.* M8.0 lands the helper entry's offer,
   claim, pick arms and wait as code called by nothing, L1.1 owns those functions and A12.1 the
   drivers', the two in parallel; the critical path is M8.0 → L1.1; L's one `mt-heap` change
   (`LEVEL0_CHUNK_WORDS`, `begin_level0_attempt`) is named and goes in with M8.0 (J row 1, L.3,
   L.4, L.7, L.8).
7. *Minor — eight Context claims corrected*: `Interpreter`'s 31 fields; the verifier's callers
   through `verify_method_with`; the store sites are `exec.rs`'s and the gate also tests
   `process.attempt.is_some()`; `request_drivers`' `want` is computed by its callers;
   `AttemptAccess` is the trait's implementation; `statement.rs:79–130` with per-command messages;
   191 `runSchedule:…during:` sends; the stage-6 gate's six numbered steps over sixteen commands.
8. *Minor — house rules and completeness*: "Level 0 adds no syntax" stated (A.5, D6); amendments
   for ADR-008 and ADR-017 added; open questions 9–12 marked the administrator's to overrule.

**The re-check** (2026-10-29, of 834b8b7): every finding resolved, the record mergeable as Proposed,
with six minor items folded in here: N1 the cancellation path arrives at `#level0Dropped` per slot
and at `#level0Rewound` before delivering (C.8, N.2); N2 `Held → Running` is a claim only a released
hold's token may make (H10 step 2); N3 the owner clears `waiting` when it proceeds without parking,
a stale wake completes no other wait, reset at slot reuse and checked by the model (C.5, K.3); N4
how `level0_diff.py` recognises a single-process scripted test — a script binding at most one role
and a trace naming one process, or an explicit list (F.2, K.4); N5 the `Speculative` mode's
`read_shared`, `write_shared`, the unit hooks and `write_owned` answer `Guard` themselves, since
`read_binding` and `write_binding` reach the mode without `dispatch` (C.4); N6 H.1 names `Preempted`
beside `Issued`, and L.7's `Heap::save` sentence says what it means.

## The administrator's decisions (D40, 2026-10-29)

The administrator decided the twelve questions on 2026-10-29 (D40), after this record was merged as
Proposed (main f5e4d39), every one as the record proposed or recommended; the stream defaults 13 to
16 stand. The sections named read with these decisions; the integrator applies them to the slices'
briefs.

1. **The go/no-go rule and the flag's default** (G.5). *Decided*: as proposed — the flag is kept,
   off by default, when the 4-way kernel of 100 µs bodies reaches 2× and the 8-way 3× on 15
   workers, the idle cost is at most 2 % of the `Plain` loop, the thrash workload stays within 1.5×
   and the flag-off rows and the three checks hold on the release machine.
2. **`--reference --level0` as the deterministic test form** (A.2, F.4). *Decided*: accepted; the
   flag-off reference executor stays the oracle (§34.2).
3. **The release** (M.1, M.3). *Decided*: one release at M8's close through the extended gate —
   0.2.0 if the flag is kept, 0.1.1 if not —, the 0.1.x cuts with it; no 0.1.1 before. *Changed on
   2026-10-30 (D47, ADR-023 question 11): 0.2.0 whether or not the flag is kept, weak references
   alone being a new facility with a layout change; K, L.6, M.1 and M.4 carry the note.*
4. **D38's row** (J rows 1 and 2). *Decided*: the check stays 5× on the release machine in the cold
   shape and the administrator's 8× stays the target by the number; the administrator re-decides the
   check's shape and value when A12.1's and P2.1's numbers are in. *Decided on 2026-10-30 (D46),
   with A12.1's and P2.1's numbers in, as the integrator recommended: the check stays at least 5× in
   the cold shape on the release machine (the warm shape reads the same 5.76×), and the
   administrator's 8× target is closed for 0.2; A12.1's three changes to the establishment's shared
   structures — the relabel without the chunk table's lock, member starts off the acceptor's lines,
   parked wakes off its tenure — are recorded for after M8.*
5. **The hand-overs' placement** (J). *Decided*: as tabled — all nine slices in M8, the scheduler
   slices first, the census in round 2, the tool and runner slices beside Level 0.
6. **The stream letter** (L.2). *Decided*: `WS-L`.
7. **Tools in M8** (J rows 7 and 9). *Decided*: E9.1 and E9.2 as tabled.
8. **The leftover-turn check** (J row 8). *Decided*: a report in the runner's summary, not a
   failure, until a turn outliving a passing test has a meaning.
9. **The summary's route** (B.1). *Decided*: runtime guards with the static candidacy summary
   computed at the method cache; no compiler or image change.
10. **Deferred references stack-only** (D.2). *Decided*: as proposed; heap slots M9's.
11. **Borrowed read-only storage out** (B.2, F.5). *Decided*: as proposed; in under validation M9's.
12. **Speculation inside transactions off** (C.9). *Decided*: as proposed; M9's.

*Consequence*: slice M8.0 (L.3), then round 1 — WS-L1.1, WS-A12.1, WS-A12.2, WS-B8.1, WS-D8.1,
WS-P2.1 and WS-H2.1 — as L.4 tables it. The design round's worktree was removed after the merge.

## The administrator's decisions (D49, D50, 2026-10-31)

After round 2's report, the integrator asked the administrator for the go/no-go on P2.2's table,
proposing to take this record's acceptance as built — and ADR-023's — at M8's close, after the
corpus review and the Windows version (D48) add their notes, and recommended keeping ADR-017 E.2's
rule for E9.2's departure 1. The administrator answered: "Regarding my decisions 1. and 2.:
approved".

1. **The go/no-go** (G.5, L.6; D49). *Decided*: the flag is kept, off by default. All four of
   G.5's criteria are met on P2.2's table (the notes of slice P2.2, on c28a66e): (i) the 4-way
   kernel of 100 µs bodies 3.15–3.45× and the 8-way 5.10–5.53× on 15 workers, (ii) the idle cost
   −0.22 % and −0.65 %, (iii) the thrash workload 0.98–1.02× with suppression visible, (iv) the
   flag-off checks 10.19×, 9.10× and 5.81×. Round 3 follows L.6's kept branch as amended by D47 and
   D48; this record and ADR-023 are accepted as built at M8's close, before the tag `v0.2.0`.
2. **An actor an earlier evaluation spawned** (the notes of slice E9.2, departure 1; D50).
   *Decided*: ADR-017 E.2's rule stays — such an actor is closed by the evaluation that spawned it
   or by its own turns; the processes tool lists it and says so. The documents describe it as
   built.

## The administrator's decisions (D51, 2026-11-01)

After slice C9.1's merge, the integrator put its D-question to the administrator (the notes of slice
C9.1, "The D-question for the administrator"), recommending option 1 with the timing (ii). The
administrator answered: "I follow your recommendations (1). Please plan changes as they best fit."

1. **A hint, a richer summary, or the runtime** (A.5, B.1, question 9; D51). *Decided*: option 1 —
   no hint pragma and no compiler analysis. A.5 stands: Level 0 adds no syntax, no pragma, no
   annotation. The summary stays the runtime's, computed at the method cache (question 9). The
   runtime learns what a hint would say, by the review's rows 5, 3 and 2 for WS-L.
2. **When** (the owner left it to the integrator: "as they best fit"). *Planned*:
   - **Slice WS-L1.6, round 3**, before P2.3, while the Windows slices wait for ADR-024's answers:
     row 5, the summary's `NO_RECEIVER_READ` cleared by a push of `self` (B.3). It is a few lines
     of `summary.rs` that can only refuse, and the image and the fixpoint stay untouched. P2.3's
     baseline and the release gate then measure it.
   - **Slice WS-L1.7, after the tag `v0.2.0`**, in a 0.2.x release: row 3, the predictor's lessons
     kept until the method changes and shared by the workers, with the diagnostics primitive that
     starts the predictor afresh for `Conformance-LevelZero`'s tests; and row 2, a constant-time
     `Attempt::owns`. They are measured together on top of row 5, rows 1 and 4 beside them where
     they pay. Row 3 changes H.2's rule and adds a primitive. Row 2's range test is the
     transactions' too (ADR-019 C.2), so it moves the flag-off checks' path. Neither belongs
     between the Windows slices and the cut. Row 2's share is still an estimate, best measured once
     rows 5 and 3 have removed the drops they remove.
   - The review's row for WS-B (B8), a second class without a superclass refused at planning,
     goes with round 3's fixes before P2.3.

## Implementation notes (M8.0, integrator, 2026-10-29)

Slice M8.0 (L.3, "Slice M8.0, the vocabulary") on main 48131c4 (D40), the commit every round-1
stream branches from — nothing of it speculates. A first agent began it and paused it for the
administrator's restart (58b44e5, the lower crates and the attempt table); a second completed it on
the same branch after reviewing that commit (the fixes below). What landed, with the exact names as
registered:

- **The flag (A.1–A.2).** `--level0` and `--level0=restricted`, parsed by `cli.rs`'s
  `parse_runtime_flag` for the global position, `verify`, `run`, `test` and `serve`; any other value
  is a usage error, exit status 2 ("`--level0=broad` is not built: restricted Level 0 is the only
  form …"), `--level-0` stays unknown, `build --level0` is refused by `parse_build` and the global
  `--level0 build` by `parse` ("`--level0` is not a build option: the boot phase never speculates").
  The help of the global options, `run`, `test`, `serve` and `verify` names it.
  `RuntimeOptions.level0: bool`, default `false`; `World::level0()` and `World::set_level0(bool)`
  over `World.level0: AtomicBool`, set by `Session::over_with` before the workers start (the boot
  phase's `Session::over` keeps the default).
- **The dispatch (C.4).** `Interpreter::run_for` tests in C.4's order — `process.kind.is_shell()` →
  `transactions::Speculative`, `process.txn.is_some()` → `InAttempt`, `self.world.level0()` →
  `transactions::Level0`, else `Plain` —, the two new arms out of line (`run_speculative`,
  `run_level0`, `#[inline(never)]`) so that the loop's `Plain` and `InAttempt` arms keep their code.
  `Interpreter::step` and `Interpreter::send` keep their two-way dispatch, since C.4 names
  `run_for`: whether `perform:`'s re-dispatch and the one-step API need the new modes is L1.1's.
- **The modes (C.4).** `transactions::Level0` (`IN_ATTEMPT` false) and `transactions::Speculative`
  (`IN_ATTEMPT` true), `Mode` impls whose `Access<'a>` is `mt_authority::Plain`, so `GUARDED` is
  false on both: skeletons, under which every send runs inline exactly as without the flag.
- **The barrier (C.4; ADR-002, ADR-015 as amended).** `AccessMode::GUARDED`, a required const, false
  on `Plain`, `AttemptAccess` and the barrier's test modes; `ModeFault::Guard`; `AccessFault::Guard`
  (departure 1); `barrier::dispatch` tests `M::GUARDED` first and takes `dispatch_guarded` (cold,
  never inlined): a tag-1 read admitted, a tag-1 write `Immutable`, every other tag `Guard`, the
  owner's home tag included, the caches untouched — a test mode with `GUARDED` true shows it.
  `denied` maps `ModeFault::Guard`; `exec::mode_fault`, `unwind.rs`'s two sites and `raise_fault`
  handle it (a guard reaching `raise_fault` is a defect, `Step::Error`), and so do `mt-facilities`'
  `failure::refused` (a broken layout: no export runs in a guarded mode) and `shared::mode_failed`
  (`Step::Error`: no shared primitive has a speculative instantiation). The admission of the
  attempt's own chunks is L1.1's, with the `Speculative` mode's access, which must carry the ranges.
- **The primitive table (C.4).** `PrimitiveEntry.fun_speculative: Option<PrimFn>`, `None` on every
  row of the three tables (set by `PrimitiveEntry::classified`; the builder `.speculative(fun)` is
  used by no row); `L0Class { Admitted, Guard }` beside `TxClass`, exported as `mt_interp::L0Class`:
  `L0Class::of(effect)` admits `Pure`, `ImmutableRead` and `ManagedReadWrite`,
  `L0Class::of_entry(&entry)` answers `Guard` for `objectId` and for a row without the column — so
  every row is a guard in M8.0 —, `L0Class::symbol` names them `admitted` and `guard`.
- **The summary (B.3).** `mt_bytecode::summary::candidacy(&CompiledMethod) -> Candidacy`, a `u16` of
  bits: `NO_MANAGED_STORE` (bit 0), `NO_THIS_CONTEXT` (1), `NO_RECEIVER_READ` (2), `PRIMITIVE_OK`
  (3), `HAS_LOOP` (4) and the send count in bits 8–11 (`sends()`, saturating at `SENDS_MAX`, 15);
  `may_speculate()`, `has(flag)`, `from_bits` and `bits`, and `Candidacy::NONE` for code that does
  not decode; seven unit tests. The summary is nine bits, so B.1's `CacheEntry.summary: u8` must
  pack it and keep a pattern for `UNKNOWN`: L1.1's, with the entry's measured growth.
- **The deferred oop (D.1).** `Oop::deferred(slot: u8, generation: u64) -> Oop`, the word
  `(generation << 11) | (slot << 3) | TAG_DEFERRED`, the generation's low
  `Oop::DEFERRED_GENERATION_BITS` (53) bits; `deferred_slot() -> Option<u8>` and
  `deferred_generation() -> Option<u64>`; `mt-core`'s invariant updated; the heap's assertions, the
  loader's and completion's refusals unchanged.
- **The heap (C.4, L.7).** `mt_heap::LEVEL0_CHUNK_WORDS` (2⁸) and
  `Heap::begin_level0_attempt(worker, id)`, a label whose first chunk takes 256 words, doubling at
  every refill; called by nothing, tested beside the nested and member labels.
- **The process (C.2, C.5, D.7).** `ProcessKind { Logical, Shell { owner: u64 } }` (default
  `Logical`; `is_shell()`) and `Process.kind`, `Logical` from every constructor and from `rearm`;
  `Process.level0: Option<Arc<Level0Table>>` (departure 2), `None` everywhere, dropped by `empty`
  and `rearm`, traced by `Process`'s `Roots`; `WaitReason::Level0(u8)`, kind `level0`, which
  `waitChains` shows as a known edge ending its chain (`actor_diagnostics::wait_edge`); `AttemptKind
  { Transaction, Level0 }` (default `Transaction`) and `Attempt.kind`, `Transaction` from
  `Attempt::new`; `FrameRef` derives `Default` (index 0, generation 0: no frame).
- **The attempt table (C.2, C.3, C.5; `mt_process::level0`).** `LEVEL0_SLOTS` (8); `Level0State {
  Free, Issued, Running, Preempted, Held, Done, Dropped, Resolved }` with `is_live` and `name`
  (`free`, `issued` for a preempted or held attempt too, `running`, `done` for a resolved one too,
  `dropped`); `DropCause { None, Guard, Exception, Epoch, Cancelled, Pressure }` with `name`
  (`none`, `guard`, `exception`, `epoch`, `cancellation`, `pressure`); `Level0Ref { pid: u64, slot:
  u8, generation: u64 }` with `deferred()`; `Level0Issue { frame, pc: u32, operand_height: u32,
  temps: Vec<Oop>, method: Oop, issued_ns: u64 }` (departure 3); `Level0Slot`, its fields private;
  `Level0Table::new(pid)` with `pid`, `live`, `state`, `generation`, `order`, `cause`, `is_current`,
  `reference_of(oop)`, `free_slot`, `issue(slot, shell, fill)`, `claimable`, `claim(reference,
  from_hold)`, `hand_back(reference, shell, state)`, `complete(reference, shell, result) -> bool`,
  `drop_attempt(reference, shell, cause) -> bool`, `abandon(slot, cause)`, `request_drop`,
  `drop_requested`, `begin_wait`, `end_wait`, `waiting`, `resolve`, `free`, `with_issue`,
  `live_slots_in_order`, `holds_shell` and `trace`. A slot's state and generation are one word,
  `generation << 8 | state`, so that every transition is one compare-and-swap of both (departure 4);
  `free` empties the kept shell's frames and stack, so a free slot holds no oop. Seven unit tests,
  the park's Dekker pair among them between two threads over 2000 rounds.
- **The helper entry (C.3, C.5, H10; `mt_sched`).** `SlotKind::Helper(Level0Ref)`, its slot carrying
  the owner's `Arc<Level0Table>` (`ProcessSlot.level0`); helper ids counted from
  `mt_sched::HELPER_IDS` (2⁶²) up (departure 5); `Scheduler::offer_level0(&table, reference, band,
  pool) -> bool` (departure 6), `helper_of(id) -> Option<Level0Ref>`, `helper_count()`,
  `claim_level0(id) -> Option<Level0Claim>` (`Level0Claim { table, reference, shell }`; a failed
  claim retires the entry), `requeue_level0(id)`, `retire_level0(id)` (idempotent), `is_helper(id)`,
  the `Helper` arm of `pick` (`pick` is the former pick, `pick_entry`, with a stale token retired
  and the pick repeated: one comparison with a constant per pick for everything else),
  `park_level0(pid, process, slot) -> Parked` (C.5's two halves: `begin_wait`, the park only while
  the slot is `Running` or `Held`, else `end_wait`, `last_wait` set, the process requeued and
  `WokenMeanwhile` answered) and `wake_level0(&table, slot) -> bool`; `driver_scope` answers `None`
  for a helper; the deadlock report treats a live helper entry as progress. The released hold's
  re-offer, which claims `Held → Running` (F.4), is L1.2's: `claim_level0` claims with `from_hold`
  false, and the pick's arm keeps a token of a `Held` slot. Four unit tests.
- **The interpreter's Level 0 module (N.1, N.2; `mt_interp::level0`).** The checkpoint names
  `ISSUED` to `REWOUND` and `CHECKPOINTS` (`level0Issued`, `level0Started`, `level0Completed`,
  `level0Resolving`, `level0Accepted`, `level0Dropped`, `level0Rewound`), arrived at by nothing;
  `Level0Counters` (fourteen `AtomicU64`s, `FIELDS`, `snapshot()`), the world's
  (`World::level0_counters()`); `mode_name`; `prim_level0_mode` and `prim_level0_stats`.
- **The primitives (N.1).** In the kernel table after the concurrency rows: `level0Mode`, built
  (departure 7), `level0Stats`, built over the zero counters (departure 8), its record `{ mode.
  candidates. attempts. accepted. dropped. droppedByGuard. droppedByException. droppedByEpoch.
  droppedByCancellation. droppedByPressure. helped. waited. rewinds. suppressed. liveAttempts }`
  exactly N.1's, and `level0WithoutDo`, the always-failing `not_implemented`, a **Placeholder**
  without its façade (departure 9); all three `Diagnostics`, `TxClass::Diagnostic` and
  `L0Class::Guard`. The kernel table has 181 rows (133 + 20 + 13 + 12 + 3); `corpus/PRIMITIVES.md`
  gains the section "Restricted Level 0" and a convention bullet on `L0Class`.
- **The corpus (A.3, N.3).** `RuntimeDiagnostics class >> levelZeroMode` and `levelZero` (category
  `#levelZero`), the class comment's M8 paragraph with §21.6's sentence; `StagedConformance class >>
  current` answers the boot-time record when its `levelZero` equals `RuntimeDiagnostics
  levelZeroMode`, and otherwise `Current withLevelZero: mode`, a completed copy (a new instance
  method); `printOn:` says "Level 0 disabled" or "restricted Level 0 (--level0)", the class comment
  and `levelZero`'s comment state the session's field. `StagedConformanceTest >>
  testLevelZeroHasNoEntryPoint`'s selector check admits exactly `levelZero` and `levelZeroMode`, the
  minimal change that keeps it passing; D8.1 renames and rewrites it (A.3). Under `--level0` it and
  `testTheImageCarriesTheStatement` still assert the flag-off record, which D8.1's legs complete.
  The image gains three methods: 6325.
- **The command line's statement (A.3).** `crates/manytalk/tests/statement.rs`:
  `level0_is_one_session_flag_off_by_default` (R-21.1-01: the refusals and the help) and
  `replay_and_record_have_no_option` (R-21.1-02), split from the former
  `level0_replay_and_record_have_no_option` — the matrix's notes follow —;
  `the_image_carries_the_statement_the_binary_prints` gains the flag's legs under both executors
  (`run --level0` and `--level0=restricted` answering `7`, `#restricted` from `levelZeroMode` and
  the record, the record's printString, `levelZero`'s fifteen fields with every count 0, `test
  --level0`, `serve --level0` started and stopped at the end of its input, `verify --level0`).
- **The tools and the plan (K.1, K.2, A.3).** `tools/spec_matrix.py`: `STATEMENT_STAGE` 8,
  `FLAG_STAGE` 7, `FLAG_ROWS_HEADING` "The rows of stage 7, passing behind the flag" (each row
  `missing`, `planned` or `passing`, `FLAG_ROW_STATUSES`) and `LATER_ROWS_HEADING` "The rows of
  stages 8 and 9" (none `passing`) — A.3's headings; the brief's "under the existing one" read as
  the existing list renamed —, `docs/maintain/conformance.md`'s statement split, its Level 0 row naming the
  flag; `tools/stage_plan.py`'s `STAGES[7]` with K.1's vocabulary and a per-stage `forms` field
  (stage 7: `sunit`, `interleaving`, `rust-harness`, `differential`; every other stage the four of
  `FORMS`), `conformance/stage7-plan.toml` committed empty; the pins in `test_stage_plan.py` (stages
  2 to 7, a stage-7 class), `test_spec_matrix.py` (the three lists) and `test_stage6_gate.py` (the
  stage-6 gate's loop stays 6 to 2). The checkpoint names of N.2 are registered in `STAGES[7]` and
  in `mt_interp::level0::CHECKPOINTS`.
- **Amendments and pointers.** Dated notes "Amendment (ADR-022: …, 2026-10-29)" in ADR-001, -002,
  -003, -005, -006, -008, -009, -011, -013, -014, -015, -016, -017, -018, -019, -020 and -021, as
  this record's list has them, each with what slice M8.0 declared; `docs/maintain/development.md` (the stream
  row `L`, `--level0` in the `manytalk` rows, the tools' rows, the crates), `docs/use/glossary.md` (the
  two vocabularies), `docs/understand/architecture.md`, `docs/maintain/roadmap.md`, `CHANGELOG.md`, `corpus/README.md`.
  `README.md` is untouched.

**Departures from L.3 and the sections it names**, each decided conservatively:

1. `AccessFault::Guard` beside `ModeFault::Guard`: the barrier's `dispatch` answers `Denied`, whose
   faults are `AccessFault`s, so the const test needs a fault kind of its own to be real code; the
   barrier's callers map it, and nothing signals it.
2. `Process.level0` is an `Option<Arc<Level0Table>>`, not C.2's `Box`: helpers reach the slots'
   words while the owner runs, and C.8's "freed after the last hand-back" is the `Arc`'s semantics.
3. `Level0Issue.temps` is a `Vec<Oop>`, not C.2's `SmallVec<[Oop; 8]>`: ADR-007 keeps the workspace
   on the standard library; the vector keeps its capacity across the slot's reuse, and a push past
   it is the spill C.2 names.
4. A slot's state and generation are one word, not C.2's two fields: with two, a token's generation
   check and its state's compare-and-swap were separate, and between them the owner could help,
   complete, resolve, free and re-issue the slot, after which the stale token's compare-and-swap
   `Issued → Running` would have claimed the new attempt — a stale token claiming, which H10 step 2
   and K.3's model forbid.
5. Helper ids are counted from `HELPER_IDS` (2⁶²), beside the drivers' but in a range of their own,
   so that `is_helper` is one comparison with a constant, which `pick`'s arm pays per pick;
   `is_driver` keeps its meaning (beyond the pid space), true for helper ids as well, so WS-L1.1's
   executor arm tests `is_helper` first.
6. `offer_level0` takes the owner's table beside C.3's `Level0Ref`, band and pool: the token's taker
   must reach the owner's slots without the owner's process, which may be running on another worker;
   the entry's slot keeps the `Arc`.
7. `level0Mode` is built, not a placeholder (the integrator's decision for L.3's *Verifies* line):
   `RuntimeDiagnostics levelZeroMode` answers `#restricted` under the flag and `#disabled` without,
   and `StagedConformance current` reads it.
8. `level0Stats` is built over a record of zero counters (accepted by the integrator for M8.0): the
   record's fields are N.1's, and L1.1 makes the counters count.
9. `level0WithoutDo` is a registered placeholder without the corpus façade `withoutLevelZeroDo:`,
   against L.3's "façades": a façade declaring an unimplemented primitive makes the image use it,
   which `statement.rs`'s R-21.1-04 test refuses (every primitive the image uses is implemented).
   WS-L1.2 adds the primitive and the façade together; `corpus/PRIMITIVES.md` and `corpus/README.md`
   say so.

**The paused commit reviewed** (58b44e5, against C.2–C.5, D.1 and B.3; its encoding, chunk size,
summary bits, barrier branch and table layout agree with them): fixed here — the slot's window
(departure 4); `level0.rs`'s tracing test, never compiled, whose visitor would have panicked on a
shell's `Oop::NULL` object slot; two exhaustive matches of `ModeFault` in `mt-facilities` the new
variant broke, which only `mt-interp`'s check had missed; `dispatch_guarded`'s comment, a line of
which Markdown read as a list item (clippy's `doc_lazy_continuation`), and `AccessFault::Guard`'s
link to the private `dispatch_guarded` (rustdoc); `summary.rs`'s formatting (rustfmt);
`live_slots_in_order` sorting with `sort_unstable_by_key`, which never allocates.

**Verification** (on the slice's binaries in release, built from 57a9ecf — main was merged twice
afterwards, a4ad282 and 29a3156, documents and tools only, so the binaries stand for the merged tree
—, against an export of 48131c4 built and run the same way): `scripts/check.sh` green on the merged
tree. The SUnit suite under each executor: 1606 tests, 1562 passing and 44 skipped, the base's
counts, identical per test in the results files — the slice adds no SUnit test; its cargo tests are
named above —; the fault-injection build passes all 1606 under each executor. Under `--level0` the
suite answers the same but for the two tests of `StagedConformanceTest` that assert the flag-off
record (`testTheImageCarriesTheStatement`, `testLevelZeroHasNoEntryPoint`), under both executors:
nothing speculates. The interleaving packages (the stage-6 gate's selection) over reference seeds
1..100 under both executors: 152 of 152, identical per test against the base. `manytalk inspect` on
the rebuilt image: runtime layout version 9, 547 classes, 6325 methods (the base's 6322 and the
three added), 550 globals, 251 primitives used (249: `level0Mode` and `level0Stats`), every one
implemented but the two exception markers, as on the base; `manytalk verify` green, and `verify
--fixpoint --parallel` over the whole corpus 6325 methods, 7094 blocks, 0 differences. `manytalk
--version` unchanged: `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)`. `run --level0
--eval '3 + 4'` answers 7 under both executors, `RuntimeDiagnostics levelZeroMode` `#restricted`
with the flag and `#disabled` without; `--level0=broad`, `--level-0`, `build --level0` and `--level0
build` exit with status 2.

**Costs** (step 5; one hold of the measuring lock, 11:31–11:45, on the machine the benches report as
an Apple M4 Max with 16 hardware threads, quiet by the administrator's rule — readings of 3.4 to 4.8
%, every run bracketed by two and a run read at 5 % or more repeated —; release builds of the base,
an export of 48131c4, and of the slice, 57a9ecf, each image built by its own binary). The `Plain`
loop of the local M5.0 bench (the whole command: start, image load and 10⁶ iterations), alternating,
5 runs each, medians: 2799 ms for the base against 2851 ms for the slice on their own images (+1.9
%), 2825 against 2846 ms with both binaries over the base's image (+0.7 %) and 2791 against 2825 ms
over the slice's (+1.2 %). `tx_costs --only plain,rollback --runs 5`: its `plain` loop, timed inside
the doit, 2978 against 3053 ms (+2.5 %); crossed over 7 runs alternating, 3021 ms base on its image,
3043 ms slice on the base's image (+0.7 %), 3038 ms base on the slice's image (+0.6 %) and 3077 ms
slice on its own (+1.9 %); the `rollback` section's owned rows outside an attempt within noise
(writes 941 and 928 against 927 and 918 ms, reads 818 against 822 ms), the empty transaction 822.5
against 842.5 ns per attempt. So the code costs the dispatch-bound loop about 0.7 to 1.3 % over a
fixed image and the image's placement about 0.6 % — within the runs' spread, 2 to 6 % within one
build, as M7.0's +2.0 % was, but of one sign in both benches. The dispatch's `GUARDED` test is a
constant `false` in both unguarded instantiations, which the optimiser removes, and `run_for`'s two
added tests run once per quantum; the candidates P2.1 and L1.1 should measure are the larger
`Process` (760 bytes from 736: `kind` and `level0` move the hot fields in Rust's layout) and
`PrimitiveEntry` (48 bytes from 40), and the code placement of the two new mode instantiations
beside `Plain`'s.

*Integrator's note at the merge (2026-10-29):* the slice merged as reported (branch
`worktree-agent-ad079fbce0132c464` at db2e712, which had merged main f266d86; 66 files). The `Plain`
loop's +0.7 to +1.9 % and `tx_costs`' +2.5 % lie inside the runs' spread and the ranges `RESULTS.md`
records, as M7.0's +2.0 % did, so G.4 holds on this base. Slice WS-P2.1's pass 1 measures every
flag-off row on it against P1.4; slice WS-L1.1, which owns the dispatch and the primitive table's
third column, reports the `Plain` loop against 48131c4 too and tries `fun_speculative` as a parallel
column if the entry's growth from 40 to 48 bytes is the cause. Round 1 inherits four facts. The
candidacy takes nine bits, which B.1's `u8` cache summary must pack (L1.1). `is_driver` is true for
helper ids, so the executor's and the drivers' arms test `is_helper` first (L1.1, A12.1).
`StagedConformanceTest >> testTheImageCarriesTheStatement` and `testLevelZeroHasNoEntryPoint` assert
the flag-off record and fail under `--level0` until slice WS-D8.1 makes them hold under both, so
L1.1's suite under the flag counts those two apart until D8.1 merges. `statement.rs`'s former Level
0 and replay test is now two tests, `level0_is_one_session_flag_off_by_default` and
`replay_and_record_have_no_option`, which D8.1's statement rows name.

## Implementation notes of slice H2.1 (WS-H2, round 1, 2026-10-29)

Slice WS-H2.1 (L.2, L.4, L.9's row H2.1) on main 9e0b819, the merge of M8.0: the round-1 slice of
the documentation stream. Documentation only — nothing under `*.rs`, `Cargo.*`, `corpus/` or `web/`
changed, so no measured row can move —, written as this record fixes M8 and marked *in progress*
wherever a slice has not merged; the integrator removes the marks at M8's close. What landed:

- **`docs/maintain/development.md`.** The work-stream table names M8's streams and their files in its second
  sentences (L.2, L.7), in place of M7's (ADR-021 K keeps those): the `L` row gains a first
  sentence, the stream's lasting ownership (Level 0, the restricted form from M8, the broader form
  M9's), before WS-L1's files and slices; A names WS-A12 (the drivers' functions, `families.rs` and
  `mt-ledger`'s claims; `grants.rs`; `tables.rs` and the census), B WS-B8 (the plan literal in both
  compilers, `inspect`'s census line), D WS-D8 (the statement, the stage-7 plan and gate,
  `Conformance-LevelZero`, the runner, `level0_diff.py`, `baseline_check.py`'s machine line), E
  WS-E9 (the durable tool sessions of D42, `inspect`'s registry, the implementors index, the cuts,
  the attempts view's Level 0 leg), P WS-P2 (`level0_costs`, `--warm`, the two `RESULTS.md`
  sections, P2.3's baseline) and H WS-H2 (H2.1 and H2.2); C and G say that M8 has no stream of
  theirs (L.2, L.7), and F is unchanged. The paragraph after the table gives L.7's shared files
  instead of M7's. The rows of `test`, `serve` and `verify --fixpoint` describe `--level0`, which
  the `run` row has described since M8.0; the rows the other round-1 slices add — `level0_costs`,
  `--warm`, the runner's budget — are theirs, as their briefs say. The debugging section gains
  "Restricted Level 0": how a run tells it is flagged (`levelZeroMode`, `StagedConformance current
  levelZero`; the results file records no flag), the counters and the test that is never vacuous,
  the oracle for a test that fails only under the flag (outcomes compared, the pass traces of
  multi-process tests legally different, F.2), N.2's checkpoints, the `#level0` wait edge and
  §21.6's caveat.
- **`docs/understand/architecture.md`.** Section 7, now "Level 0 (ADR-006, ADR-022)", rewritten from "deferred"
  to the restricted form: the flag off as the product and the two vocabularies kept apart; the flag
  and the modes (A, C.4); the candidate send (B, C.1); the speculative attempt with its shell,
  token, helper and guards (C.2–C.4, H10); the deferred reference (D); acceptance and the rewind
  (C.5–C.8); the barriers (E); scheduling, progress and collection (H, C.9, D.7, I); the oracle and
  the measurement (F, G, K) — each paragraph naming the slice that builds it, *in progress* but for
  M8.0's parts. Section 3 gains a paragraph "Attempt modes" (departure 1). Three smaller
  corrections: H0's bits 6–7 stay unused (M.2), the tag `110` is `Oop::deferred` (D.1), and a
  sequential fold gains nothing in M8 (D.5).
- **`docs/use/glossary.md`.** New: candidacy summary (B.1, B.3), committed projection (F.1;
  §21.2–21.4), deterministic form (A.2, F.4), differential oracle (F.1, F.2, K.4), guard (B.1, B.2,
  C.4), resolution with observation (C.5, C.6, D.3, D.4), rewind (C.7, C.8), shell (C.2, D.7), slot
  and token (C.2, C.3, H10). Extended: the helper as worker and entry (C.3–C.5, H.1), the predictor
  with its suppression (H.2, H.3), the irrevocable prefix as broader Level 0's, M9's; Level 0, the
  reference language, the staged-conformance statement, diagnostics, the baseline and the tag
  budget's horizon for M8; the barrier, the candidate send and the speculative attempt marked with
  their slice. The closed children's candidate, promotion and window stand beside them as M8.0
  wrote them (the Context's last paragraph).
- **`docs/maintain/conformance.md`**, "Reference mode": `--reference` runs Level 0 off unless `--level0` is
  given; without the flag it is the differential oracle, §34.2's reference executor; with it, the
  deterministic form, a test form and never the oracle (A.2, F.4; D40, question 2), its parts in
  progress. The statement's rows are D8.1's and untouched; the paragraph stands beside either text.
- **`CHANGELOG.md`** (one entry under Unreleased, Added) and **`docs/maintain/roadmap.md`** (one line in M8's
  progress paragraph), as every round-1 slice adds them.

### The documents of round 2 and the release — the plan WS-H2.2 executes (L.4–L.6, M; D40)

One row per document: what changes for the release, the slices whose reports supply the facts (H2.2
writes about a facility only after its slice's report, so that no document describes what is not
built), the sentence H2.2 writes and the gate. The sentences are written for a kept flag and the
release 0.2.0 (M.1, D40 question 3); should G.5's rule remove the flag, the release is 0.1.1 and
each row's last clause says what changes instead (A.4). ⟨…⟩ marks what a slice's numbers fill in.
*Amended on 2026-10-30 (D47):* the release is 0.2.0 in both cases; a row's clause for a removed flag
keeps what it says about the flag and reads 0.2.0 where it says 0.1.1.

| Document | What changes | Facts from | The sentence H2.2 writes | Gate |
|---|---|---|---|---|
| `README.md` | The M8 row: the integrator's at every merge (the entries below the table), `done` with M8's summary at the close. The paragraph under the table becomes 0.2's statement pointer — the reference language in every execution without `--level0`, restricted Level 0 behind it, broader Level 0 (stage 8) among what 0.2 leaves out (A.3) —, its link following the statement's heading; G.3's honest expectation, one sentence after the pointer; the baseline pointer naming P2.3's flag-off section and the sibling section of the flag's numbers (G.1). The quickstart block gets **no `--level0` line**: the flag is off by default, and every line of the block must run unattended on a fresh clone and say what it shows (ADR-021 G.5); at most one sentence in the prose after the block points to getting-started's Level 0 section. The archive section: `0.2.0` in the archive's name, the tag `v0.2.0`, the version line `manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 9)` (M.2). "What is different": Level 0 among the four levels, restricted and behind the flag. The documentation list: the conformance line's statement of 0.2. The prose after the block names a reload keeping the tab's session, its workspace text and the browser's selection (E9.0, D42) only if H2.2 judges it a first user's fact. *With 0.1.1*: the pointer stays 0.1's with one sentence on the experiment and its numbers (A.4), `0.1.1` in the archive section | the integrator (the row); D8.1, D8.2 (the statement); E9.0 (the reload); P2.2 and the administrator's go/no-go (the numbers, the flag's fate); P2.3 (the baseline's section); round 3 (the version) | "ManyTalk 0.2 implements the reference language — stages 1 to 6 under both executors, Level 0 disabled — in every execution without `--level0`, and with `--level0`, off by default, restricted Level 0 (stage 7): sends of pure methods run ahead on helper workers, their results deferred references the caller resolves at first use, checked by the differential oracle and the two stage-7 rows. Its gain is on several independent pure sends of 100 µs or more inside one method — ⟨P2.2's 4-way⟩× and ⟨8-way⟩× on 15 workers —, while loops, collections and transaction-heavy code gain nothing in 0.2 (ADR-022 G.3)." | `scripts/quickstart-check.sh` (the block unchanged); `tools/docs_check.py`; the release gate's step 8 for the version |
| `CHANGELOG.md` | `## [0.2.0] - <date>` cut from `[Unreleased]` in round 3, an empty `[Unreleased]` above it (ADR-021 G.6, as M7's close cut 0.1.0 in 4f3c8d6), with the subsections listed after this table; the slice-level detail of `[Unreleased]` is not carried over. H2.2 drafts the section from `[Unreleased]`; the integrator cuts it. *With 0.1.1*: `## [0.1.1] - <date>`, restricted Level 0 under *Known limits* as an experiment built, measured and left out (its numbers, the branch `m8-level0`) | every slice's entry under `[Unreleased]`; P2.2's table and the go/no-go; round 3 (the date, `rustc --version`) | The section's first line: "ManyTalk 0.2 (milestone M8): the reference language as in 0.1, and restricted Level 0 (specification stage 7) behind `--level0`, off by default; macOS on Apple Silicon, built with ⟨`rustc --version`⟩." *With 0.1.1*: "ManyTalk 0.1.1 (milestone M8): M7's hand-overs; restricted Level 0 was built behind a flag, measured and left out (ADR-022 G.5)." | the release gate's step 8 (`## [<version>]`, the version `manytalk --version` prints; K.4) |
| `docs/learn/getting-started.md` | A section "11. Restricted Level 0" before "What 0.2 leaves out" (12) and "Where to look next" (13): how to turn it on (`run --level0 --eval`, `test --level0`, `serve --level0`; `RuntimeDiagnostics levelZeroMode`); what gains (a method with several independent pure sends of 100 µs or more, written as standard Smalltalk with nothing to change — Level 0 adds no syntax, A.5); what does not (loops, `collect:`, `inject:into:`, work inside `Transaction atomic:`; a method that stores into mutable state, never tried, or reads it, dropped once and then suppressed; sends under the predictor's floor); that the answers are the same with and without the flag (§21.4); and §21.6 for `levelZero`, `levelZeroMode` and `withoutLevelZeroDo:`. Section 11 becomes "What 0.2 leaves out": broader Level 0 (stage 8) where it says Level 0; `StagedConformance current levelZero` shown with both answers; the known limits without the web tools' cuts (E9.2 ships them), with the tag budget as A12.3 leaves it and restricted Level 0's own limits (G.3, D.2, C.9, B.2). Sections 6 and 7 (the browser tools, editing in the browser): a reload reattaching to its session with the workspace text and the browser's selection, the workspace's busy cursor during an evaluation, the evaluation cancelled from the Processes tab (E9.0, D42). *With 0.1.1*: no new section; section 11 names the experiment | L1.1, L1.2 (what speculates, the predictor, `withoutLevelZeroDo:`); P2.2 (the numbers); D8.1, D8.2 (the statement); E9.0 (the durable sessions); E9.2 (the cuts); A12.3 (the census); the go/no-go | "`manytalk run --level0` (and `test` and `serve`) turns on restricted Level 0, off by default: a send of a pure method may run ahead on another worker while the method that sent it goes on, its result waited for where it is first used. The answers are the reference language's, with the flag or without (§21.4); what changes is the time — ⟨P2.2's numbers⟩ on several independent pure sends of 100 µs or more inside one method —, and loops, collections and work inside `Transaction atomic:` gain nothing. `RuntimeDiagnostics levelZero` counts what speculated: an implementation observation that no application decision may depend on (§21.6)." | `scripts/quickstart-check.sh` for the commands it shares with the README (none new); `tools/docs_check.py` |
| `docs/use/web-tools.md` | The processes tool's *Provisional attempts* lists Level 0 attempts beside the transactions — the owner's pid, the state, the method's class and selector — with the badge *Level 0* beside *diagnostics*, and shows `diag.levelZero`'s record while the mode is `#restricted` (N.1, N.3); the protocol section gains `diag.levelZero` and the attempts' Level 0 fields; "Verifying" gains `--attempts`' leg `attempts.level0`; E9.2's cuts — `diag.workers` (counts only), `lifecycle.actors` with `lifecycle.closeActor`, `inspect.elements`' paging, `--cancel` —, their "cut from 0.1" notes becoming "since slice WS-E9.2"; E9.2's Workers column (D43) — per process the workers running it, its speculative attempts and its structured operations' members, the busy workers of the total above the table, a running process listed with its name and steps under the parallel executor —; E9.1's `code.implementors`, `code.senders` and the browser's menu. **What E9.0 supplies** (L.4 as amended, D42), written as it merges: the protocol of a durable session — the session id kept in the tab's session storage, a reload reattaching to its session and only a missing or unknown id starting a new one, a newer tab presenting the same id taking the session over while the older one says so, a detached session living for a grace period and while an evaluation runs —; the process model's section, a session now two processes (the socket and the tools; the evaluations and the inspector's objects); the workspace and the inspector unresponsive with a busy cursor during an evaluation, and the evaluation cancelled from the Processes tab as another connection is ended; the workspace text and the browser's selection kept across a reload; `browser_check.py`'s new legs (L.9's row E9.0). The E9 slices write their operations' sections as they merge (every stream sending its rows, L.7); at the release H2.2 checks the introduction's list of tools, the tools' table, the README's documentation line, and that the process model's section and `SECURITY.md` tell one story. *With 0.1.1*: no Level 0 badge or leg; the cuts and the index stay | E9.0; E9.1; E9.2; L1.2 (Level 0 attempts in `attemptsSnapshot`, N.1) | "Since M8 *Provisional attempts* also lists the speculative attempts of restricted Level 0 under `--level0` — the owner's pid, the state, the method's class and selector — with the badge *Level 0*, and the view shows `diag.levelZero`'s counts while the session runs restricted Level 0: counts and names, never a value (§31, §21.6)." | `tools/tests/test_browser_check.py`; the release gate's step 4 (`--attempts` with `attempts.level0`; `--cancel` once E9.2 ships it, D8.2's step list) |
| `SECURITY.md` | "Supported versions" names the series at the cut, 0.2.x on `main` (0.1.x with 0.1.1), as CONTRIBUTING's release step 2 says; whether 0.1.x keeps its support beside 0.2.x is a question for the administrator (default: the current series only, the table's rule for the states before 0.1). The diagnostics bullet gains `diag.levelZero` (the mode and counts) and the Level 0 attempts of `diag.attempts` (the owner's pid, the state, the method's class and selector) — never a value, a location or a worker —, and E9.2's `diag.workers` (counts), the Workers column (a count per process, no worker identity; D43), `lifecycle.actors` with `lifecycle.closeActor` (the session's own actors) and `inspect.elements` (under the task's authority). `serve --level0` (A.1) **needs one sentence**: the flag changes how a doit executes, not what it may do, so the threat model stands. "As implemented in milestones M1 to M7" gains M8. **What E9.0 supplies** (L.4 as amended, D42): the paragraph on the session id — kept in the tab's session storage, as the token is; a reload or a newer tab presenting it reattaching to its session or taking it over; a detached session living for a grace period and while an evaluation runs —, which H2.2 reads at the release beside the bullet "The token is shown once". *With 0.1.1*: no Level 0 sentence; the rest stands | E9.0 (the session id); E9.2 (the diagnostics' fields); L1.1 (what an attempt may do); round 3 (the series) | "`manytalk serve --level0` runs restricted Level 0 in every connection's doit (ADR-022 A.1): an execution strategy, not an authority — a speculative attempt reads only immutable data and its own allocations, publishes nothing and performs no effect before it is accepted, and every execution's committed projection is a permitted reference trace (§21.4) —, so the flag grants nothing that evaluation does not already grant." | — |
| `CONTRIBUTING.md` | "Gates": `scripts/check.sh`'s new line `manytalk test --level0 --filter Conformance-LevelZero` under both executors and `spec_matrix.py --check`'s stage-7 rule (K.5). "The release", step 1: the gate's step 1b, `scripts/stage7-gate.sh` with `tools/level0_diff.py` its differential check, and step 3's statement legs with and without the flag (K.4); a paragraph on the measuring rules (G.2; ADR-021 E.2): a quiet machine (total CPU below 5 % in the second sample of `top -l 2 -n 0 -s 2`), the measuring lock, medians of 5, the same binary with the flag on and off alternating run by run, every table naming its commit, binary, command and conditions, the checks binding the release machine (D39); step 2's ADR accepted at the close is ADR-022; "the first is ManyTalk 0.1" with 0.2 beside it. *With 0.1.1*: no stage-7 gate or Level 0 line (A.4); the measuring rules stay | D8.1, D8.2 (the gates and the scripts); P2.2, P2.3 (the method as run) | "The stage-7 gate, `scripts/stage7-gate.sh` (ADR-022 K.4), runs every row of stages 1 to 6 with the flag off, the suite and `Conformance-LevelZero` with `--level0` under both executors, and `tools/level0_diff.py`, which fails when a test's outcome or failure message under the flag differs from the reference executor's without it." | — (`tools/tests/test_stage7_gate.py` and `test_release_gate.py` hold the scripts, D8.2) |
| `docs/maintain/conformance.md` | The statement's final text, H2.2's with D8.2 (A.3): the heading "The staged-conformance statement of ManyTalk 0.2" — the README's and getting-started's links carry its anchor, which `docs_check.py` does not check, so H2.2 changes them with it —, A.3's paragraph, the Level 0 row as D8.1 rewrote it. "Reference mode": H2.1's *in progress* marks removed. D8.1's "The stage-7 plan" and D8.2's "The stage-7 gate" checked against the code; "The release gate": step 1b, step 3's two legs and the step count; "The baseline check": the machine line (D8.1) and the warm number (P2.1). *With 0.1.1*: the statement 0.1's with one sentence on the experiment and its numbers, the two rows `missing` again, `STATEMENT_STAGE` 7 (A.4) | D8.1, D8.2, P2.1; the go/no-go | A.3's paragraph, verbatim ("ManyTalk 0.2 is a conforming implementation of the reference language; every execution without `--level0` is a reference execution, as 0.1's were. …"), its "(F)" written as "(ADR-022 F)" | `tools/spec_matrix.py --check` (`STATEMENT_STAGE`, the two lists); `tools/docs_check.py` |
| `docs/understand/architecture.md` | Section 7's and section 3's *in progress* marks removed by the integrator at M8's close (L.6), each paragraph checked against its slice's notes (the constants as P2.2 sets them, the departures); the baseline pointer of section 8 gains P2.1's two sections at P2.1's merge — one sentence, P2.1's — and P2.3's at the close; section 9 gains E9.0's durable sessions (a session's two processes, the reattachment of a reload), E9.1's operations, and the Level 0 attempts, `diag.levelZero` and the Workers column among the diagnostics (E9.2; D43). *With 0.1.1*: section 7 says the restricted form was built, measured and removed, with its numbers and the branch `m8-level0` (A.4, G.5) | every slice's notes; the integrator | P2.1's, in the baseline pointer: "M8 measures it again: "ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0 base (9e0b819)" re-measures every category with the flag off on M8.0's base (slice WS-P2.1), and the sibling section "ManyTalk 0.2: restricted Level 0 behind `--level0` (pass 1, the `idle` row on 9e0b819)" holds the flag's numbers, its heading not naming the baseline, which stays the flag-off one (ADR-022 G.1)." | `tools/docs_check.py`; a review item for the prose |
| `docs/maintain/development.md` | The command rows the slices send: P2.1's `level0_costs` and `family_costs --warm`, D8.1's per-test budget and soak line in the `test` row, B8.1's census line in the `inspect` row, D8.2's `scripts/stage7-gate.sh`, `tools/level0_diff.py`, the release gate's step 1b and `check.sh`'s new line, E9.1's `inspect` timing; the repository map's `corpus/Conformance-LevelZero` (D8.1) and `tools/level0_diff.py` (D8.2); the debugging note's *in progress* marks; the stream table at the close (M9's streams, the integrator's) | the slices' reports | — (the rows as the slices send them) | `tools/docs_check.py` |
| `docs/use/glossary.md` | The *in progress* marks; the staged-conformance statement's and the baseline's entries as 0.2 has them; the tag budget and its horizon after A12.3's census and reissue. *With 0.1.1*: the Level 0 terms say "built in M8 and removed (ADR-022 G.5), kept on the branch `m8-level0`" | L1.1, L1.2, D8.1, D8.2, A12.3, P2.2 | — | — |
| `docs/maintain/roadmap.md` | M8's row and section done at the close, every slice's line; the go/no-go as a decision of the table; "After the first outcome" with M9's levers as the Consequences list them (heap-slot deferred references, an undo log of the prefix, borrowed storage under validation, speculation inside transactions, per-site prediction, cluster-aware helpers) | the integrator; the administrator | — | — |
| `docs/maintain/adr/README.md` | ADR-022's status at the close — "Accepted (<date>) as built, with the departures in its implementation notes and the amendments made at the merges (D4x)" — and ADR-006's "Level 0 staging Proposed until M8" replaced; the integrator's in round 3 (L.6), H2.2 drafting the two lines in its report | the administrator's acceptance | ADR-006's: "…; Level 0 staging as ADR-022 built it (⟨date⟩): restricted Level 0, broader Level 0 M9's" | — |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | The slices write their rows: L1.1 the `Speculative` column of every primitive row, L1.2 `level0WithoutDo`'s façade with its placeholder mark removed, D8.1 `Conformance-LevelZero`'s line; H2.2 checks every package of `corpus/` against `corpus/README.md`'s table | L1.1, L1.2, D8.1 | — | `crates/mt-syntax/tests/corpus_syntax.rs` (the primitives' cross-check) |
| `docs/understand/programming-model/README.md` | Unchanged: example 20 (`E-33.6-20`, nontransactional Level 0 suffix recovery) stays stage 8's, M9's | — | — | — |

**Weak references** (the administrator's decision D44, from main ccc8cf1, merged here): ADR-023
designs them in a design round during round 1 and proposes the slices — W1, the corpus concept with
its contracts final; W2, the runtime that makes every part of it weak (ephemerons, the symbol table,
the reclamation of unreachable idle actors) —, their rounds the integrator's. The rows above gain
their facts once ADR-023 names the slices, and H2.2 writes them only after their reports: the stream
table their streams' rows; the glossary *weak reference* and *ephemeron*; the architecture a
paragraph beside the collector's; `SECURITY.md`'s known limit on an actor spawned from the workspace
and never closed ("reclaiming those needs weak references"), rewritten or kept as W2 leaves it; the
README's M8 row and the CHANGELOG's *Added* their clause; `docs/learn/getting-started.md` the concept, if
the corpus's protocol gives a user one to call.

**The README's M8 row, merge by merge** (the integrator's; one clause per merge, in the voice of the
rows above it). Round 1: L1.1 — restricted Level 0 built behind the flag, candidate sends run as
speculative attempts on helper workers, deferred references resolved at observation, every drop
rewound and re-executed inline, nothing changing without the flag; A12.1 — D38's levers, those kept
and the row's number on 15 workers; A12.2 — `parks`' range grants indexed by slot; B8.1 — a literal
`under:` plan built once in both compilers, `inspect`'s census of speculable methods; D8.1 — the
statement of 0.2, the stage-7 plan with its tests as skeletons, the runner's soak line, per-test
budget and leftover-turn report, the baseline's machine line; P2.1 — the warm checks, the flag-off
baseline re-measured on M8.0's base; E9.0 — durable tool sessions, a reload reattaching to its
session, the tools answering during an evaluation, the evaluation cancelled from the Processes tab
(D42); H2.1 — the documents. Round 2: L1.2 — the predictor, `withoutLevelZeroDo:`, Level 0 attempts
in the diagnostics; A12.3 — the tag census and the reissue of retired tags; D8.2 — the stage-7 gate
with the differential oracle, both stage-7 rows passing behind the flag; E9.1 — the implementors
index; E9.2 — the 0.1.x cuts, the processes tool's Workers column (D43) and Level 0 attempts in the
web tools; P2.2 — the win measured, the go/no-go table; H2.2 — the documents of the release. Round
3: the administrator's go/no-go, P2.3's baseline, the release gate with step 1b, the tag. At the
close the row reads `done (<date>)` with M8's summary as M7's row has its own: what M8 brought, the
suite's counts under each executor with and without the flag, the stage-7 gate's rows over 1000
seeds, G.3's numbers, the release.

**The CHANGELOG's section, planned and not yet cut** (the structure of ADR-021 G.6, as 0.1.0's):

- *Added*: restricted Level 0 behind `--level0` — the modes, the speculative attempt and the
  deferred reference, the barriers, the predictor, the diagnostics, the stage-7 rows and gate, the
  differential oracle — with P2.2's numbers; and the hand-overs: D38's levers as A12.1 kept them,
  the plan literal (B8.1), `parks`' index (A12.2), the census and the reissue (A12.3), `inspect`'s
  census line and registry and the implementors index (B8.1, E9.1), the durable tool sessions (E9.0,
  D42), the 0.1.x cuts and the processes tool's Workers column (E9.2, D43), the runner's soak line,
  per-test budget and leftover-turn report and the baseline's machine line (D8.1), the warm checks
  (P2.1).
- *Changed*: the statement of 0.2 (A.3), `StagedConformance current` answering the session's mode;
  the release gate's step 1b and step 3's two legs; `baseline_check.py`'s machine rule (D39 in code)
  and its warm number; the tag budget's known limit (A12.3); a reload reattaching to its tool
  session instead of starting a new one (ADR-008 as E9.0 amends it).
- *Removed*: with 0.1.1 the flag and its modes (L1.3; kept on the branch `m8-level0`); otherwise
  what a slice names as removed.
- *Fixed*: the defects the slices name as such.
- *Specification*: none consumed unless a slice proposes a revision; `F-34.3-194`'s reference stays
  the administrator's (J row 12).
- *Known limits*: the statement's refusals, broader Level 0 among them; what restricted Level 0
  does not gain (G.3) and why — deferred references stack-only (D.2), no speculation inside
  transactions (C.9), borrowed storage out (B.2), each M9's lever —; the predictor's defaults as
  P2.2 sets them; the tag budget as A12.3 leaves it; the browser's edits ephemeral unless
  `--sources-dir`; the unsigned archive; `SECURITY.md`'s known limits.
- The toolchain line (`rustc --version`, ADR-021 G.3).

**Decided conservatively, where the brief left room (the departures):**

1. **No §4 attempt-modes paragraph existed** in `docs/understand/architecture.md` to gain the two modes: no
   paragraph mirrors ADR-015 §4. The brief's paragraph is written as section 3's new "Attempt modes"
   (ADR-015 §4 as amended by ADR-019 and ADR-022), beside the memory model's paragraph, which
   mirrors ADR-015 §1–2; section 7 points to it.
2. **Section 7 is about a page and a half** (110 lines), not one: B–E, H and I with each part's
   slice and status do not fit in fewer lines without dropping a guard or a barrier row's kind; F
   and G share its last paragraph.
3. **The stream table's second sentences are M8's instead of M7's**, as H1.1 wrote M7's beside the
   single sentences of the table before it; M7's stay in ADR-021 K. C and G gain a sentence saying
   M8 has no stream of theirs, since L.2 says so of G and L.7 hands C's files to other streams; F,
   which neither names, is unchanged.
4. **The `L` row gains a first sentence** (the stream's lasting ownership), M8.0's sentence becoming
   WS-L1's second, as the other rows have them.
5. **The other round-1 slices' command rows are left to them** (`level0_costs` and `--warm` are
   P2.1's, the runner's budget D8.1's, the census line B8.1's — their briefs assign them), and no
   placeholder sentence is written for them: a row naming what is not built would have to be undone
   if the slice changed its names.
6. **A CHANGELOG entry and a roadmap line**, which the brief does not list, are added as every
   round-1 slice adds them (the house rule that documentation is part of done).
7. **One glossary entry per term the Context lists**: observation inside "Resolution", the
   suppression inside "Predictor", the worker and the entry inside "Helper", the slot and the token
   in one entry, as the brief pairs them.
8. **Beyond section 7**, three statements of the architecture that M8 made inexact are corrected
   (H0's bits 6–7, the tag `110`, the sequential fold), and "Reference mode"'s first sentence says
   that `--reference` runs Level 0 off unless `--level0` is given.
9. **WS-E9.0, the Workers column and weak references**, which the administrator's decisions D42 to
   D44 added to round 1, to WS-E9.2 and to M8 after this slice began (main 366a70a, e21c516 and
   ccc8cf1, all merged here), are in the plan, the first two in the stream table's E row too: by L.4
   as amended, `docs/use/web-tools.md`'s protocol and process model and `SECURITY.md`'s paragraph on the
   session id are E9.0's to write, which the H row and the plan's rows say; weak references wait for
   ADR-023's slices (the paragraph after the table).

**A question for the administrator, raised and not decided:** whether 0.1.x keeps its support beside
0.2.x after the cut (`SECURITY.md`'s "Supported versions"); the default is the table's rule, the
current series only.

**Verification** (on 9e0b819, with main merged three times, 366a70a, e21c516 and ccc8cf1, the
administrator's decisions D42 to D44 in documents only): every line this slice added to a Markdown
file is at most 100 characters by Python's `len()` outside tables and fenced code, no continuation
line begins a block and no line begins with `>>` (a scratch check over the diff against 9e0b819),
and every row of the tables touched keeps its column count; every claim checked against this record
and against the code on 9e0b819 — `cli.rs`'s help texts and `parse_verify`, `test.rs`'s results file
(no flag recorded), `RuntimeDiagnostics`' comments, M8.0's notes for what is built —;
`scripts/check.sh` green on the tree with 366a70a merged (about 15 minutes beside the other slices'
builds), again with e21c516 merged, and on the final tree with ccc8cf1 merged.

**For WS-H2.2, the round-1 slices and the integrator:**

- *WS-H2.2*: the table above is the work list; write about a facility only after its slice's
  report; draft the CHANGELOG's section with the structure above, the date and the toolchain line
  left to round 3; rename the statement's heading with its two anchor links; raise the support
  question in the report if the administrator has not answered it.
- *The integrator*: remove the *in progress* marks at M8's close — section 7 and section 3's
  "Attempt modes" of the architecture, the glossary's Level 0 entries, the development guide's
  debugging note and its `test`, `serve` and `verify` rows, conformance's "Reference mode" —; at
  P2.1's merge, add its sentence to the architecture's baseline pointer (the table's row) if P2.1
  has not; the README's M8 row as listed above.
- *The round-1 slices*: the stream table names your files as L.2 and L.7 have them; a slice whose
  files differ (the runner's file, the census line's) corrects its own row's sentence in its merge.

## Implementation notes of slice D8.1 (WS-D8, round 1)

Slice WS-D8.1 (L.4; L.9's row D8.1; A.3, F.5, F.6, K.1–K.3, J rows 8 and 10) on main 9e0b819, the
merge of slice M8.0, with main 366a70a (the documents of D42) merged before its runs and main
3bb5648 (D43, D44 and slice H2.1's documents) before the last: the conformance side of round 1.
What landed, with the exact names:

- **The statement (A.3).** `docs/maintain/conformance.md`'s statement keeps its heading and its 0.1 text,
  as the brief asks until WS-H2.2 writes 0.2's, and gains A.3's sentences as what the flag runs
  ("What M8 builds behind the flag": restricted Level 0 behind the flag, built by WS-L1.1); its
  Level 0 row is A.3's — "off by default; one entry point, the session flag; no class, no
  application primitive" —, its test cell naming `StagedConformanceTest` and `statement.rs`.
  `R-21.1-01`'s text in `tools/spec_matrix.py`'s `SEEDED` and in the matrix became "Level 0 off by
  default, behind --level0: every execution without the session flag manytalk --level0 is one of
  the reference language — … —, the flag the one entry point of restricted Level 0 (no class, no
  application primitive); StagedConformance current levelZero answers #disabled without the flag
  and #restricted with it", the identifier keeping its meaning, its notes saying what changed and
  when. `StagedConformanceTest >> testLevelZeroHasNoEntryPoint` became
  `testLevelZeroIsOffByDefaultAndHasOneEntryPoint`: the seven globals absent; the diagnostics
  namespace's selectors naming Level 0 exactly its readers (`levelZero`, `levelZeroMode` and, once
  WS-L1.2 adds it, `withoutLevelZeroDo:`), each declaring a primitive of Level 0; `Processor`
  understanding neither `levelZero` nor `levelZeroMode`, `Transaction` not `speculate:`; no method
  of `Object`, `Behavior`, `Process`, `Processor class`, `BlockClosure`, `CompiledMethod`,
  `SystemDictionary`, `Transaction`, `Transaction class` or `RuntimeDiagnostics` declaring a
  primitive of Level 0 (a bounded set: K8's lesson for a soaked test); `RuntimeDiagnostics
  levelZero` fifteen fields, the mode first and the counts non-negative Integers, the record's mode
  the session's; and without the flag every count 0 (F.6's flag-off invariance, never asserted
  under the flag). `testTheImageCarriesTheStatement` reads the mode and asserts the record's
  `levelZero` equal to it, `printOn:` saying "restricted Level 0 (--level0)" or "Level 0 disabled"
  and never the other. `crates/manytalk/tests/statement.rs` keeps M8.0's legs and gains
  `level0_primitives_are_diagnostics`: the primitives of the binary's three tables whose names
  begin with `level0` are exactly `level0Mode`, `level0Stats` and `level0WithoutDo`, each
  `Diagnostics`. `StagedConformance`'s class comment and `Conformance-Statement`'s package comment
  follow; ADR-021's amendment note records the change.
- **The stage-7 plan (K.1, K.2).** `conformance/stage7-plan.toml` plans both rows, each
  `interleaving` with an `sunit` leg, `level0 = true`, `deterministic = true`, streams `["WS-L",
  "WS-D8"]`, `blocked_by` naming `WS-L1.1`, `WS-L1.2` and `WS-D8.2` with what each builds for the
  row: F-34.3-191 (`level0-hashes`; orders `hashSurvivesAcceptance`, `droppedHashIsGone`,
  `codeChangeDropsAtAcceptance`; checkpoints `level0Completed`, `level0Accepted`,
  `level0Dropped`, `level0Rewound`) and F-34.3-192 (`level0-barriers`; orders
  `revocationDuringAttempt`, `grantAfterInFlightAttempt`; checkpoints `level0Resolving`,
  `level0Completed`, `level0Accepted`, `level0Dropped`, `level0Rewound`, `leaseReturned`,
  `scopeForkBeforeAcceptance`), with F.5's sketches and K.2's stances in their `ambiguity` fields.
  `STAGES[7]` gains the checkpoint `scopeForkBeforeAcceptance` (departure 2). `conformance_sync.py
  --sync` linked the seven row tests: both rows `planned`, 288 of 307 rows linked.
- **`Conformance-LevelZero` (K.2, K.3).** Ten classes: the harness `Level0Case`, the fixture
  `Level0Fixture` (an identity class with one field, `datum`; its pure class-side methods
  `sumTo:`, `hashedStructuresOf:`, `hashedStructuresOf:readingDatumOf:noting:`, `versionedAnswer`,
  `firstOf:`, `digitsOf:`, `sumIsEven:`, `sumTo:thenDatumOf:`, its instance-side `sumTo:`,
  `storeSumOf:` and the actor turn `sum:`), the value class `Level0Workload` (`seed:`, `run`,
  `digest`, `sizes`; two kernels for WS-D8.2 to replace by F.3's) and seven test classes with 43
  tests, every one a skeleton (below). The package comment and every class comment name each leg
  with its row and §.
- **The runner (J row 8; `crates/manytalk/src/test.rs`, `session.rs`).** A soak's line ends with
  the seeds run and the test's wall time over them, `… ok [1000 seeds, 12.345 s]` (`result_line`),
  and every results entry carries `duration_ms`. `RuntimeOptions.test_budget` (default
  `DEFAULT_TEST_BUDGET`, 20) and `RuntimeOptions::test_budget_limit()`, `K` times the per-test limit
  (`effective_timeout`) in a soak, `None` with `K` = 0, without `--seeds` or without a limit;
  `run_seeds` stops a test's seeds once a seed has run and the budget is spent, and `spend_budget`
  makes the test an error, "the test's budget is spent: its N seed(s) took T s, past K times the
  per-test limit of L s (--test-budget K); the remaining seeds were not run". After every seed,
  `leftover_turns` reads the ledger's actor records (`Ledger::actor_ids`, `with_actor`,
  `ActorRecord::active` and `spawner`): an active turn whose pid exceeds the test's, after the
  `Transcript`'s drain and the idle actors' closing, outlived its test; `leftover_report` prints
  `leftover turns: N actor turn(s) outlived the seed of their test, S of them of actors the test
  spawned, after M test(s) — a report, not a failure (ADR-022 J row 8):` and a line per test with
  its seeds (ten named, the rest counted) and its actors (an image service's marked "an actor the
  test did not spawn"), and the entry carries `leftover_turns`; nothing fails.
  `scripts/stage6-gate.sh` and `scripts/release-gate.sh` repeat the report's line in their
  summaries. **`cli.rs`'s change, a commit of its own** (L.7): `parse_test` parses
  `--test-budget <k>` into the field `test_budget` of `RuntimeOptions` (an option of `test` alone),
  `TEST_USAGE` names it and the soak line, and `the_test_budget_is_a_test_option` checks it;
  `tests/test_cmd.rs`'s `a_soaks_budget_stops_a_tests_remaining_seeds` runs the budget end to end
  in the same commit.
- **The machine line (J row 10; D39).** `RESULTS.md`'s last baseline section, P1.4's, gains a
  paragraph beginning **Machine:** that names `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu`
  `12` and `hw.perflevel1.physicalcpu` `4`, the release machine as the benches read it from
  `sysctl` (read on that machine on 2026-10-29: P1.4's conditions name the chip and its cores, not
  the model identifier). `tools/baseline_check.py`: contract item 5; `Machine` (`model`,
  `performance`, `efficiency`; `parse` for `MODEL:P:E`), `MACHINE_KEYS`, `section_machine`,
  `sysctl`, `this_machine`, `check_machine` (answering whether the checks bind here),
  `parse_bench(…, binding)` reporting, elsewhere,
  `bench data …: 4.50× — data on this machine, not the release machine (D39)`, `Report.binding`,
  `check(…, read_machine=)` and `--this-machine MODEL:P:E`; the closing line on another machine,
  "… every recorded check holds; not the release machine (D39): a rerun's numbers are data, not
  the gate's verdict". `scripts/release-gate.sh`'s summary repeats the machine line and the data.

**The skeletons** (K.2; ADR-020 S's practice): every test written with its assertions, its first
statement a skip on one line naming the slices it waits for, `needs WS-L1.1 (ADR-022 L)` (32 tests),
`needs WS-L1.1, WS-L1.2 (ADR-022 L)` (8: the legs that hold a helper's checkpoint, the thrash
workload's predictor, the attempts listing, `withoutLevelZeroDo:`) or `needs WS-L1.1, WS-L1.2,
WS-D8.2 (ADR-022 L)` (3: the workloads). By class and leg:

- `LevelZeroHashTest` (F-34.3-191): `testTheHashObservedInsideAnAttemptIsTheHashAfterAcceptance`
  (a; L1.1), `testTheHashSurvivesACollectionWhileTheAttemptIsHeld` (b, `hashSurvivesAcceptance`;
  L1.1, L1.2), `testADroppedAttemptsKeysAreGoneAndTheReexecutionsStand` (c, `droppedHashIsGone`;
  L1.1), `testACodeChangeDropsTheResultAtAcceptance` (d, `codeChangeDropsAtAcceptance`; L1.1,
  L1.2).
- `LevelZeroRevocationTest` (F-34.3-192):
  `testARevocationDropsTheInFlightAttemptBeforeTheLeaseReturns` (a, `revocationDuringAttempt`;
  L1.1, L1.2), `testASendWithALentOperandIsNeverAccepted` (b; L1.1),
  `testAGrantResolvesTheOwnersInFlightAttemptFirst` (c, `grantAfterInFlightAttempt`; L1.1, L1.2).
- `Level0OperandTest` (§25.2, 13; L1.1): a receiver, an argument, a primitive operand, `==`,
  `identityHash`, a store, an outer-temporary store, a block capture, a return, a non-local return,
  `thisContext`, `printOn:`, a conditional jump.
- `Level0BarrierTest` (E.1's 15 rows; L1.1, row 13 L1.2 too): spawning (before `#childAccepted`),
  a future's observation, process control, synchronisation (before the body's note), an authority
  operation, transaction entry (before `#atomicEntered`), an irrevocable effect, reflective
  modification, a signal, a managed store (before `#sharedWriteBeforeAcceptance`), a block's
  capture, diagnostics, cancellation delivery (the drop and the rewind), a turn's end (before
  `#actorTurnEnded`), ID reservation.
- `Level0ProgressTest` (§26): `testAThrashingWorkloadCompletesWithItsMethodSuppressed` (L1.1,
  L1.2), `testObservingAtOnceNeverWaitsForAnEntryNobodyRuns` (L1.1),
  `testOneWorkerAnswersTheOraclesDigest` (L1.1, L1.2, D8.2).
- `Level0WorkloadTest` (F.2, the `differential` form; L1.1, L1.2, D8.2):
  `testEverySeedsDigestUnderTheFlagIsTheOraclesDigest`,
  `testBothReceiverShapesAnswerTheOraclesDigest`.
- `Level0DiagnosticsTest` (N.1, N.3): `testTheRecordCountsAnAcceptedAttempt` (L1.1),
  `testAHeldAttemptIsListedByAttempts` (L1.1, L1.2),
  `testWithoutLevelZeroDoTurnsCandidacyOffForItsExtent` (L1.1, L1.2).

**Departures from the brief, F.5 and K**, each decided conservatively:

1. *The skip lines name the slices each test waits for*, not `needs WS-L1.1 (ADR-022 L)` alone: a
   leg that holds a helper's checkpoint waits for L1.2's deterministic holds (L.5), the workloads
   for D8.2 (ADR-020 S's practice: a test names the slices of the table it waits for).
   `test_stage_plan.py` pins the forms.
2. *F-34.3-192's grant leg binds `#scopeForkBeforeAcceptance`*, not F.5's `#leaseGranted`, which
   only a sequential-lending grant's invocation passes (ADR-018 I): a fork under an exclusive borrow
   is granted at its acceptance, before which the forking owner arrives at
   `#scopeForkBeforeAcceptance`. `STAGES[7]` gains the name (15 checkpoints).
3. *F-34.3-192's "the owner cancels the scope" is a sibling's failure*, which cancels the unfinished
   children (§10.5): a `TaskScope` exposes no cancel (§10.9 as built).
4. *F-34.3-192's leg (b) asserts "never accepted"*, not F.5's "never a candidate": C.1 as the review
   revised it admits an argument of any kind, the guard catching the read; no acceptance and the
   datum read inline hold under both readings.
5. *F-34.3-191's "accepted in at least one seed" is asserted in every seed*: each test forgets the
   predictor first (`Level0Case >> forgetPredictions` moves the code epoch, with which H.2 resets
   the predictor's records).
6. *F-34.3-191's scripted legs issue their sends in the test process*, not in a task: a task's
   result must be a value or a read-only Array, and the legs' structures are identity objects; a
   watcher task forces the collection (b) and installs the new code (d) while the attempt is held,
   as F.5 (b) describes.
7. *The budget*: none without a per-test limit (a reference soak without `--timeout` keeps no
   limit); a seed that has begun ends, and a test whose last seed ends past the budget is not
   stopped; the spent budget makes the test an `error`, as a timeout is.
8. *The leftover-turn report counts the turns after every seed*, passing or not, and tells the
   turns of actors the test spawned from an image service's, which K8 noted would need a rule of
   its own.
9. *The machine*: a baseline section without its `**Machine:**` paragraph fails; a machine whose
   keys cannot be read counts as another machine; the recorded checks bind everywhere, being the
   release machine's numbers, and only a rerun's are data elsewhere.
10. *`scripts/check.sh` gains no line*: K.5's `manytalk test --level0 --filter
    Conformance-LevelZero` under both executors would run 43 skips today, and `check.sh` builds no
    image; the slice that un-skips the first test adds it, with a fresh image of its own.
11. *Without the flag every test of the package skips* (`requireLevelZero`), as a test the plan
    flags `level0` may in the oracle's run (K.4), so the package rides in the stage-6 soak's
    `Conformance-` selection harmlessly.
12. *The stage-6 gate's soak runs under `--test-budget 100`* (1000 s a test), not the default 20
    (200 s): the default would fail the 1000-seed soak, the release gate's step 1, on the two
    tests of `PackageManagerTest` whose walks over every linked class WS-K8 recorded as passing in
    about five minutes each. Run with the soak's class-defining tests (`ValueEvolutionTest`,
    `ValueEqualityTest`, `ConformanceSchemasTest`, `ExportProjectionTest`,
    `Example07ValueVersions`) over parallel seeds 1..1000 on 4 workers, both spent the default —
    `testAMethodChangeNamingNoBoundClassIsRefusedBeforeEffect` at seed 617 (0.32 s a seed),
    `testTheClassesOfAPackageAreItsBoundClasses` at seed 731 (0.27 s), some 320 and 270 s
    projected for the 1000 —, every other test of the run under 52 s. The default stays the
    brief's policy, 20, for every other soak; whether the walks should read a smaller population
    (WS-K8's lesson, which K8 declined for them) or the gate keep the larger budget is the
    integrator's and WS-C's, and the gate's comment says why it carries 100.
13. *The development guide's rows are written here*, though the brief names
    `docs/maintain/development.md` H2.1's: H2.1's departure 5 left the slices' command rows to them and its
    note asks a round-1 slice to correct its own row's sentence, so at the merge with main 3bb5648
    the `test` row gains `--test-budget K`, the soak line, `duration_ms` and the leftover-turn
    report, the `baseline_check.py` row the machine line and `--this-machine`, the stage-6 gate's
    row its soak's budget, and the stream table's D row names the runner's files (`test.rs`,
    `RuntimeOptions.test_budget` in `session.rs`).

**For WS-L1.1, WS-L1.2 and WS-D8.2** (what the skeletons assume, each a place to adjust a test
rather than the mechanism if the mechanism is built otherwise):

- A shell arrives at its checkpoints under its owner's name (C.2: its pid is the owner's), so a
  script binds `#level0Started` and `#level0Completed` with `checkpoint:for:occurrence:` by the
  issuing process's role; an issuing process names itself just before its candidate send, its
  operands computed first, and `Level0Case class >> begin:` makes both notes' names before the
  region it opens (answering the end note for `end:`), so that no send of the harness — a
  concatenation — can be an attempt inside a region `passesOf:` reads.
- The checkpoint trace records names, not processes: the skeletons read N.2's names from it only
  between role-named notes of an issuing process the test process waits for (`passesOf:`), or bind
  them in scripts; `Checkpoint await: #level0Completed` (legs (b) and (d) of F-34.3-191, the
  attempts listing) takes the first completion since the install, which the test's own process
  does not make before it.
- `RuntimeDiagnostics processes` marks a process waiting on its attempt with `waitKind #level0`
  (N.1); `RuntimeDiagnostics attempts` lists a Level 0 attempt as a record holding `#level0` and
  the method's selector; `withoutLevelZeroDo:` refuses a block with an argument with
  `InvalidArgument`; `levelZero`'s fields are N.1's order (`Level0Case class >> fields`).
- An actor's turn runs under its actor's name (`Level0BarrierTest`'s row 14 binds `barrier14`).
- The fixture's pure methods have a loop or several sends (H.2's cost hint); the one-send helpers
  of the operand tests (`sumReturnedBy:`, `sumByNonLocalReturn:`) rely on the predictor not
  admitting them, so that the frame a test exercises is the one that issued the attempt.
- `statement.rs`'s `the_image_carries_the_statement_the_binary_prints` asserts every count 0 under
  the flag "before WS-L1.1" (M8.0's leg, kept): L1.1 relaxes it when its counters count.
- The runner's report already names the `SystemChangeNotifier`'s turn, an image service's, after
  some of the tests that install or remove methods (the service's publication still running when
  the test ends): six to eight tests in the reference runs of the suite and two to five in the
  parallel ones, and `StagedConformanceTest >> testAnUnknownPrimitiveFallsIntoItsBody` after 36
  and 54 of 100 parallel seeds in two runs; the turns of actors a test spawned: none in the suite.
  The set varies from run to run with the same seed, with the flag and without it, so a difference
  between two reports is no difference of interleaving: the interleaving packages' results
  entries, their seeds and orders, are the check that the flag-off path is main's (F.6).
- The stage-7 gate's soak (WS-D8.2's) will meet `PackageManagerTest`'s two walks too if its
  selection is the stage-6 soak's: departure 12's budget applies to it as well.

**Verification** (the slice's release, fault-injection and debug binaries on its tree at main
366a70a, beside main 9e0b819's binary and image — 366a70a changed documents only —; the machine
other slices' runs and a measuring hold kept busy, so no time here is a measurement).
`scripts/check.sh` green. The suite under each executor, with and without `--level0` (the
parallel runs under `--timeout 120`): 1649 tests, 1562 passed and 87 skipped, every test of main's
run keeping its status but `StagedConformanceTest`'s two flag legs, which failed on main under the
flag (`Expected #disabled but was #restricted`) and pass, and the 43 new tests skipped; the
fault-injection build 1606 passed and 43 skipped under each executor. The stage-6 gate's
interleaving packages (152 tests) over seeds 1..100, reference and parallel: every entry of the
results file — status, seeds, failed seeds, orders — main's, and the reference run's the same
under `--level0`. `Conformance-Statement` and `Conformance-LevelZero` in the debug build under
`MANYTALK_GC_STRESS=7` and over parallel seeds 1..100 in release, each with and without the flag:
10 passed, 43 skipped. `cargo test -p manytalk` (`statement.rs`, `test_cmd.rs`, the runner's and
the session's unit tests, `cli.rs`'s), the tools' 260 tests, `docs_check.py`,
`spec_matrix.py --check` and `stage_plan.py --check` for stages 2 to 7. 52 doits over the
fixture, the harness and the bodies that need no mechanism answered what the tests expect. The
budget: departure 12's soak and `test_cmd.rs`'s end-to-end test. The machine: `baseline_check.py`
on the tree reads `Mac16,6` with 12 and 4 cores, so the checks bind here; its one failure, item
2's re-measure (code changed since `9b2c121`, M8.0's and this slice's), is main's too since M8.0
(WS-P2.1 measures the M8.0 base); its tests run the other machine's fixture, which passes with the
note.

**The final verification** (the tree merged with main 3bb5648, documents only since 366a70a, with
the harness's last change: `Level0Case class >> begin:` making its notes' names before the region,
F-34.3-192 (a)'s borrower computing its operand before it names itself). `scripts/check.sh` green.
The suite under each executor, with and without `--level0`: 1649 tests, 1562 passed and 87
skipped, test by test main's statuses but the two flag legs (and
`CorpusParseTest >> testParsesClassGroup16`, which timed out under load in main's parallel run and
passes); the fault-injection build 1606 passed and 43 skipped under each executor; the interleaving
packages' entries main's under both executors, and the reference run's under `--level0`; the two
packages over parallel seeds 1..100 with and without the flag, and under `MANYTALK_GC_STRESS=7` in
the debug build under both executors with and without it: 10 passed, 43 skipped;
`baseline_check.py` as above.
## Implementation notes of slice E9.0 (WS-E9, round 1)

Slice WS-E9.0 (2026-10-29) builds the administrator's decision D42 — durable tool sessions in the
browser (L.4 as amended, L.9's row) — in `corpus/Web-Server`, `corpus/Web-Tools`, `web/`,
`tools/browser_check.py` with `tools/tests/test_browser_check.py`, `crates/manytalk/tests/serve.rs`
and the documents. It touches no runtime crate, no file of the other round-1 slices and no option
of `serve`. ADR-008's "Implementation notes (M8, durable tool sessions, WS-E9.0)" record the design
in the protocol's terms; this is the slice's account.

- **The session id** is a `SessionToken` the connection task generates for every upgrade and the
  listener records when the task's connection becomes a new session: 16 bytes of operating-system
  entropy, compared in constant time over every live session (`HttpServer >> sessionPresenting:`),
  never printed, logged or shown, checked only after the server token. The page keeps it in the
  tab's `sessionStorage` (`manytalk.session`) and presents it as the upgrade's `session` query
  parameter; the first frame of every connection, `session.attached`, carries it. A known id
  reattaches, a missing, unknown or retired one starts a new session.
- **The split's line** is `ToolSession class >> evaluatorOperations`: `eval.evaluate`,
  `inspect.object`, `inspect.fields`, `inspect.id`, `inspect.release`, `inspect.elements`,
  `diag.owner` and `lifecycle.regions` run in the session's **evaluator actor** (`session <n>
  evaluations`, a `ToolEvaluator`), forwarded as the request's text, one actor request each, and
  answered as JSON text; everything else — `code.*`, `diag.*` but `diag.owner`, `lifecycle.self`,
  `transcript.*`, `session.ping`, `server.*`, the reattach and the takeover — runs in the session's
  **front process** (`session <n>`, the connection task that started the session), which keeps
  answering while an evaluation runs.
- **The cancel's design.** Each evaluation is a turn of the evaluator actor, and an evaluator's
  turn records its pid in the third cell of the session's control cell for the evaluation's extent.
  `server.cancelEvaluation { pid }` cancels the session's own evaluation through the actor request
  the front process made (its `Task`, owner-bound to the front process, ADR-011 C.5), and another
  session's through the listener actor (`HttpServer >> cancelEvaluation:`), which finds the session
  by the cell and hands it a `SessionRequest` `#cancelEvaluation`, so that the session cancels its
  own request: the authority stays where WS-E8.4 put it, and no session holds another's capability.
  The turn alone ends (ADR-017 D.2): the evaluator actor and its domain — the inspector's other
  objects, the kept regions — and the session go on; the evaluation's reply is the new error tag
  `evaluationCancelled`. `server.evaluations` lists the evaluators' active turns for the Processes
  view's **Cancel…** (from `RuntimeDiagnostics actors`, an evaluator named after its session).
- **The grace period** is `ToolSession class >> detachedGraceMillis`, 60 000 ms. A detached session
  waits for a reattach for that long and for as long as an evaluation of it runs, then for the grace
  period again; an evaluation answered while detached is pushed as `eval.completed` on the
  reattach. Then the session retires: it asks the listener to forget its id
  (`HttpServer >> retireSession:`), closes a connection handed over meanwhile and its evaluator, and
  ends.
- **The takeover.** The listener hands a session every connection presenting its id; a session that
  has a connection pushes `session.takenOver` on it, closes it and adopts the newer one. The older
  page enters the state `takenOver`, does not reconnect by itself, and offers **Take it back** and
  **New session**.
- **The operations' names**: the pushes `session.attached { session, number, resumed, evaluating,
  evaluator, graceMillis }`, `session.takenOver { number }` and `eval.completed { result | error,
  purpose }`; the requests `server.evaluations` and `server.cancelEvaluation { pid }`; the error tag
  `evaluationCancelled`; `eval.evaluate`'s optional `purpose`. In the image: `SessionRequest` (the
  listener's requests to a session, a value), `ToolEvaluator`, `EvaluatorRequest`,
  `ServerConnection >> beSession:number:queue:`, `presents:`, `retireSession`, `hand:`,
  `evaluationPid`, `HttpServer >> attach:handle:queue:token:`, `retireSession:`,
  `cancelEvaluation:`, `ToolSession >> serveAs:token:queue:control:` and `serveSlice`, and
  `HttpRequestHandler >> presentedSession`.
- **The page** keeps the workspace's text and selection (`manytalk.workspace`), the browser's
  selection (`manytalk.browser`) and the inspector's handle with its trail (`manytalk.inspector`) in
  `sessionStorage`; during an evaluation the workspace and the inspector do not react and show the
  busy cursor.

**Departures.** (1) D42 suggested each evaluation as a structured child of the evaluating process;
the evaluator is an **actor** instead, its turns the evaluations: a structured child's regions are
its own (`OwnedRegion create` in a child belongs to the child, a `SharedRegion` it creates is
managed by it) and retire with it, so the kept regions of the Regions view and a shared region's
management would end with each evaluation, while a turn's regions and allocations are its actor's
(ADR-017 A.3) and a cancelled turn ends alone. A consequence the tools show: an evaluated object's
owner is the evaluator actor (`diag.owner` `actor`, where it was `process`), and a scope an
evaluation opens is owned by the evaluator's turn; `browser_check.py --inspect` and `--regions` and
`serve.rs` follow. (2) A session's front process is named `session <n>`, no longer `connection
<handle>` (which names a connection task only until its session takes the socket over): the name
stays across reloads, as the pid does. (3) `lifecycle.regions` reads the kept regions, the
evaluator's, so it waits for a running evaluation; the Regions view then asks `diag.grants` alone
and keeps its lifecycle part. (4) The page runs one evaluation at a time per session, as the
workspace is busy anyway; the protocol queues a second in the evaluator's mailbox. (5) A reattach
waits for the listener's slice in progress (at most 250 ms): the reload leg measured about a second
from the reload to the reattached page. (6) The inspector reopens the object it showed after a
reload — beyond D42's point 5, since the objects now survive one. (7) `server.evaluations` finds the
evaluators by their names; for a moment it may list an inspector request's turn, whose cancel
answers `notFound`. (8) The brief's "add your legs to `tools/browser_legs.py`'s list": the flags
are in `browser_check.py`'s `main`, which `browser_legs.py --offered` reads; the release gate's own
list (`scripts/release-gate.sh`, step 4) is D8.2's to extend with `--reload`, `--busy`,
`--cancel-evaluation` and `--takeover`. (9) `web/embed.py` cuts a file of more than 8192 bytes
into literals of at most 8192 bytes, which `WebAssets class >> join:` puts back together (the
served bytes unchanged; `web/EMBED.md`): with the slice's assets in one literal each,
`CorpusParseTest >> testParsesClassGroup16` (WS-B8's) passed the parallel executor's 10 s per test,
10.25 s where main's took 9.1 s. The in-image parser's time is quadratic in the length of a literal
that holds a non-ASCII character — `Parser >> unquote:` copies and enumerates the token's text by
character, and a non-ASCII `String` indexes its characters in linear time —, so `WebAssets` alone
parsed in 9.8 s (8.7 s on main); cut, it parses in about 2 s and the group in 2.3 s. Unquoting the
scanner's bytes would make that parse linear for every literal, a matter for WS-B.

**For WS-E9.2.** The rows it builds on: every tab's session is a front process `session <n>` (a
`Task`, the connection table's record, its pid stable across reloads) and an evaluator actor
`session <n> evaluations`, whose turns appear in `diag.processes` only while they run, each a fresh
pid — the same pattern as the listener's `web server` turns, so one actor row with its current
turn's pid, on `lifecycle.actors`, would serve both; `server.evaluations` already answers the
evaluators' current turns. `server.cancelConnection` of another session's front process ends that
session — its evaluator closed with it — and the `--cancel` leg for another connection's task
should name a `session <n>` row; `browser_check.py`'s `processes_view` answers each row's
`evaluation` (`own`, `other`) and its control (`ownEvaluation`, `evaluation`, `connection`).

## Implementation notes of slice B8.1 (WS-B8, round 1, 2026-10-29)

Slice WS-B8.1 (J row 3; B.4; L.4 and L.9's row B8.1; D39 question 3) on main 9e0b819, merged with
main ccc8cf1 (the administrator's decisions D42 to D44) and 6bc9e11 (slice WS-H2.1's documents and
D45), documents only, and with 698a839 (slices WS-D8.1 and WS-E9.0: the runner, the statement, the
sessions and the web tools, no code on a plan's path) before its final verification: the literal
`under:` plan built once, in both compilers, and `inspect`'s census line. Nothing of it
speculates; bytecode 2, image format 1 and runtime layout 9 are unchanged (M.2): no opcode, no
verifier change, no image-format change.

**What is recognised, the standard form beside it.** The standard form builds its plan when it
runs, `[ total ] futureUnder: (CapturePlan snapshotting: #(total))` — ADR-013's constructor, which
J row 3's `CapturePlan names:` means (departure 1). Its shortcut is ADR-013 §2's snapshot shorthand,
a literal array of Symbols as the plan argument of an `under:` form: the last keyword `under:` after
another, or the one keyword `<operation>Under:` — the selector shape `manytalk lint` reads
(`mt_compiler::plans::under_index`), a private selector no operation. Such an argument compiles to a
capture-plan literal, its names merged in first-occurrence order as `CapturePlan` merges them, and
equal plans of one literal frame share a slot as every equal literal does; sends, cascades and
super sends alike. Unchanged, and evaluated when they run: a literal array in any other position,
one with an element that is not a Symbol (`[ 1 ] futureUnder: #(1 2)` still fails in the façade's
`asCapturePlan` with `InvalidArgument`), an Array held in a variable, a composition (`#(a)
asCapturePlan , other`) and the standard form itself — folding its send would hide a later code
modification of `CapturePlan` or of its binding from the methods compiled before it (§28.3), so
neither compiler folds a send (the brief's "if you can tell it at compile time": not without that
cost; departure 2).

**The literal's representation in both compilers.** In `mt-bytecode` the new variant
`Literal::CapturePlan(Vec<String>)` holds the plan's distinct names; `pushLiteral` pushes it, which
the verifier admits as it admits every plain literal (neither a block nor a binding), its code
untouched; the disassembler prints it as the value's `printOn:` does, `CapturePlan(#total #count)`,
`CapturePlan()` for the empty plan.
`mt-compiler`'s `Compiler::argument` pushes the plan argument as that literal (`plan_literal`). In
`Kernel-Compiler`, the `MethodModel`'s literal frame holds the `CapturePlan` value itself, which
`CodeGenerator >> planLiteralOf:selector:index:` builds with `CapturePlan snapshotting:` when the
method is compiled (`planIndexOf:` mirrors `under_index`, `keyOfPlan:` the Debug-keyed sharing of a
slot, `argument:of:at:` `Compiler::argument`); `MethodModel class >> printLiteral:on:` prints it as
the Rust disassembler does. `mt-boot`'s `CodeLowerer` builds the literal into the completed
`CapturePlan` value the standard form answers: the read-only Array of the name Symbols as
`snapshotting`, one empty read-only Array for `borrowing` and `allocating` — and for `snapshotting`
when there is no name: a plan's empty facets share one Array, as every empty facet of a plan the
corpus builds holds `CapturePlan noEntries`' one —, the `snapshotKey` String of the names in
ascending byte order (`CapturePlan class >> keyOf:`), `requestKey` `nil`, completed by the
completer (`mt_values`, the descriptor's equality key), so its hash is the hash of the plan built at
run time; its slots come from the class's fields (`CAPTURE_PLAN_SLOTS`; `CodeClasses.capture_plan`,
read from the plan at the boot and from the image at run time; a layout with another field is
refused, `LowerError::UnexpectedSlot`). The boot, the live doits (`run --eval`), `compilerCompile`
and `compiledMethodAssemble` share the lowering; the assembly converts a model's plan back to
`Literal::CapturePlan` (`compiled_code::plan_literal`, a plan with requests refused), and so does
`methodDisassemble` for an installed one. A plan literal is one value per site, the same object at
every evaluation: equal (`=`) to the standard form's plan, hashing and printing alike, a constant
(`#admissible` for repeated sharing); not `==` to a plan the standard form builds at run time, whose
snapshot Array is the call site's own literal Array, as two plans built at two sites are not `==`
either (§1.2's representation identity counts an identity object by identity). *Since ADR-042* the
snapshot array is a `LiteralArray`, a value, so such plans are `==` too.

**The façades.** `CapturePlan >> asCapturePlan` already answered itself, so the façades took a
prebuilt plan as it was; what they still paid on it was the test for requests, `hasRequests`
sending `notEmpty` to both facets, 1.0 µs an establishment (the probe in the numbers below). A
plan's `requestKey` is `nil` exactly when it holds no request (`requestKeyOf:`), so `hasRequests`
reads that field, `asIndependentPlan` tests it inline, and `asStructuredPlanFor:` answers a plan of
snapshot names after the operation's check (now three inlined `==` tests instead of `includes:`): no
check below it can refuse a plan without requests. Composition with `,` is unchanged.

**The fixpoint and the golden tests.** `Recompiler >> literal:equals:` compares a model's
`CapturePlan` with the image's field by field through `instVarAt:` (`plan:equals:`): the snapshot
Array read-only with the same names in the same order, the request facets empty and read-only, the
key String by `=` and its format kind, the request key `nil`. `manytalk verify corpus <image>
--fixpoint --parallel` over the whole corpus: 6338 methods, 7126 blocks, 0 differences (25 s on 15
workers), the corpus's 44 plan literals (`manytalk build`'s `44 capture plans`) among them; on the
tree merged with main 698a839, 6573 methods, 7286 blocks, 0 differences, the same 44 plans. The
golden tests of both compilers gain two cases, `ADR-022 J row 3 literal plans of under: forms`
(shortcut) and its standard form, the in-image copy regenerated by `to_smalltalk.py` (their
harness's globals gain `CapturePlan`, `Generator` and `Task`); `CodeGeneratorFixture` gains
`plans:with:` (the golden case, its empty plan on a block in a variable, since `manytalk lint`
reports an empty literal plan on a block literal) and `pairPlan`. New tests: `semantics.rs`'s
`literal_plans_are_capture_plan_literals` and its port `CodeGeneratorTest >>
testLiteralPlansAreCapturePlanLiterals`, `RecompilerTest >> testPlantedPlanLiteralsAreReported`
(the same names in another order reported as `literal 3: image CapturePlan(#total #count),
recompiled CapturePlan(#count #total)`), `CapturePlanTest >> testALiteralPlanIsBuiltOnce`;
extended: `MethodCompilerTest >> testAssembledMethodsEqualTheInstalledOnes` (the two fixtures
through `compiledMethodAssemble` and `compilerCompile`), `crates/manytalk/tests/compile.rs` (three
methods with plan literals: the live lowering's values, their completion and hashes equal the
boot's), `crates/mt-boot/tests/corpus.rs` (every plan literal of the corpus as a value with those
fields; the census against the compiler's models) and the unit tests of `mt-bytecode`'s `Literal`
display.

**The census line (B.4).** `ImageView::speculable_census` runs `mt_bytecode::summary::candidacy`
over every method of every class and metaclass of the class table, read back from the heap — the
bytecodes, the primitive's name and effect, the `CompiledBlock` literals with theirs —, and
`manytalk inspect` prints `speculable methods: 5410 of 6338 (by their bytecode, ADR-022 B.3)` on
the slice's image, after the primitives' line, and 5607 of 6573 on the tree merged with main
698a839: 85 % of the methods show no managed store, no `thisContext` and no primitive B.3 excludes
(a primitive's category as `manytalk build` resolves it from the registry; `corpus.rs`'s plan,
built without the registry's categories, counts 5267 of the slice's 6338, every primitive declared
without `effect:` unclassified there). The line is `cli.rs`'s, a commit of its
own (450f222) as the integrator's file asks; `ImageReport` carries the two counts
(`speculable_methods`, `census_methods`), and `corpus.rs` holds the census over the image equal to
the census over the compiler's models. *The review of `summary.rs`* (L.7: L's, reviewed by B8):
`candidacy` implements B.3's bits as written — the receiver-variable stores clearing both
`NO_MANAGED_STORE` and `NO_RECEIVER_READ`, the outer-temporary and binding stores the first, a read
of a receiver variable the second, `pushThisContext` anywhere in the method or its blocks
`NO_THIS_CONTEXT`, `objectId` and every category but the three refused by `PRIMITIVE_OK`, the
temporary stores and `sendSpecial` ignored, code that does not decode `NONE` —; no finding. A
capture-plan literal changes no bit: it is pushed by `pushLiteral` and is a completed value, which
B.2 lets an attempt read.

**Verification** (the slice's release binaries and image on its tree merged with main 6bc9e11,
whose code is the slice's commit b17d17f; `git diff` against the measured tree touches documents
only): `scripts/check.sh` green — the debug fixpoint over Kernel-Objects, `temporaries.rs`
(converting the corpus changes nothing, the classic form compiles to the same code) and `manytalk
lint corpus` (no finding) among its gates. The SUnit suite under each executor: 1609 tests, 1565
passing and 44 skipped — 9e0b819's 1606, 1562 and 44 and the three new tests —; the
fault-injection build passes all 1609 under each executor. `Conformance-Structured`,
`Conformance-Closures` and `Examples-ProgrammingModel` over parallel seeds 1..100: 87 tests, 86
passing, 1 skipped (an exhaustion test without the feature); under `MANYTALK_GC_STRESS=17` with
the debug binary, with `CapturePlanTest`, under each executor: 97 tests, 96 passing, 1 skipped;
`compile.rs`'s round trip under `MANYTALK_GC_STRESS=1` (the live lowering collected at every
allocation). The interleaving packages (the stage-6 gate's selection) over seeds 1..100 under each
executor: 152 of 152, as on the base. `manytalk inspect`: runtime layout version 9, 547 classes,
6338 methods (the base's 6325 and the 13 added), 550 globals, 251 primitives used, 9097 Symbols
(9081), 37 901 completed byte values, 35 582 of the ASCII kind (37 744 and 35 433: the new
methods' sources and the plans' key Strings), 2006 literal Arrays and 44 capture plans (2022 and
none), and the census line; `manytalk verify` green; `manytalk --version` unchanged, `manytalk
0.1.0 (image format 1, bytecode 2, runtime layout 9)`.

Everything again on the tree merged with main 698a839 (84f7c2c; its release, debug and
fault-injection binaries and a fresh image; the merge brings no code on a plan's path, so nothing
was measured again): `scripts/check.sh` green (`manytalk lint corpus`: 6573 methods, no finding).
The suite under each executor: 1662 tests, 1575 passing and 87 skipped (D8.1's 43 Level 0
skeletons among the skipped), the three new tests passing; the fault-injection build 1619 passing
and 43 skipped under each executor. The three packages over parallel seeds 1..100: 87 tests, 86
passing, 1 skipped; under `MANYTALK_GC_STRESS=17` with `CapturePlanTest`, under each executor: 97,
96 and 1; `compile.rs`'s round trip under `MANYTALK_GC_STRESS=1`; the interleaving packages over
seeds 1..100 under each executor: 152 of 152. The fixpoint over the whole corpus: 6573 methods,
7286 blocks, 0 differences. `manytalk inspect`: runtime layout version 9, 560 classes, 6573 methods,
563 globals, 251 primitives used, 9415 Symbols, 39 185 completed byte values, 36 716 of the ASCII
kind, 2020 literal Arrays, 44 capture plans and `speculable methods: 5607 of 6573`; `manytalk
verify` green; `manytalk --version` unchanged.

**The numbers** (one hold of the measuring lock, 17:46–18:27, on the machine the benches report as
an Apple M4 Max with 16 hardware threads; quiet by the administrator's rule — every run bracketed by
two readings, a run read at 5 % or more repeated, the kept runs' readings 3.1 to 4.9 %; release
builds of the base, an export of 9e0b819, and of the slice, b17d17f, each image built by its own
binary). `sched_costs --only contexts`, the builds alternating run by run (`--runs 1` each), medians
of 5, µs per establishment on 4 workers:

| establishment | 9e0b819 | B8.1 |
|---|---:|---:|
| a future with no capture, `[ 7 ] future` | 1.75 | 1.70 |
| the primitive alone (`childCreate`) | 1.50 | 1.50 |
| an empty plan, `[ 7 ] futureUnder: #()` | 13.50 | **2.50** |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | 24.90 | **2.70** |
| eight snapshot entries | 199.15 | **3.75** |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 2.90 | 2.85 |
| `asSafeCallable` construction, one captured binding | 0.95 | 0.95 |
| a turn's start (per message) | 2.85 | 2.95 |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 3.30 | 3.30 |
| the same under `BorrowRequest readOnly:` (per fork) | 44.00 | 43.50 |
| `TransferResult build: [ Array with: i ]` | 10.90 | 10.85 |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 19.45 | 18.55 |
| the plan alone, eight names | 190.25 | 192.50 |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 31.50 | 29.60 |

J row 3's rule holds: a fork under an empty plan — the row `[ 7 ] futureUnder: #()` — costs 1.00 µs
more than `childCreate` (12.00 on the base), the first snapshot entry 0.20 µs more and each further
one 0.15 µs (on the base 11.40 and 24.89): the plan is no longer the establishment, and what
remains over `childCreate` is the façade's two sends and the resolver's reading of the plan. The
rows that build their plan when they run — the explicit `asCapturePlan`, a borrow's `TaskScope
plan:for:` — keep their cost, as the standard form keeps its meaning (the borrow's plan 6 % cheaper
by `asStructuredPlanFor:`'s inlined operation check). A probe beside the bench (`manytalk run
--workers 4`, the builds alternating, medians of 5): `[ 7 ] futureUnder: plan` over a plan built
beforehand — the façade's own cost — 3.50 µs on the base, 2.00 µs over `childCreate`, the rule's
very edge, which `hasRequests`'s `notEmpty` sends make (departure 3), and 2.50 µs on the slice;
`privateSpawnUnder: plan` 1.90 µs on both (departure 6); a structured fork under a literal plan,
`scope fork: [ i ] under: #()`, 29.7 µs on the base and 4.8 µs on the slice (a plain fork 3.3 µs),
under `#(a)` 40.8 and 4.7 µs.

The three checks (`family_costs --only scaling --workers 15`, two runs a build alternating, each
the median of 3; the slice's second run marked twice at its bracket, its values shown for their
agreement): G.5's 10 µs bodies outside a transaction 9.60× and 9.89× on the base, 10.00× (10.26×,
10.15×) on the slice, at least 8×; Q.2's 100 µs bodies inside one transaction 8.31× and 8.44×,
8.72× (8.57×, 8.50×), at least 7×; G.5's 10 µs bodies inside one transaction 5.56× and 5.53×,
5.49× (5.46×, 5.60×), at least 5× (D38). `tx_costs --only plain --runs 5`, four builds alternating
run by run: C.1's `Plain` loop 3032 ms on the base, 3044 ms on the slice (+0.4 %), the base's binary
over the slice's image 3033 ms (+0.0 %), the slice's binary over the base's image 3016 ms (−0.5 %) —
no code and no placement effect beyond the runs' spread. `tx_costs --only rollback --runs 5`, both
builds alternating (the third run; the two before it marked at a bracket, agreeing): an empty
transaction 830 against 845 ns per attempt; owned writes outside an attempt 934 against 915 ms,
inside 967 against 977 ms; repeated writes 925 and 908, 945 and 951 ms; reads 808 and 804, 843 and
844 ms — within their spread, as M8.0's notes recorded them.

**Departures**, each decided conservatively:

1. The standard form is `CapturePlan snapshotting: #(…)`, ADR-013's constructor; J row 3's and
   ADR-013's amendment's `CapturePlan names:` does not exist, and no alias was added.
2. Only the literal-array shortcut is recognised; the standard form with a literal array stays a
   send (above), so the brief's optional recognition of it is not built.
3. Beyond J row 3: `hasRequests`, `asIndependentPlan` and `asStructuredPlanFor:` read `requestKey`
   instead of sending `notEmpty` to the facets — without it a plan taken as it is by `futureUnder:`
   still paid 2.00 µs over `childCreate`, the rule's very edge (the probe). Behaviour is unchanged:
   the key is `nil` exactly when there is no request.
4. `LowerStats` counts capture plans (`manytalk build`'s line gains `N capture plans`), and
   `LowerError` gains `UnexpectedSlot`. `crates/mt-interp/tests/common/mod.rs`, the hand-built test
   kernels' own lowering (WS-A's), gains the arm the new variant needs: a capture-plan literal there
   panics, since those kernels define no `CapturePlan` and their sources pass plans in variables.
5. A method of a program's own that takes an `under:` argument receives the plan, not the Array, for
   a literal written there (ADR-013 §1 makes `under:` the plan's keyword; every `under:` method of
   the corpus passes its argument to `asCapturePlan` or `TaskScope plan:for:`).
6. `capture::resolve` still finds the class `CapturePlan` by a scan of the globals table at every
   establishment under a plan (`Interpreter::global_class`; the probe's `privateSpawnUnder: plan`
   costs 0.40 µs more than the plain forms' Array): `mt-interp`'s resolver is not this slice's, and
   the rule holds without it; a class index cached with the boundary engine's
   (`BoundaryKinds::add_plan_element` already holds it) is the lever.

## Implementation notes of slice L1.1 (WS-L, round 1)

Slice WS-L1.1 (L.4's round 1, the critical path) on main 9e0b819 (366a70a when it began; the
commits between were documents only), main merged three times before its verification
(6bc9e11, the documents of WS-H2.1; 698a839, WS-D8.1 and WS-E9.0; b6ca973, ADR-023). What landed,
crate by crate, with the exact names:

- **The guarded barrier (`mt-authority`; C.4, B.2).** `AccessMode::guarded_owns(&mut self, heap,
  oop) -> bool`, a default method answering `false`, overridden by the one guarded mode;
  `dispatch_guarded` admits a tag-1 read (a tag-1 write stays `Immutable`), then an object whose
  tag is not `Tag::RUNTIME` and that `guarded_owns` finds in the attempt's chunks — read and written
  in place —, and answers `Guard` for everything else, the caches untouched; the runtime tag is
  tested before the range so that no runtime object is ever the attempt's.
- **The process (`mt-process`; C.2, C.5, C.7, D.7).** `ProcessKind::Shell { owner, slot }` (the
  slot added to M8.0's variant) and `ProcessKind::shell_slot`; `NativeKind::Level0Boundary { slot,
  phase }` with `Level0Phase { Start, Body, Dropped(DropCause) }`, the shell's bottom frame, whose
  phase records `#level0Started` and a drop's cause; `ReExecuteWait::Level0(slot)`, the
  observation's wait. `Level0Issue` gains the send's `operands` (the rewind pushes them back), the
  attempt's id and `code_epoch`, `predictor_index`, and the owner's facts `abandoned` and `helped`;
  `Level0Table` gains `reference`, `take_kept_shell`, `keep_shell` and `empty_shell` (a shell is
  reused across issues of its slot), `issuer` and `has_live_issuer_from` (a frame's live slots),
  `has_resolved`, and `mark_inline` and `take_inline` (H.3: the send a rewind left its frame at
  executes inline once).
- **The scheduler (`mt-sched`; H.1, H.2).** `Scheduler::level0_nanos` (the predictor's floor
  under the parallel executor; the reference executor reads no clock for Level 0); the helper entry
  of M8.0 called.
- **The summary (`mt-bytecode`; B.1, B.3).** `summary::candidacy_of(codes, primitive)`, the
  summary over a method's bytecodes and its blocks', which the interpreter collects from the
  method's literals at any depth.
- **The modes (`mt-interp::transactions`; C.4).** `Mode::LEVEL0` and `Mode::SPECULATIVE`,
  constants false by default; `Level0` (`LEVEL0` true, `Plain`'s access) and `Speculative`
  (`SPECULATIVE` and `IN_ATTEMPT` true) whose access is `SpeculativeAccess` over the shell's
  attempt record, `GUARDED` true, every hook answering `Guard`; the dispatch of C.4 also chooses the
  mode of `Interpreter::send` and of the public `Interpreter::step`.
- **Candidacy (C.1, B.1, H.2; `mt-interp::send`, `level0`).** `MethodCache` keeps B.1's summary
  byte in a parallel `Vec<u8>`, allocated at the worker's first `Level0` consideration and reset
  with its entry (`SUMMARY_UNKNOWN`, `SUMMARY_KNOWN`, `SUMMARY_CANDIDATE`,
  `SUMMARY_NO_RECEIVER_READ`); `lookup_cached_at` answers the entry's index beside the method. In
  the `Level0` mode a `Send` or `SuperSend` resolved to a method without a primitive tests the
  byte's candidate bit — one test for a method that may never speculate —; an unknown byte is
  computed by `Interpreter::level0_classify` from the worker's `Predictor` record of the method,
  or from its bytecodes when it has none. `Interpreter::level0_consider` then asks the predictor,
  the process (unmasked, outside a transaction, not a shell, its home bound, no allocation
  domain, no default lease), the frame (a method or block frame), the operands
  (C.1 item 2: the receiver an immediate, `nil`, `true`, `false`, a tag-1 object, a class, or an
  object of the process's home tag under `NO_RECEIVER_READ`; an argument an immediate, a tag-1
  object, a class, a block whose manifest captures no mutable cell and has no non-local return, or
  an object of the home tag — a borrowed, region-0, shared or runtime object refused), the
  owner's authority over its home subdivision (whole: no live grant suspends it), H.3's inline
  mark and a free slot.
- **The issue (C.3).** `Interpreter::level0_issue`: an attempt id (`World::next_attempt_id`), the
  shell prepared — the owner's pid and its `Process` object, `AuthorityContext::new(SHELL_PRINCIPAL,
  home region, home subdivision)` with `SHELL_PRINCIPAL` = `Pid::LIMIT`, a `Level0` attempt record
  with the code epoch, the `Level0Boundary` frame, the method activated above it over the moved
  operands —, the rewind point recorded, `Oop::deferred(slot, generation)` pushed, the helper entry
  offered (`offer_level0` in the process's band and pool), `#level0Issued`.
- **The helper's run (C.4, H10; `mt-interp::executor`).** `Executor::run_helper` claims the shell
  (`claim_level0`; the arm tests `is_helper` before `is_driver`), and `run_level0_attempt` attaches
  its label (`Heap::begin_level0_attempt`), arrives at `#level0Started`, runs `RUN_ON_QUANTA` (64)
  quanta in the `Speculative` mode with the shell lent as the worker's running process, detaches
  the label (`end_attempt`) and hands the shell back preempted, completed (`#level0Completed`, the
  first look at a drop request, `complete`, the second look) or dropped (the shell emptied, the
  chunks discarded, `drop_attempt`), waking a waiting owner.
- **The speculative attempt's guards (B.2, C.4).** The gate of the `Speculative` mode's send runs
  a primitive only when `L0Class::of_entry` admits its row, through `fun_speculative`; any other row
  ends the attempt (`level0_guard_cause`: `Exception` for the signal rows, `Guard` otherwise), as do
  `doesNotUnderstand:` and a non-Boolean jump (`Exception`), a guarded access (`Guard`), a moved
  epoch at a safepoint (`Epoch`), a drop request (`Interpreter::level0_poll`), `PushThisContext`
  and a non-local return out of the attempt (`Guard`), and an allocation refusal (`Pressure`):
  `Interpreter::level0_drop` drops the frames above the boundary without their cleanups and
  records the cause in its phase.
- **The third column (C.4; `mt-interp::primitives`).** 70 rows of the kernel table: 33 shared (the
  row's own function: storage-free, or reading only immediates, completed values, headers and
  runtime metadata only code modification changes; the string rows through
  `text::app_bytes_in`, shell-aware), 37 built — the `Speculative` instantiation of a mode-generic
  row (`basic_at::<M>` and its kind) or a function of the new module `primitives::speculative`
  that checks its receiver first (`Tag::RUNTIME` and its kind) —; no row of the facilities' or the
  transactions' tables. `corpus/PRIMITIVES.md` lists each row's column, and a test compares the
  lists with the registry.
- **Resolution, acceptance, the rewind (C.5–C.8, D.3–D.5, E.1).** `Interpreter::level0_resolve`
  resolves every live slot in issue order at every resolution point of D.3 — a send's operands, a
  special send's slow path, a conditional jump, a return, a block's capture, `thisContext` — and at
  every barrier of E.1 (a primitive of the barrier rows, `level0_barrier`; a managed store, a
  store into a materialised frame's temporaries among them): `Done` is validated against the code
  epoch and accepted (`level0_accept`: `commit_attempt(id, None)`,
  `#level0Accepted`, the result substituted in the issuing frame's stack region and temporaries and
  in the later slots' snapshots, the slot `Resolved` until its frame returns); `Dropped` (and a
  stale `Done`) rewinds (`level0_rewind`, `level0_restore`: later slots abandoned, the frames above
  dropped without their cleanups, the frame's region rebuilt from its base — the temporaries and
  the operands pending under the receiver from the snapshot, then the send's receiver and
  arguments —, `pc` at the send, marked inline); an unfinished one parks the observing
  instruction (`level0_park` under a `ReExecute` frame, `level0_park_send` under a `Resend` frame
  for a barrier primitive) and the executor helps or parks the owner on `#level0`. C.8:
  `level0_cancel` before a cancellation's delivery (the `unwind` hook), `level0_end` when a process
  settles; `level0_abandon` stores the drop request before its compare-and-swap (below);
  `level0_sweep` frees what may go at the next candidacy.
- **The predictor (H.2).** `Predictor`, per worker, `PREDICTOR_ENTRIES` (1024) records in two-way
  sets (`PREDICTOR_WAYS`), keyed by the class index, the selector's and the method's identity hashes
  and the code epoch — so that it survives the method cache's emptying at every collection —; a
  record with a history (a suppression, a back-off exponent, a zero-overlap run) never gives its
  way, and a method without a record is no candidate on that worker. The policy is H.2's:
  `LEVEL0_ELIGIBLE_SENDS` (4), the first drop of any cause or `LEVEL0_ZERO_OVERLAP` (4) zero-overlap
  observations suppressing for 2^k candidacies, k from 1 to `LEVEL0_BACKOFF_MAX` (10), then until
  the epoch moves; zero overlap is an attempt the owner helped or waited for, or, under the
  parallel executor, one shorter than `LEVEL0_FLOOR_NS` (30 µs).
- **The counters and the checkpoints (N.1–N.3).** `SessionCounters`: one `Level0Counters` per
  worker on its own 128-byte line (`COUNTER_WORKERS` = 64, beyond which workers share modulo),
  relaxed, the live gauge's parts wrapping and their sum exact while no worker counts;
  `RuntimeDiagnostics levelZero` sums them (amended below, 2026-12-25).
  `Interpreter::level0_arrive` arrives at N.2's names as at every runtime-internal
  checkpoint — each arrival recorded in the trace, never rolled back, an unconstrained one a seeded
  decision in reference mode —, the helper's under its owner's name (the shell's process object is
  the owner's), its name and frame worked out only while a script is installed; a hold there is
  passed (L1.2's).
- **Tests.** `mt-interp`'s unit tests (the counters, the predictor's back-off and ways, the barrier
  rows and the guard causes, the third column against the categories); `mt-interp/tests/level0.rs`
  (ten tests over the kernel image booted as `manytalk build` boots it, each doit run with the
  flag and without, the answers equal: issue, help and acceptance, a guard's drop and rewind, a
  rewind that restores the operands pending under the send, a signal's drop, every resolution
  point, a full table, the flag off, a seed's replay, collections at every allocation with
  attempts live, the contract's third column);
  `manytalk/tests/level0.rs` (a doit under `--level0` under both executors, its answer the
  flag-off one; without the flag every count 0); `mt-conformance/tests/level0_rows.rs` (K.3's
  harness: the deferred oop through a collection, the shells traced by their owner and a running
  one by its worker, a running shell lent at a world stop, the hand-back cycle under the heap's
  stress mode, a helper stopped by its owner's drop request); `mt-conformance/tests/level0_model.rs`
  (below); and in the corpus `Conformance-LevelZero`, WS-D8.1's skeletons (merged first, which
  superseded the slice's own `sunit` leg of F-34.3-191): the skip line removed from the 32 tests
  that named WS-L1.1 alone, touching nothing else — `LevelZeroHashTest`'s legs (a) and (c),
  `LevelZeroRevocationTest`'s lent operand, the thirteen of `Level0OperandTest`, the fourteen of
  `Level0BarrierTest` but the cancellation's, `Level0DiagnosticsTest`'s accepted attempt and
  `Level0ProgressTest`'s helping path —, every one passing under `--level0` on both executors;
  the eleven that name WS-L1.2 or WS-D8.2 too stay skipped. `scripts/check.sh` runs the package
  under `--level0` on both executors over a freshly built image.
- **A fix outside the mechanism.** `Interpreter::start_send` gives up the cancellation mask of the
  process's last settlement (`Executor::settle` masks a settling process, §8.4): `manytalk test`
  re-arms the process that ran `selector:` for `runCase`, which therefore ran masked — never a
  Level 0 candidate (C.1 item 3) and with its cancellation deferred — in every session, the flag
  off included. The suite's counts are unchanged by it.

**The model check** (K.3; `level0_model.rs`, a `stateright` model of one owner, a two-slot table,
two helpers and the token queue). Its properties hold in the bounded configuration that `cargo test`
runs (2 347 460 states) and at the full bound (`--include-ignored`, 7 577 753 states): (W) no wake
is lost, (A) a stale wake completes no other wait, (G) no stale token claims, (H) only a released
hold's token claims from `Held`, (R) every shell is rooted by exactly one party, (C) every attempt's
chunks are decided exactly once and never while open, (T) nothing leaks at the end; the state graph
is acyclic, so (T) at the terminal states is the protocol's liveness. Nine seeded defects are each
found: `ParkWithoutReread` and `HelperReadsWaitingFirst` (W), `TokenWithoutGeneration` (G),
`OwnerFreesRunning` (R), `NoSecondRecheck` and `RequestAfterRead` (T), `HeldClaimableByAnyToken`
(H), and the model's own `WakeTakenAsOutcome` (A) and `WakeForgotten` (W). Written before the
code's last step, it found the one change of the protocol: **the owner's abandonment stores the
drop request before its compare-and-swap** (C.8's "first marks every live slot dropped"). In M8.0's
order — `abandon`, then `request_drop` when the slot was running — a helper could publish `Done`
and make its second look between the owner's read and its store, and an owner that ended left the
attempt's chunks undecided for ever (the defect `RequestAfterRead`, a ten-step trace). The model
also records three facts for L1.2: a property "every slot `Free` or `Resolved` at the end" cannot
hold, since C.8 lets an owner end while an abandoned attempt is out (its slot ends `Dropped`); an
older generation's helper may wake the owner of a newer one, harmless because a wake only makes the
owner look again; and (H) needs a second token of a held attempt — M8.0's pick arm keeps a `Held`
slot's token, so a hold requeues it and the release offers another; L1.2 chooses F.4's reading or
this one, the compare-and-swap making either safe.

**Departures**, each decided conservatively:

1. A shell's object slot is the owner's `Process` object, not C.2's `Oop::NULL`: the contexts the
   attempt materialises (a block's home, `thisContext` is a guard) name their process.
2. A shell's authority context names `SHELL_PRINCIPAL`, beyond the pid space, with the owner's home
   region and subdivision: its allocations take the owner's home tag, and an access that reaches
   `Plain`'s slow path from a primitive finds no authority and faults, so the attempt drops.
3. A materialised frame issues as any other, and a store into one of its temporaries — which live
   in its heap `Context` — is a barrier of the `Level0` mode (E.1 row 10's managed store), so no
   deferred reference enters a heap slot (D.2) and a rewind finds the `Context`'s temporaries as
   they were at the issue; the snapshot holds the stack's alone. Every block creation materialises
   its frame, so refusing such frames — the slice's first form — left most methods with a block
   unable to issue (`Level0BarrierTest>>testAFuturesObservationResolvesFirst` found it).
4. B.1's summary byte packs the decision, not the nine bits (the integrator's note at M8.0's merge):
   `KNOWN`, `CANDIDATE` (`MAY_SPECULATE` and the cost hint) and `NO_RECEIVER_READ` in a parallel
   array of the method cache, the nine bits in the worker's predictor record; H.2's history lives
   in that record, keyed and set-associative, rather than in a `score` byte of the entry — the
   method cache is emptied at every collection, which would forget every suppression, and
   `CacheEntry` keeps its 32 bytes.
5. The block rows of category *(that of the block)* — `blockValue`, `blockValueWithArguments`,
   `performWithArguments` — are admitted with the third column (C.4 admits three categories): the
   block or the send runs in the attempt's own mode, under its guards, as B.2 has blocks evaluated
   inside an attempt.
6. A bound `WriteOnce` is read through `sharedAt`, which has no third column: its read is a guard,
   not B.2's acquire load, until K.1's `writeOnceValue` primitive exists (the corpus defers it as an
   optimisation). A guard is sound.
7. The abandonment's order (above): C.8's text, which M8.0's code had reversed.
8. Candidacy checks the owner's authority over its own home subdivision (one read of the tables
   per issue): a live grant that suspends it would make the guarded range test admit what the
   inline send could not access.
9. `candidates` counts a send whose byte says it is worth trying, before the predictor's say, and
   `suppressed` counts the predictor's refusals, a missing record included; `helped` and `waited`
   count an attempt once at most.
10. Holds at N.2's checkpoints pass until L1.2. (The slice's first form arrived at them only while a
    script or an awaiter watched them; `Conformance-LevelZero`'s tests read the unscripted trace,
    as N.2's "an attempt's arrivals are recorded" has it, so every arrival is recorded now, and
    `level0_diff.py` (D8.2) leaves the `#level0…` names out when it compares a single-process
    scripted test's traces flag on against off.)
11. The rewind restores the operands pending under the send, not only the temporaries, where C.7
    cuts the operand stack to the height below the receiver: after the issue the continuation may
    consume a pending operand without observing a deferred reference — a cascade's last part takes
    the receiver its earlier parts duplicated —, and the cut alone left the replay one operand
    short (the suite under the flag found it: `ByteWriterTest`, `Sha1Test`; the regression test
    `a_rewind_restores_the_operands_pending_under_the_send`). `Level0Issue.temps` is the frame's
    region from its base to the send's receiver.

**Verification** (2026-10-30, on the tree merged with eea7c16; release builds, the images built
by their own binaries). `scripts/check.sh` green. The SUnit suite, under each executor: without the
flag 1662 tests, 1575 passing and 87 skipped, main's counts, and after the whole suite
`RuntimeDiagnostics levelZero` reads `#disabled` and fourteen zeros (a scratch test that runs last);
under `--level0` 1607 passing, 55 skipped (the eleven of `Conformance-LevelZero` that wait for
WS-L1.2 or WS-D8.2 among them), none failing — the reference run's record after the suite read
71 593 attempts, 54 261 accepted, 17 332 dropped (15 700 by a guard, 119 by a signal, 96 by the
epoch, 1 417 by a cancellation), 47 031 helped, 15 915 rewinds, nothing live. The fault-injection
build: 1619 passing and 43 skipped without the flag, 1651 and 11 with it, under each executor. The
interleaving packages (the stage-6 gate's selection) over reference seeds 1..100 without the flag:
152 of 152 under each executor, identical per test against eea7c16. `MANYTALK_GC_STRESS=997` over
the whole suite under the flag, both executors, and `MANYTALK_GC_STRESS=17` in a debug build over
365 tests where attempts are issued, dropped and rewound most (`Conformance-LevelZero`,
`Web-Server`, the iterable, ordered-collection, generator and context-reflection tests), both
executors: green. `level0_model` at its full bound with every seeded defect: green. `manytalk
inspect`: runtime layout 9, the primitives used 251 and implemented 249 as on main; `manytalk
--version` unchanged.

**Costs** (one hold of the measuring lock, 02:03–02:21 on 2026-10-30, on the release machine, an
Apple M4 Max of 16 hardware threads; readings of total CPU 2.8 to 5.5 % around most runs, median
3.9 %, 55 of 252 at 5 % or more — the runs after a parallel kernel most of them — and not repeated
within the one hold; medians of 5, the builds alternating run by run):

- The `Plain` loop of the local M5.0 bench (the whole command), each build over its own image, at
  two environment sizes (a variable of 1 byte and of 3 000): the slice 2883 and 2859 ms against
  eea7c16's 2851 and 2808 (+1.1 and +1.8 %), 9e0b819's 2854 and 2840 (+1.0 and +0.7 %) and
  48131c4's 2842 and 2816 (+1.4 and +1.5 %). `tx_costs --only plain` (timed inside the doit):
  3082 ms against 3047 (eea7c16, +1.1 %), 3075 (9e0b819, +0.2 %) and 3022 (48131c4, +2.0 %).
  Inside the runs' spread, as M8.0's +0.7 to +1.9 % were; the 48-byte `PrimitiveEntry` (M8.0's)
  shows no cost of its own, so `fun_speculative` stays in the entry.
- G.1's `idle` row, the slice alone, the flag off against on: the `Plain` loop (methods the summary
  rejects) 2854 against 2851 ms (−0.1 %); a loop over a wrapper whose `MAY_SPECULATE` callee the
  predictor suppresses after its zero-overlap attempts (a few dozen attempts, then every
  candidacy suppressed) 373 against 383 ms (+2.7 %): the predictor's lookup per candidacy, which a
  suppressed method still pays — the lever is a suppression bit in the cache byte.
- The 4-way kernel (`four:` sending four pure Integer loops and storing their sum) on 15 workers,
  `manytalk run --workers 15 --level0` against the same without the flag, 1 000 repetitions:
  100 µs bodies 374 against 212 ms with a class receiver (1.76×) and 386 against 206 ms with an
  instance receiver under `NO_RECEIVER_READ` (1.87×); 1 ms bodies 2.71×; 10 µs bodies 1.10×. The
  record shows why the 100 µs kernel stays under 2×: of 4 000 candidacies 1 596 were suppressed —
  the continuation waits at its first observation for the attempt it issued first, and H.2 counts
  a wait as zero overlap though the other three attempts overlapped it; counting the attempt's
  own run against the wait (D8.2's thrash workload checks the other side) is the predictor's
  lever, WS-L1.2's policy and P2.2's numbers.
- An attempt helped on one worker (the reference executor, the same kernel at 100 µs): 371 against
  400 ms for 1 994 attempts, about 15 µs per attempt — the issue, the park, the help and the
  acceptance —, P2.1's `attempt` and `handoff` rows to measure it apart.
- The suite's wall time: 26.1 and 26.2 s without the flag against 29.4 and 29.1 s with it under
  the reference executor (+12 %), 26.3 and 26.8 against 29.2 and 29.6 s under the parallel one
  (+11 %). The interleaving selection over reference seeds 1..20 without the flag: 2384 ms against
  eea7c16's 2487 (−4.1 %). `CorpusParseTest>>testParsesClassGroup16` without the flag under the
  parallel executor: 2.12 to 2.14 s against eea7c16's 2.11 to 2.25 s (the 10 s limit's timeouts
  seen earlier came from a loaded machine).

**What the next slices need.** WS-L1.2: `withoutLevelZeroDo:` turns candidacy off at
`Interpreter::level0_consider`'s head (a counter on the process); a hold at a Level 0 checkpoint is
`Level0Table::hand_back(reference, shell, Held)` from `run_level0_attempt` at the helper's
`level0_arrive` and a released hold's claim `claim(reference, true)` (`Scheduler::claim_level0`
passes `false` today); `RuntimeDiagnostics attempts` lists Level 0 slots from `Process.level0`
(`Level0Table::state`, `reference`, `with_issue`), and the processes' snapshot names the `#level0`
wait. WS-D8.2: `--reference --level0` replays by seed (one helper entry in the one queue, the owner
helping; no clock read); the counts are relaxed sums, exact once the run is quiescent; the model's
full bound is `cargo test --release -p mt-conformance --test level0_model -- --include-ignored`.
WS-E9.2: a process's live attempts are `Process.level0`'s `Level0Table::live()`, its shells running
on helpers are the claimed helper entries, and a shell runs under its owner's pid. WS-P2.2: the
stream defaults are `LEVEL0_SLOTS` (8), `LEVEL0_CHUNK_WORDS` (256), `LEVEL0_FLOOR_NS` (30 µs),
`LEVEL0_ZERO_OVERLAP` (4), `LEVEL0_BACKOFF_MAX` (10), `LEVEL0_ELIGIBLE_SENDS` (4),
`PREDICTOR_ENTRIES` (1024) and `PREDICTOR_WAYS` (2), all in `mt_interp::level0` but the first two;
and a frame issues at most eight attempts in its lifetime — an accepted slot stays `Resolved` until
its frame returns (D.4, D.5) —, so a workload's candidate sends belong in a method of their own,
as G.1's kernel has them, and a loop in one frame speculates eight times and then runs inline.

## Implementation notes of slice A12.2 (WS-A12, round 1)

Slice WS-A12.2 (J row 4, L.4, L.9's row A12.2; ADR-021's notes of slice P1.2, "Named for M8"),
2026-10-29, on main 9e0b819 (slice M8.0), brought to main 366a70a (D42's documents) before its first
commit, merged with main 6bc9e11 (slice WS-H2.1's documents) and 698a839 (slices WS-D8.1 and
WS-E9.0, no runtime crate) before it was measured, with b6ca973 (ADR-023, documents only) after,
and with eea7c16 (slice WS-B8.1) and fce6c08 (slice WS-L1.1, restricted Level 0's mechanism)
before its final verification. It indexes the grant table so that an access finds the grants over
its own slots without walking the rest; nothing outside `mt-authority` changes. What landed, in
`crates/mt-authority/src/grants.rs` (the grant table), its new module `grants/range_index.rs` and
the call sites in `fresh.rs`:

- **The range index** (`grants::range_index::RangeIndex`). One treap per identity hash of a range's
  target, keyed by `(first slot, lease, part)` — `part` the range's ordinal among its grant's range
  parts, in `for_each_range`'s order (since 2026-12-27 its place among all the grant's parts, which
  are one flat list; ADR-018's amendment on what a large union costs) —, each node's priority a hash of its key (splitmix64's
  finaliser: a tree's shape depends on its keys alone, so every run builds the same trees) and each
  node keeping its subtree's greatest end, which makes it an interval tree. The live ranges of one
  object overlap where read-only grants do and where a sub-lease lies inside the lease it is
  delegated from (§4.15.2), so a query cannot stop at the neighbours of its first slot as A11.1's
  registration index does (an object's valid registrations are disjoint): it prunes every subtree
  that ends at or before its slots or begins at or after their end. `visit_overlapping(hash, a, b,
  f)` and `visit_from(hash, lo, f)` (the named slots, from `NAMED_SLOTS` on) visit in key order
  until the visitor breaks, O(log n + m); a zero-length part is indexed — it counts for its
  subdivision, B.4 step 4 — and never reported. The nodes of every tree live in one arena, a freed
  node chained through its `left` link: `reserve_tree(hash)` and `reserve(parts)` at step 2 make
  `insert` at the acceptance allocation-free, and `remove` at a return never allocates. A node
  names its grant by lease and part and holds no oop — the grant table confirms its target against
  the grant's coverage (`part_over`) —, so the index is no root, adds nothing to a collection's
  root count and needs no tracing. A tree's entry stays when its last part leaves, and stayed for every
  object that was ever lent. *Since 2026-12-28* step 2 drops the entries of the empty trees once they are
  more than half of all and more than 64 (`forget_emptied`), before the plan secures its own.
- **The grant table** (`GrantTable`). `by_region` keeps only the grants with a part that is not a
  range (`Coverage::only_ranges`: a range, or a non-empty union of ranges only, is in no list),
  read through `subtrees_of`; every range part of every live grant, a listed union's included, is
  in the index; `ranged` counts per region its grants of ranges only, which `region_has_grants`
  reads and which tells the rare paths below whether to look for them. Both kept an entry for every region
  that was ever lent in. *Since 2026-12-28* they go with the region's record (`retire`): a region with a
  live grant never retires, and in one that does nobody lends any more. The queries are
  `visit_ranges_over(probe, f)` — `range_overlaps`' rule, a positive part meeting the slots or, for
  an access to the named slots, any part over them —, `any_range_over`, `find_range_over` and
  `names_object`; `ranges_of` and `of_region` are gone.
- **The barrier's slow path.** `decide`'s two walks over the object's range grants — the sub-leases
  that suspend the context's range lease, the ranges that suspend the access — are index queries; a
  refusal's classification runs `decide` twice more over the same queries, and `local_exclusion`
  reads the region's list, then the index over the slots touched. `subtree_verdict` and
  `shared_region_verdict` read the region's list, to which a grant of ranges only never mattered:
  it covers no subdivision.
- **Structural operations and diagnostics.** `storage_lent_by` reads the region's list over the
  subdivision and the index over the object, a `LentBy` accumulator feeding `Lent`'s verdict;
  `footprint_is_lent` and `footprint_lent_by` (an unregistration, a temporary footprint's release)
  read the region's list and, while the region has grants of ranges only, every grant for them;
  `grants_of_region` (`regionGrants`) lists the region's list, then the grants of ranges only by
  lease.
- **The admission** (B.3 step 1; ADR-018's amendment). `validate_grants` decides the plan's
  pairwise check once, `first_plan_overlap`: a plan of at most `PAIRWISE_DIRECT` (16) requests pair
  by pair as before, a larger one by `first_overlap_swept`, which sorts the plan's ranges of
  positive length by object and first slot and sweeps each object — a range meets exactly the
  ranges entered before it that end past its first slot, and the earliest of them by request, of
  every one for an exclusive range and of the exclusive ones for a read-only one, is kept in
  min-heaps whose passed tops leave for good —, the pairs with a part that is not a range compared
  by `coverages_overlap` as before. Its answer is the request M4's loop refused, the least `i` that
  clashes with an earlier `j` where they overlap, checked where the loop checked it (after `i`'s
  issuer and footprint, before its live grants). A request's compatibility with the live grants
  reads its region's list by the overlap rule, the index over its ranges and, for a request with a
  part that is not a range while the region has grants of ranges only, those by the rule
  (`visit_overlapping_live`). `install_grants` validates again in the table's scratch, which
  `reserve_grants` secures with the index's trees and nodes, so the acceptance allocates nothing.
- **The holders' lists** (departure 4). M4 reserved the plan's length in every holder's list
  (`reserve_grants`, and `reserve_entries` for allocation leases) and kept every holder's list for
  the session: a family of k members holding one grant each reserved k² entries — the address
  space of 800 MB at 10 000 members — and left k lists behind. `reserve_holders` reserves each
  holder's list by the grants it takes, the plan's pids sorted in the scratch's room so that the
  acceptance's top-up allocates nothing, and `remove_grant` drops a holder's list with its last
  grant (a deallocation: the return still allocates nothing).
- **`fresh.rs`'s call sites.** The two checks of a whole-region grant read the region's list,
  `completes_in_own_fresh_storage` asks `names_object` and `check_temporaries` the index once per
  span; `coverage_names` and `for_each_range_of` are gone.
- **Tests.** `range_index`'s four: the trees against a walk over a model through 4 000 random
  inserts and removals over colliding hashes and overlapping, nested, zero-length and named ranges;
  a visit stopping where its visitor breaks; insertion after reservation and removal under the
  allocation guard; `parks`' shape at 10 000 parts in logarithmic depth. `grants`' five: the sweep
  against M4's loop over 600 random plans of 17 to 64 requests (ranges of two objects of one hash
  and of a third, zero-length ranges, unions, subtrees, read-only and exclusive; both answers
  drawn); a large plan refused where the loop refuses it; a family of 2 000 transaction-local unit
  ranges over a shared region's Array, accepted and returned under the allocation guard, a member's
  own slot admitted, its neighbours' `OwnershipError` decided by their positions, an external
  execution coordinating, an unlent slot open, each holder's list reserved by its one grant and gone
  with it; a union of a subtree and a range listed and indexed; two objects of one identity hash
  keeping their grants apart.

**The numbers** (the machine the benches report as an Apple M4 Max with 16 cores and 128 GB,
macOS 27.2 26B123, `rustc 1.99.1`; release builds of exports of 9e0b819 and of main 698a839 and of
the slice's tree merged with 698a839, each over the image it built from its own corpus — 698a839
changed no runtime crate since 9e0b819, only `manytalk`'s runner and the corpus, 560 classes and
6 560 methods against 547 and 6 325, so it is the slice's base runtime over the slice's own corpus
—; the measuring lock held from 23:19 on 2026-10-29 to 00:14, its first quiet reading at 23:36, and
from 02:23 to 02:32 on 2026-10-30, its first at 02:24; every run after a quiet reading, total CPU
below 5 % in `top`'s second sample, and repeated while the bench's own readings before or after it
reached 5 % — 21 of `parks`' tries and 9 of `contexts`' were, and are left out —; medians of 5).
**`parks`**, `family_costs --runs 1 --only parks --parks-members 2000,10000`, the three builds
alternating run by run, each cell 9e0b819, 698a839 and the slice, µs a member (the doit's clock
counts milliseconds, half a microsecond a member at 2 000 and a tenth at 10 000):

| members | workers | a park | the predecessor's slot denied, window 0 | the successor's slot denied, window 0 |
|---:|---:|---|---|---|
| 2 000 | 1 | 16.5, 16.0, **1.0** | 20.5, 20.0, **9.5** | 32.0, 31.0, **10.5** |
| 2 000 | 15 | 19.0, 15.5, **6.0** | 28.0, 27.0, **17.5** | 39.0, 37.5, **18.5** |
| 10 000 | 1 | 81.3, 81.3, **1.3** | 58.3, 57.3, **9.9** | 113.6, 112.8, **10.9** |
| 10 000 | 15 | 97.5, 91.4, **5.7** | 68.9, 68.1, **17.6** | 123.0, 122.2, **18.7** |

J row 4's rule holds on the slice's tree: a member at 10 000 costs what it costs at 2 000 — a park
1.3 against 1.0 µs on one worker and 5.7 against 6.0 on fifteen, the denials 9.9 against 9.5, 10.9
against 10.5, 17.6 against 17.5 and 18.7 against 18.5, within the clock's half microsecond at
2 000 —, where on both bases a park grows about five times from 2 000 to 10 000 members (16.5 to
81.3 µs on one worker, 19.0 to 97.5 on fifteen) and the denials three to four times. The whole
operation of 10 000 members on one worker, the predecessor's slot under window 16, takes 107 ms
against 1 391 on 9e0b819 and 1 379 on 698a839; of 2 000, 21 ms against 73 and 71.

**The rows that must not move**, main 698a839 against the slice, the two builds alternating. What
the index costs a range grant's registration and return lies inside `parks`' park, 1.0 µs a member
at 2 000 and 1.3 at 10 000 with all of the member's work. `sched_costs --only contexts`, µs an
establishment, medians of 5: a structured fork under a read-only borrow of a whole region — a
subtree grant admitted, listed in its region's list and returned, its holder's list reserved by the
slice's rule — 44.10 against 44.40 (its runs 43.70–45.40 and 44.00–45.20); the read-only borrow's
plan alone 31.80 against 32.60 (31.10–32.30 and 32.10–33.00), a plan the corpus builds without
reaching a grant table; a plain future 1.70 against 1.75 and the primitive alone 1.45 against 1.55,
one and two milliseconds of about 30 on the doit's clock, on paths the slice does not change; every
other row within 1.4 %. `tx_costs --only rollback,detection --runs 5`, inside an attempt: the owned
rows — the first and the repeated owned write, the owned read — 980 against 987, 950 against 965 and
849 against 858 ms (+0.7 to +1.6 %), the empty transaction 872.5 against 852.5 ns an attempt; the
shared rows −1.3 to +3.3 %, the largest the `SharedStorage` write, 668 against 690 ms, and the `var`
class variable write, 650 against 670, neither reaching a grant table — within the runs' spread, 2
to 6 % within one build, that M8.0's notes recorded. The three checks, `family_costs --only scaling`
on fifteen workers, two runs each: G.5's 10 µs bodies outside a transaction 9.95× and 9.89× on
698a839, 10.40× and 10.26× on the slice, at least 8×; Q.2's 100 µs bodies inside one transaction
8.52× and 8.39×, 8.57× and 8.48×, at least 7×; G.5's 10 µs bodies inside one transaction 5.55× and
5.38×, 5.70× and 5.53×, at least 5× (D38).

**Departures**, each decided conservatively:

1. **A module of its own**, `grants/range_index.rs` beside `grants/access_queues.rs`: the tree and
   its tests are self-contained, and `grants.rs` keeps the rules.
2. **Treaps with a subtree's greatest end, not A11.1's `BTreeMap`**: the live ranges of one object
   may overlap, so the neighbours of a first slot do not suffice, and a `BTreeMap` allocates its
   nodes at insertion, where the acceptance must not allocate after step 2 (B.3; the tests install
   under the allocation guard).
3. **The index is keyed by identity hash across regions**, as M4's lists per hash were, not per
   region as A11.1's registration index is: every caller knows the target's hash, and the target
   confirms the region, since every range of a live grant lies in its grant's region
   (`footprint_valid_for`).
4. **The holders' lists** are beyond J row 4's words: their reservation was the admission's growth
   with the family in memory — k² entries — and part of what the brief asks a registration and a
   return to cost; reserved exactly and dropped at the last return.
5. **A grant of ranges only is in no region's list**, so the paths that need every grant of a
   region walk every grant for them, while the region has any (`ranged`): a request with a part
   that is not a range (a subtree lent beside lent ranges), an unregistration and a temporary
   footprint's release (`footprint_is_lent`, `footprint_lent_by`) and the diagnostics
   (`grants_of_region`, whose order is now the region's list, then the grants of ranges only by
   lease; no test pins the order). The access path never walks.
6. **Which grant a coordination or a family's refusal names** when several exclude an access: the
   first of the region's list, else the first in the index's order (the lowest first slot), where M4
   named the first of the region's list in installation order up to removals. Each is a grant that
   excludes the access: a waiter re-validates at the return (§4.16.6), and a family refusal's
   decider is one of the excluding positions, whose verdict holds while any of them is live (D.3).
7. **`PAIRWISE_DIRECT`, 16**: a plan of at most 16 requests keeps the pairwise loop, which costs
   less than the sweep's sorting there and leaves every small plan's path as it was. *Since
   2026-12-27* it is 16 parts and not only 16 requests, and the sweep looks subtrees up in a sorted
   list (ADR-018's amendment on what a large union costs).
8. **Found, not changed**: the acceptance clones a union's coverage into its grant
   (`install_grants`, WS-A6's), which allocates, so a plan lending a union has never been
   allocation-free at its acceptance; no test installed one under the guard (this slice's union
   test installs outside it). And a family of k subregion grants in one region still walks its k
   grants per access through the region's list, its admission comparing subtree requests in pairs:
   J row 4 names range grants; an index of subtree grants by root subdivision (an access walking its
   subdivision's ancestors) would serve such families.

**For A12.3** (the census and the reissue, `tables.rs`): the range index holds no tag and no oop,
so the census needs nothing from it; the grants' coverages name subdivisions (`Subtree`, `Fresh`,
`Range { sub }`) that live while the grant does — a region a grant names never retires, and a
subdivision with live range grants counts them —, so no reissued tag is named by a live grant.
`Subdivision.range_grants` counts the range parts installed over the subdivision, zero-length ones
included, through `subdivision_entry` (which promotes a batched record) at the acceptance and the
return, so a reissued tag's fresh record starts at 0. The registration index in `tables.rs`
(A11.1's `ranges`) is untouched. `tx_grants`' alias tests on a reissued tag meet the grant table as
before: a range grant is confirmed by its target's identity, a verdict by tag reads the tag's
subdivision record.

**Verification** (on the slice's tree merged with main 698a839; every run after the machine's
restart of 2026-10-29 22:13, the earlier runs, stopped with the spend limit, repeated):
`scripts/check.sh` green; the SUnit suite under each executor 1659 tests, 1572 passing and 87
skipped, main 698a839's counts and every test's outcome equal to its own — the slice adds no SUnit
test; its tests are `mt-authority`'s nine above —; the fault-injection build's 1659 under each
executor, 1616 passing, the 43 skipped D8.1's Level 0 skeletons ("needs WS-L1.1 (ADR-022 L)" and
its kin); `Conformance-Borrowing`, `Conformance-Allocation`, `Conformance-TransactionLocal` and
`Conformance-ClosedChildren`, 103 tests, over parallel seeds 1..100 and under
`MANYTALK_GC_STRESS=7` with each executor; the interleaving packages of the stage-6 gate, 152 tests,
over reference seeds 1..100, test for test as on 698a839; `tx_grants` (18), `tx_families` (8),
`lease_rows` (1) and `tx_stress` (26) in release, `tx_grants` and `tx_families` also under
`MANYTALK_GC_STRESS=7`. Again on the tree merged with main eea7c16 (slice WS-B8.1), after the
measurements, from 02:37 on 2026-10-30: `scripts/check.sh` green; the suite under each executor 1662
tests, 1575 passing and 87 skipped, test for test as on eea7c16; the fault-injection build's 1662
under each executor, 1619 passing, the same 43 skipped; the four packages' 103 tests over parallel
seeds 1..100 and under `MANYTALK_GC_STRESS=7` with each executor; the interleaving packages' 152
tests over reference seeds 1..100, test for test as on eea7c16; the release rows as above. Last on
the tree merged with main fce6c08 (slice WS-L1.1), from 03:05: the suite under each executor 1662
tests, 1575 passing and 87 skipped, and under `--level0` 1607 passing and 55 skipped (44 needing
the fault-injection build, 11 of `Conformance-LevelZero` WS-L1.2's or WS-D8.2's); the
fault-injection build's 1662 under each executor, 1619 passing and 43 skipped (32 needing
`--level0`, those 11); the interleaving packages' 152 tests over reference seeds 1..100 — each of
these test for test as main fce6c08's own builds, its fault-injection build included, answer it —;
the four packages' 103 tests over parallel seeds 1..100 and under `MANYTALK_GC_STRESS=7` with each
executor; the release rows as above; and `scripts/check.sh` green, its step of
`Conformance-LevelZero` under `--level0` included.

## Implementation notes of slice A12.1 (WS-A12, round 1)

Slice WS-A12.1 (J row 1, L.4, L.9's row A12.1; D38, D39, D40 question 4), 2026-10-29 and 30, on
main 9e0b819 (slice M8.0), merged with main 366a70a, 6bc9e11 and 698a839 (D42, slices WS-H2.1,
WS-D8.1 and WS-E9.0, D43 to D45), b6ca973 (ADR-023), eea7c16 (slice WS-B8.1), fce6c08 (slice
WS-L1.1) and e5922af (slice WS-A12.2), and measured on e5922af. It built D38's three levers for the
administrator's target row — G.5's 10 µs bodies inside one transaction on 15 workers under the
default window 16 — in J row 1's order, measured each by the rule (the row moves on 15 workers,
medians of 5, alternating; no row of `family_costs`, `tx_costs` or `sched_costs` slower beyond its
spread), and **keeps none**: none moves the row beyond its spread, and the forms that start more
members at once make it slower. Nothing of the runtime changes; D38's row stays at its check, at
least 5× (D40), measured at 5.74× on e5922af. The levers' code stays outside main on the branch
`a12.1-lever-switches` (f0dc5d6, the slice's tree merged with e5922af), as WS-A11.6's switches
stayed on `a11.6-idle-switches`.

**How it was measured.** Each lever was built behind an environment switch of one experimental
build, so that every arm runs the same binary — E.2's placement effects, up to 9 %, cannot separate
arms — and every arm's environment has the same size; main e5922af's own release binary ran beside
them as the base, all over the image it built from its corpus. The switch build with every lever
off read 173 ms against the base's 172 on 15 workers and 219 against 217 on 8. One hold of the
measuring lock, 04:26 to 04:40 on 2026-10-30, its first quiet reading at 04:26 (4.8 %), on the
machine the benches report as an Apple M4 Max with 16 hardware threads, 12 of them performance
cores; the arms alternating run by run, each run bracketed by two readings of total CPU (user and
sys in `top`'s second sample) and repeated once when a reading reached 5 % — 36 of 133 runs were,
12 kept after their second try (the desktop's own load), the unmarked readings 2.7 to 4.9 % —;
medians of 5, the window 32 of 3. No lever passed the rule's first half, so its second, the
benches' rows, was run against none. Beside the medians, two scratch builds never committed explain
them: a per-position timeline (each position stamped when made ready, claimed, started, handed in,
established and settled; per-thread counters of the drivers' and the members' events), and the
`profiling` build sampled by `/usr/bin/sample` for 3 s at a millisecond over twenty of the row's
operations.

**Where the time goes on the base.** In the timeline build with every lever off (187 and 189 ms an
operation, its marks' own cost included), per position, medians over 98 000 of each operation's
100 000: made ready to claimed 10.5 to 11.1 µs, claimed to started 0.2, started to handed in 14.7
(the body, 9.9 µs in the inline loop, with the member's start, attempt and hand-in), handed in to
established 2.0 to 2.2, established to settled 0.5; made ready to established 28 µs in the median
and 32 on average — the window keeps 17 positions in flight, so 100 000 positions take 188 ms. A
position waits 11 µs for a driver because the drivers are busy, not because workers lack: at an
establishment's request the operation has 11.2 to 11.6 live drivers of 15 and about 8 positions
ready (the request's count), while four workers sleep in the idle wait (27 % of the workers'
samples). K.4's request adds a driver only while the ready count exceeds the live drivers, so the
operation keeps the drivers its start leaves it — 63 to 103 drivers created in all for 100 000
positions; slice A11.4's "about 11 live drivers" — and the backlog of ready positions is what lets
every driver find work. 81 % of the members wait spinning for their
establishment (`await_establishment`, 19 % of the samples), 98 % of them settle unparked, 0.3 % of
all park; in the `profiling` build the acceptor's role costs 0.41 µs a position (2.7 % of the
samples), a member's materialisation 0.33.

**The numbers**, D38's row (`Transaction atomic: [ (1 to: 100000) parallelCollect: … ]`, 50
iterations a body), elapsed ms, medians of 5 with their range, and the speed-up over the arm's own
inline loop (975 to 991 ms):

| arm | 15 workers | 8 workers |
|---|---|---|
| main e5922af | 172 (169–175), 5.74× | 217 (213–224), 4.53× |
| the switch build, every lever off | 173 (171–178), 5.68× | 219 (218–222), 4.47× |
| (a) drivers waiting, at most 2 an operation, 20 µs | 174 (172–192), 5.65× | 220 (218–223), 4.45× |
| (a) as above, with (c) | 170 (168–186), 5.76× | 215 (214–221), 4.54× |
| (a) 15 waiting, 200 µs, with (c) | 172 (166–224), 5.68× | 216 (215–220), 4.58× |
| (a) supply raised while none waits, 15 waiting, 200 µs, with (c) | 268 (261–273), 3.65× | 218 (214–226), 4.45× |
| (a) supply raised at every establishment, 15 waiting, 20 µs, with (c) | 339 (321–358), 2.89× | 217 (213–220), 4.55× |
| (b) settled by the establisher, no wait spinning | 195 (193–198), 5.08× | 207 (204–208), 4.75× |
| (b) settled by the establisher, the wait spinning kept | 172 (170–185), 5.67× | 221 (217–226), 4.45× |
| (c) the claim word | 171 (166–184), 5.80× | 216 (214–226), 4.54× |

Under the window 32 instead of 16, 15 workers, medians of 3: main 213 ms (4.57×), (c) 210, (a)'s
supply raised while none waits 259 — a wider window is slower, as slice A11.4 found.

**(a) The drivers' supply.** Built: a transactional operation's driver whose claim finds nothing
ready waits on the operation (`Executor::claim_family_position`) — polling a ready count the
ledger publishes beside the positions' states, without the scope slab's lock, through the
worker's operation cache —, and claims as soon as a position is ready. What bounds the wait: its
time (20 µs, 200 µs in a variant) from the first claim that found nothing; the number of an
operation's drivers waiting at once (2, 4 or 15); anything else waiting for the worker
(`Scheduler::may_run_on`: its deque, or the pool's injection queue with no idle worker — so no
helper entry, H.4, and no woken member waits behind a waiting driver); the worker's attention word,
a world stop acknowledged at the wait (a driver holds no oop but its interpreter's roots); and the
operation's end, once no position is left unclaimed. An idle pool pays nothing: only a live
operation's drivers wait, on their own workers. Beside it the supply: an establishment that makes
a position ready requests the admission's supply, `min(window + 1, pool workers)` — 15 here —,
instead of the ready count; or the same only while no driver of the operation waits. **Not kept.**
With K.4's supply the waiting drivers change nothing: the live drivers stay busy, so a claim
rarely finds nothing (50 to 66 waits in 100 000 positions) and the positions still wait for a busy
driver. The supply raised at every establishment churns drivers — 54 546 and 67 988 created for
100 000 positions, a waiting driver's wait ended 72 000 to 90 000 times by an entry queued for its
worker — and the row takes twice as long. Raised only while none waits, with long waits, the
operation keeps 15 drivers without churn and every position is claimed at once (made ready to
claimed 0.5 µs), and the row is slower still than K.4's, 268 ms: with every member starting as its
position becomes ready, the members' starts meet the acceptor's establishments on the family's
shared structures. Per position, in the `profiling` build, the acceptor's work rises from 0.41
to 1.45 µs — the relabel of the member's chunks from 0.06 to 0.35 (eight times the samples in the
chunk table's lock, which every member's hand-in also takes to end its attempt, and its
allocations to open chunks), the wakes of parked members from 0.03 to 0.31, the scope record's
establishment from 0.05 to 0.13 — and a member's materialisation from 0.33 to 1.62 µs
(`begin_member`: the member's record three times the samples, `start_running`, which reads the
frontier under the member's slot stripe, nine times); an establishment comes every 2.8 µs on
average instead of every 1.8, the members finishing ahead of the frontier wait out the 30 µs spin
and park (90 000 of 100 000), and each waits 2 to 3 ms after its establishment for a worker to
settle it. On 8 workers, where the pool's workers bind (8 live drivers of 8, made ready to claimed
20 µs in both), no form moves the row.

**(b) The members' wait.** Built: a member whose hand-in does not establish its own position parks
at once, its slot marked parked, and the establishment that takes the mark settles it — after the
acceptor's tenure (at most 32 a tenure, beyond which it is woken as before) or in the owner's step
— without waking it: `Scheduler::take_waiting` moves its slot from `Waiting` to `Running` by a
compare-and-swap (a wake that comes later is remembered as for any running process; one that came
first wins, and the member settles itself), and the establisher finishes its boundary frame, makes
its settlement as the executor makes a family member's, keeps its native process and forgets its
slot. A variant kept the wait spinning and settled only the members that parked. **Not kept**: on
15 workers the row is slower, 195 ms against 172 — the settlements, 4 to 6 µs after their
establishment, run on the establishing member's worker, the driver of the next position, while the
serial establishment binds —, and the variant leaves it where it was (172); on 8 workers, where
the workers bind, a worker freed from its member's wait gains 4.6 % (207 against 217), which the
rule, reading 15 workers, does not count. The model was not extended: the step's protocol — the
establishment, the frontier, the turn flags, who is woken when — did not change, only which worker
runs a parked member's settlement, which the model abstracts (a member waiting for its
establishment is enabled once its slot is established); with nothing kept, `family_model` is
main's.

**(c) Lock-free claims.** Built: a transactional collection that no sequential lending chains is
claimed through a claim word of its operation's shared states (`mt_ledger::MemberStates::claim`):
`next`, the next position to claim, and `limit`, the window's end, on a cache line of their own; a
claim moves `next` below `limit` by a compare-and-swap, then the position's state from `Ready` to
`Running` by another, which a cancellation's own compare-and-swap to `Cancelled` either precedes
(the position passed over as settled without running) or follows (the cancellation waking it as a
running member); the window's opening raises `limit` after the states it makes `Ready`; positions
are claimed in ascending order, as the ready stack gave them; reductions and chained collections
kept the stack. Its stress test claimed with four drivers against the establisher opening the
window one position at a time, the drivers retiring as `retire_driver` has them and a
cancellation every third round, over 96 rounds of windows 0, 1, 3 and 16. **Not kept**: 171 ms
against 172 and 216 against 217 on 8 workers, within the runs' spread — the slab's lock was never
the bound (0.4 % of the workers' samples wait on any lock in the kernel) —, so ADR-015 §2 gains no
hand-over.

**The bound that remains.** The row is the window's 17 positions over each position's time in
flight, about 30 µs, of which 11 are the wait for a free driver; every lever that shortens that
wait starts the members sooner and makes the family's serial establishment dearer, because a
member's start and the acceptor's establishment then contend on the family's shared structures —
the chunk table's lock (the members' hand-ins and allocations, the established member's chunks
relabelled into the parent's label), the slot stripes, the scope record, the wakes of the members
that park when they run ahead. On K.4's supply the lag between a position's readiness and its
claim keeps them apart; a wider window adds the same contention. The next lever is therefore not
the supply but the establishment's own shared structures: the member's chunks relabelled without
the chunk table's lock (a family's or a worker's own list), a member's start reading no line the
acceptor writes, a parked member's wake off the acceptor's tenure.

**A10.2's departure 1** (J row 11, recorded only: a sequential regrant that waits parks the
materialised member at its start), on the slice's tree, whose runtime is main e5922af's, in two
holds of the lock at 05:11 to 05:17, medians of 5: 2 000 members of one `parallelDo:` inside one
transaction, each sequentially lent one `SharedStorage` (`BorrowRequest sequential:`) and writing
it, take 25 ms on 15 workers (12.5 µs a member) and 8 ms on one (4 µs) alone, and 32 ms (16 µs)
and 138 ms (69 µs) beside an ordinary task that loops writes to the same storage outside the
transaction, whose pending write each regrant waits out, parking its member: on fifteen workers
the departure costs 3.5 µs a member; on one, each park waits for the writer's turn on the only
worker.

**The cold and the warm shape** (three operations in one process, the first the cold one, the
others warm; the same holds, medians of 5): on 15 workers the first operation takes 169 ms
(166–173), 5.76× over the inline loop's 973, and the later ones 170.5 ms (163–182), 5.71×; on 8
workers 214 ms (212–223), 4.61×, and 210 ms (201–217), 4.70×. On this tree the row's cold shape is
its warm shape within the runs' spread.

**The three checks** on the slice's tree, `family_costs --only scaling --workers 15`, two runs, each
the median of 3 (the second marked by its last reading, 5.2 %, and agreeing): G.5's 10 µs bodies
outside a transaction 9.93× and 10.40×, at least 8×; Q.2's 100 µs bodies inside one transaction
8.90× and 9.03×, at least 7×; G.5's 10 µs bodies inside one transaction 5.60× and 5.61×, at least
5× (D38) — the release tree's 10.26×, 8.81× and 5.72× (WS-P1.4).

**Departures**, each decided conservatively:

1. No lever is kept: the slice's tree changes no runtime crate (`git diff main -- crates/` is
   empty); the levers' code is on `a12.1-lever-switches`, whose switches no commit on main keeps.
2. The levers were measured as switches of one build, the base's own binary beside them, rather
   than as one build a lever: the switch build with every lever off measured the base's row within
   its spread, and the arms cannot differ by placement (E.2).
3. J row 1's "raised from `min(window + 1, pool_workers)` toward the pool's workers": on the row,
   `min(17, 15)` is the pool's 15, which the admission requests already; what A11.2's K.4 requests
   at an establishment is the ready count, so the lever raised that to the admission's supply.
4. (b) was built for both establishers, the members holding the acceptor's role and the owner: in
   A11.2's family the members make nearly every establishment, and settling only in the owner's
   step would leave the row's members as they were.
5. The timeline and the counters come from an instrumented scratch build: under its marks the arm
   of 15 waiting drivers and 200 µs claimed every position at once in each of its runs (280 and
   284 ms), uninstrumented in one run of five (224 ms); the explanations above use the arm whose
   claims are prompt in every run, raised while none waits.

**For A12.3 and P2.2.** Nothing of the runtime changed: no table, no collector path, no hand-over,
no driver function; A12.3 starts from main's tables and P2.2 reads its kernels on main's scheduler,
whose drivers never wait. For P2.2's reading: on D38's row the operation's idle workers sleep in
the idle wait (27 % of the samples), and a pool whose workers are all busy makes the family's
serial establishment dearer, so a helper that takes an idle worker from a transactional
operation's pool may cost the operation more than the worker's time.

**Verification.** The slice's tree is main e5922af's code with these documents — `git diff main --
crates/` is empty, so the suites, the fault-injection build, the seeds, the interleavings and
`family_model` are main's, which the merge of slice WS-A12.2 verified —; `scripts/check.sh` green
on it (06:24 to 06:41 on 2026-10-30), its step of `Conformance-LevelZero` under `--level0` and its
documentation check included. The forms measured above were verified before they were measured,
on the switch build merged with main 698a839 with every lever on: the SUnit suite under each
executor, 1659 tests, 1572 passing and 87 skipped, test for test as main 698a839's own builds; the
transaction and closed-children selection (`Conformance-ClosedChildren`,
`Conformance-Transactions`, `Conformance-TransactionLocal`, examples 24 and 25) over parallel seeds
1..100 with the supply raised, 15 waiting drivers and the claim word, 293 tests, 278 passing and 15
skipped, and under `MANYTALK_GC_STRESS` with each executor, 109 tests, 105 passing and 4 skipped;
the interleaving packages over reference seeds 1..100, 152 of 152; `mt-ledger`'s tests with the
claim word's two, and `mt-sched`'s with `take_waiting`'s.

## Implementation notes of slice P2.1 (WS-P2, round 1)

Slice WS-P2.1 (L.4; G.1–G.4, J row 2, L.9's row P2.1; D40 question 4) on main 9e0b819, the merge of
slice M8.0, merged with main 366a70a and 6bc9e11 (documents only), 698a839 (slices WS-D8.1 and
WS-E9.0), b6ca973 (ADR-023, documents only), eea7c16 (slice WS-B8.1), fce6c08 (slice WS-L1.1),
e5922af (slice WS-A12.2) and 77e3f56 (slice WS-A12.1, documents only) before its verification: M8's
measuring stream in round 1. It builds M8's two instruments and measures; it changes no runtime
code, and its measurements stay on 9e0b819, which RESULTS.md's section says. What landed, with the
exact names:

- **`crates/mt-conformance/benches/level0_costs.rs`** (`harness = false`, a `[[bench]]` of
  `mt-conformance`; compiled by `scripts/check.sh`, never run by it): G.1's seven sections —
  `attempt`, `handoff`, `idle`, `thrash`, `kernels`, `collect`, `corpus` — every program written
  as the doits `manytalk run [--level0] [--workers N]` evaluates, the flag on against the flag off
  alternating run by run (the first of a pair alternating round by round), one warm-up of each.
  Every doit first defines the bench's class `Level0Bench` at run time — `Behavior primDefine:`
  with its header (category `Level0-Bench`), sealed and bound, every method compiled by `Compiler
  compile:in:classified:` and installed with `addSelector:withMethod:` (ADR-021 B.1, C.3) —, then
  times its loop with `SystemClock monotonicMillis`, checks its result and answers `{ ms }`
  followed by the deltas of `RuntimeDiagnostics levelZero`'s fourteen counts over the loop (N.1's
  order). Options: `--only`, `--workers a,b,…` (the parallel worker counts of `attempt` 1,15,
  `thrash` 15, `kernels` 1,4,8,15 beside the reference executor, `collect` 1,15; `handoff` on
  15), `--runs N`, `--pads a,b,…` (`idle`'s environment sizes, default 0, 1 280 and 2 560 bytes),
  `--build NAME=MANYTALK,IMAGE` (repeated: every section on every build, alternating),
  `--manytalk`, `--image`, `--quick`. Each section prints the candidacy summaries
  (`summary::candidacy`, B.3) of the methods its rows send — this tree's corpus planned
  in-process (`mt_boot::plan_corpus`), the bench's sources compiled by `mt-compiler` — with what
  C.1 and H.2's defaults make of each send (rejected by the summary, not admitted, under the
  predictor's floor, a candidate), and says under its table whether anything speculated.
- **`family_costs --only scaling --warm`** (J row 2): after the cold table, "The checks warm:
  three operations in one process, the first discarded" — `g5_warm`, the cold doit's inline loop
  and then three operations at the doit's top level (the check's own shape: A11.6 found the
  operation's place in the doit moving it by a quarter), on the section's worker counts from 8 up;
  per check the inline loop, the first operation, operations 2 and 3 pooled over the runs
  (`middle`, the median of an even count the mean of its two middle values), the first
  operation's speed-up, the later two's, and the cold table's row beside them. `support::Args`
  reads `--warm` as a flag without a value, as `--quick`.
- **`tools/baseline_check.py`**: `warm_column`, `warm_beside` and `parse_bench_warm` — a checks
  table's column whose header begins with `warm`, and a `--warm` bench output's warm table, are
  reported beside each check ("…: 10.17× passes; warm 10.48× beside it (reported, not a
  criterion: D40 question 4)"), never checked; merged with WS-D8.1's machine line and
  release-machine rule, both kept. `tools/tests/test_baseline_check.py` covers a section without
  the column (the cold numbers alone, as before), with it (the warm number beside each check, a
  cold number under its criterion failing whatever the warm one, a warm cell without a number),
  and the bench's warm table (the 15-worker rows reported, the 8-worker ones not, the criterion
  the cold rows').

**The method as run.** Pass 1 measured on 2026-10-29 and 2026-10-30 in eight holds of the measuring
lock (`hold.py` in the slice's scratch directory: the lock taken with `O_EXCL`, a quiet reading
within 25 minutes, every command from a quiet reading of its own, a command repeated up to three
times a hold when a section was marked, at most 60 minutes a hold by the commands' estimates, ten
minutes between holds). The first day's holds were cut short by the machine's load (the first found
no quiet reading in 25 minutes), shared with the slices measuring beside this one, and stopped for
the administrator's account switch; the restart wiped the scratch directory, so every number not yet
in `RESULTS.md` was measured again on the second day, on the same trees built again byte for byte.
The builds: 9e0b819 (M8.0's merge) and 9b2c121 (the release tree) as release builds of `git
archive`s in target directories of their own, each over the image it built; e4b4bfb as C.1's base;
e773b04's benches (this slice's, over 9e0b819's crates). Nothing merged into the branch after
9e0b819 is in a measured binary, as `RESULTS.md`'s section says.

**The holds** (each one's commands, readings and repeats in `RESULTS.md`'s holds table): 1,
2026-10-29 14:25–14:50, no quiet reading in 25 minutes; 2, 15:40–15:58, the checks and `scaling
--warm` marked; 3, 16:57–17:47, the `idle` row, C.1's loop at 0 and 2 560 bytes and one check's row;
4, 18:27–18:46, `tx_costs` and `g5`, stopped for the administrator's account switch; 5, 2026-10-30
03:57–04:20, the checks cold and warm, the loop at 1 280 bytes, `scaling --warm`, `tm_costs` on both
trees, `commit_clock` but one section, the families' conflict, recovery and tm-level rows; 6,
04:41–05:08, that section, the families' layers, members, reads and parks, `sched_costs`' seven
programs; 7, 05:18–06:05, the checks over two more environment sizes, the members, round trips and
publications beside the release tree, `gc_costs`, the horizon, the soak's wall time on both trees,
`level0_costs`' other sections and, at its end, E.4 (a)'s counts; 8, 06:15–06:19, the release tree's
second `members` and `futures-loops`. Every marked command ran again, in its hold or a later one,
until its sections were quiet; none was dropped.

**The numbers at a glance** (`RESULTS.md`, "ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0
base (9e0b819)"): the three checks on 15 workers 9.99×, 8.41× and 5.76× (criteria 8×, 7×, 5×; the
release tree beside them 10.22×, 8.71×, 5.90×), **warm 10.73×, 8.57× and 5.76×** (operations 2 and 3
of three in one process; reported, not a criterion); every check holding at three sizes of the
environment. C.1's `Plain` loop 11.0–11.6 % below e4b4bfb, within 1.5 % of the release tree's. An
empty transaction 0.85 µs; a transactional read 13.2 ns a binding; a member 0.89 µs on one worker
(window 16); a retry 0.12 µs + 2.3 ns an undo entry; D.8's rule keeps the tick; a re-execution
86.4 µs; an exported failure 14.25 µs; 0.31–0.35 ms of pause per MB live, 10.9 % of the soak's
tests; the soak 1.97 s a seed, the tag budget's horizon 1.4 hours of allocating callbacks on 15
workers and 279 hours of soaking. The `idle` row: the flag on costs +0.69 % on C.1's loop verbatim,
+0.28 % over a rejected method, −0.31 % over a pure one under the floor (medians of three sizes;
G.5's rule ii allows 2 %).

**What moved against P1.4, and why** (`RESULTS.md`, "What moved against P1.4, and why where it can
be told"): (1) G.5's inline loops run 2.3 to 7.3 % faster on M8.0 than on the release tree at three
sizes of the environment while its operations take the same time, so every speed-up over an inline
loop reads lower — the checks 9.99×, 8.41× and 5.76× against the release tree's 10.22×, 8.71× and
5.90× beside them (P1.4's section 10.26×, 8.81×, 5.72×) —: the binary's code (M8.0's `run_for` keeps
its `Plain` arm and adds the skeleton modes out of line, the binary 35 680 bytes larger), not a
stack offset; not located further. (2) C.1's `Plain` loop does not move, within 1.5 % of the release
tree's at three sizes: `run_for`'s test and the barrier's `GUARDED` constant cost the dispatch
nothing measurable. (3) A member inside a transaction costs about 0.05 µs more (6 % of its overhead)
where M4's invocation costs the same: once a member, not located. (4) The round trips' and the
publications' drift against P1.3, 4 to 8 %, is the session's: beside the release tree in the same
holds they read the same within 0.3 µs. (5) Everything else reads P1.3's or the release tree's
within its noise; the parks keep their growth with the family's size, which slice A12.2 removes.

**`tools/baseline_check.py` on the section**: green where the section's tree is — on a temporary
branch at 9e0b819 carrying this branch's `RESULTS.md` and tool, "the §34.4 baseline is present,
measured on this tree, every check holds": the commit an ancestor of `HEAD` with nothing measured
changed since, the release machine's paragraph, all nine categories, the checks 9.99×, 8.41× and
5.76× passing with the warm 10.73×, 8.57× and 5.76× reported beside them. With `--with-benches` (the
slice's last window, 2026-10-30 07:02–07:15, the lock taken and released by the tool, the release
build up to date), the gate's rerun of `family_costs --runs 3 --only scaling` on 9e0b819 read 9.71×,
8.81× and 5.81×, its section marked at its opening reading (8.0 %), and repeated from a quiet
reading (3.9 / 3.5 %) 9.85×, 8.88× and 5.69×: every check passes, the verdict green both times. On
this branch, and on main after the merge, the same run answers "re-measure": the slices merged after
9e0b819 (WS-L1.1, WS-A12.2, WS-B8.1, WS-D8.1, WS-E9.0) changed 108 files under `*.rs`, `Cargo.*`,
`corpus/` and `web/`, as the tool's contract item 2 means it to — the release's own pass (P2.3)
measures the tree it releases.

**Departures.** (1) The pass's first day lost its scratch directory to the machine's restart; its
quiet rows were already in `RESULTS.md` and are kept with their times, the rest measured again. (2)
The counts (E.4 a) ran under the lock at the end of Hold 7, without quiet readings — counts do not
depend on the load —, instead of between holds with the lock free, so that no other slice's
measurement met them. (3) Rows beyond P1.3's commands, added when Hold 6's comparisons across
sessions moved: the checks over two more environment sizes and the members, round trips and
publications alternating with the release tree. (4) `level0_costs`' `kernels` and `corpus` ran once
in their `--quick` form — nothing speculates on 9e0b819 —; P2.2 runs them whole. (5)
`TaskSchedulingTest`'s 9 tests are not counted in the horizon's composition, as in every pass; on
M8.0 its run ended with an unhandled `MessageNotUnderstood`, where the release tree's did not reach
`run`'s step budget. (6) The in-process family rows ran in e773b04's bench binary, whose
`family_costs` carries the warm table's code, so their layout is not P1.3's.

**For P2.2 and P2.3.** `level0_costs` as built: `--only` over the seven sections (`attempt`,
`handoff`, `idle`, `thrash`, `kernels`, `collect`, `corpus`), `--workers a,b,…` (defaults: `attempt`
1,15; `thrash` 15; `kernels` 1,4,8,15 and the reference executor; `collect` 1,15; `handoff` on 15
only), `--runs N` (5), `--pads a,b,…` (`idle`; 0, 1 280 and 2 560 bytes), `--build
NAME=MANYTALK,IMAGE` repeated (every section on every build, alternating run by run), `--manytalk`,
`--image`, `--quick`. Every doit defines `Level0Bench` at run time and answers `{ ms }` and the
deltas of `RuntimeDiagnostics levelZero`'s fourteen counts in N.1's order, so the bench needs an
image whose façade answers fifteen fields (M8.0's does). Each section prints the candidacy summaries
of the methods it sends and says under its table whether anything speculated; on 9e0b819 nothing
does. A frame issues at most eight attempts (L1.1's notes), so the kernels' sends sit in a method of
their own, as G.1 has them. Compare builds with `--build`, the flag on and off alternating inside
each build. The baseline's warm table: `family_costs --only scaling --warm`. This section's checks
table carries a `warm` column, which `baseline_check.py` reports beside each check.

**Verification**: `scripts/check.sh` green on the branch merged with main 77e3f56 (2026-10-30
07:19–07:35: fmt, build, the workspace's tests, clippy with and without `barrier-stats`, doc, the
corpus's lint, `Conformance-LevelZero` under `--level0` with both executors — 43 tests, 32 passing
and 11 skipped each —, the conformance matrix's 307 requirements, the documents' links, the embedded
assets and the tools' 263 tests, `test_baseline_check.py`'s among them); `tools/baseline_check.py`
green on the section at 9e0b819, with and without `--with-benches` (above); every table's rows from
quiet sections, each measured row's readings in `RESULTS.md`'s holds table; nothing of the slice
runs and the measuring lock is free.

## Implementation notes of slice B8.2 (WS-B8, round 2)

Slice WS-B8.2 (2026-10-30; a hand-over of round 1, slice E9.0's departure 9) on main cfc388f: the
in-image compiler's literals in time linear in their length whatever their characters, in
`corpus/Kernel-Compiler` and its tests. No crate changes and no version touched (bytecode 2, image
format 1, runtime layout 9); the parse tree's values and the compiled methods are the same byte for
byte (the fixpoint below).

**The paths found**, each timed on a synthetic source before it was changed (`Parser
parseMethod:` in the image through `manytalk run`; data taken outside a hold, the machine read at 3
to 10 % between the runs; the sizes are a literal's bytes, the times an ASCII literal's and then
one's whose first character is é):

- `Parser >> unquote:`, every string literal and quoted symbol: the token's text decoded to a
  String, then `copyFrom: 2 to: size - 1` (ValueSequence's: an `at:` per character into an
  OrderedCollection, rebuilt through a StringBuilder), `includesSubstring:` of a doubled quote (an
  `at:` per position) and, when there is one, `do:` (an `at:` per character). A String of the ASCII
  kind answers `at:` in O(1); any other decodes up to the index unless the bytes before it are ASCII
  (`char_at`'s prefix check, slice A11.3), so a literal whose first character is not ASCII paid
  O(L²): 4, 8 and 16 KB took 10/17, 20/50 and 41/159 ms, with a doubled quote every 64 bytes 11/19,
  23/55 and 46/174 ms.
- `Parser >> symbolBodyOf:`, every symbol literal: the hashes dropped by `at:`, the rest copied
  with `copyFrom:to:` and a quoted body unquoted: a symbol of letters 10/14, 21/37 and 41/101 ms, a
  quoted one with doubled quotes 19/32, 39/87 and 78/264 ms.
- Beyond the parser, `CodeGenerator >> keyOfString:` and `keyOfSymbol:`, the literal frame's sharing
  key of every String and Symbol literal and of every selector: the literal joined to its kind and
  size with `,`, which `ValueSequence` implements by enumerating both operands with `do:`: 8/12,
  17/32 and 33/94 ms. On `WebAssets` it was a third of the in-image compile: the model of
  `mtBrowserJs` (97 KB in twelve literals) took 915 ms, its parse 587.
- Linear already, and unchanged: a comment (the scanner's byte scan, `indexOfByte:from:`; the tree
  keeps its span), 1 to 6 ms at 4 to 16 KB with é or without; a character literal
  (`codePointAt:`); a number (ASCII); the scanner's walk over the bytes of `asByteArray`
  (`ByteArray >> at:` is `basicAt:`, O(1)). `Scanner >> currentToken` counts its line and column
  from the source's start, so `tokensOf:` is quadratic in the tokens of one source whatever their
  characters; only the tests and `ClassDefinitionReader`'s short declaration texts call it.
- The token's text (`Scanner >> textFrom:to:`, `ByteArray >> decodeUtf8From:to:`) is linear in the
  token and blind to its characters, but the primitive `bytesDecodeUtf8` (WS-A's
  `crates/mt-interp/src/primitives/text.rs`) copies its receiver whole (`app_bytes`) before it
  decodes the range, so every token's text costs a copy of the method's source: sources of 32, 64
  and 128 KB of two-byte tokens parsed in 138, 283 and 650 ms, 15 % above linear at the largest.
  The corpus's methods average about 420 bytes and `WebAssets`' longest holds some forty tokens;
  reading the receiver in place (`app_bytes_in`, as `stringAt` and `stringSize` read it) would
  remove the copy. Not built: another stream's file, which nothing in the corpus pays for.
- The Rust compiler: the lexer finds a quote with `str::find`, `parser::unquote` is one
  `str::replace` and a token's text a slice, so it is linear. `Compiler primCompile:in:classified:`
  over a string literal and over a quoted symbol of 64 KB, 256 KB and 1 MB (é first, a doubled
  quote every 64 bytes): 0, 1 and 3 ms. `mt-syntax` and `mt-compiler` are unchanged.

**The representation: the scanner's bytes.** The Scanner holds the source's UTF-8 encoding, the
ByteArray whose offsets the tokens carry, and a quote (39) and a hash (35) are bytes no multi-byte
sequence contains: the bytes between a literal's quotes, the second quote of each doubled pair
dropped, decode to exactly the characters the decoded text gave unquoted. `Scanner >>
unquotedFrom:to:` scans for the first quote after the opening one; when it is the closing quote the
value is one `decodeUtf8From:to:` of the bytes between them, in place, and otherwise
`unquotedBytesFrom:to:` copies the bytes once into a `ByteBuffer` of the literal's length, the
pair's second quote dropped, and decodes the buffer once. `symbolBodyFrom:to:` skips the hash bytes
and unquotes a quoted body the same way, or decodes the rest once. `Parser >> literal` takes a
string's and a symbol's value from them; `unquote:` and `symbolBodyOf:`, which had no other sender,
are removed. The keys are written into a `StringBuilder`, whose primitive `nextPutAll:` appends each
part whole: the same Strings, so equal literals share the same slots. The alternative measured
beside the copy — the segments between doubled quotes decoded from the source's bytes and appended
to a StringBuilder — is a little cheaper on literals with few doubled quotes (64 KB with one every
64 bytes: 26 against 33 ms) but pays the decode's whole copy once per segment, so a literal dense in
doubled quotes stayed quadratic (one every other byte: 83 ms at 64 KB, 272 at 128 KB, where the copy
took 49 and 97); the copy is linear whatever the literal and builds the value once. Its loop sends
`basicAt:` and `basicAt:put:` itself, a third cheaper than `at:` and `at:put:` (31 against 48 ms at
64 KB).

**After** (data as before, the same sources): a string literal 2/3, 5/6 and 12/12 ms at 4, 8 and
16 KB, with doubled quotes 3/4, 6/7 and 13/14; a symbol 2/2, 4/5 and 10/11; a quoted symbol with
doubled quotes 3/3, 7/7 and 14/14; the keys at most 1 ms; the comment and the tokens as before.
`WebAssets`' nine assets parse in 254 ms where they took 1773 and compile to their models in 278
where they took 2832 (`mtBrowserJs` 80 and 89 ms); `manytalk verify corpus --fixpoint --package
Web-Assets` 0.51 s where it took 3.09; the whole corpus's fixpoint on 15 workers 16.8 s where it
took 18.7. `CorpusParseTest`, one run each: 9.4 s where it took 11.7, `testParsesClassGroup16`
0.59 s where it took 2.15 (and the hold, below).

**The hold** (the integrator's window on 2026-10-30, the measuring lock taken at 11:37:38 and
released at 12:14:55; single-core release runs of cfc388f's image against the slice's, alternating
run by run, each run bracketed by readings). The machine read 23 to 27 % for fifteen minutes, then
4.97 % once and 4.4 to 11.3 % from then on: 52 of the 56 runs were marked at a bracket and repeated
up to three times, and the repeats used the window — the script's deadline ended it after the first
round, before `CorpusParseTest` and the fixpoint over `Web-Assets` had a run. The numbers are data,
then, as the integrator's terms have it; a run's attempts agree within 2 % but for the slice's first
64 KB string (62 against 52 and 53 ms). Medians of each run's attempts, cfc388f against the slice,
in ms: a string literal (é first, a doubled quote every 64 bytes) 185/13 at 16 KB and 2301/53 at
64 KB; a quoted symbol 290/14 and 3494/52; a symbol 104/10 and 1164/39; a comment 5/5 and 22/23;
`keyOfString:` 104/0 and 1181/0. `CorpusParseTest` keeps the numbers taken outside the hold, two
runs each: the eighteen tests 11.7 and 12.2 s on cfc388f against 9.4 and 9.7 s on the slice,
`testParsesClassGroup16` 2.15 and 2.27 s against 0.59 and 0.60 s, every other group 3 to 25 %
faster (group 3 1.06 and 1.10 s against 0.80 and 0.82); the fixpoint over `Web-Assets` 3.09 and
3.32 s against 0.51 and 0.53 s.

**Tests**, three in `Kernel-Compiler-Tests`. `ParserTest >>
testQuotedLiteralsAreDecodedFromTheBytes`: doubled quotes alone, first, last and adjacent,
characters of two, three and four bytes beside them, the empty literal, quoted and plain symbols
with their hashes, a literal array, and 8 KB literals beginning with é or a, each value byte for
byte the expected text and of the ASCII kind exactly when its bytes are ASCII. `ParserTest >>
testLongLiteralsParseInTimeLinearInTheirLength`: a method holding a comment, a string literal, a
quoted symbol and a symbol of 64 KB each, each beginning with é and the quoted ones with a doubled
quote every 64 bytes (`ParserTest class >> literalsSourceOf:`), parses within 2.5 times what 64
methods of 1 KB take together, the same bytes, the best of three rounds with the collections' pauses
subtracted (`bestOf:large:small:`, as BorrowTest subtracts them): about 0.94 on the slice, 7.7 on
cfc388f (7284 against 949 ms, data).
`MethodCompilerTest >> testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime`: the
synthetic sources of 8 KB and of 64 bytes compile in the image to the model of the Rust compiler's
method (`Recompiler compare:with:`, the fixpoint's comparison of the literals and their kinds), and
a method of a 64 KB string literal and a 64 KB symbol (`keysSourceOf:`) compiles within 2.5 times
what 64 methods of 1 KB take: about 0.6 on the slice, 7.6 on cfc388f (6780 against 890 ms). The
bound is a ratio of two sizes of the same bytes, not a time limit: a loaded machine slows both sides
alike, and the best of three rounds drops a disturbed one. The three take about 1.95 s under each
executor, less than `CorpusParseTest` saves. The golden tests are unchanged.

**Verification** on the slice's tree at cfc388f, its release binary and a fresh image:
`manytalk verify corpus <image> --fixpoint` over the whole corpus 6584 methods, 7296 blocks and 0
differences under each executor (16.8 s on 15 workers, 65.8 s under the reference executor); `cargo
test -p mt-boot --test corpus` green; the suite under each executor 1665 tests, 1578 passing and 87
skipped — cfc388f's 1662, 1575 and 87 and the three new tests —, and with `--level0` 1610 passing
and 55 skipped (1607 and 55, and the three); the fault-injection build 1622 passing and 43 skipped
under each executor (1619 and 43, and the three); `manytalk lint corpus` without a finding over 6584
methods; `scripts/check.sh` green.

**Departures.** (1) Beyond the scanner and the parser, the code generator's two keys: the in-image
compiler's handling of a literal, which the fixpoint over `WebAssets` paid for a third of its time.
(2) Two paths found and left: `tokensOf:`'s line and column per token (tests and declaration texts
only, any characters) and the decode primitive's whole copy (another stream's file; nothing in the
corpus pays for it). (3) The web texts — `web/EMBED.md`, the comment in `web/embed.py` and the
`join:` comment it generates into `WebAssets` — still say that the image's parser takes quadratic
time; they are WS-E9's, a wording change with `embed.py`'s regeneration, and the 8 KB cut stays as
the brief asks. (4) The tests' synthetic sources are built on `ParserTest`'s class side, which
`MethodCompilerTest` shares, with BorrowTest's subtraction of the collections' pauses.

**For the other slices.** WS-W1.1 (`ClassDefinitionReader`): its quoted strings already decode the
segments between doubled quotes from the bytes, linear but for the decode's copy per segment;
nothing of it changed. WS-E9.x: the three web texts above. WS-A: `bytesDecodeUtf8`'s copy of its
receiver. The new selectors: `Scanner >> unquotedFrom:to:`, `unquotedBytesFrom:to:` and
`symbolBodyFrom:to:` (the offsets a token's span, 0-based and half-open); `ParserTest class >>
literalsSourceOf:`, `keysSourceOf:`, `literalText:first:`, `symbolText:`,
`millisecondsWithoutPausesToRun:` and `bestOf:large:small:`. Removed: `Parser >> unquote:` and
`symbolBodyOf:`.

## Implementation notes of slice E9.1 (WS-E9, round 2)

Slice WS-E9.1 (J row 7; L.5, L.7 and L.9's row E9.1; D40 question 7, E9.1 as tabled) on main
cfc388f, merged with main 5c5bc52 (slices WS-B8.2 and WS-W1.1) before its final verification:
`inspect`'s registry built once, the selector index `PackageManager` maintains, the tool operations
`code.implementors` and `code.senders` and the browser's method menu. No primitive, no runtime
crate, no layout, bytecode or image-format change; nothing of it speculates. What landed, with the
exact names:

- **`inspect`'s registry once — and where its time was.** `crates/manytalk/src/cli.rs` (the
  integrator's file, its own commit 582ab20): `primitive_is_implemented(registry, name)` takes the
  registry, which `inspect` builds once (`session::primitive_registry`) instead of once a name.
  Measured first, as the brief asked: that alone saves some 40 ms of a debug build's 12.5 s — a
  registry costs about 0.17 ms to build —, because the time was elsewhere:
  `mt_boot::ImageView::primitive_names` (`crates/mt-boot/src/inspect.rs`, WS-B's file, its own
  commit 8e8d4ef) looked every selector of every method dictionary up again by its text
  (`method_at`, which searches the symbol table through `find_symbol`, a `Vec` of its 9 414 symbols
  built per call), a walk of the table a method; a sample of the run showed nothing else. It now
  pairs each dictionary's selectors with its methods (`ImageView::methods`). The output is byte for
  byte main's (`cmp` against cfc388f's binary on one fresh image), and `statement.rs`' check of the
  names against the registry is unchanged. The numbers below.
- **The index** (`corpus/System/PackageManager.class.st`, its class comment's paragraph "The
  selector index"). Two `IdentityDictionary`s, `instanceImplementors` and `classImplementors`, from
  a selector to the Array of the names of the classes bound to their names whose own method
  dictionary (the class's, the metaclass's) holds it — Symbols both, values, so no weak structure
  (ADR-023 E.1's verdict); an Array rather than a set, since most selectors have one implementor
  and the senders' walk reads them all (an `IdentitySet` a selector walked four times slower) —,
  `indexEpoch`, the code-modification epoch at which the index is exact (nil before the first
  query), and `indexBuilds`, the walks that built it. **Built at the first query, not at boot**:
  the epoch that tells whether the index is exact (§28.3, the session's counter) starts again in
  every session, so an index the boot left in the image could not be checked against it; the image
  stays as it was (no state in the boot's `PackageManager`, the image's size and the boot
  unchanged); and a session no tool asks pays nothing. The build (`buildIndex`) walks the global
  table as `classesInPackage:` reads it — a name's value that is a class of that name, so a retired
  class (a former version, a removed class, one declared and never bound) implements nothing — and
  enters each side's selectors from its `methodDictionary` snapshot; the epoch brackets the walk,
  which is repeated when a modification came between (`walkAttempts`, 3; a third walk that meets
  one answers what it read and leaves the index without an epoch). **Maintained by the one
  writer**: every change `PackageManager` applies is entered in place by
  `index:afterAdvancing:from:` — a method saved or removed enters or withdraws one name
  (`enter:under:in:`, `withdraw:under:in:`), a class definition enters the class's selectors under
  its name (`enterClass:`) and a new version withdraws the old version's first (`withdrawClass:`), a
  header change enters the class's own again (`classUpdate` may regenerate the class side's
  `initializeDeclaredBindings`), a class removal withdraws them. Each code-modification primitive
  advances the epoch exactly once (`behaviorInstallMethod`, `behaviorRemoveSelector`,
  `classDefine`, `classBind`, `classUpdate`, `globalRemove`; `classSeal` not at all), so a change of
  the manager advances it by a number it knows — 1 for a method saved or removed, a header change
  and a class removal, the methods plus 2 for a definition or a new version
  (`complete:with:sources:kind:version:from:replacing:`, which `applyNewClass:definition:` and
  `applyNewVersion:definition:` now call with the epoch read before `primDefine:`) —; the index
  stays exact, at the epoch after the change, when it was exact at the epoch read before the first
  primitive and the epoch moved by exactly that number. Any other advance — a test fixture's direct
  `addSelector:withMethod:`, `Smalltalk at:put:`, a class-side `initialize` that changes code, an
  abandoned definition — leaves the index at its old epoch, and the next query walks
  (`validIndex`): correctness never depends on the maintenance, which only keeps the index from
  being walked again. **Exact at every moment its readers can observe**: a reader observes it only
  in a manager's turn, which first compares the index's epoch with the current one; equal, no
  method dictionary changed since it was exact (every installation and removal advances the epoch
  under its world stop), so the answer is the image's at that read.
- **The requests.** `PackageManager implementorsOf: aSymbol` — `{ className. side }` pairs, side
  `#instance` or `#class`, sorted by name, the instance side first —, `sendersOf: aSymbol` —
  `{ className. side. selector }` triples, the methods whose literal frame or a block's (nested
  ones included; `CompiledMethod >> literals`, ADR-021 B.2) holds the Symbol, every method of the
  index read once in the turn (`literalsOf:include:`), the walk bracketed by the epoch as the build
  is — and `selectorIndexBuilds`; read-only Arrays of read-only Arrays of Symbols, values that
  cross the actor boundary; `InvalidArgument` for anything but a Symbol; refused inside a
  transaction as every request (ADR-019 H.4).
- **The operations** (`corpus/Web-Tools/ToolSession.class.st`, its class comment's paragraph
  "Implementors and senders"; the front process's, ADR-008's split as D42 amended it):
  `code.implementors` and `code.senders { selector, from?, limit? }` answer `{ selector, kind,
  note, total, from, limit, methods: [{ class, side, selector, package, protocol }] }` —
  `references:id:operation:`, `methodListOf:selector:operation:from:limit:`,
  `methodRowOf:selector:` —, every row the browser's address of the method, its package
  (`packageNameOf:`) and protocol (`Behavior >> protocolOf:`) read through reflection, `null` for a
  method that went since the manager answered; bounded as the diagnostics are and paged as
  `inspect.elements` is designed — `limit` 1 to `methodListLimitMaximum` (1 000), `methodListLimit`
  (100) when absent, `from` the 1-based position of the first row, `total` all of them —;
  `badRequest` for a missing or empty selector or a mistyped `from` or `limit`, `refused { reason,
  properties }` inside a transaction. `kind` (`selectorKindOf:`) is `special` for the fourteen
  selectors `sendSpecial` sends (`Bytecodes specialSelectors`, mt_bytecode's `SpecialSelector`),
  `inlined` for `ToolSession class >> inlinedSelectors` — the eighteen selectors mt_compiler's
  `inline_shape` and `CodeGenerator >> inlineShapeOf:` compile inline where a literal block is
  their receiver or argument, twenty-two since slice WS-K90 added the `ifNil:` family (ADR-004's
  amendment), the list checked against `CodeGenerator class >> inlinedSelectors`, outside which the
  generator inlines nothing —, `ordinary` otherwise, with `note` (`selectorNoteOf:operation:`)
  the browser's sentence for the first two.
- **The menu** (`web/mt-browser.js`, `web/style.css`, the embedded `WebAssets` regenerated):
  **Method ▾** in the selectors' tool bar and a selector's context menu (the right button,
  Shift+F10, the context-menu key) open the method menu, the WAI-ARIA menu button (`role="menu"`,
  its entries `menuitem`s; Enter, Space or Down on the button, Up, Down, Home, End, Enter and Space
  in it, Escape back to where it was opened, Tab or a click elsewhere closing it), enabled whenever
  a selector is selected — a retired version's or a derived method too: it reads. **Implementors**
  and **Senders** (`openReferences`) open the list above the source pane (`referencesHeading`, a
  `listbox` of `referenceLabel`s, the note, **More** — `moreReferences`, the next page appended —,
  **Close**); choosing a method (`openReference`) selects its package, class, side, protocol and
  selector in the four lists, as a reload's restore does, and shows its source, the list staying
  open with the method marked; every method or class change event asks for the list again,
  keeping the marked method while it is listed. The selectors' tool bar wraps inside its column
  now that it holds three buttons, and the source pane's heading no longer shrinks when the list
  makes the pane scroll.

**The numbers** (data, not §34.4 measurements: the brief asked for no hold). `manytalk inspect` of
one fresh image of cfc388f's corpus (251 primitive names), debug builds of four trees alternating
run by run, medians of five: cfc388f 12.52 s (49.9 ms a name); the registry built once alone
(582ab20) 12.50 s (49.8 ms); `primitive_names` alone 0.339 s (1.35 ms); both, the merged branch's
binary, 0.297 s (1.18 ms) — the brief's bound, 10 ms a primitive name, met eight times over, every
output the same bytes. No quiet reading came in 25 minutes of the afternoon's load, so every round
read 17 to 62 %; the morning's runs at 8 to 15 % agree within 2 % (12.27, 12.21, 0.330, 0.295 s).
The index in a release build, one doit under the reference executor at 17 to 20 %, three runs over
6 766 methods: the first query, its build included, 180 to 185 ms; a query of a valid index 2 to 3
ms; a senders walk 159 to 185 ms. `PackageManagerTest`'s new test costs 52 ms a seed over 100
parallel seeds (5.2 s), its first seed's build included — every change of the test goes through the
manager, so the index is exact behind it and the soak's later seeds walk nothing (the stage-6
gate's soak runs `PackageManagerTest`: a test walking at every seed would add some four minutes
over 1 000 seeds).

**Departures.** (1) *The registry was not `inspect`'s time.* The brief's item 1, measured, saved
some 40 ms of the debug run's 12.5 s; the 12 s were `ImageView::primitive_names`', fixed in WS-B's
`crates/mt-boot/src/inspect.rs` by a separate commit, so that the bound the brief set holds. (2)
*Senders by a walk over the index's methods, not a second index.* The brief names one map, selector
to implementors; a senders map would hold every literal Symbol of every method (some 84 000
literals) and need each replaced method's old literals at every save. The walk reads the methods
the index enumerates without the class hierarchy — what ADR-021's K7 notes asked the index for — in
the manager's turn, so its answer is one moment's too. (3) *The special and the inlined selectors
are named, not found.* A `sendSpecial` names no literal; finding its senders would decode every
method's bytecodes in the image (`Bytecodes decode:at:`, some 500 KB of them per query). The answer
names the kind and says so, as the brief's "named as such" reads; a `perform: #=` or a send the
compiler could not inline is still found by its literal. (4) *The inlined selectors are listed in
`ToolSession`*, Kernel-Compiler having no list of them (WS-B8.2's files);
`ToolSessionTest >> testInlinedSelectorsAreTheCompilersInlineForms` compiles each one's inline form
in the image and finds no literal of it, and the same selector sent to a variable in the frame, so
the list cannot drift from the compiler unseen. (5) *A Symbol inside a literal Array is not a
sender*: data, where Pharo counts it; a pushed Symbol is, the frame not telling it from a sent one.
(6) *`PackageManagerTest` checks the maintenance in place, `ToolSessionTest` the walk after a change
behind the manager's back* (both through the operations as well): the soak runs the former over
1 000 seeds. (7) *`tools/browser_check.py`*: `browser_pane`'s list counts read the four lists only
(`.mt-list[data-list]`), the references list being a list too, and step 10 finds the export pane's
**Close** in its pane (`pane_button`), the list's **Close** coming first in the page. (8)
`complete:with:sources:kind:version:` became `complete:with:sources:kind:version:from:replacing:`;
ADR-023 G.7's later small changes in `PackageManager` (`definableTypesOf:`, `shapeOfType:`) do not
touch it.

**For the other slices.** WS-E9.2 (beside it in `ToolSession`, `web/`, `browser_check.py`,
`docs/use/web-tools.md`): the new names — `ToolSession >> implementors:id:`, `senders:id:`,
`references:id:operation:`, `methodListOf:selector:operation:from:limit:`, `methodRowOf:selector:`,
`selectorKindOf:`, `selectorNoteOf:operation:`, `ToolSession class >> methodListLimit`,
`methodListLimitMaximum`, `inlinedSelectors`, the dispatch lines after `code.export`; in the page
`#buildMethodMenu`, `#buildReferencesPane`, the `references` getter and `openReferences`,
`moreReferences`, `closeReferences`, `openReference`, the exports `referenceLabel` and
`referencesHeading`, the pane above the source pane's heading; in `browser_check.py`
`references_steps` (the `--edit` leg's step 4b, `edit.references`), `references_state`,
`reference_label`, `references_heading`, `right_click_element`. `inspect.elements`' paging, E9.2's,
might take the same `{ from, limit }` words. WS-B8.2: `BoundaryRules >> tableFromImageFor:` still
walks the class hierarchy for the classes that define a selector (K7's hand-over); `PackageManager
implementorsOf:` answers that, but as a request, which a compile running in one of the manager's
own turns could not make (§15.9.1). WS-W2.1 and WS-W2.2: the index holds Symbols only and needs no
weak treatment.

**Verification** on the branch merged with main 5c5bc52 (slices WS-B8.2 and WS-W1.1), its release
and fault-injection binaries and a fresh image: the suite under each executor 1759 tests, 1672
passing and 87 skipped — main's 1753, 1666 and 87 and the six new tests —, the fault-injection
build 1716 passing and 43 skipped under each executor (1710 and 43, and the six);
`PackageManagerTest` (17 tests) over parallel seeds 1..100, every one passing (22.5 s);
`PackageManagerTest` and `ToolSessionTest` under `--level0` with each executor, 107 passing; the
whole-corpus fixpoint (`verify --fixpoint --parallel`) 6766 methods, 7577 blocks, 0 differences
(24.2 s on 15 workers); `manytalk convert corpus` changing nothing and `cargo test -p mt-boot
--test temporaries` green (ADR-012's converted form); `tools/browser_check.py` on throw-away
servers (`serve --port 0`, stopped by their stop line; DevTools on port 9351) — `--edit` with
`edit.ok`, `edit.complete` and `edit.references` true and no console problem, the default leg,
and before the merge `--reload`, `--busy` and `--two-tabs` —; the tools' tests (268, the five new
mirrors' among them); `scripts/check.sh` green on the merged branch (2026-10-30 13:44 to 14:03; a
run started at 12:53 was stopped when slice WS-A12.3 took the measuring lock at 13:03, and run
again after its hold). Nothing of the slice runs, and it took no measuring lock (its brief asked for
no hold).

At the integrator's request, beside the slice, its own commit 45a520d: `web/EMBED.md`, the comment
in `web/embed.py` and the `join:` comment it generates into `WebAssets` no longer say the image's
parser is quadratic in a long literal (ADR-022's notes of slice B8.2, departure 3); the 8 KB cut
stays, and `WebAssets` is regenerated (`web/embed.py --check` green).

## Implementation notes of slice L1.2 (WS-L, round 2)

Slice WS-L1.2 (L.5's round 2, the critical path) on main cfc388f (round 1 complete, D46 and D47
recorded), merged with main 5c5bc52 (slices WS-B8.2 and WS-W1.1) before its verification and its
measurements: restricted Level 0's policy, its suppression bit, `withoutLevelZeroDo:`, Level 0
attempts in `RuntimeDiagnostics attempts` and the deterministic form's holds, on L1.1's mechanism.
What landed, crate by crate, with the exact names:

- **The predictor's policy (`mt-interp::level0`; H.2).** An attempt's overlap is credited for what
  it ran while its owner was busy: `zero_overlap(reference, issue, started, done)`, called by
  `Interpreter::level0_zero_overlap` at every acceptance. Under the reference executor nothing
  changes — an attempt the owner helped or waited for is zero overlap, no clock read (F.4). Under
  the parallel executor an attempt whose duration from its issue to its completion is under
  `LEVEL0_FLOOR_NS` is zero overlap whatever its owner did (H.2's "issued_ns to Done", where L1.1
  measured the issue to the observation); one its owner neither helped nor waited for is overlap;
  and one it helped or waited for is overlap when that wait was **shared** — a later attempt of the
  owner, issued after this one, was `Issued`, `Preempted` or `Running` (in flight, or claimable by
  another worker) or already `Done` (run beside it) when the wait or the help began
  (`Executor::level0_shared`, with more than one worker): the speculation let the continuation issue
  it before this one's result — or when the attempt had run on a helper for at least the new
  `LEVEL0_CREDIT_NS` before the owner came to wait for it. So the n-way kernel's first observation,
  whose wait the other attempts overlap and after which they are found done, is no zero overlap any
  more, nor is its last observation's short wait at the end of a long run beside the owner; the
  thrash workload's attempts observed at once, alone, stay zero overlap, and its attempts a guard
  drops are suppressed at the first drop as before. The owner's facts are the issue record's:
  `helped`, `waited`, the new `shared` and `wait_ns` (`Executor::level0_note_wait`), the slot's
  `note_started`/`note_done` words (`Level0Table::timing`). The lesson is learnt on the worker that
  observes: the issue record keeps the send's keys (`class_key`, `selector_hash`) and the method
  cache's index of its entry (`cache_index`), replacing L1.1's index into the issuing worker's
  predictor, and `Interpreter::level0_learn` finds the method's record there by them, or places one.
- **The suppression bit (`mt-interp::send`, `level0`; B.1, H.2).** The cache byte's packing, in
  `MethodCache`'s rustdoc (a table): bit 7 `SUMMARY_KNOWN`, bit 0 `SUMMARY_CANDIDATE`, bit 1
  `SUMMARY_NO_RECEIVER_READ`, and the new bit 2 `SUMMARY_SUPPRESSED`; bits 3–6 unused. A method the
  predictor suppresses for a count of candidacies has `SUPPRESSED` and not `CANDIDATE`, and the
  method cache's new parallel array (`MethodCache.level0_record`) names its record: the send tests
  `SUMMARY_CONSIDER` (the two bits) once, and `Interpreter::level0_candidacy` — out of line — counts
  the candidacy down on that record (`level0_countdown`: counted as a candidate and as suppressed),
  the countdown's end setting `CANDIDATE` again (`MethodCache::level0_unsuppress`, H.2's "the bit
  cleared at the back-off's end"). A suppressed record never yields its way (it has a history), so
  the index stays its method's while the entry lives. A lesson that suppresses sets the bit of the
  method's entry on the learning worker when the entry is still the method's
  (`MethodCache::level0_follow`); a classification reads the record's suppression into the byte
  (`level0_classify`). A method suppressed until the epoch moves has neither bit: its send costs one
  test of the byte, as a method the summary rejects, and counts as no candidate.
- **`withoutLevelZeroDo:` (`mt-interp`, `mt-process`, the corpus; N.1, F.2).** The primitive
  `level0WithoutDo` (`level0::prim_level0_without_do`, M8.0's placeholder built) raises the new
  `Process.level0_off` count, pushes a `NativeKind::Level0Without` frame (`RuntimeCleanup`) over
  its receiver and argument and evaluates the block above it; the frame's step answers the
  block's value (`Interpreter::step_level0_without`), and its drop hook (`Process::run_drop_hook`)
  lowers the count on every exit — the return, a non-local return, an unwinding, a cancellation.
  `Interpreter::level0_consider` and `level0_countdown` test the count first, before anything is
  counted. A block with an argument, or anything but a block, fails into the façade's body,
  `RuntimeDiagnostics class >> withoutLevelZeroDo:`, which signals `InvalidArgument`. The image
  gains two methods, the façade and `Level0Case >> waitForIdleActors` (departure 10): 6728 where
  main 5c5bc52 has 6726, its 572 classes unchanged.
- **Level 0 attempts in `attempts` (`mt-interp::transactions`; N.1, N.3; §21.6).**
  `prim_attempts_snapshot` takes each process's `Process.level0` under its slot lock (the calling
  process's own directly; never a shell's stack), reads every live slot afterwards
  (`level0_rows`: the state, the attempt id, the method) and lists it as a `Level0Row` among the
  transactions' rows, ordered by the attempt id (the world's counter the transactions' ages come
  from), then by pid, the limit counting both. A Level 0 record has `LEVEL0_ATTEMPT_FIELDS` (21)
  elements: the seventeen of a transaction's with their meaning — the owner's pid and name,
  retries 0, the state (`#issued` for an issued, preempted or held attempt, `#running`, `#done`,
  `#dropped`: `Level0State::name`), `waitKind` nil, the counts 0, the family's six and the family
  nil — then `kind` `#level0`, `class` the name of the method's class as a String (`Foo`,
  `Foo class`; `compiled_code::behavior_name`), `selector` the method's selector and `slot` the
  slot of the owner's table. A transaction's record keeps its seventeen (`ATTEMPT_FIELDS`), which
  `FamilyDiagnosticsTest` and `ToolSessionTest` pin. `RuntimeDiagnostics processes` already named
  the owner's wait `#level0` (M8.0's `WaitReason::Level0` kind); nothing changed there.
- **The holds (`mt-sched`, `mt-interp`, `mt-process`; F.4, N.2, H10 steps 2–3).** F.4's reading,
  modelled first: a held attempt has one token, its hold's. A helper checkpoint's arrival,
  `Interpreter::level0_arrive_helper`, goes through `Scheduler::reach_level0`, whose hold makes a
  **hold's entry** under the checkpoint lock — a `SlotKind::Helper` slot of the attempt's reference
  marked `level0_hold`, `Running`, in the owner's band and pool, live and a live helper entry — and
  lists it in the hold list in the owner's place (`Level0Reach::Hold(entry)`). The runner — a
  helper, or the owner helping — hands the shell back `Running → Held` (`Level0Table::hand_back`),
  its boundary frame's phase recording the checkpoint (`Level0Phase::HeldStarted`, before the label
  is attached; `HeldCompleted`, the result kept as the shell's operand), takes a **second look** at
  the drop request — an owner that abandoned the attempt while it ran gets it dropped there, `Held →
  Dropped`, whoever wins discarding (C.8's Dekker pair, as the publication's; departure 3) —, and
  parks the entry (`Scheduler::park_level0_hold`): it joins `Scheduler.held_helpers`, the held
  entries the deadlock report counts as no progress, unless a release came meanwhile (its
  `wake_pending`), when it is queued at once. The runner's own token is retired (`Level0End::Held`).
  The owner's abandonment drops a `Held` slot at once (`Level0Table::abandon` takes `Held` beside
  `Issued`, `Preempted` and `Done`), as does its look at an abandoned slot. The release (the
  script's, or its uninstall) wakes the entry; its claim takes `Held → Running`
  (`Scheduler::claim_level0` passes the slot's `level0_hold` as `from_hold`), and the run arrives at
  the checkpoint again (`rearrival`), the holder's re-arrival, which passes: into the body, or to
  the publication of the kept result (`Executor::level0_completed`). An ordinary token of a held
  attempt is dropped by the pick (`drop_stale_token`), which keeps a `Held` slot's token only for a
  hold's entry. The holder of a helper checkpoint's name is the owner's pid, as in L1.1 (D8.1's
  scripts bind the issuing process's role); the runner says whether it arrives again, so that
  another attempt of the owner arriving at a name the owner holds is a new arrival — counted by an
  occurrence binding, held with an entry of its own under a plain one. The deadlock report names a
  held attempt by its owner ("an attempt of process N held at #level0Completed waiting for #x"). The
  continuation's own checkpoints hold its process: `#level0Resolving`, `#level0Accepted` and
  `#level0Dropped` are arrived at before their effects (`Resolution::Hold`), so the observing
  instruction parks under a `ReExecute` frame (`ReExecuteWait::Level0Checkpoint`,
  `Exec::Level0Hold`, or the barrier's `Resend` frame) and executes again, arriving there again;
  `#level0Issued` and `#level0Rewound`, after theirs, park the process under a
  `NativeKind::Level0Checkpoint` frame (`Interpreter::level0_hold_after`, `step_level0_checkpoint`),
  which arrives again and pops; the cancellation's `#level0Dropped` and `#level0Rewound` are passes
  that never hold (`Interpreter::level0_pass`, `Scheduler::pass`), the delivery being under way.
- **Tests.** `level0_model.rs` (below); `mt-sched`'s
  `a_held_helper_checkpoint_parks_the_attempts_entry_and_its_release_reoffers_it` and
  `a_release_before_the_hold_entry_parks_is_remembered`; `mt-interp`'s
  `an_attempts_overlap_is_credited_for_what_it_ran_while_its_owner_was_busy`,
  `a_records_suppression_is_what_its_entrys_byte_shows`,
  `a_level0_park_delivers_a_due_cancellation_instead_of_parking` and
  `the_summary_byte_follows_the_predictors_suppression`; `mt-interp/tests/level0.rs`'s
  `without_level_zero_do_turns_candidacy_off_for_its_extent_on_every_exit` and
  `a_method_suppressed_until_the_epoch_moves_is_no_candidate_any_more`; `level0_rows.rs`'s
  `a_held_shell_keeps_its_result_through_collections_until_its_hold_is_released`. In the corpus,
  the skip line removed from the eight tests of `Conformance-LevelZero` that named WS-L1.1 and
  WS-L1.2 alone — `LevelZeroHashTest`'s legs (b) and (d), `LevelZeroRevocationTest`'s (a) and
  (c), `Level0BarrierTest`'s row 13, `Level0ProgressTest`'s thrash workload,
  `Level0DiagnosticsTest`'s attempts listing and `withoutLevelZeroDo:` —; the three that name
  WS-D8.2 too stay skipped: `Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigest` and
  `Level0WorkloadTest`'s two.

**The model** (`level0_model.rs`, K.3), extended before the code: the hold in three steps —
listed with its entry, the shell still out and its chunks closed (`Helper::Holding`); the
hand-back, `Running → Held`, the helper's token retired; then the second look
(`Helper::Looking`), which drops an attempt whose drop request is there, and the entry parked,
or, released meanwhile, its token offered at once —, the owner's help reaching a hold
(`HelpHolds`, `HelpHandBack`), the owner's abandonment and its look again dropping a `Held` slot,
and the release offering the hold's token to a parked entry or remembering it for the hand-back.
A new property, **(O)** no held attempt outlives its owner: once the owner has ended, no slot is
`Held` but one whose runner has still to take its second look (a step no collection comes
between), since a held shell lies in its slot, which only the owner's process traces (D.7). Four
seeded defects: `ReleaseWithoutHoldToken` (the release re-offers an ordinary token, which never
claims `Held`: the brief's "a release that claims without the hold's token") and
`ReleaseLostBeforeHandBack` (a release between the listing and the hand-back lost), each breaking
(W); `AbandonLeavesHeld` (the first reading, departure 3) and `NoHoldLook` (the hand-back without
its second look), each breaking (O). The properties hold: the bounded configuration 2 290 479
states, the full bound 9 806 599, 69 of 80 kinds of step reached in each — every kind but the
eleven defects' own —, all thirteen seeded defects found. L1.1's three facts stand: (T)
admits an abandoned attempt left `Dropped` by an owner that ended, an older generation's helper may
wake a newer owner harmlessly, and (H) holds by the claim's compare-and-swap; the one token makes
the second token of L1.1's reading unnecessary.

**Departures**, each decided conservatively:

1. *F.4's reading, with a fresh entry.* The hold's entry is made at the hold rather than the
   runner's token moved to the hold list: one code path for a helper's hold and the owner's help's,
   which has no token. The entry is made under the checkpoint lock, so a release always finds it.
2. *The holder is the owner's pid, the re-arrival the runner's say* (above).
3. *A held attempt never outlives its owner* (C.8, D.7): the owner's abandonment drops a `Held`
   slot at once — its shell is back in the slot, no runner has it —, and the runner's hand-back
   takes a second look at the drop request, so that an attempt abandoned while it ran is dropped
   once handed back; the hold's entry, released later, finds its token stale and retires. The
   first reading left a held attempt to its hold's token (L1.1's model: the drop request stored,
   the token honouring it once the release let it run), and `MANYTALK_GC_STRESS=7` found it
   wanting: in F-34.3-192's leg (a) the borrower ends while its attempt is held until the
   scope's outcome, the held shell lies in a slot only its owner's process traced, and the
   hold's token, once released, read the owner's `Process` object through a stale oop (an
   invalid header). The model's property (O) and its defects `AbandonLeavesHeld` and
   `NoHoldLook` record the finding. A hold never released is released by the script's
   uninstall, which wakes every held entry.
4. *The cancellation's arrivals never hold*: C.8's `#level0Dropped` and `#level0Rewound` come
   during the delivery, which cannot park; they are `Scheduler::pass`es (recorded and released, no
   seeded draw). The continuation's other arrivals hold as above.
5. *`#level0Accepted` is arrived at before the commit and the substitution* (L1.1: after
   `Level0Table::resolve`), and a stale epoch's `#level0Dropped` before the owner's drop: a hold
   there finds the slot as it was, for the instruction's next execution.
6. *The floor's duration is H.2's, issue to completion*, not L1.1's issue to observation, and the
   two credit rules and `LEVEL0_CREDIT_NS` are new.
7. *The lesson is learnt on the observing worker* by the send's keys (above).
8. *A method suppressed until the epoch moves counts nothing*: neither `candidates` nor
   `suppressed` (L1.1's departure 9 counted every candidacy): its byte says it is no candidate.
9. *A Level 0 record has 21 elements, a transaction's keeps 17* (above).
10. *Five tests of `Conformance-LevelZero` adjusted where the skeletons assumed a mechanism built
    otherwise*, nothing else of them touched: `Level0DiagnosticsTest class >> heldAs:` allocates an
    Array first — a process issues an attempt only once its home region exists (C.1 item 3), a
    fresh task's first allocation creating it, and the role, a literal String, is a completed
    value whose copy allocates nothing —; `LevelZeroRevocationTest`'s leg (a) gives its borrower
    private allocation beside its borrow (`, AllocationRequest private`): a structured child under
    the default allocation lease has no home region and is never a candidate, so a borrow holder
    speculates only with private allocation (F.5's boundary holds the stronger for it) — and
    orders the attempt's held arrival at `#level0Completed` before the sibling's failure, since an
    attempt the borrower helps may be preempted and the cancellation then abandon it before it
    completes; `Level0BarrierTest`'s row 13 awaits the hold before it cancels, and the attempts
    listing waits until `diag0` waits on its attempt, for the parallel executor; and
    `Level0Case >> forgetPredictions` waits for the image's actors to be idle
    (`waitForIdleActors`): the `SystemChangeNotifier`'s turns that its code change starts
    consider candidate sends and issue attempts of their own, which made five of L1.1's tests fail
    at some of 200 reference seeds on main cfc388f too (`Level0BarrierTest`'s spawning,
    synchronisation, transaction entry and managed store at seeds 88 and 182,
    `Level0OperandTest`'s outer-temporary store at seed 53) and made the `withoutLevelZeroDo:`
    test count six candidates of the notifier's.
11. *A Level 0 park is a cancellation point that looks* (`park_or_deliver`, C.5, C.8): the parks
    of an observation, a barrier and a continuation's hold push their frame and, when a
    cancellation is due (requested, unmasked, not accepted yet), answer `Continue` instead of
    parking, so that the frame's step delivers it. The reference soak (seeds 1 to 300) found the
    window at seed 269 of leg (a): a `ReExecute` frame's step — its safepoint — ended the owner's
    quantum; the sibling failed, and the scope's cancellation found the owner runnable, its wake
    moot and cleared (ADR-011 B.2); the observation executed again in the next quantum, met no
    safepoint and parked on the attempt held until the scope's outcome. L1.1's waits had the same
    window, harmless there: a running attempt's publication wakes its owner, whose next step then
    delivers. A `ReExecute` frame of another wait whose instruction executes in the next step
    (ADR-019 F.3's access waits) has the same window; whether a wake still follows there is that
    protocol's question, not changed here.

**What the next slices need.** WS-D8.2: `RuntimeDiagnostics withoutLevelZeroDo:` for the oracle's
digest in `Level0WorkloadTest` (both runs in one process); `Level0Case >> waitForIdleActors`, which
`forgetPredictions` now calls; a borrow holder speculates only with private allocation; the
cancellation's `#level0Dropped` and `#level0Rewound` never hold; `conformance/stage7-plan.toml`'s
assertion for F-34.3-192 (a) may name the borrower's private allocation and the added order; the
three tests that still skip are D8.2's to un-skip. WS-E9.2: the Level 0 record's elements 18 to 21
(`kind` `#level0`, `class` a String, `selector` a Symbol, `slot` an Integer), its state names, its
first seventeen as a transaction's; a process another worker runs at the snapshot is not listed (a
test lists once its owner waits); the view's badge reads element 18. WS-P2.2: the constants, all
in `mt_interp::level0` but the first two, are `LEVEL0_SLOTS` (8, `mt_process`),
`LEVEL0_CHUNK_WORDS` (256, `mt_heap`), `LEVEL0_FLOOR_NS` (30 µs), `LEVEL0_CREDIT_NS` (30 µs),
`LEVEL0_ZERO_OVERLAP` (4), `LEVEL0_BACKOFF_MAX` (10), `LEVEL0_ELIGIBLE_SENDS` (4),
`PREDICTOR_ENTRIES` (1024) and `PREDICTOR_WAYS` (2).

**Measurements** (G.1, G.5). One hold: the lock taken at 14:33:46 and released at 15:17:47,
44 minutes. The first quiet reading, 4 %, came at 14:46:38 after a 13-minute wait; the desktop
alone sat at 5–9 % meanwhile. Section (d) ran in a window of its own (below). The bench was
this tree's `level0_costs`, with `--build l12=` this tree's release binary and image (head 818edce)
and `--build main=` main 5c5bc52's, built in the scratch directory. Within each build the flag
was off and on alternately, run by run; each row had a warm-up and the median of five runs. Each
section's CPU brackets stand beside its numbers. The bench marked thrash and kernels for repeat,
their brackets being above 5 %. By the integrator's decision they stand as data, the effects
being far larger than the background; WS-P2.2 measures every G.1 row again for the go/no-go
table, in its own holds.

- **Kernels** (`--only kernels --workers 15`; CPU 7.7 % before, 8.7 % after). The speed-up is
  flag-off time over flag-on time, the class receiver / the ordinary one:

  | body | n | 15 workers, this tree | 15 workers, main | reference, this tree | reference, main |
  |---|---:|---:|---:|---:|---:|
  | 10 µs | 2 | 0.99× / 1.00× | 0.98× / 1.02× | 0.98× / 0.98× | 0.97× / 0.98× |
  | 10 µs | 4 | 0.98× / 1.00× | 0.99× / 0.99× | 1.00× / 1.00× | 1.00× / 0.98× |
  | 10 µs | 8 | 0.99× / 1.04× | 0.99× / 1.04× | 0.91× / 0.92× | 0.89× / 0.84× |
  | 100 µs | 2 | 1.76× / 1.75× | 0.98× / 1.00× | 1.00× / 1.00× | 1.00× / 0.99× |
  | 100 µs | 4 | **3.09× / 3.26×** | 1.08× / 1.06× | 0.95× / 0.98× | 0.98× / 0.97× |
  | 100 µs | 8 | **3.14× / 3.11×** | 1.61× / 1.47× | 0.94× / 0.96× | 0.96× / 0.95× |
  | 1 000 µs | 2 | 1.87× / 1.86× | 1.08× / 1.04× | 1.00× / 0.98× | 0.99× / 1.00× |
  | 1 000 µs | 4 | 3.46× / 3.47× | 1.86× / 1.80× | 0.98× / 0.96× | 0.95× / 0.97× |
  | 1 000 µs | 8 | 3.57× / 3.58× | 3.14× / 2.97× | 0.97× / 0.96× | 0.96× / 0.96× |

  On 15 workers the 100 µs four-way kernel's every send is attempted and accepted: 10 000 of
  10 000, where main attempts 2 028 and its first observation suppresses the method. The
  credit's effect, the n-way kernel's first observation no zero overlap any more, is the slice's
  claim. The reference executor gains nothing, as the deterministic form is built to.
- **Thrash** (`--only thrash`, 15 workers; CPU 6.3 % before, 7.0 % after). The numbers come from
  the bench's own methods, not from `Level0Fixture class >> sumTo:thenDatumOf:`: WS-D8.2's
  report found that the cost hint never admits that one and that its inner `sumTo:` is what is
  attempted. The methods are `Level0Bench class >> guarded:`, a loop of 250 iterations and then a
  read of the class-side `var` slot `hits`, a shared cell, so that a guard drops every attempt,
  sent 20 000 times with a short prefix and 2 000 times with a long one (500 µs of pure work
  between the send and the barrier); and `Level0Bench class >> pure50:`, 50 µs, observed at
  once, sent 20 000 times. Flag on over flag off, this tree / main: 1.01× / 1.00× (short), 1.00×
  / 1.00× (long), 1.01× / 1.00× (`pure50:`), so G.5 (iii)'s 1.5× holds. With the short prefix
  13 attempts are made and 12 dropped by the guard on both builds. `suppressed` counts 2 047
  against main's 19 991 and `candidates` 2 074 against 20 018: departure 8, where L1.1 counted
  every candidacy. With the long prefix, 25 attempts and 24 drops (main 28 and 27); `pure50:`, 9
  attempts and 8 accepted on both.
- **Attempt and handoff** (CPU 4.7 / 3.9 % and 4.5 / 4.3 %). `one:` (1 µs, observed at once),
  flag on over off: 1.07× on one worker (main 1.06×), 1.07× on 15 (main 1.04×). `zero:` on 15:
  1.18× on both. Both builds issue 9 attempts per row, 8 accepted, and then none. The rows
  therefore measure the flag's per-send cost on a method whose attempts have stopped — about
  100 ns a send here and 65–90 on main, a difference within the rows' resolution (20 ms of a
  300 ms loop) — and not an attempt's round trip, which needs the suppression off (P2.2's).
- **Idle** (`--only idle`, the reference executor; CPU 4.6 % before, 4.5 % after), per pad of
  0 / 1 280 / 2 560 bytes:

  | loop | build | flag off, ms | flag on, ms | cost, % of flag off (median) |
  |---|---|---|---|---|
  | `Plain` | this tree | 3126 / 3073 / 3110 | 3119 / 3137 / 3176 | −0.22 / 2.08 / 2.12 (**2.08**) |
  | `Plain` | main | 3096 / 3072 / 3105 | 3126 / 3097 / 3083 | 0.97 / 0.81 / −0.71 (0.81) |
  | `rejected:` | this tree | 3290 / 3257 / 3287 | 3324 / 3285 / 3253 | 1.03 / 0.86 / −1.03 (0.86) |
  | `rejected:` | main | 3239 / 3241 / 3260 | 3228 / 3219 / 3228 | −0.34 / −0.68 / −0.98 (−0.68) |
  | `pure:` | this tree | 3244 / 3221 / 3244 | 3254 / 3247 / 3260 | 0.31 / 0.81 / 0.49 (0.49) |
  | `pure:` | main | 3210 / 3219 / 3236 | 3197 / 3275 / 3211 | −0.40 / 1.74 / −0.77 (−0.40) |

  The flag-off `Plain` loop is within noise of main: 3110 against 3096 ms, the medians of the
  sizes, +0.45 %. **Its cost under the flag, 2.08 %, is just above G.5 (ii)'s 2 %** (main
  0.81 %; P2.1 0.69 % on M8.0's base): the one go/no-go criterion at risk.

  Three things in this slice touch that loop's sends:
  - The send's test of its byte is still one test, of `SUMMARY_CONSIDER` (two bits) where L1.1
    tested one.
  - The record-index array (`MethodCache.level0_record`, two bytes an entry) is written at a
    classification and read only by a send whose byte has a CONSIDER bit; the countdown runs only
    there. The `Plain` loop makes 47 518 candidacies against main's 90 927 (departure 8), and
    12 attempts on both.
  - The Level0 mode's `step` and `send` gained the hold's arms (`Exec::Level0Hold`,
    `Resolution::Hold`, the barrier gate's choice of `WaitReason`), never taken there.

  A barrier's or observation's resolution is unchanged while no slot lives (`table.live() == 0`,
  after the same `Arc` clone as L1.1's). Nothing on the loop's path does more work. Within one
  build the cost moves with the pad: −0.22 % at 0 bytes, 2.1 % at 1 280 and at 2 560. So I read
  it as code and stack layout (E.2's trap), not as instructions; (d) measures a suppressed callee
  directly. The lever, should P2.2's table confirm the cost: keep the hold's arms out of the
  Level0 mode's hot `step` and `send`. That means `Exec::Level0Hold` folded into `Exec::Control`,
  built by the cold `level0_resolution`, and the barrier gate's `WaitReason` chosen inside the
  cold `level0_park_send`, so that the hot loop's code is L1.1's again. It is not built here: the
  mechanism's cost is WS-L's, and the integrator plans the follow-up.
- **A suppressed callee** (section (d)): not measured. It ran twice and produced nothing:
  - as the first hold's last section, where its doit did not compile (a temporary assigned
    inside a block needs `var`, ADR-012 §2);
  - in a window of its own from 15:57:04 to 15:58:24 (the lock taken and released by my
    script; a quiet reading of 4 % at 15:57:20; CPU 6.1 % before and 5.0 % after), where its
    3 M sends of `Level0Fixture sumTo: 3` exceeded `manytalk run`'s step budget.

  The nearest rows: the idle section's `pure:` loop, a `MAY_SPECULATE` callee under the floor,
  0.49 % under the flag against main's −0.40 %; and the thrash section's `guarded:`, suppressed
  until the epoch moves after 13 attempts, 1.01× against 1.00×. WS-P2.2's table measures a
  suppressed callee's own row.

The constants stay as they were, P2.2's starting point, which it sets by its numbers:
- `LEVEL0_FLOOR_NS`: 30 µs.
- `LEVEL0_CREDIT_NS`: 30 µs, new. It equals the floor by construction: a wait that comes after
  the attempt ran as long as the floor overlapped what a wake costs. The kernels' rows show its
  effect at that value.
- `LEVEL0_ZERO_OVERLAP`: 4.
- `LEVEL0_BACKOFF_MAX`: 10.
- `LEVEL0_ELIGIBLE_SENDS`: 4.
- `PREDICTOR_ENTRIES`: 1024; `PREDICTOR_WAYS`: 2.
- `LEVEL0_SLOTS`: 8; `LEVEL0_CHUNK_WORDS`: 256.

**Verification** (on the branch merged with main 5c5bc52, head 818edce):
- **The suite**, 1753 tests under each executor: 1666 passing and 87 skipped without the flag,
  as on main; 1706 and 47 with it (main 1698 and 55). The fault-injection build: 1710 and 43
  without the flag, 1750 and 3 with it.
- **`Conformance-LevelZero` under `--level0`**: 40 passing and 3 skipped under each executor, over
  reference seeds 1 to 300 and parallel seeds 1 to 100. Under `MANYTALK_GC_STRESS=7` in the
  debug build the same with each executor; the parallel run needs `--timeout 300`, the 10 s
  default being too short for a debug build that collects at every seventh allocation.
- **The interleaving packages** (the stage-6 gate's 152 tests) over reference seeds 1 to 100
  without the flag: as on main 5c5bc52.
- **The model and the rows**: `level0_model` at its full bound with every seeded defect;
  `level0_rows`.
- **The counts**: after the whole suite without the flag, every count of `RuntimeDiagnostics
  levelZero` is 0 (a scratch package's last test).
- **The image and the version**: 572 classes and 6728 methods, runtime layout 9; `manytalk
  --version` unchanged (0.1.0).
- **`scripts/check.sh`**: green on the branch before the merge and after it (14:13–14:30).

My heavy jobs met two other slices' holds:
- a 21-second parallel soak during WS-B8.2's hold (11:37–12:14);
- the suites and the GC stress runs from 13:03 to 13:07:58, during WS-A12.3's Hold A, reported
  at once, and A12.3 repeated its runs from that window.

Nothing of the slice runs, and the measuring lock is free.

## Implementation notes of slice L1.3 (WS-L, round 2)

Slice WS-L1.3 (2026-10-30; a follow-up of slice L1.2) on main 4af8938, where L1.2, E9.1 and A12.3
are merged. Its subject is G.5 (ii)'s idle row: L1.2's hold had measured the idle `Plain` loop at
2.08 % under the flag, against main 5c5bc52's 0.81 % and the 2 % that G.5 (ii) allows. It tried
the lever L1.2's notes named, then WS-P2.2's.

Each try was measured in a window of its own against main 4af8938, whose base was built in the
scratch directory: `level0_costs --only idle` (three pads; `Plain`, `rejected:`, `pure:`) and
`--only attempt,handoff`. The flag was off and on alternately, run by run; each row had a warm-up
and the median of five runs. **Both tries are reverted by their keep rules: the slice changes no
code.**

**The quiet reading of main.** In try 1's window main 4af8938 — L1.2's code — costs **0.00 %**
on the idle `Plain` loop under the flag: the median of the pads, 1.94 / 0.00 / 0.00 %. That
window's quiet reading was 2.7 %, after a 14-minute wait; the sections' brackets were 2.7–3.0 %
by my script and 5.0 / 3.1 % by the bench. In try 2's window main costs 0.26 % (0.26 to
0.86 %). **On a quiet machine L1.2's code costs about nothing on the idle loop. The 2.08 % of
L1.2's hold was that session's layout and noise.**

**Try 1: the hold's arms out of the hot loop.** The lever of L1.2's notes:
- `Exec::Level0Hold` removed. The hold rode in L1.1's one `Exec::Level0Wait` arm, which carried
  the `Resolution` (`Wait` or `Hold`) instead of the slot.
- `Interpreter::level0_park` and `level0_park_send` cold and never inlined, each choosing the
  frame and the wait; `level0_park_checkpoint` folded into the first.
- The barrier gate in `send` L1.1's match again.

I did not fold the hold into `Exec::Control`, as the brief had it. Building the parked step in the
cold `level0_resolution` needs the instruction's `pc`, from which the `ReExecute` frame executes
the instruction again, and that function does not have it. Passing it would add two arguments at
every barrier's and observation's call site in `exec`: more code in the hot function, the
opposite of the lever.

Window: the lock taken 16:52:47, released 17:18:52. Numbers, this tree / main, the medians of the
pads with their ranges:

| row | flag off, ms | flag on, ms | cost under the flag |
|---|---|---|---|
| `Plain` | 3077 (3074–3091) / 3035 (3035–3044) | 3109 (3107–3120) / 3035 (3035–3103) | 0.97 % (0.94 to 1.14) / 0.00 % (0.00 to 1.94) |
| `rejected:` | 3245 (3236–3246) / 3214 (3212–3228) | 3254 (3254–3262) / 3210 (3202–3225) | 0.28 % / −0.09 % |
| `pure:` | 3220 (3217–3244) / 3191 (3162–3205) | 3230 (3212–3269) / 3206 (3190–3208) | 0.40 % / 0.47 % |

- `attempt` (`one:`): 120 ns a send on one worker and 115 on 15, against main's 85 and 80.
- `handoff` (`zero:`): 85 ns a send against 90.

The keep rule was: the `Plain` loop's median cost under the flag falls, and no other row moves
beyond its spread. The cost did not fall, and every loop ran about 1 % slower with the flag off,
which is the binary's layout. **Reverted.**

**Try 2: fail fast on a full table.** WS-P2.2's finding, from the code:
- An accepted slot stays `Resolved` until its issuing frame returns (D.5).
- So a loop that sends a candidate from its own frame — the doit's — makes eight attempts and then
  runs with a full table.
- Every later candidate send of that frame pays all of `level0_consider` and then runs inline:
  the predictor's lookup, the process's and the operands' checks, the authority's `verdict_at`,
  the scheduler's slot lookup, the `Arc` clone, `take_inline`, `level0_sweep` and the slot search.
- The predictor learns nothing from it.

The change: after the process's cheap checks, which come after the predictor's say so that its
side effects stay as they were, an existing table is swept, and with no free slot the send runs
inline at once. The later sweep went: an existing table has been swept by then, and a new one is
all free. The counts are unchanged: a 2 000-send loop makes 2 000 candidates, 8 attempts and 8
acceptances on both builds.

Window: the lock taken 17:25:05, released 17:48:24. The quiet reading was 2 % at 17:36:08, after
an 11-minute wait; the brackets were 2.3–2.8 %. Numbers:

| row | flag off, ms | flag on, ms | cost under the flag |
|---|---|---|---|
| `Plain` | 3054 (3050–3056) / 3038 (3023–3043) | 3068 (3058–3075) / 3049 (3046–3051) | 0.39 % (0.13 to 0.82) / 0.26 % (0.26 to 0.86) |
| `rejected:` | 3191 (3186–3209) / 3192 (3187–3199) | 3207 (3203–3240) / 3195 (3192–3221) | 0.38 % / 0.25 % |
| `pure:` | 3174 (3168–3190) / 3196 (3179–3198) | 3178 (3155–3181) / 3186 (3164–3188) | 0.13 % / −0.38 % |

- `attempt` (`one:`): 282 / 283 ms with the flag off and 294 / 301 ms with it on one worker, so
  **60 against 90 ns a send**. On 15 workers, **55 against 85**.
- `handoff` (`zero:`): **50 against 75 ns a send**.

The full-table path fell by about a third, 25 to 30 ns a send. That is beyond the spread of main's
readings over both windows (80 to 90 ns). But the `Plain` loop's times moved beyond their spread
with the flag off and on alike: +16 and +19 ms, about 0.5 %, and the ranges do not overlap. The
rule was: keep it if the `attempt` row falls beyond its spread and no idle row, the flag off or
on, moves beyond its own. So it is **reverted**.

The flag-off path does not run the changed code. Both tries' binaries ran the `Plain` loop 0.5 to
1.4 % slower with the flag off than main's. That is a difference of the binaries' layout, not of
the code measured: the two were built from trees at different paths, which alone changes the
strings the binaries embed.

The change, for P2.2's table and a later decision: in `level0_consider`, after the process's
checks,

```rust
if let Some(table) = process.level0.as_deref() {
    self.level0_sweep(heap, process, table);
    if table.free_slot().is_none() {
        return None;
    }
}
```

with the later `level0_sweep` removed.

**The attempt and handoff rows, corrected.** L1.2's notes put those rows' "9 attempts, then none"
down to the predictor's suppression. P2.2's reading is the right one:
- The rows send their candidate from the doit's own loop.
- Its eight accepted slots stay `Resolved` until the doit returns (D.5). The ninth attempt is the
  one a guard dropped; its slot was rewound and freed.
- Every later send runs inline through the full-table path above.

So those rows never measured the predictor nor an attempt's round trip: they measure the
full-table path's cost per send. So does L1.2's `pure50:` thrash row, which is observed at once
from the doit's loop.

**Verification**: the tree is main 4af8938's code, with no crate changed. `scripts/check.sh` is
green on it with these notes. The constants are unchanged (P2.2's). Nothing of the slice runs,
and the measuring lock is free.

## Implementation notes of slice L1.4 (WS-L, round 2)

Slice WS-L1.4 (2026-10-30) on main c4cf6df, where WS-E9.2, WS-D8.2 and L1.3's notes are merged. It
adopts L1.3's second try, the fail-fast on a full attempt table (WS-P2.2's finding), which L1.3
had reverted on a reading that did not reproduce.

**The change** (`mt-interp::level0`, `Interpreter::level0_consider`). After the process's cheap
checks — themselves after the predictor's say, so that its side effects stay as they were — an
existing table is swept, and with no free slot the send runs inline at once:

```rust
if let Some(table) = process.level0.as_deref() {
    self.level0_sweep(heap, process, table);
    table.free_slot()?;
}
```

The later `level0_sweep` before the slot search went: an existing table has been swept by then,
and a new one is all free. A send whose table is full — eight slots resolved and kept by a loop's
own frame until it returns (D.5), or live — so no longer pays the operands' checks, the authority's
`verdict_at`, the scheduler's slot lookup, the `Arc` clone or `take_inline`, which the full table
makes moot. Candidacy is counted where it was, and the suites' and soaks' counts are main's. One
corner behaves differently. A send that a rewind left its frame at (H.3's inline-once flag) and
that finds the table full now keeps its flag for its next candidacy, where the old order spent it
on the full table; it still runs inline once, a little later. The code is the patch L1.3's notes
recorded, which P2.2 measured: only its comment and `level0_consider`'s rustdoc name this slice,
and its `if table.free_slot().is_none() { return None; }` is written `table.free_slot()?;` for
clippy's `question_mark` lint, the same code.

**The measurement: WS-P2.2's Hold 2** (20:49–21:36, quiet), in the `RESULTS.md` section of commit
f58963ef on branch `worktree-agent-a5777db4e6504b9bc`. P2.2 built a scratch build `fullfst` of
exactly this patch, at a source path of the same length as the tree it was compared with: c28a66e,
main c4cf6df plus P2.2's benches.
- **The full-table idle row** (P2.2's `full` row, a looped pure method sent from the loop's own
  frame): +3.03 % (2.18–3.61 %) under the flag on main, about 86 ns a send; +1.37 % (1.25–2.50 %)
  with `fullfst`, about 60 ns.
- **Every other idle row**, flag off and on, within −0.6 % to +0.3 % of main's.

L1.3's +16 ms reading of the `Plain` loop did not reproduce. It came from the path length, which
changes the strings a binary embeds, as L1.3's notes suspected. By L1.3's keep rule — the full-table
path falls beyond its spread, and no idle row moves beyond its own — the change is kept.

**The floor, and a cap tried and not kept** (a commit of its own, after the fail-fast). The
measurement is WS-P2.2's Holds 6 (03:16–03:51, mostly quiet) and 7 (03:56–04:32, quiet), in the
`RESULTS.md` of its branch `worktree-agent-a5777db4e6504b9bc` once written up. Hold 6 measured each
constant as a one-constant scratch build against c28a66e at an equal-length path. Hold 7 measured
the three changes together as a scratch build `l14-all`: this slice's fail-fast, the floor at
15 µs and the cap at 2.
- **`LEVEL0_FLOOR_NS`, 30 → 15 µs, kept**, and `LEVEL0_CREDIT_NS` with it, which equals the floor
  by definition.
  - The eight-way kernel of 10 µs bodies goes from 1.01× to 1.86× on 15 workers (96 744 of
    100 000 sends attempted): its attempts are no longer found zero-overlap.
  - The four-way one stays at 1.00×: its attempts still finish under 15 µs, since the floor counts
    from the issue to the completion and so takes the wake's time in with the body's.
  - `thrash`, idle and the 1 µs and 100 µs kernels do not move.
- **`LEVEL0_BACKOFF_MAX`, 10 → 2, tried and not kept.** With it, a method is suppressed for 2 and
  then 4 candidacies, and after its third lesson until the code epoch moves.
  - Alone (Hold 6), it took the corpus's common tests to +9.9 % under the flag from +12.0 %: 3
    guard drops before a method's lasting suppression instead of 11, and 12 zero-overlap attempts
    instead of 44.
  - Beside the floor (Hold 7), that gain was not confirmed: the flag cost 10.9 % with `l14-all`
    against 10.0 % on c28a66e, and c28a66e alone ranges 10.0–12.1 % across Holds 5 to 7.
  - It also cut the floor's gain. The eight-way 10 µs kernel read 1.67× / 1.63× against 1.86×
    with the floor alone: a record's third back-off lasts until the epoch moves, so 7 876 of
    100 000 sends were no candidates at all, and 168 were counted down, (2 + 4) per record.
  - The 100 µs kernels, thrash, idle and the full-table row (50 against 92 ns a send) were as
    before.

Following P2.2's recommendation, the integrator decided: this slice ships the fail-fast and the
15 µs floor, and the cap stays at 10. The floor had been set at three times A11.6's measured push
wake (7–13 µs) before anything speculated; P2.2's table shows the shorter floor gaining where
attempts of 10 µs run beside each other, and costing no row. No test asserts either constant's
value.

**Verification** (on main c4cf6df with the change, each heavy job started through a guard that
waits while the measuring lock exists):
- **The suite**, 1772 tests: 1681 passing and 91 skipped without the flag under each executor;
  1728 and 44 with it — main c4cf6df's counts, its reference runs taken beside.
- **The fault-injection build**: 1725 and 47 without the flag, all 1772 passing with it.
- **`Conformance-LevelZero` under `--level0`**: 47 of 47 over reference seeds 1 to 300 and parallel
  seeds 1 to 100. Under `MANYTALK_GC_STRESS=7` in the debug build with each executor: 47 of 47 with
  each (the parallel run under `--timeout 300`, the 10 s default too short for a debug build
  collecting at every seventh allocation).
- **The model and the rows**: `level0_model` at its full bound with every seeded defect;
  `level0_rows`.
- **`scripts/check.sh`**: green (23:02–23:20, begun through the guard once WS-P2.2's lock was
  gone). A first run from 22:16 stopped at clippy's `question_mark` lint on the patch's
  `if … is_none() { return None; }`, now `table.free_slot()?;`. The suite's counts above were
  taken before that rewrite, which is the same code.
- **The live gauge's test** (below): `mt-interp`'s Level 0 tests, 13 of 13, the new one among
  them.
- **The image**: 574 classes and 6847 methods, as main's; runtime layout 9; version 0.1.0.

All of it again on the final code, the fail-fast and the 15 µs floor (05:08–05:44, the lock
free throughout):
- every suite count above;
- `Conformance-LevelZero` 47 of 47 over reference seeds 1 to 300 and parallel seeds 1 to 100, and
  under GC stress 7 with each executor;
- `level0_model` at its full bound and `level0_rows`;
- `mt-interp`'s Level 0 tests, 13 of 13;
- `scripts/check.sh` green (05:26–05:44).

A run with the cap at 2 as well had passed the suites, the soaks, GC stress, the model and the
rows (03:55–04:49) before the decision. Its `check.sh` was stopped, and the back-off test it had
needed restated in the cap's terms is back as it was.

**The live gauge** (WS-P2.2's question from its Hold 3). After the soak's selection ran once under
the flag on 15 workers — 118 classes and 974 tests; 31 374 attempts, 17 950 accepted, 13 163
dropped — 100 attempts were counted live at the pass's end. Does the gauge stay exact when owners
end with abandoned attempts? It does, by construction:
- Every attempt raises the gauge once, at its issue (`level0_issue`, beside `attempts`).
- It lowers the gauge exactly once, with exactly one of `accepted` or `dropped`:
  - `level0_accept` at an acceptance;
  - `level0_count_drop` at the owner's look at a dropped slot or a stale one;
  - `level0_abandon` at an abandonment — C.7's later slots, C.8's cancellation, or the owner's end
    in `level0_end` — counted once under the issue record's `abandoned`.
- The drops that follow an abandonment count nothing more: the owner's `Held → Dropped` and
  `Done → Dropped` compare-and-swaps, the runner's second looks after its publication and after
  its hand-back (818edce), and the owner's look again (`level0_settle_abandoned`).

So within any one snapshot `attempts − accepted − dropped` equals the gauge, and an owner that
settles leaves nothing live: `level0_end` abandons whatever it has not resolved. The new test
`an_owner_cancelled_with_live_attempts_gives_each_back_to_the_live_gauge_once` (`mt-interp`'s
Level 0 tests, seeds 1 to 3) checks this for a structured child cancelled by its sibling's failure
with an attempt it never observed: the attempt is counted as dropped by cancellation, every
attempt is accepted or dropped, and nothing is live afterwards.

The pass's 100 are attempts of processes that had not ended when it read the gauge, for instance
a process parked with attempts issued and not yet observed. Its own figures differ from that
identity, 261 against 100, so they mix windows or snapshots; read in one snapshot, after every
process of the pass has ended, the gauge is 0. No accounting bug, so no fix.

**Round 3's open WS-L questions**, from P2.2's notes. The same pass refused about 2.1 million
candidacies past the predictor — full tables, inadmissible operands, a receiver never admissible —
against its 31 374 attempts, so the first two questions weigh:
- **A candidate whose receiver is never admissible.** `OrderedCollection >> roomFor:` in the
  `Plain` loop's wrap-around is refused at the receiver test (C.1, an ordinary receiver whose slots
  it reads) on every send. The predictor never learns of it, since a refusal teaches it nothing, so
  the send pays its candidacy each time. One lever: a refusal that teaches the record, as a drop
  does.
- **A slot held by a long-lived frame** (D.5). An accepted slot is freed only when its issuing
  frame returns, so a loop in a long-lived frame — a doit, a server's loop, an actor's turn
  method — fills the table with eight resolved slots and speculates no more until it returns.
  This slice makes that state cheap, not rare. A lever would free a resolved slot once its result
  has been substituted wherever the frame can still read the deferred reference.
- **One back-off cap for two kinds of lesson** (P2.2's Hold 7). `LEVEL0_BACKOFF_MAX` serves both
  guard drops, which repeat at a cost, and zero-overlap lessons, which a run beside other work may
  undo. The cap at 2 cut the floor's gain by taking a kernel's records out of candidacy for good.
  A cap for drops alone would separate them.
- **The floor measured on the attempt's own run.** The floor counts from the issue to the
  completion, so it mixes the body's time with the wake's (P2.2's Hold 6). An attempt of 10 µs
  waited for 10 µs reads 20, and one woken at once 10. The four-way 10 µs kernel stays under
  15 µs and gains nothing. Measuring the floor on the run alone — `note_started` to `note_done`,
  both already kept per slot — would give the full gain of the 10 µs kernels, and would not count
  against the attempt a wake the owner's own scheduling caused.

## Implementation notes of slice A12.3 (WS-A12, round 2)

Slice WS-A12.3 (J rows 5 and 6, L.5, L.9's row A12.3; ADR-018 G.3 and its open question 6; D37
question 10), 2026-10-30, on main cfc388f (D46, D47). It issues retired tags again once a full
collection proves that no live object carries them, which turns 0.1.0's horizon — a lineage spent
after its 2³² − 3 tags — into a bound on the tags held at once. What landed, crate by crate:

- **`mt-heap`: the census** (`census.rs`, new; `gc.rs`, `lib.rs`, `image.rs`). `TagCensus`, one
  bit per tag of the issued range from `FIRST_CENSUSED_TAG` (3, the first dynamic tag) below the
  limit its hooks ask for — the tables' high-water mark —: tags 0 and 1 and region 0's tag 2 are
  never noted (ADR-001: no subdivision's; region 0 never retires). The copier carries it
  (`Copier.census`) and `fwd` notes the H1 tag of every object it copies, where the copy reads H1
  anyway: one subtraction and one comparison per object, and, for a covered tag that is not the
  previous object's, one bit set, the first bit of a word recording the word. The bitmap lives in
  the shared heap from one collection to the next (`SharedHeap.census`), allocated zeroed and grown
  with the mark — all zero between censuses, so growing copies nothing —, and a census clears only
  the words it touched. The runtime's part is `CollectionHooks`, registered once per heap
  (`SharedHeap::set_collection_hooks`, `has_collection_hooks`): `census_limit()` before the copy,
  `census_taken(&TagCensus)` after it — both inside the collection's round, both part of the pause
  —, the census read through `proves_absent(tag)` and `absent_mask(word)`, 64 tags at a time; a
  collection whose hooks ask for none notes nothing; `GcStats.censuses` counts those that took one;
  an image's relocation (`Heap::load`) takes none.
- **`mt-authority`: the reissue** (`tables.rs`; `shared_tables.rs`; `fresh.rs`'s debug accessor;
  `batch.rs`'s module documentation and its tests' budgets; `lib.rs`). The tables keep the retired
  tags that **await a census** as runs (`awaiting`): a record leaving the map (`retire`,
  `retire_subtree`), a batch leaving the tables with its retired slots, its promoted slots whose
  record left the map since and its unused tags (`drop_spent_batches`), a restore's gaps
  (`retire_tags`). `census_limit()` answers the mark while a tag awaits or a spent batch waits to
  leave; `reissue_absent(absent)` frees the awaiting tags the census proves absent (below); the
  **free** tags are runs (`free`) issued again before the mark grows — `issue_tag` for a record of
  the map takes the highest, `reserve_batch_tags` for a worker's batch the top of the highest run
  that holds the whole batch, else the mark, else the highest run's tags when the mark has fewer
  left — and a free run that reaches the mark lowers it (`trim_free_top`). A restore takes its own
  root tag above the mark, never a free one (`create_region_rooted`). `TagReissue` is the tables'
  `CollectionHooks`: its `census_taken` frees and, when a tag became free, flushes every authority
  cache inside the round — the shared epoch advanced, every process the scheduler holds flushed
  through its `Quiescer` —, as `Interpreter::flush_every_cache_in_round` does. `TagBudget` gains
  `free`, `reissued` (the tags returned so far) and `held` (the tags below the mark that are not
  free); `issued` counts every issue, a reissued tag again, in 64 bits; `available()` is the limit
  less `held` and the credits. `awaits_census(tag)` and `is_free_tag(tag)` answer a tag's state
  (diagnostics, tests).
- **`mt-interp`** (`retirement.rs`, `primitives/system.rs`). `Interpreter::install_tag_census`
  registers `TagReissue` (the session's tables, its scheduler as the flush) with the heap; every
  retirement batch calls it before it retires anything (idempotent: the heap keeps the first), so a
  session that retires nothing censuses nothing, and the first collection after its first batch
  also censuses a restored image's gaps. `tagBudget` answers
  `{ issued. retired. credits. remaining. reissued }`, the fifth field new; `retired` is `issued`
  less the live subdivisions, the issues that retired.
- **The corpus.** `RuntimeDiagnostics class >> tagBudget`'s comment and the class comment's M7
  paragraph (WS-L's file, a small change in a commit of its own); `corpus/PRIMITIVES.md`'s row;
  `InspectorPrimitivesTest`: the record's five fields, the remainder bounded by the tags reissued
  meanwhile (a census during a test may raise it), and
  `testTagBudgetReissuesRetiredTagsAfterAFullCollection` — rounds of 300 allocating callbacks, a
  forced collection after each, until `reissued` moves (`tagBudget reissued` counting after a full
  collection, L.9).
- **Tests.** `mt-heap`: the census's bitmap (noted, proved absent, the reserved tags and the tags
  from the limit on outside it; reused and grown), and a collection taking the census its hooks ask
  for inside its round — a dead object's tag proved absent, a live one's not, a census under
  collector stress, none when the hooks ask for none. `mt-authority`: a retired tag reissued only
  after a census proves it absent, the one a live object carries kept and its alias failing for
  every principal, the reissued tag's fresh record (no parent, no child, `range_grants` 0, its new
  region's) and its new owner's verdict; the mark lowered over free tags at its top and a restore
  taking its own tag; a retired child's tag out of its parent's lazy list before its reissue, the
  parent's later retirement leaving the new record alone; a batch's tags returning once it leaves
  the tables, a pinned batch's retired slot kept, the next batch taking a free run whole; and
  `TagReissue` over a real heap and collection — no census while nothing awaits, the flush (the
  shared epoch, the scheduler's quiescer) only when a tag became free. `tx_grants` (J row 5's
  "alias tests extended to a reissued tag"; the file had no test by that name, so two legs, both
  executors): `a_retained_alias_keeps_its_retired_tag_and_fails_before_and_after_the_reissue` — an
  alias the harness retains into a region retired with its owner keeps the region's tag from the
  reissue and fails with `OwnershipError`, read and write, before and after the regions created
  since took the returned tags (the free ones first, then the mark), a stale admission of a
  returned tag in a parked process's caches gone after the round that returned it, the alias's tag
  returned once the alias is dropped —; and
  `transaction_local_grants_over_regions_on_reissued_tags_wait_and_return` — two owners' regions
  on returned tags lent through exclusive transaction-local grants, the owners' bytecode and
  primitive accesses waiting and completing after the commit, the records counting no range grant
  afterwards.

**The proof and its order inside the stop.** A collection's leader stops the world (every other
worker parked at a safepoint or inside an allocation's request, or held idle), then: (1)
`census_limit` under the tables' read lock, released; (2) the copy — the roots traced, the tables'
trace taking and releasing their write lock —, every survivor's tag noted; (3) the new space
installed (chunk table, `IdTable`, the flip); (4) `census_taken` under the write lock: the spent
batches leave the tables, their tags awaiting; every list of children that may still name a
retired child (`lazy_parents`, ADR-018 A9.1's lazy removal) is compacted; the awaiting runs,
sorted and merged, are cut around the batches the tables hold — a tag inside one leaves the list
and returns with its batch — and sorted by the census 64 tags at a time, the absent ones freed
(their kind and seal bits cleared), the carried ones awaiting the next census; the free run that
reaches the mark lowers it; the lock released; (5) when a tag became free, the shared epoch
advances and every process the scheduler holds is flushed; (6) the round's release. The proof
holds until the tag is issued again: the collector copies H1 verbatim, an allocation takes a live
selection's tag, `set_tag` a live subdivision's (a registration, a consolidation) and completion
tag 1, so nothing writes a retired tag into an object. No structure names a freed tag: grants and
leases name live subdivisions only (a region a grant names never retires, `retirable`; a default
subdivision retires with its forgotten holder, whose grants returned first, D.6, or before that with the
storage of its invoker or the region of its owner, and then its lease record goes with it,
`forget_ended_default`: several workers can forget a child after its invoker), a pending
registration names a footprint or a storage, and the batch's range and the lists of children are
handled above; debug builds assert it over every grant, lease record, valid footprint and record's parent
(`assert_unnamed`, which says who names the tag). An allocation lease's record comes and goes with its grant, and the
footprints of a region are freed before its subdivisions. Beneath a default subdivision that never escaped only the
subdivisions of settled children hang: whoever registers a subregion there, or lends one, has reached an object of it.
`retire_defaults` retires a subdivision only if its record is still that child's. No cache admits a freed tag: the processes the scheduler holds are flushed in
the round, and a running process — the leader's own, a worker's parked inside an allocation, whose
caches J.6's shared epoch reaches for shared verdicts — caches only tags it holds authority over,
none of which retires while it lives (ADR-018 G.3: a retired tag is one nobody can hold authority
over again, and every loss of authority flushes the loser's caches: a lease's return, an escrow, a
transfer).

**J row 6, the batches: the scan stays, no index by holder.** The census does not replace A11.5's
scan over the taken slots of the batches that still answer for a record: it proves that no object
carries a tag, not that a holder was forgotten, and a forgotten holder's record must leave the
tables at its retirement batch, census or none, while a census runs only at a collection. What the
census changes: a retired slot's tag returns to the budget once its batch has left the tables, and
so do a batch's unused tags, no longer only at an image save; a batch a live record pins keeps its
retired slots' tags out of reach until its last record retires or is promoted, since the lookup by
tag needs the batches' ranges disjoint and a tag inside a held batch's range is never freed.
No workload shows either cost: in Hold A's sustained probe (ten operations of 100 000 allocating
callbacks in one process on 15 workers, every callback's record a batch's slot, every holder
forgotten and retired by a retirement batch's scan) an operation takes the same time on main and on
the slice — 1118 against 1125 ms for the ten, the census's two rounds included —, and the tags held
at the end, about 425 000 of the million issued, are those issued since the last census with the
open batches' unused ones, where main holds every one.

**The horizon's new sentence, for WS-H2.2** (the statement's known limits and `SECURITY.md`; L.5,
D37 question 10): *An image lineage holds at most 2³² − 3 region tags at once: since M8 every full
collection returns the retired tags no live object carries, and they are issued again before the
lineage's high-water mark grows (ADR-022 J row 5). A workload exhausts the budget only by spending
it between two full collections — a parallel callback or a future that allocates spends one tag,
about 1.3 hours of such callbacks on 15 workers without a collection (14 on one), while such a
workload collects about every half second; compute-only callbacks and futures spend none, the
stage-6 soak about 8 500 tags a seed.* (`sched_costs --only horizon` on the merged tree, Hold A
below: 884 956 tags a second on 15 workers, 84 531 on one, the soak's 8 475 a pass; the collection
interval from the sustained probe: two collections in 1 000 000 allocating callbacks, 1.1 s on 15
workers; an allocating future's tag from Hold B's count of `gc_costs`' futures. The bench
reads the same number on main, 1.3 hours: before the slice it was the lineage's lifetime, now it is
the longest interval between two collections the budget allows.) The slice brought WS-H2.1's
documents to the same facts in a commit of its own: the glossary's *tag budget* and *tag budget's
horizon* entries and a new one, *tag census*; `docs/understand/architecture.md`'s section 3 (the tables'
paragraph) and section 4 (the rounds of the shared heap and M4's overview). The statement's known
limits and `SECURITY.md` stay H2.2's (L.7's table).

**The interface WS-W2.1 builds on** (ADR-023 G.6–G.7). `mt_heap::CollectionHooks` (`census.rs`),
one registration per heap (`SharedHeap::set_collection_hooks`), asked once per collection in
`SharedHeap::collect_world` (`self.hooks.get()`): `census_limit()` before the copy and
`census_taken(&TagCensus)` after the copy and the weak pass, both by the leader inside the round.
W2.1's weak policy joins the trait as a method asked before the copy beside `census_limit` — a
default method keeps `TagReissue` as it is —, the policy travels in `Copier` beside `census`, and
`copy`'s signature gains its parameter beside `census: &mut TagCensus` (`Heap::load` passing its
own, as it passes an empty census); `Collected` is unchanged. The tables' accessors W2.1 needs for
the lent regions and a tag's domain (G.7) go beside `census_limit` in `tables.rs`, and the
registration (`Interpreter::install_tag_census`, `mt-interp/src/retirement.rs`) is the place to
install the hooks once they carry the policy — eagerly then, since a session that never retires
still needs its weak policy.

**The numbers.** Two holds of the measuring lock in the integrator's windows, on the machine the
benches report as an Apple M4 Max (16 hardware threads, 12 performance cores), `rustc 1.99.1`;
release builds of `git archive`s of main 5c5bc52 (*base*) and of the slice's tree merged with it,
42dca9d (*mine*), at paths of equal length, each over the image it built from its own corpus.
**Hold A**, 2026-10-30 13:03:17 to 13:44:12: 164 readings of 5 % or more while the machine settled
from other slices' runs, the first quiet one at 13:10:56 (4.7 %), no run started before it; the
driver was replaced at 13:13 under the same lock (`hold2.py`: no repeat of the horizon's runs,
whose tag counts do not depend on the load; one of a timed comparison while the window allowed).
The machine's idle level stayed at the line, so **every run was marked** (5.0 to 18.6 % before or
after it): under the session's rule its timings are data, its tag counts exact.

| row (15 workers unless named) | base | mine |
|---|---:|---:|
| G.5's allocating callbacks, one operation of 100 000 a process: ms (medians of 5) | 107 | 108 |
| … collections during it, tags issued, tags held after it | 0, 100 000, about 100 360 | 0, 100 000, about 100 360 |
| ten such operations in one process: ms (medians of 3) | 1118 | 1125 |
| … collections, tags returned by the censuses, tags held after them | 2, —, 1 000 263 | 2, 577 857, 422 406 |
| `sched_costs --only horizon`: G.5's allocating rows, ms; tags a second; hours | 113; 884 956; 1.3 | 113; 884 956; 1.3 |
| … on one worker: tags a second; hours | 84 317; 14.1 | 84 531; 14.1 |
| … the stage-6 soak's selection: tags issued, retired a pass; hours at its rate | 8 474.7, 6 400.0; 2 597 | 8 475.3, 6 400.7; 2 619 |
| `sched_costs --only subdivisions`, allocating callbacks: ms; speed-up (medians of 3) | 114; 9.78× | 117; 9.38× |
| … compute-only callbacks: ms; speed-up | 98; 10.10× | 99; 10.17× |
| … allocating on 8, 4, 2 workers and one: ms | 174, 315, 658, 1157 | 173, 311, 611, 1164 |
| `tx_costs --only plain`, C.1's loop, two runs of medians of 5: ms | 3134, 3110 | 3171, 3150 |

What they say. A single operation of 100 000 allocating callbacks collects nothing in either build,
so the census costs it nothing — the probes read it at 107 and 108 ms, the horizon's section at 113
and 113 —, and the subdivisions row's 114 against 117 ms is the marked section's; the ten operations
in one process collect twice, and the slice's two censuses return 57 % of the tags issued, leaving
the tags issued since the last census held instead of every one, at the same time within 0.6 %. The
horizon's number does not move — the tags a workload spends a second are the same — but its meaning
does (above). C.1's loop reads 1.2 and 1.3 % slower in both runs, inside the 2–6 % spread M8.0's
notes recorded within one build: the slice changes no dispatch or access path, and no collection
of that doit censuses anything (no retirement batch registers the hooks), so it is the binary's
placement (E.2) — stated, not removed.

**Hold B**, 2026-10-30 15:19:12 to 15:54:25 (35.2 minutes, in the window after WS-L1.2's first
hold): `gc_costs --runs 1 --only heap,rate` ten times, the builds alternating run by run (base,
mine, mine, base, …), both sections in one invocation so that the bench's two settling waits were
paid once a run; the first quiet reading at 15:20:00 (4.7 %). The machine's idle level stood at the
line again — the window server and an interactive application busy beside the runs —, so the
driver (`holdb.py`) ran each invocation once and then repeated the marked ones once while the hold
allowed: of the nineteen runs, base's first and the repeat of base's fourth read under 5 % before
and after, every other one 5.1 to 17.1 % in at least one of its readings. Each value below is the
median of five runs per build — a run's unmarked try where it had one, else its first —, and its
timings are data, as Hold A's.

| `gc_costs --only heap`: the runtime's pause per collection, ms | 1 worker: base, mine | 4 workers | 15 workers |
|---|---:|---:|---:|
| 10 MB graph (22.5 MB live after), 20 collections a run | 7.18, 7.01 | 7.22, 7.13 | 7.34, 7.24 |
| 100 MB (117.5 MB live), 10 collections | 40.22, 39.40 | 40.64, 39.72 | 39.67, 39.71 |
| 1 GB (1068 MB live), 5 collections | 353.05, 352.84 | 373.95, 361.94 | 363.54, 364.59 |

| `gc_costs --only rate`, 100 000 bodies each allocating 16 Arrays of 16 slots | base: ms; collections; pauses' share | mine |
|---|---:|---:|
| allocating callbacks (`parallelCollect:`), 1 worker | 1483; 7; 1.8 % | 1480; 7; 1.8 % |
| … 2 workers | 771; 7; 3.6 % | 774; 7; 3.5 % |
| … 4 workers | 410; 7; 6.8 % | 411; 7; 6.8 % |
| … 8 workers | 235; 6; 10.5 % | 235; 6; 10.4 % |
| … 15 workers | 158; 4; 10.9 % | 158; 4; 10.8 % |
| allocating futures (batches of 10 000), 1 worker | 1734; 9; 1.9 % | 1731; 9; 2.0 % |
| … 2 workers | 936; 9; 3.6 % | 931; 9; 3.6 % |
| … 4 workers | 551; 15; 10.0 % | 550; 15; 10.1 % |
| … 8 workers | 469; 8; 6.5 % | 470; 9; 7.4 % |
| … 15 workers | 508; 9; 6.5 % | 513; 9; 6.8 % |

What they say. The heap section's doit retires nothing, so none of its collections takes a census:
its rows show what every collection pays for a copy that notes tags over an empty range, and that is
nothing measurable — mine reads at most 0.3 % slower (100 MB and 1 GB on 15 workers) and up to 3.2 %
faster elsewhere, 0.31 to 0.35 ms of pause per MB live on both builds. The rate section's operations
do take censuses: untimed probes of the same operations on mine after the hold
(`RuntimeDiagnostics tagBudget` and `collections` around one operation) count 4 collections and
90 305 of the 100 000 tags issued returned during the callbacks' operation on 15 workers (7 and
97 025 on one worker), and 8 and 90 909 during the futures' — 11 000 to 23 000 tags a census on
average —, where base returns none. The elapsed times stay within 1 %. The pause per collection (the
share times the elapsed time over the collections) stays within 0.1 ms for the callbacks on every
worker count (3.8 to 4.3 ms on both builds) and for the futures on 2, 4 and 8 workers — the 8
workers' 6.5 against 7.4 % is the count of collections, 8 against 9, which varies run by run on both
builds —; for the futures on 1 and 15 workers it reads about 0.2 ms higher on mine (3.66 against
3.85 and 3.67 against 3.88 ms; on 15 workers base's runs of nine collections 3.71 to 3.75, mine's
3.86 to 3.92), about 5 %, the share's rounding to a tenth of a per cent included. The likely cause,
not measured apart, is what a census does when it frees tags: the reissue over the awaiting runs and
the flush of every process the scheduler holds, the batch's 10 000 futures among them, where a
`parallelCollect:` materialises its invocations lazily. A lever if it ever matters (none of this
slice's): flush only the processes whose caches can name a freed tag.

**Departures**, each decided conservatively:

1. **The bitmap is cleared by its touched words and kept between collections**, beside J row 5's
   "a bitmap over the issued range": the range's history never costs a census (§29.1), only the
   live objects and the awaiting tags do.
2. **The mark comes down** over a free run that reaches it — beyond the brief —, so the census's
   range and a saved image's mark stay at the highest tag held.
3. **`TagBudget.issued` counts every issue** (64 bits) and `retired` the issues that retired, so
   that a workload's rate of issue — `sched_costs`' horizon reads `issued`'s delta — is the tags it
   consumes whether they come from the mark or the free runs; `available()` reads `held`, no longer
   `issued`. The record's first four fields keep their order and the bench runs as it is.
4. **The unused tags of a batch that leaves the tables** return through the census and count in
   `reissued`, though no holder ever had them: they await a proof like any tag below the mark
   without a record, which keeps one path for every tag that comes back.
5. **The registration is lazy**, at the first retirement batch of a session, in `retirement.rs`:
   no file of WS-L's (`mt-interp/src/lib.rs`) changes, and a session that retires nothing pays no
   census.
6. **The flush is the scheduler's and the shared epoch's**, as `flush_every_cache_in_round`; a
   running process's own caches are not reached (the argument above), as no quiescence round of the
   runtime reaches a process parked inside an allocation.
7. **`tx_grants`' alias tests**: the file had none by that name; the two legs above extend it to
   reissued tags, the first one retained alias by the harness — the only holder that can keep an
   alias into a region retired with its owner, which no Smalltalk program can (§4.20.1).
8. **The named-tag check is a debug assertion**; in release the retirement invariant (G.3) is the
   proof, as it already is for every verdict by tag.
9. **A pinned batch's retired slots are not reissued** (J row 6 above).
10. **ADR-002 amended too** (its "tables' storage" amendments), beside the brief's ADR-018 and
    ADR-001 notes, by CLAUDE.md's rule for an authority structure.
11. **The base is main 5c5bc52**, not cfc388f: main moved before the holds, and the slice's tree
    merged with it differs from it by the slice alone (the integrator's word).
12. **Hold A's procedure**: the first driver repeated every marked run three times, which would
    have spent the window on the horizon's two runs of 8 to 13 minutes; it was replaced under the
    same lock by one that repeats a timed comparison once while the window allows and the horizon
    not at all. Every run stayed marked; its timings are data.
13. **Hold B's procedure**: `heap` and `rate` in one invocation — ten invocations, not twenty —,
    so that the bench's settling waits (up to 60 s twice an invocation) fit the window; the marked
    runs repeated once after the first pass, not at once, so that every build's five runs came
    first; the censuses' counts from untimed probes after the hold.

**Verification.** On the slice's tree before the merge: `cargo test --workspace` green (82 test
runs, the crates' doc-tests among them); the SUnit suite 1663 tests, 1576 passing and 87 skipped
under each executor, main cfc388f's 1662, 1575 and 87 and the slice's one test; the fault-injection
build's 1663, 1620 passing and 43 skipped under each executor; under `--level0` 1663, 1608 passing
and 55 skipped under each executor; `MANYTALK_GC_STRESS=7` over `Conformance-Ownership`,
`Conformance-Borrowing`, `Conformance-Allocation`, the structured suites and
`InspectorPrimitivesTest`, 164 tests, 156 passing and 8 skipped under each executor; the transaction
and closed-children selection with the runtime's transaction suites over parallel seeds 1..100, 236
tests, 229 passing and 7 skipped; the exit tests in release (`tx_stress` 26, `shared_cells` 18,
`tx_grants` 20, `tx_families` 8, `lease_rows` 1, `level0_rows` 5, `level0_model` 2) and `tx_grants`,
`tx_families` and `level0_rows` under `MANYTALK_GC_STRESS=7`; `tx_grants`' new legs under stress 1,
3 and 7; two builds of the image byte-identical, `verify` green, `manytalk --version` unchanged
(runtime layout 9); rustfmt, clippy and rustdoc with warnings as errors. On the tree merged with
main 5c5bc52: the suite 1754 tests, 1667 passing and 87 skipped under each executor (main's 1753,
1666 and 87 and the slice's one); the fault-injection build's 1754, 1711 passing and 43 skipped
under each executor (main's 1753, 1710 and 43 and the slice's one); under `--level0` 1754, 1699
passing and 55 skipped under each executor; the stress selection's 164, 156 and 8 under each
executor and the seeds' 236, 229 and 7, as before the merge; the exit tests in release and the three
under stress with the counts above; `cargo test --workspace` green; `family_model` at its full
bound, its 5 tests in 359 s. `scripts/check.sh` on the final tree (a607ccc, these notes' last
sentence apart) passed every gate, 2026-10-30 15:58 to 16:15, its `Conformance-LevelZero` under
`--level0` 43 tests, 32 passing and 11 skipped under each executor; two earlier runs were stopped
by the slice's guard inside their `cargo test` when WS-L1.2 took the measuring lock (14:33, 15:57).

## Implementation notes of slice E9.2 (WS-E9, round 2)

Slice WS-E9.2 (2026-10-30, on main cfc388f) ships J row 9 — the administrator's cuts to 0.1.x (D37,
question 6) — and the processes tool's Workers column (L.5 as amended by the administrator's
decision D43), in `corpus/Web-Tools`, `corpus/Web-Server`, `web/`, `tools/browser_check.py` with
`tools/browser_legs.py` and their tests, over a small runtime change; ADR-008's notes "M8, the 0.1.x
cuts and the Workers column" record it in the protocol's terms, `docs/use/web-tools.md` the shapes.
What landed, with the exact names:

- **The scheduler's word** (`mt-sched`, a section of its own in `scheduler.rs`; none of WS-A12's
  driver functions or WS-L's helper-entry functions touched). One `WorkerRun` record per worker
  thread (`Scheduler.runs`, sized by `new` and `with_secondary_pool`), alone on its 128-byte line:
  `word`, 0 or the pid the worker runs with `RUN_SHELL` (bit 63) set for a speculative attempt's
  shell, which runs under its owner's pid (L1.1's notes); and `object`, `steps` and
  `parked_shell`, published only while the worker parks at a safepoint with the process. The
  functions: `publish_run(worker, pid, shell)` and `clear_run(worker)` (relaxed stores, the run's
  start and end), `publish_parked(worker, object, steps, shell)` and `clear_parked(worker)`,
  `worker_runs() -> Vec<WorkerRunInfo>`, `others_running(worker)` and `worker_counts() ->
  Vec<PoolWorkers>` (per pool: the threads, the busy ones, those running a shell, and the idle
  bookkeeping's spinning and sleeping counts). `mt-interp`'s executor publishes in `run_quanta`,
  which every run of a process passes — `run_one`'s, a driver's inline invocations (`run_claimed`,
  `run_family_driver`), a helper's shells and an owner's help (`run_level0_attempt`) —: two relaxed
  stores per run, the parked pair only when the attention word stops the world.
- **The Workers column** (D43). `processesSnapshot`'s records gain `workers` and `workerParts {
  running. attempts. members }`: the worker running the process, those running its attempts'
  shells, and those running a member of its structured operations at any depth, read through
  `Ledger::structured_ancestry` (ADR-019 I.2's: a fork's parent is its scope's owner, an
  invocation's its operation's). Under the parallel executor the snapshot is read inside a world
  stop (`Interpreter::stop_world`, a quiescence round) whenever another worker publishes a run, so
  that a process another worker holds is named from the object its worker published as it parked,
  with its steps — where before the slice its row showed neither —; the caller's own row comes
  first.
  `RuntimeDiagnostics workers` (the new primitive `workersSnapshot`, WS-L's table) answers `{
  executor. total. busy. attempts. spinning. sleeping. pools }`, counts only. In the tools:
  `diag.workers`, the rows' two keys, the **Workers** column after **Steps** (blank for none, its
  title the parts), the line above the table ("Workers: 15 of 15 busy · …"); the members' names and
  steps under `serve --parallel`. A shell's attempt counts for its owner (`attempts`), a member's
  run for the member and each structured ancestor (`members`). Data: an evaluation's
  `parallelCollect:` over 14 busy members on 15 workers reads 14 on its row and "15 of 15 busy";
  under `--level0` an owner with two attempts running reads `{ running 0. attempts 2. members 0 }`
  (it was helping one itself).
- **The cuts.** `diag.workers` (above). `lifecycle.actors`: the actors the session holds a handle
  for — its evaluator (the front process's control), the listener, the sources writer, and every
  `ActorControl` or `ActorReference` an evaluation answers (`ToolSession >> keepIfActor:`,
  `keepActor:control:`, at most `keptActorsLimit`, 16), a control's reference taken in the
  evaluating process, its principal — each `{ ref, name, role, state, turn, control, closable,
  reason }`, `turn` the pid of its current turn (`RuntimeDiagnostics actors`' `activeTurn`, matched
  by the reference's identity hash): the listener and each session's evaluator one row whose turn
  changes (E9.0's note). In a durable session the front process answers it, an evaluation running
  or not: its evaluator hands it the references (`ToolEvaluator >> shareActorsThrough:`, its first
  message after the init turn, then `shareActor:`; `ToolSession >> takeSharedActors` every slice).
  `lifecycle.closeActor { ref }` closes through the control (`ActorControl >> close`, §15.7) when
  the session's process is its principal, refusing otherwise (`closeRefusalFor:role:state:`,
  `mayClose:`). `inspect.elements { ref, from, limit }` (`inspectElements:id:`): the indexed
  elements a page at a time, `elementsPageDefault` 64, `elementsPageMaximum` 256;
  `unavailableOperations` is empty. The page: "This session's actors" (badge *lifecycle*) with
  **Close…**, the Inspector's **Elements** with **Previous** and **Next**.
- **Restricted Level 0 in the tools** (N.1, N.3; ADR-008's amendment). `diag.levelZero` answers
  `RuntimeDiagnostics levelZero` under `ToolSession class >> levelZeroFieldNames`
  (`levelZeroDiagnostics`), counts only. `diag.attempts` names the four elements a Level 0
  attempt's record appends (L1.2's `LEVEL0_ATTEMPT_FIELDS`: `kind`, `class`, `selector`, `slot`,
  in `attemptFieldNames`) and counts those records apart (`attemptsAnswerOver:limitedTo:`,
  `isLevelZeroAttempt:`): `level0` and `level0ByState`, while `byState`, `retries`, `families`,
  `members` and `byMember` count the transactions alone and `total` every record. The page: the
  badge *Level 0* beside *diagnostics* in the heading while the mode is `restricted` or a Level 0
  record is listed, a line of the session's counts (`describeLevelZero`), the totals line with the
  Level 0 attempts apart, and a **Kind** column after **Name** — `transaction`, or the badge
  *Level 0* with the method (`Class>>selector`) and the slot (`describeAttemptKind`,
  `#markLevelZero`).
- **The legs.** `browser_check.py --cancel` (the first tab's front process cancelled from the
  second tab's Processes view, its tab reconnecting to a new session) and `--workers` (the column
  under `serve --parallel`, `assess_workers`), `--inspect`'s sixth step (the pages,
  `assess_elements_pages`), `--attempts`' fifth step `attempts.level0_rendering` (stubbed answers
  with the flag and without, `assess_level0_rendering`) and its sixth, N.3's `attempts.level0` — a
  future's `Level0Fixture sumTo: 1000` held at `#level0Completed` (a `ScheduleScript` bound to the
  owner's name, F.4) in one tab, listed from the other (`level0_held_doit`, `assess_level0_held`),
  skipped with its reason and the leg incomplete against a server without the flag;
  `browser_legs.py`'s `SERVER_OPTIONS` starts `--workers`' server with `--parallel` and
  `--attempts`' with `--level0`.

**Departures**, each decided conservatively:

1. **An actor an earlier evaluation of a durable session spawned is listed, not closable.** D.7
   meant `lifecycle.closeActor` for "the actors the session's own evaluations spawned and kept";
   E9.0 moved the evaluations into turns of the evaluator actor, each a fresh process, and an
   `ActorControl` speaks for its principal, the spawning process, or for a turn of the actor itself
   (ADR-017 E.2, `Interpreter::spawner_holds`). So in the browser such an actor can be closed only
   by the evaluation that spawned it or by its own turns; the row says so and the close refuses
   (`OwnershipError`). A session evaluating in its own process (a test's) closes its evaluations'
   actors. Letting a later turn of the spawning turn's actor speak for the control — the actor
   being the turn's principal for its regions already (ADR-017 A.3) — would change ADR-017's
   authorization rule, not the tools; it is a question for the administrator, not built.
   *Decided on 2026-10-31 (D50):* the rule stays as built.
2. **Two more words beside the per-worker word**: the parked object and steps, written only at a
   safepoint's park. Naming a running process needs its object, which only its worker holds; a
   world stop orders the worker's stores before the leader's reads, and no collection moves an
   object inside a quiescence round, so neither the collector nor the word need change.
3. **`processesSnapshot` stops the world** under the parallel executor whenever another worker
   runs anything (once per Processes view refresh, as `waitChainsSnapshot` already did); a quiet
   image takes no stop. A process another worker holds at another kind of safepoint (one waiting
   to lead a round of its own) keeps its row without name or steps, as before. So does one that waits in
   the operating system, for as long as it waits, and one that is between two runs when the primitive
   looks for others that run, and is taken up before its row is read (2026-12-28).
4. **The count is inclusive**: an evaluation's row counts its members' workers and each member's row
   its own, so the column answers D43's question per process; the line above the table counts the
   busy workers once.
5. **`diag.workers`' busy is the published word** (the asking session's worker always): a worker
   between two runs — a driver claiming positions, a settlement — counts idle for that moment.
6. **A shell parked at a safepoint names its owner** (its object is the owner's, L1.1's departure 1)
   without steps: an owner helping its own attempt is parked in its worker's interpreter meanwhile.
7. **The caller's own row comes first** in `RuntimeDiagnostics processes`, since
   `ConnectionTask class >> activeProcessPid` finds it by its name and state and other running rows
   have names now.
8. **`diag.levelZero` is the slice's** although its brief names only the view's badge and leg: N.3
   and ADR-008's amendment give the operation to E9.2, and the view shows its record while the mode
   is `restricted`. A transaction's record keeps its seventeen elements and no `kind` (the page
   says `transaction`), and `byState` counts the transactions alone, so that a transaction's
   `running` and an attempt's are never tallied together; `total` stays every record, which
   `limit` cuts.
9. **The attempts leg runs under `--level0`.** `attempts.level0` needs restricted Level 0, so
   `tools/browser_legs.py` starts `--attempts`' server with `--level0` (`SERVER_OPTIONS`) and every
   step of the leg runs under the flag — the held transaction, the access cycle and the families
   pass there as without it, as they did on main c50e1e6 before L1.2's merge, where the Level 0
   step alone failed (no hold yet) —; against a server without the flag the step is skipped with
   its reason and `attempts.complete` is false. The hold is L1.2's (F.4: `#level0Completed` bound
   to the owner's name), built after L1.2 was on main as the brief ordered; the leg forgets no
   prediction — a fresh server's predictor has seen nothing of `Level0Fixture class >> sumTo:`,
   and moving the code epoch would install a method into the served image.

**For the slices beside it.** WS-D8.2: the release gate's step 4 may add `--cancel` and `--workers`
(D37's cut is shipped; `test_release_gate.py`'s check that no code line names `--cancel` goes with
it: one word in `browser_flags` and in `FLAGS`), `browser_legs.py` starting `--workers`' server
with `--parallel` and `--attempts`' with `--level0` (`SERVER_OPTIONS`; without the flag the leg's
`complete` is false). WS-H2.2:
`SECURITY.md`'s diagnostics bullet gains `diag.workers` (counts), the Workers column (a count per
process, no worker identity), `lifecycle.actors` with `lifecycle.closeActor` (the session's own
actors, closed only by their principal) and `inspect.elements` (under the task's authority);
`docs/understand/architecture.md`'s section 9 the Workers column among the diagnostics. WS-P2.2 and WS-A12:
the run word costs two relaxed stores per run of a process (`run_quanta`); the parked pair costs
nothing but at a world stop. WS-L1.2: the tools name its records' four elements as its branch has
them (`kind`, `class`, `selector`, `slot` after the seventeen) — a change of their order or number
is a change of `ToolSession class >> attemptFieldNames` too.

**Verification** (2026-10-30, on the slice merged with main 4af8938: WS-E9.1, WS-L1.2 and WS-A12.3
on it). `scripts/check.sh` green. The SUnit suite: 1768 tests, 1681 passing and 87 skipped under
each executor, 1721 passing and 47 skipped under `--level0` with each, the fault-injection build
1725 passing and 43 skipped under each — main's 1760 tests with 1673, 1713 and 1717 passing, and the
slice's eight `ToolSessionTest` legs (`diag.workers` counts only; the Workers counts of a
`parallelCollect:`; `lifecycle.closeActor` on an idle actor with its refusals and on a busy one; a
durable session's actors with its evaluator's turn; `inspect.elements` past one page;
`diag.levelZero` with the flag and without; Level 0 records counted apart) —. Over 200 parallel,
100 reference and 100 parallel `--level0` seeds the Workers leg and the actors' legs hold. Small
changes to other streams' files, each in a commit of its own: WS-L's kernel table registers
`workersSnapshot` with `RuntimeDiagnostics workers` and the `PRIMITIVES.md` rows; WS-D8's
`StagedConformanceTest` (R-21.1-08) asks `inspect.elements` beside its siblings, notReadable over
another principal's object, where it pinned the cut's `unavailable`, with the row's note and the
statement's text; `mt-tx`'s test pin of the registry's size (253, 29 diagnostics). The browser
checks against throw-away servers on `--port 0`: all thirteen legs pass — the default,
`--two-tabs`, `--actor-cycle`, `--regions`, `--attempts` (its server under `--level0`: the held
transaction, the access cycle, the families, the Level 0 rendering and `attempts.level0`, an
attempt of `Level0Fixture class>>sumTo:` in slot 0 listed `issued` with its owner waiting on
`level0`, the badge, the session's counts with one attempt live, the doit answering 500500 once
released), `--edit`, `--inspect` with its pages, `--reload`, `--busy`, `--cancel-evaluation`,
`--takeover`, and the new `--cancel` and `--workers` (under `serve --parallel`: "Workers: 15 of 15
busy", the evaluation's row 14, its 14 members named and running) —; the tool tests green.

**Data, not a measurement** (the integrator's word: no quiet machine to wait for; each run between
CPU readings, main 4af8938's release build beside the slice's merged with it). C.1's `Plain` loop
(`tx_costs --only plain`, the builds alternating, medians of 7): 3079 ms per million iterations on
main, 3100 on the slice (+0.7 %; the runs 3056–3108 and 3063–3108 overlap), at 8.2 % CPU before and
10.0 % after. `sched_costs`' scheduling rows, main twice and the slice once (its run began at 86 %
CPU): the overhead per future of 10 µs bodies 3.57 and 3.43 µs against 3.38 under the reference
executor, 3.60 and 3.44 against 3.72 on one worker; the speed-ups on 15 workers 2.05× and 2.05×
against 2.10× (10 µs bodies), 9.67× and 8.33× against 9.01× (100 µs), 10.65× and 9.08× against
9.61× (1 ms); a future's round trip 2.04 and 2.06 µs against 2.30 (reference), 6.68 and 6.08
against 6.20 (15 workers); the subdivisions' 8.95× and 8.44× against 9.04× on 15 workers, the
allocating callbacks at 93.0 % and 92.7 % against 93.2 % of the compute-only ones. Main's two runs
differ more than either differs from the slice's: the rows did not move, and no measuring window
was asked for.

## Implementation notes of slice D8.2 (WS-D8, round 2)

Slice WS-D8.2 (L.5's round 2; L.9's row D8.2; F.2–F.6, K.3–K.5, M as D47 amends it) on main
cfc388f (D46 and D47), the conformance side of round 2 beside WS-L1.2, which builds the mechanisms
several of its tests need. What landed, with the exact names:

- **The workloads (F.3; `corpus/Conformance-LevelZero`).** `Level0Workload` keeps D8.1's shape —
  `seed:`, `seed`, `sizes`, `run`, `digest` — and runs through **`Level0WorkloadRun`** (new), the
  driver: an ordinary object with the fields `workload`, `state`, `fixture`, `cell`, `kernels` and
  `results`, every method of which reads one of its fields, so that none of its sends is ever a
  candidate (C.1: an ordinary receiver is admitted only under `NO_RECEIVER_READ`), every method
  runs inline in the continuation, and each family issues all its kernels before it observes any
  (`next:`, the seeded draws, stores into `state`, a barrier, so the draws come first). Its eight
  families, `run` sending them as a cascade and each recording its result in `results`: `numeric`
  (two to eight independent sends, the width drawn, of `sumTo:`, `harmonic:`,
  `digitSumOfFactorial:`, `gcdSumTo:`, `floatSeries:` and `collatzLongestBelow:`, class-side and
  instance-side), `sequences` (`pipeline:` and `map:over:` over an Interval and a read-only Array,
  `map:over:`'s block capturing nothing, a plain binding, or a `var` cell — refused at candidacy),
  `strings` (`numbersJoined:`, `shout:times:`, `symbolFor:suffix:`, whose `asSymbol` is a guard),
  `hashes` (`Level0Fixture hashedStructuresOf:` and `Level0Kernels valueFactsOf:`: facts only),
  `signals` (`ZeroDivide`, `SubscriptOutOfBounds`, `MessageNotUnderstood` after loops, handled in
  the issuing frame), `prefix` (C.7: two guarded sends, a long prefix reading `fixture`'s datum and
  `cell`, a `SharedStorage`, a pure send, then the observation), `thrash` (twelve guarded sends
  observed at once) and `corpus` (one of four pairs of the corpus's own pure methods by the draw).
  **`Level0Kernels`** (new) holds the kernels: class-side the full set, instance-side `sumTo:`,
  `harmonic:` and `digitSumOfFactorial:` (the ordinary receiver), and the class variable `var
  Tally`, a shared cell of region 0 that only the boot's `initialize` writes, read by
  `tallyAfterSumTo:` (B.2: `read_shared` answers `Guard`). A digest costs about 5 ms without the
  flag (data, a busy machine).
- **`Level0WorkloadTest`** keeps D8.1's two tests and gains four, one per kind the brief names:
  `testTheThrashWorkloadIsSuppressedAndAnswersTheOraclesResult` (a guard's drop and a suppression
  over seeds 1 to 4), `testTheSignallingKernelsDropAndTheirHandlersAnswer` (a drop with the cause
  exception), `testTheGuardedKernelsRewindTheLongPrefix` (a guard's drop and a rewind) and
  `testTheCorpusMethodsAnswerTheOraclesResult` (seeds 1 to 8, all four pairs of sites), each
  comparing one family's result inside `withoutLevelZeroDo:` with the flagged run's and asserting
  that the flagged run attempted (`deltasOf:seed:`); they and D8.1's three that named WS-D8.2
  (`Level0WorkloadTest`'s two, `Level0ProgressTest >> testOneWorkerAnswersTheOraclesDigest`)
  skipped with `needs WS-L1.1, WS-L1.2 (ADR-022 L)` until WS-L1.2's `withoutLevelZeroDo:` merged
  (main 4af8938), and run since f0094ee: every one of the package's 47 tests runs under the flag.
- **The runner (`crates/manytalk/src/test.rs`).** A passing test that completed a script keeps its
  pass trace (`script_status().trace`) in a single-seed run, and the results file writes
  `checkpoints` for any entry that has one (a failing entry's before); a passing soak keeps none.
  `a_passing_single_seed_scripted_test_keeps_its_pass_trace` covers it.
- **`tools/level0_diff.py`** (new; F.2–F.4, K.4): `results --pair ORACLE[,…] FLAGGED[,…]` (repeated)
  `[--traces] [--trace-tests FILE] [--require-passing TEXT]…`, `tests` (a selection under the
  oracle, `--reference --level0` and `--parallel --level0`, each `--coverage` into `--out`) and
  `workloads` (`(Level0Workload seed: N) digest` under `manytalk run` per seed: the oracle,
  `--reference --level0`, and `--workers N --level0` for each `--workers`, 1 and the default count
  by default). Its rules: a flagged test's status and message (the seed prefix dropped) are the
  oracle's worst outcome's; the oracle's skips "needs manytalk --level0" and "needs feature
  fault-injection" do not bind, the flagged outcome then passing or skipping; a flagged test the
  oracle never ran is reported; `--require-passing` over every flagged file, a pattern no file
  matched reported; `--traces` between single-seed runs of one executor and seed, the `level0…`
  names left out; the workloads' digests equal, every flagged run attempting, the oracle
  considering no candidate. Exit 0, 1 (a disagreement, printed `level0_diff: DISAGREEMENT …`) or 2.
  `conformance/level0-trace-tests.toml` (new) lists the traced tests in `[[group]]`s with a
  `reason`: 65 scripted tests. `tools/tests/test_level0_diff.py` (11 tests) runs it over
  `tools/tests/fixtures/level0_diff` — `oracle.json`, `flagged.json` with six seeded
  disagreements (an outcome, a message, a flag-only test erring, a test the oracle never ran, a
  reordered trace among level0 names, a workload test skipped) and two agreements a careless check
  would flag (a trace equal once the level0 names go, a multi-process test reordered and unlisted),
  `agreeing.json` (a soak naming other seeds), `trace-tests.toml` — and over stand-in binaries, one
  answering another digest under the flag at seed 3.
- **`scripts/stage7-gate.sh`** (new; K.4) `[--seeds N] [--out DIR] [--dry-run] [--no-build]
  [--skip-stage6] [--stage6-out DIR]`, its steps as K.4 numbers them: 0 the binaries and an image;
  1 `stage6-gate.sh --seeds N --out DIR/stage6 --no-build` (`--dry-run` below 1000 seeds), or with
  `--skip-stage6` a check that the stage-6 gate's five results files are in `--stage6-out`; 2
  `reference-level0` (the suite at seed 1), `reference-fi-level0`, `interleavings-level0`
  (`Conformance-LevelZero` over reference seeds 1..300) and `gc-stress-level0`
  (`MANYTALK_GC_STRESS=97`, seeds 1..10); 3 `soak-level0` (the stage-6 soak's selection verbatim,
  `--parallel --level0 --seeds 1..N --test-budget 100`), `soak-fi-level0`, `one-worker-level0`
  (`--workers 1`, seeds 1..min(N, 100)) and `gc-stress-parallel-level0`; 4 `differential`
  (`level0_diff.py results --traces --require-passing Level0WorkloadTest`, every flagged file
  paired with the stage-6 gate's `results.json`, the fault-injection runs with its `results-fi.json`
  too) and `workloads` (`level0_diff.py workloads --seeds 1..min(N, 100)`); 5 `exit-tests`
  (`MANYTALK_GC_STRESS=61 cargo test --release -p mt-conformance --test level0_rows --test
  level0_model --test tx_grants`) and `model-check` (`level0_model -- --include-ignored`); 6 the
  plans 7 to 2, `conformance_sync.py --check`, `spec_matrix.py --check`, `gate-stage6` (a dry run)
  and `gate-stage7` (`--stage 7 --require-mode reference,parallel --require-soak N` over the
  stage-6 gate's five files and the eight flagged ones; a dry run below 1000 seeds, with
  `--dry-run` or after a failed step). `tools/tests/test_stage7_gate.py` (8 tests) keeps the
  soak's and the fault-injection selections equal to the stage-6 gate's, the package filter
  selecting exactly `Conformance-LevelZero`, every flagged run carrying `--level0` and writing a
  file the differential check pairs and the ingestion reads, K.4's order, every step's limit, the
  help and the refusals.
- **The release gate** (K.4, M as D47 amends it): step **1b** `scripts/stage7-gate.sh --seeds N
  --out DIR/stage7 --no-build --skip-stage6 --stage6-out DIR/stage6` (with `--dry-run` below 1000
  seeds, the limit 3600 + 18·N s); step 3's legs `statement-reference-level0` and
  `statement-parallel-level0`; step 4's leg list gains `--reload`, `--busy`, `--cancel-evaluation`
  and `--takeover` (WS-E9.0's, D42); step 8 expects `release_version=0.2.0` of `Cargo.toml`'s
  workspace version, the version line and the CHANGELOG's heading — failing until round 3 sets the
  version, as J.1 intends; the summary repeats the stage-7 gate's verdict and the differential
  check's lines. `test_release_gate.py` gains step 1b's order and directory, step 3's legs and step
  8's shell run against stand-ins (passing on 0.2.0, failing on each of the three wrong), and the
  eleven steps (17 listed).
- **The plans and the matrix.** `stage_plan.py --stage 7 --check` and `spec_matrix.py --check`
  green, both rows `planned` — no run of this slice ingests 1000 seeds; `test_stage_plan.py` counts
  47 tests of the package, all 47 running (no skip line is left).

**Departures**, each decided conservatively:

1. *Every test of the slice waited for WS-L1.2*: the in-process differential form needs
   `withoutLevelZeroDo:`, which WS-L1.2 built; the comparison across sessions, which needs
   nothing more, ran from the start (`level0_diff.py workloads`, the gate's step 4). Before the
   merge a scratch image with a stand-in `withoutLevelZeroDo:` (the block's value, the epoch moved
   after it, never committed) ran the seven tests green over reference seeds 1..5, parallel seeds
   1..100 and under `MANYTALK_GC_STRESS=97` with both executors; after it they run on the real
   primitive (the final verification below).
2. *The three skeletons' skip lines name WS-L1.2 alone* (`needs WS-L1.1, WS-L1.2`), D8.2's part
   being in; no test's name or row changed, `Level0Workload`'s protocol neither.
3. *`run` and `digest` delegate to a driver.* A send from the continuation of a method with a loop
   or four sends is itself a candidate and runs whole as one attempt, its callees inline in the
   `Speculative` mode (C.4: depth one): D8.1's `digest` was one attempt from the test and its `run`
   issued nothing. The driver's field reads keep every one of its methods inline (C.1), and the
   workload's two messages are under the cost hint.
4. *Four tests beyond the skeletons'*, one per kind the brief names (above), in the class F.2's
   form gives them.
5. *The runner keeps a passing scripted test's trace* (single-seed runs): F.2 reads the trace and
   the script's roles from the results file, which recorded a trace for failing entries only and
   no role at all (`run.schedules` is a boolean; the trace names checkpoints, never processes).
6. *Every traced test is in the explicit list*, F.2's recognition by roles being unbuildable from
   the results file (5). The list is empirical: 65 of 187 scripted tests held one status and one
   trace over 120 survey runs (the scripted tests alone over reference seeds 1..40 and the whole
   suite over 1..20, each flag off and on); the whole suite's runs dropped four the filtered runs
   kept (`ConformanceIllustrativeOutcomeTest >> testTheIllustrativeOutcomeWhenTheTransactionAborts`,
   `ConformanceLocalGrantTest >> testADelayedWriteLandsAfterAnAbort` and two `ToolSessionTest`
   legs), a whole suite's earlier tests changing the session the later ones run in. The gate
   compares the whole suite's runs at seed 1. The list's comment says how an entry leaves it.
7. *K.4's trace invariance against the release's binary is not built*: the `v0.1.0` binary's
   results files carry no pass trace of a passing test (5), and the gate builds no second binary.
   The flag off's invariance stands on the stage-6 gate's outcomes on this tree, every row of
   stages 1 to 6 under both executors; `level0_diff.py results --pair <a 0.1.0 run> <a flag-off
   run>` compares outcomes should the integrator want the release's binary read.
8. *`--stage6-out DIR`*, beyond K.4's options: `--skip-stage6` must read the stage-6 gate's
   results (K.4 step 6, "over steps 1 to 3's files"), so the release gate names its step 1's
   directory.
9. *Steps beyond K.4's text*, from the plan's `blocked_by` ("under MANYTALK_GC_STRESS") and F.6:
   the package under GC stress with both executors, on one worker, and the fault-injection build's
   reference selection under the flag (stage 6's pairing).
10. *The flagged runs' oracle is the reference executor's run without the flag* (F.2), the parallel
    soaks' included; the fault-injection runs' adds the fault-injection build's reference run.
11. *The interleaving step runs the whole package over 300 reference seeds*, not the rows' tests
    alone: every scripted test of the package, at little cost.
12. *Step 8 reads the version three times* — `Cargo.toml`'s, the binary's, the CHANGELOG's —, its
    messages without an apostrophe so that its shell can be tested as written.
13. *`--cancel` stays out of step 4's list*: D37 cut it until WS-E9.2 ships it; E9.2's report or
    the integrator adds it (one word in `browser_flags` and in `test_release_gate.py`'s `FLAGS`).
    *Added by the integrator at this slice's merge (2026-10-30), with E9.2's `--workers` leg; the
    test's check that no code line names `--cancel` went with it.*

**For WS-L1.2, WS-P2.2, WS-H2.2 and the integrator:**

- *WS-L1.2* (merged first): the seven tests that waited for `withoutLevelZeroDo:` lost their first
  line after its merge, here (f0094ee), and `forgetPredictions` keeps L1.2's `waitForIdleActors`,
  which this slice's flush had anticipated for the same race (the merge, b7a8d1f). D8.1's
  `Level0Fixture class >> sumTo:thenDatumOf:` has no loop and two sends, so H.2's cost hint never
  admits it: on this tree `Level0ProgressTest class >> thrash:reading:` over 100 sends tries 25
  attempts — the inner `sumTo:`s, 24 accepted — and its one guard drop is `thrash:reading:` itself,
  first sent as a candidate; `Level0Kernels class >> sumTo:thenDatumOf:` carries the loop inline (6
  attempts, 6 guard drops, 95 suppressions over 100 sends). The skeleton's assertions hold either
  way.
- *WS-P2.2*: the families are a ready corpus of every attempt outcome (seed 3 under the reference
  executor: 80 attempts, 43 accepted, 37 dropped — 30 by a guard, 3 by a signal, 4 by a rewind —,
  33 rewinds, 146 suppressions; under the parallel one 106 attempts, 61 dropped, 6 waits); and
  `level0_diff.py workloads` times nothing.
- *WS-H2.2*: `docs/maintain/conformance.md` has "The workloads", "The differential check" and "The stage-7
  gate" and the release gate's step 1b; `docs/maintain/development.md` the rows of `stage7-gate.sh` and
  `level0_diff.py` and the map's lines; CONTRIBUTING's sentence on the stage-7 gate (the plan's
  row) may name `--skip-stage6 --stage6-out` for the release gate's use.
- *The integrator*: should G.5 remove the flag (A.4, L1.3), the removal touches
  `scripts/stage7-gate.sh` and `tools/tests/test_stage7_gate.py`, the release gate's step 1b (its
  `run_step`, help, `STEPS` and the dry run's 17 listed steps in `test_release_gate.py`, the
  summary pattern's `stage-[67]`) and step 3's two `--level0` legs, `tools/level0_diff.py` with its
  tests, fixtures and `conformance/level0-trace-tests.toml`, `Conformance-LevelZero` with the
  workloads, and `docs/maintain/conformance.md`'s and `docs/maintain/development.md`'s stage-7 parts; step 8 keeps
  `0.2.0` (D47), and the runner's pass trace may stay, harmless and useful to any scripted test.

**The rehearsal** (`scripts/stage7-gate.sh --seeds 100 --out <scratch>`, 2026-10-30 11:27–11:50,
22 min 46 s; the slice's tree at 531f462; another slice took the measuring lock at 11:37 and other
slices' runs kept the machine busy: every time is data). Every step ran; the gate failed, on four
steps, each understood:

| Step | Result | s | Peak |
|---|---|---:|---:|
| build-release, build-fi, image | passed | 1 | 138 MB |
| stage6-gate (100 seeds, a dry run) | passed — every step of it: the reference run 1575 passed and 91 skipped, the soak's 979 tests (888 passed, 91 skipped), stage gate 6 all 286 rows | 925 | 64.5 GB |
| reference-level0 | passed — 1666 tests, 1607 passed, 59 skipped | 30 | 130 MB |
| reference-fi-level0 | passed — 27 tests | 0 | 43 MB |
| interleavings-level0 (seeds 1..300) | **FAILED** — 26 passed, 6 failed (Level0BarrierTest's three, Level0OperandTest's three: the harness, below) | 35 | 127 MB |
| gc-stress-level0 (`MANYTALK_GC_STRESS=97`, seeds 1..10) | passed — 32 passed, 15 skipped | 11 | 57 MB |
| soak-level0 (seeds 1..100) | **FAILED** — 979 tests, 919 passed, 59 skipped, 1 error (TaskSchedulingTest's helper, below) | 263 | 277 MB |
| soak-fi-level0 | passed — 234 tests | 26 | 173 MB |
| one-worker-level0 (seeds 1..100) | passed — 32 passed, 15 skipped | 11 | 126 MB |
| gc-stress-parallel-level0 | passed — 32 passed, 15 skipped | 12 | 62 MB |
| differential | **FAILED** — 3094 outcomes, 65 traces (all equal): the 6 and the 1 above, and the six `Level0WorkloadTest`s skipped (WS-L1.2) | 1 | 30 MB |
| workloads (seeds 1..100) | passed — 400 runs, every digest the oracle's | 9 | 46 MB |
| exit-tests, model-check | passed — under GC stress `level0_rows` 5, `level0_model` 2 (1 ignored) and `tx_grants` 18; then `level0_model`'s 3 with its full bound, 2.5 s | 27 | 66.6 GB |
| plan-stage7..2, conformance-sync, statement-matrix, gate-stage6 | passed | 1 | 27 MB |
| gate-stage7 (a dry run) | **FAILED** — stage gate 7: 286 of 288 rows, both stage-7 rows `planned` (four of their seven tests wait for WS-L1.2); mode gate and soak gate passed | 0 | 27 MB |

Two of the four were defects the gate exists to find, both in tests, both fixed:

- *The harness* (65a1f97): `Level0Case >> forgetPredictions` installs and removes a method, and
  `SystemChangeNotifier`'s turns publishing the two changes speculate under the flag as any process
  does; the trace records names, not processes, so at a few of the 300 seeds such a turn's attempt
  stood among a region's passes ahead of the body's `#level0Issued`. `forgetPredictions` ended
  with `SystemChangeNotifier flush`, and the package passed reference seeds 1..1000 under the flag;
  WS-L1.2, which met the same race, had `forgetPredictions` wait for every actor to be idle
  (`waitForIdleActors`), the stronger form, which the merge of main 4af8938 kept.
- *`Kernel-Tests.TaskSchedulingTest >> waitUntilWaiting:`* (3ab72e5, a small change to WS-C's file):
  it read `RuntimeDiagnostics processes` twice, and a process another worker runs at the moment of
  a snapshot is listed without its name (§31), so the second read missed the process the first had
  found — `nil at: 4` at one parallel seed under the flag. A race of the helper's, outside the
  refinement guarantee (§21.6), whose window the flag's latency widened; one snapshot per look now.

The other two are the gate saying that WS-L1.2 has not merged: the workload tests skip, so
`--require-passing Level0WorkloadTest` fails, and the rows' scripted legs skip, so the rows stay
`planned`. `level0_diff.py` named each disagreement once per flagged file then; since 7f363a2 it
names a required test once.

**Verification** (release builds over images built by their own binaries, the machine busy with
other slices' runs, so no time here is a measurement):

- *On cfc388f with the slice.* The suite under each executor, without the flag and with it: 1666
  tests, 1575 passing and 91 skipped, and 1607 and 59; the fault-injection build 1619 and 47, and
  1651 and 15 — cfc388f's counts and the four new tests, which skip until WS-L1.2. The second
  rehearsal (12:20–12:44, 24 min 20 s; the tree at 08dff14, both fixes in): every step passed but
  the two that wait for WS-L1.2 — `differential`, the six `Level0WorkloadTest`s skipped, and
  `gate-stage7`, stage gate 7 at 286 of 288 rows with the mode and soak gates passed —: the stage-6
  gate inside in 987 s (stage gate 6, all 286 rows), the flagged soak's 979 tests (920 passed, 59
  skipped) in 294 s, the package over reference seeds 1..300, on one worker and under GC stress
  with both executors (32 passed, 15 skipped each), 3094 outcomes and 65 traces the oracle's, the
  workloads' 400 runs every digest the oracle's, the exit tests and the model check at its full
  bound.
- *After merging main 5c5bc52* (c0b8e32; WS-B8.2 and WS-W1.1): the suite under each executor 1757
  tests, 1666 passing and 91 skipped without the flag, 1698 and 59 with it; the fault-injection
  build 1710 and 47, and 1742 and 15 — main's counts and the four. `scripts/check.sh` green
  (13:44–14:05): fmt, build, the workspace's tests (the runner's new unit test among them),
  clippy, doc, the corpus's lint, `Conformance-LevelZero` under `--level0` with both executors (32
  passed, 15 skipped each), the matrix, the documents' links, the embedded assets and the tools'
  285 tests. The third rehearsal (14:06–14:28, 22 min 8 s, the lock free throughout) as the second:
  every step passed but `differential` (the six `Level0WorkloadTest`s skipped; 3185 outcomes and
  65 traces the oracle's) and `gate-stage7` (286 of 288 rows; the mode and soak gates passed) — the
  stage-6 gate inside in 897 s (stage gates 5 and 6, all 236 and all 286 rows), the reference runs'
  1757 tests (1666 and 91 without the flag, 1698 and 59 with it), the flagged soak's 979 tests (920
  passed, 59 skipped) in 260 s, the workloads' 400 runs every digest the oracle's.
- The tools' 285 tests (`test_level0_diff.py` 12 over the fixture, `test_stage7_gate.py` 8,
  `test_release_gate.py`'s new legs); `stage_plan.py --stage 7 --check`, `spec_matrix.py --check`
  and `docs_check.py` green; `release-gate.sh --dry-run --seeds 1000` lists the eleven steps (17
  lines) — 1b without `--dry-run` at 1000 seeds, step 3's two flagged legs, step 4's four E9.0
  legs, step 8 expecting 0.2.0 —; `manytalk --version` prints 0.1.0 (the version is round 3's).
- *The lock.* No §34.4 measurement is the slice's. Its heavy jobs met other slices' holds twice:
  the first rehearsal, begun at 11:27 with the lock free, ran into a hold taken at 11:37, and four
  short test runs between 11:45 and 11:53 started inside that hold without a fresh look; `check.sh`,
  begun at 12:52 with the lock free, was stopped at 13:08 inside WS-A12.3's hold (from 13:03) and
  run again after it. Every later heavy job looked in the foreground first and started through a
  wrapper that exits while the lock exists.
- *After WS-L1.2's merge*, the slice's last step (main 4af8938 — WS-E9.1, WS-L1.2, WS-A12.3 —
  merged as b7a8d1f; the seven tests' first lines removed in f0094ee): the suite under each
  executor 1764 tests, 1673 passing and 91 skipped without the flag and 1720 and 44 with it; the
  fault-injection build 1717 and 47, and with the flag all 1764 passing — main's counts and the
  slice's tests (the four new skipping without the flag, all seven passing with it);
  `Conformance-LevelZero` under `--level0` 47 passing under each executor; `scripts/check.sh` green
  (17:19–17:36, the tools' 290 tests among it; begun with the lock free, it ran into WS-L1.3's
  second hold from 17:25 and was let finish). **The stage-7 gate passed over 100 seeds** (17:49 to
  18:14, 25 min 23 s, the lock free throughout), every step: the stage-6 gate inside in 910 s
  (stage gates 5 and 6, all 236 and all 286 rows; its reference run 1764 tests, 1673 passed, its
  soak's 980 tests, 889 passed); the suite under `--reference --level0` 1764 tests, 1720 passed and
  44 skipped; `Conformance-LevelZero` 47 of 47 over reference seeds 1..300 (105 s), on one worker
  over seeds 1..100 and under `MANYTALK_GC_STRESS=97` with both executors; the flagged soak's 980
  tests over parallel seeds 1..100, 936 passed and 44 skipped (275 s), the fault-injection soak's
  234 passed; `differential` 3193 outcomes and 65 traces the oracle's, the 36 results of the six
  `Level0WorkloadTest`s passing; the workloads' 400 runs every digest the oracle's; the exit tests
  and the model check at its full bound (3 tests, 4.4 s); and `gate-stage7` — a dry run below 1000
  seeds — stage gate 7 with all 288 rows passing, both stage-7 rows `planned` → `passing`, the
  mode and soak gates passed. Nothing was written: the gate over 1000 seeds records the rows.

## Implementation notes of slice P2.2 (WS-P2, round 2)

Slice WS-P2.2 (L.5's round 2; L.9's row P2.2; G.1–G.5, H.2, H.4, H.5) on main 4af8938, merged with
main c4cf6df (slices WS-E9.2, WS-D8.2 and WS-L1.3) before its first hold, so that every hold
measured one tree: **c28a66e**, whose `manytalk` is c4cf6df's runtime — this slice changes no
runtime code; main moved on during the pass (slices WS-W2.1 and WS-W2.2, runtime layout 10) and
the pass stayed on c28a66e, as the integrator ruled. It measured every row of G.1 with the flag on
against the flag off in seven holds of the measuring lock (2026-10-30 19:03 to 2026-10-31 04:32),
tried the predictor's defaults the numbers pointed at, and gives the administrator G.5's go/no-go
table for round 3. What landed, with the exact names:

- **`crates/mt-conformance/benches/support/mod.rs`**: `Bracket` (a timed run's two CPU readings
  and its tries; `marked`, `shown`), `Bracketer` (`from_args`: `--tries N`, default 2, and
  `--brackets off`; `run`; `forget`; the reading after a run is the next run's before) and
  `brackets_summary` — G.2's "every run bracketed by CPU readings", which P2.1's benches did per
  section.
- **`crates/mt-conformance/benches/level0_costs.rs`**:
  - every timed run bracketed and a marked one repeated, every section printing each run's time
    and readings under its tables, and every ratio with its range over the paired runs (round k's
    flag-off run against its flag-on run);
  - **every candidate send in a method of its own**: `attempt` sends `one:` from `oneVia:`,
    `handoff` `zero:` from `zeroVia:`, `thrash`'s no-overlap row `pure50:` from `pure50Via:`;
  - every doit defines `Level0Bench` inside `RuntimeDiagnostics withoutLevelZeroDo:` (the class
    its block's answer) and waits there, before its counts and its clock, until the image's actors
    are idle (`Level0Case >> waitForIdleActors`' condition);
  - `idle` gains two rows (`--idle-rows plain,rejected,pure,suppressed,full`, `--idle-runs N`): a
    candidate the predictor suppresses (`looped:` from `loopedVia:`) and the same candidate sent
    from the loop's own frame (the full table);
  - `thrash` runs under the reference executor too and names the method each count comes from;
    `kernels` takes `--bodies` (1 µs bodies on request), `--ways`, `--shapes` and `--pads` (each
    row at each environment size, the speed-ups size by size and their median); every section but
    `corpus` takes `--executors`; `corpus` takes medians of `--runs` (P2.1 capped it at 3) and
    times `Conformance-LevelZero`'s seeded workloads (`--workload-seeds`, WS-D8.2's families) with
    their counts.

**What P2.1's bench measured, and what it did not.** An accepted slot stays `Resolved` until its
issuing frame returns (D.5). P2.1's `attempt`, `handoff` and `pure50:` rows sent their candidate
from the doit's own loop: after eight acceptances the table was full, and every later send ran
inline through the whole candidacy test (`level0_consider`) — those rows measured that path, about
90 ns a send, not an attempt and not the predictor (WS-L1.2's "9 attempts, then none", which
WS-L1.3's notes corrected on this slice's reading). Two defects of this slice's own bench were found
in Hold 1 and fixed before their rows were measured again: the `SystemChangeNotifier`'s turns that
a doit's definition of `Level0Bench` starts ran inside the timed loops under the flag (a stray
attempt a row; 5194744), and one send of that definition — the in-image compiler's, a class
receiver with literal arguments — was attempted and accepted in the doit's own frame, so that its
slot stayed `Resolved` for the whole loop and every 8-way kernel call had seven slots (8 750
attempts for 10 000 sends, 3.12–3.13× on 15 workers where all eight attempted read 4.92–5.53×;
b36407f, 8408ded).

**The method as run.** Seven holds in the integrator's windows, each held by the scratch
`hold.py` (the lock created with `O_EXCL`; a quiet reading — total CPU, user + sys of the second
sample of `top -l 2 -n 0 -s 2`, below 5 % — before a hold's first command, at most 25 minutes'
wait, and before every command, at most 3 minutes', then run anyway with every run's readings
given; at most 60 minutes; the lock released on every exit). The flag on and off alternate run by
run in one binary, the first of a pair round by round, the builds in turn where several run; one
warm-up of each, the median of 5 (the `idle` row's of 7 in Hold 1); every timed run bracketed, a
run read at 5 % or more repeated once and kept marked when both tries were. Every binary is a
release build of a `git archive` of c28a66e, its sources and target at paths of the same length
(a binary embeds its sources' paths, and WS-L1.3 saw a path's length alone move C.1's loop by
0.5–1.4 %), over the image it built — byte for byte this tree's for every build. Scratch builds
from the same archive with one change each, never merged: `nosupzo` (`level0_learn`'s zero-overlap
lesson off), `fullfst` (WS-L1.3's try 2), `floor15` (`LEVEL0_FLOOR_NS` 15 µs), `bkoff02`
(`LEVEL0_BACKOFF_MAX` 2) and `l14-all` (WS-L1.4's patch eeb47be5 with both constants). P2.1's builds
of the release tree (9b2c121), M8.0 (9e0b819) and e4b4bfb served the flag-off rows.

**The holds** (each one's commands, runs, repeats and readings in `RESULTS.md`'s holds table):

| hold | the lock | what it measured |
|---|---|---|
| 1 | 19:03:38–19:43:50 | the kernels of 100 µs bodies; `idle` (7 runs); `thrash`; `attempt`, `handoff` |
| 2 | 20:49:18–21:36:13 | the 8-way kernels again; `attempt`, `handoff` on `nosupzo` and `fullfst`; five `idle` rows against `fullfst`; `collect` |
| 3 | 22:17:03–23:02:50 | `corpus` (no quiet reading until 22:33:56: another slice's test run, begun before the lock) |
| 4 | 23:46:43–00:45:12 | the decisive kernel rows over three sizes; the 10 µs and 1 000 µs kernels (from about 00:15 WS-W2.2's debug builds inside the lock) |
| 5 | 01:06:02–01:45:06 | G.4's flag-off rows; the 10 µs kernels on `nosupzo`; the per-test durations; the member lead |
| 6 | 03:16:23–03:51:52 | `floor15` and `bkoff02` against this tree |
| 7 | 03:56:29–04:32:20 | `l14-all` (the three changes together) against this tree: the 10 µs and 100 µs kernels, `thrash`, two `idle` rows, the per-test durations |

**The numbers at a glance** (15 workers unless named; `RESULTS.md`, "ManyTalk 0.2: restricted
Level 0 behind `--level0` (pass 2, every row of G.1 on c28a66e)"):

- *The win* (`kernels`): 100 µs bodies — the 4-way **3.15× and 3.45×** (ordinary and class
  receivers, medians of three environment sizes), the 8-way **5.10× and 5.53×**; 1 000 µs bodies
  1.86–1.96×, 3.42–3.66× and 6.40–6.56× for n = 2, 4, 8 on 8 and 15 workers; 10 µs and 1 µs bodies
  1.0× (the predictor's floor keeps them inline; attempted at every send, 10 µs bodies reach 1.63×
  and 2.04×; with WS-L1.4's three changes the 8-way kernel of 10 µs bodies 1.63–1.67×); the
  reference executor and one worker 0.95–1.08× (layout spread on 1.0) but for the 8-way of 10 µs
  bodies under the reference executor, **0.89–0.90×**.
- *The idle cost*: G.1's two rows **−0.22 % and −0.65 %** (Hold 1, medians of three sizes, 7 runs),
  −0.62 % and −0.16 % in Hold 2; C.1's loop verbatim −0.29 % and −0.62 %; a suppressed callee
  −0.49 %; a candidate sent from its loop's own frame (the full table) **+3.03 %**, +1.37 % with
  try 2 (Hold 7: +2.13 % on this tree, +1.97 % with WS-L1.4's three changes).
- *Fallback progress* (`thrash`): **1.00–1.02×** with H.2's counts to the unit (11 drops, then 2 046
  suppressed candidacies, then the sends never considered).
- *Speculative bookkeeping*: an attempt **0.86 µs** on one worker and **1.37 µs** on 15, a 0 µs
  round trip **2.35 µs** (the continuation helps 99.9 % of what it observes at once); a send of a
  method suppressed until the epoch moves 5–15 ns.
- *`collect:`*: 0.99× and 1.00× (D.5).
- *The corpus*: the fixpoint 1.01×; on the tests both settings pass, the flag costs **10–12 % of
  the suite** and about 14 % of the soak's selection, from guard drops and their rewinds in
  compiler-like code; the seeded workloads 1.04× under the reference executor and 0.95× on 15
  workers.
- *The flag-off rows* (G.4): the checks **10.19×, 9.10× and 5.81×** (warm 10.21×, 8.87×, 5.89×), the
  release tree beside them within 4 %; C.1's loop within 2 % of M8.0's and the release tree's.

**The go/no-go table (G.5)** — the administrator's in round 3; c28a66e, the release machine:

| G.5 | criterion | measured | met? |
|---|---|---|---|
| (i) | the 4-way kernel of 100 µs bodies at least 2× on 15 workers | **3.15×** ordinary receivers, **3.45×** class receivers — medians of three environment sizes, 3.14–3.48× at every size; 3.14–3.43× in Holds 1, 6 and 7, the flag-on runs in two groups by a helper's placement, the slower still about 2.9× | **met** |
| (i) | the 8-way kernel of 100 µs bodies at least 3× on 15 workers | **5.10×** ordinary, **5.53×** class — 5.09–5.55× at every size; 4.92–5.53× in Holds 2, 6 and 7 | **met** |
| (ii) | the idle cost of the candidacy test at most 2 % of the `Plain` loop | over a method the summary rejects **−0.22 %**, over a `MAY_SPECULATE` method under the cost hint **−0.65 %** (medians of three sizes, 7 runs; Hold 2 −0.62 % and −0.16 %); C.1's loop verbatim −0.29 %, −0.62 % and −0.82 % (Holds 1, 2 and 7) | **met** |
| — | not named by G.5: a candidate sent from a loop's own frame, its table full after eight acceptances (D.5) | **+3.03 %** on this tree in Hold 2 and +2.13 % in Hold 7 (86 and 92 ns a send); **+1.37 %** with try 2 (`fullfst`, Hold 2, 60 ns) and +1.97 % with WS-L1.4's three changes (Hold 7, 50 ns) | 2 to 3 % on this tree, 1.4 to 2.0 % with WS-L1.4 |
| (iii) | the thrash workload within 1.5× of its flag-off time, its long-prefix row included, the suppression visible | **1.00×** short prefix, **1.02×** long prefix, **1.00×** no overlap (reference executor; 0.98–1.02× on 15 workers in Holds 1, 6 and 7); 11 drops, 2 046 suppressed candidacies, 17 933 sends never considered | **met** |
| (iv) | the flag-off rows hold (G.4), the suite's flag-off outcomes and traces unchanged (F.6) | the checks **10.19×, 9.10×, 5.81×** against 8×, 7×, 5× (warm 10.21×, 8.87×, 5.89×); C.1's loop within 2 % of M8.0's and the release tree's at three sizes; the suite 1 772 tests, 1 681 passing and 91 skipped without the flag under each executor, main's; the stage-7 gate over 100 seeds: 3 193 outcomes and 65 traces the oracle's (WS-D8.2); the pass traces against the 0.1.0 binary not compared (D8.2's departure 7: its results carry none) | **met** (the trace comparison with 0.1.0 as WS-D8.2 left it) |

**The honest expectation G.3 asks the README and the CHANGELOG to state**: restricted Level 0 wins
on several independent pure sends of 100 µs or more inside one method — on 15 workers the 4-way
kernel runs 3.15–3.45× and the 8-way 5.10–5.53× faster, the 8-way of 1 000 µs bodies 6.4× —; with
the stream defaults 10 µs bodies gain nothing (the predictor's floor keeps them inline), and
WS-L1.4's floor of 15 µs brings the 8-way kernel of 10 µs bodies to 1.6–1.9× but not the 4-way;
loops, collections and transaction-heavy code gain nothing (`collect:` 1.00×); and code the summary
takes for pure but that reads mutable state pays: on the tests the corpus runs with the flag and
without, the flag costs about 10 to 12 % of the suite's time and about 14 % of the soak's
selection's, from guard drops and their rewinds in compiler-like code — with WS-L1.4's three changes
as without them (Hold 7). Should the flag be removed (A.4, L.6), the removal touches the
`--level0` option and its help, the `Level0` and `Speculative` modes' dispatch and modules,
`Conformance-LevelZero` with its workloads, the stage-7 plan and gate (`scripts/stage7-gate.sh`,
`tools/level0_diff.py` with their tests, the release gate's step 1b and step 3's two flagged legs),
the statement's stage-7 rows (back to `missing`, `STATEMENT_STAGE` 7), `level0_costs` and this
section of `RESULTS.md` (WS-D8.2's notes "For the integrator"); the release is 0.2.0 either way
(D47).

**The predictor's defaults (H.2).** G.5's rows are met with the stream defaults, and no constant
can move them. Two numbers pointed at two values, each tried alone in Hold 6 and together with
try 2 in Hold 7: `LEVEL0_FLOOR_NS` 15 µs (the 10 µs kernels, attempted at every send, reach
1.6–2.0×) doubles the 8-way kernel of 10 µs bodies (1.01× to 1.86×) and leaves the 4-way at 1.0× —
the floor counts from the issue to the completion, the wake included, and a 4-way call's attempts
finish under 15 µs —; `LEVEL0_BACKOFF_MAX` 2 took the corpus's cost under the flag from 12.0 % to
9.9 % of the suite's common tests in Hold 6 (three drops rather than eleven before a method's
suppression lasts). Neither moves the 1 µs bodies, the 100 µs kernels, the thrash workload or the
idle loop. By the keep rule both were kept after Hold 6; the integrator ruled that they ship with
slice WS-L1.4, beside try 2, after this pass, so that every table stays on c28a66e, and that the
reserve hold measure the three together (`l14-all`, WS-L1.4's eeb47be5 with both constants). **Hold
7 moves two things beyond Holds 2 and 6.** The floor and the back-off cap interact on the 8-way
kernel of 10 µs bodies: 1.67× (class receivers; 1.63× ordinary) where the floor alone read 1.86×;
the floor alone attempted 96 744 of the 100 000 sends and counted 3 256 down, the three changes
attempt 91 956 and count 168 down, and their other 7 876 sends count as no candidate — what a
record suppressed until the epoch moves makes of a send: an 8-way call's attempts that finish
under 15 µs give a worker four zero-overlap observations in a row now and then, and with the cap at
2 a record's third back-off lasts (the 8-way kernel of 100 µs bodies attempts all its 10 000 sends
with the three changes, so try 2 does not find the table full there). And the cap's gain on the
corpus is not confirmed: 10.9 % with the three changes against this tree's 10.0 % in the same hold,
this tree's own reading between 10.0 and 12.1 % over Holds 5 to 7. The rest reads as in Holds 2 and
6: the 100 µs kernels, the thrash workload (three drops before the suppression lasts), the idle
loop, and the full table cheaper with try 2 at every size (50 against 92 ns a send). **By the keep
rule the floor and try 2 are kept and the back-off cap is not**: its target is not moved beyond
the spread, and it takes part of the floor's gain — this slice's reading for WS-L1.4 is try 2 and
`LEVEL0_FLOOR_NS` 15 µs, `LEVEL0_BACKOFF_MAX` left at 10; what WS-L1.4 ships is the integrator's
decision. Not tried, no number pointing at them: `LEVEL0_ZERO_OVERLAP`, `LEVEL0_ELIGIBLE_SENDS`,
`PREDICTOR_ENTRIES` and
`PREDICTOR_WAYS`, `LEVEL0_SLOTS` (eight suffice an 8-way kernel once no long-lived frame holds a
slot), `LEVEL0_CHUNK_WORDS`.

**For WS-L in round 3** (the mechanism is not this slice's; each question went to the integrator as
it came): (1) *the full table* — WS-L1.4, try 2, after this pass; (2) *a candidate whose receiver
is never admissible*: `OrderedCollection >> roomFor:` passes the cost hint and reads its ordinary
receiver, so each of its sends counts a candidacy, takes the predictor's lookup and the process's
checks and is refused at the receiver's test, for ever (10 000 sends, 10 000 candidacies, no
attempt); C.1's loop meets it at every wrap-around of its `OrderedCollection` — the lever a test of
the receiver's shape before the consider path, or a lesson from the refusal; (3) *a slot held by
a long-lived frame* (D.5): a doit, a server's loop or a test that once had an attempt accepted keeps
the slot for its life — the bench's own defect above; (4) *the reference executor's attempts*: H.2's
reference rule counts zero overlap only for an attempt its owner helped or waited for, and one the
seed runs as an entry before the owner looks is neither, so the 8-way kernel keeps issuing — 68 162
of 100 000 sends of 10 µs bodies, 0.89–0.90× —; (5) *the floor on the attempt's own run*: counted
from the attempt's start rather than its issue, a floor would admit the 4-way kernel of 10 µs bodies
as it admits the 8-way; (6) *one back-off cap for two lessons*: `LEVEL0_BACKOFF_MAX` serves the
guard drops (the corpus's, where a cap of 2 would spare rewinds) and the zero-overlap observations
(the 10 µs kernels', where it suppresses for good a method that overlaps most of the time, Hold 7)
— a cap for drops alone would separate them. The live gauge's question (100 at the end of the
composed soak pass) is answered by WS-L1.4: exact by construction.

**Departures**, each decided conservatively:

1. *Seven holds, not six*: the integrator added WS-L1.3's try 2 (`fullfst`) to Hold 2 and moved the
   10 µs and 1 000 µs kernels to a hold of their own; the reserve hold measured the three changes
   WS-L1.4 ships, together.
2. *The rows P2.1's bench built, rebuilt*: each candidate send in a method of its own, the class's
   definition and the wait for idle actors with candidacy off — what G.1's rows mean, which the
   bench as built did not measure.
3. *Every run bracketed by the bench itself* (`Bracketer`), not by a driver around whole commands;
   a marked run repeated once, kept marked when both tries were.
4. *An attempt's cost on a scratch build* (`nosupzo`): with the stream defaults a send observed at
   once is suppressed after four observations, and G.3's µs per attempt needs every send attempted.
5. *The corpus's ratios read on the tests both settings pass* (the per-test durations of
   `--coverage` runs): under the flag 47 tests run that skip without it, so the commands' wall
   times compare different work.
6. *The constants not committed here*: the floor kept by the keep rule, the back-off cap kept after
   Hold 6 and not confirmed by Hold 7; with try 2 they are WS-L1.4's to ship after this pass (the
   integrator's ruling), Holds 2, 6 and 7 their measurement.
7. *No profile of the member's 0.05 µs*: it read 0.02–0.04 µs, inside its runs' spread; left to
   P2.3.

**For P2.3 and WS-H2.2.** `level0_costs` as now built (above): give `--pads 0,1280,2560` to the
decisive kernel rows, whose flag-off loop falls in two layout groups about 8 % apart, and read the
paired runs' ranges; the 4-way kernel's flag-on runs fall in two groups by a helper's placement on
an efficiency core (about 305 and 355 ms). The idle row: the verbatim loop now considers candidates
of its own (its `OrderedCollection`'s wrap-around). The corpus row: compare the tests both settings
pass. The flag-off baseline's checks on this tree read 10.19×, 9.10× and 5.81×, and
`tools/baseline_check.py` answers "re-measure" on every tree after 9e0b819, as its contract means it
to, until P2.3's section. For H2.2: the honest expectation above, and G.3's numbers — the 4-way
3.15–3.45×, the 8-way 5.10–5.53×, the idle cost within 0.7 %, the thrash workload within 1.02×,
the corpus about 10 to 12 %, with WS-L1.4's three changes as without them.

**Verification.** The slice changes no runtime code: its `manytalk` is c4cf6df's, and the suite's
counts are main's — 1 772 tests, 1 681 passed and 91 skipped under each executor without the flag,
1 728 passed and 44 skipped with it, in every run of the corpus's commands and durations (Holds 3,
5, 6 and 7). `scripts/check.sh` passed on the final tree (2026-10-31, the lock free): the format,
the build, the workspace's tests (1 161 passed, 4 ignored), clippy with and without
`barrier-stats`, rustdoc, the corpus lint, `Conformance-LevelZero` under the flag 47 of 47 under
each executor, the conformance matrix (307 requirements), `tools/docs_check.py` (119 links in 80
files), the embedded assets and the tools' 307 tests. The bench ran as committed in the holds that
name its commit (5194744, b36407f, 435385f, f1997780), and every command's output gives each run's
readings. `tools/baseline_check.py` answers "re-measure" on this tree (149 files changed since
9e0b819) and, given Hold 5's `family_costs` output, reports the three checks passing. Seven holds,
each lock released on its exit; no lock held and no process of the slice running at its end.

## Implementation notes of slice L1.5 (WS-L, round 3)

Slice WS-L1.5 (2026-10-31), on main c81b0a81 (D48–D50 recorded). It does two things:
- it answers the four WS-L questions L1.4's notes left, as four levers, each measured alone, then
  together, and kept by the brief's rule;
- it builds the per-method attribution that WS-C9.1's review of the corpus starts from (D48).

The levers live in `mt-interp::level0`. The integrator kept all four.

1. **A refusal teaches the record.** A candidacy refused at C.1 item 2 — a receiver or an argument
   an attempt may not read — now backs the method's record off as a drop does
   (`Interpreter::level0_refused`, on the record the predictor's say found), and the method cache's
   entry follows the suppression. Before, a refusal taught nothing. `OrderedCollection >> roomFor:`,
   `at:` and `do:` and `HashedCollection >> scanFor:` paid the whole candidacy test and were
   refused at every send.
2. **An accepted slot is freed at its acceptance** (D.5 amended; C.5, C.6 and D.4 with it).
   `level0_accept` frees the slot after the predictor's lesson. The deferred reference can stand in
   only two places, both substituted at the acceptance:
   - the issuing frame's region, from its base to the stack's top, which covers every frame above
     it;
   - the later live slots' snapshots (D.4).

   Everything else resolves it first (D.3, E.1, C.1 item 2): an operand of a send (a deferred
   operand is never admissible, so no shell or later operand holds one), a return, a store into
   the heap or into a materialised frame's temporaries, a block's creation, `thisContext`. So
   nothing reads the slot again, and D.4's "a copy that the scan could miss cannot exist" now rests
   on the scan alone. A loop in a long-lived frame — a doit, a server's loop, an actor's turn
   method — no longer fills the table with eight resolved slots and speculates no more. The result
   and the snapshot stop being roots at the acceptance, so ADR-023's notes of slice W2.1, departure
   7 (a result kept until the owner's next candidate send), no longer arises.
3. **One cap per kind of lesson.** A drop of any cause, and lever 1's refusal, back off to the new
   `LEVEL0_DROP_BACKOFF_MAX`, 2: suppressed for 2, then 4 candidacies, and after the third lesson
   until the code epoch moves. A run of zero-overlap observations keeps `LEVEL0_BACKOFF_MAX`, 10.
   One exponent counts both kinds; each lesson checks its own cap.
4. **The floor on the attempt's own run.** Under the parallel executor an attempt is measured from
   its first run's start to its completion (`note_started` to `note_done`, kept per slot since
   L1.2) against the new `LEVEL0_RUN_FLOOR_NS`, 5 µs. An attempt without a recorded start is
   measured from its issue against `LEVEL0_FLOOR_NS`, 15 µs, as before. `LEVEL0_CREDIT_NS` keeps
   `LEVEL0_FLOOR_NS`.

While they were measured, each lever had a cargo switch (`l15-no-refusal`, `-free`, `-caps`,
`-floor`, and `l15-run-floor-15` for lever 4 against 15 µs). The final commit removes them; the
tests state the kept behaviour:
- `a_receiver_never_admissible_teaches_its_methods_record`: `OrderedCollection >> at:` over 300
  sends, fewer than 40 refusals;
- `an_accepted_slot_is_freed_at_its_acceptance`: a loop of 40 observed sends in one frame, more
  than nine attempts;
- the suppression test in lever 3's terms (cap + 1 drops, 2 + 4 suppressed candidacies);
- the floor's unit test for the run and the issue.

`a_full_table_runs_the_next_send_inline` now counts accepted attempts, at most eight. Its answer's
`printString` issues attempts of its own once the nine sends' slots are freed.

**Why lever 4 has a floor of its own, and why 5 µs.** An attempt's run starts no earlier than its
issue (`note_started` is the first runner's reading), so the run from `note_started` to
`note_done` is never longer than the time from issue to completion. Measured against the same
15 µs floor, the run can only find more attempts zero-overlap than the issue does:
- every attempt of a 10 µs body, since its run lasts about 10 µs however long its wake took;
- with them, the eight-way 10 µs kernel's gain. L1.4's 15 µs floor gave it 1.86×, because there
  waiting for a free helper made issue-to-completion 15 µs or more.

L1.4's notes expected the measure alone to bring the full gain of the 10 µs kernels. It cannot.

The floor the run needs is another quantity: the attempt's own fixed cost, not the wake's latency.
The run leaves the wake out by construction, and the wake (A11.6's push wake of 7–13 µs) is what
the 15 µs issue floor, and the 30 µs before it, were sized for. WS-P2.2 measured the fixed cost two
ways:
- its `handoff` row with the zero-overlap lesson off (build `nosupzo`, Hold 2): 200 000 sends of a
  0 µs body, each observed at once on 15 workers, took 570 ms with the flag against 99 ms without.
  That is 2.36 µs an attempt for the round trip — the issue, the hand-off or the owner's help, the
  publication and the acceptance;
- its `attempt` row: 0.86 µs an attempt on one worker, 1.37 µs on 15.

A run of twice the round trip, about 5 µs, leaves at least half of itself as overlap once the
owner's share of that cost is paid. A shorter run spends more on its own bookkeeping than it
overlaps, whatever the owner did meanwhile, so it is a zero-overlap observation. An attempt without
a recorded start is measured from its issue against `LEVEL0_FLOOR_NS` as before. Under the
parallel executor that never happens once the attempt has run; under the reference executor the
floor is not read at all, since it reads no clock (F.4). `LEVEL0_CREDIT_NS` keeps `LEVEL0_FLOOR_NS`.
The credit counts a run beside an owner that then came to wait, which is H.2's other rule.

**Hold 1: each lever alone, and the four together** (12:37–13:31, the integrator's window, the
lock held throughout; every run bracketed by CPU readings, medians of 5, on 15 workers unless
noted). The builds were `git archive`s at paths of the same length:
- m, main c81b0a81;
- l1 to l4, one lever each, the others' switches on; l4 is lever 4 against its 5 µs run floor;
- l4b, lever 4 against 15 µs;
- all, every lever;
- all-no-l2, every lever but the second.

Beside `level0_costs`' sections (run as committed, main's bench binary) ran one scratch row, lever
2's target: **the long loop**. It is a doit's own loop of 200 iterations, each making four
independent sends — `400 factorial` to `403 factorial`, about 470 µs each — observed at the
iteration's end, on 15 workers, flag off and on alternating, timed inside the doit.

The integrator refined the keep rule as the hold began: a lever is judged alone and by its share
in the combination. A lever whose cost alone another kept lever removes stays if `all` costs no
more than `all` without it on that lever's target row and on the corpus row, and no G.5 row loses;
a lever that fails both alone and in the combination goes. So the corpus section gained `all` and
`all-no-l2`. The refinement reached the hold one minute into that section. The hold's script was
stopped by its pids with the lock left in place, `all-no-l2` was built (about 20 s, nothing
measuring), and the script started again, taking the same lock over (12:39:21).

| row (G.1) | m | l1 | l2 | l3 | l4 | l4b | all |
|---|---:|---:|---:|---:|---:|---:|---:|
| kernel, 10 µs bodies, 4-way, class (speed-up) | 1.00× | | | 1.01× | **1.40×** | 0.99× | **1.48×** |
| kernel, 10 µs, 8-way | 1.89× | | | 1.84× | 1.85× | **1.01×** | 1.93× |
| kernel, 100 µs, 4-way | 3.13× | | | 3.20× | 3.22× | 3.09× | 3.17× |
| kernel, 100 µs, 8-way | 5.08× | | | 5.07× | 5.06× | 5.07× | 5.04× |
| idle `plain` (reference executor; on − off) | 0.52 % | 1.80 % | 0.33 % | | | | 0.42 % |
| idle `full`, the loop's own frame | 2.35 % | 2.72 % | **−0.56 %** | | | | 0.14 % |
| thrash, guarded, short prefix (on / off) | 0.99× | | | 1.00× | | | 0.98× |
| thrash, guarded, long prefix | 1.00× | | | 1.00× | | | 0.99× |
| thrash, pure 50 µs observed at once | 0.99× | | | 1.00× | | | 0.99× |
| the long loop (speed-up) | 1.01× | | **2.32×** | | | | **2.65×** |
| the corpus's tests under the flag, parallel (/ m) | 1.000× | 1.009× | 1.017× | 1.009× | 1.018× | | 0.997× |

The paired ranges, run by run:
- 10 µs kernels: m 1.00–1.02× (4-way) and 1.82–1.91× (8-way); l4 1.37–1.42× and 1.83–1.87×; all
  1.42–1.53× and 1.89–2.03×; l3's 8-way 1.82–1.89×.
- Idle: m's `plain` −0.42 to 1.76 %, l1's 1.11 to 2.34 %.
- The long loop: l2 2.10–2.38×, all 2.50–2.75×.
- The corpus row, each build paired with m in the same round:

  | build | ratio to m | paired range |
  |---|---:|---|
  | l1 | 1.009× | 0.965–1.016× |
  | l2 | 1.017× | 0.976–1.029× |
  | l3 | 1.009× | 0.980–1.017× |
  | l4 | 1.018× | 0.984–1.022× |
  | all | 0.997× | 0.980–1.016× |
  | all-no-l2 | 0.996× | 0.978–1.000× |

  m's own rounds spread 32.4–33.6 s. All against all-no-l2, paired: 1.002× (0.994–1.024×).
- Counts in the rows: m's `plain` loop 47 512 candidacies (about 45 000 of them refusals of
  `roomFor:`'s receiver), l1's 4 114, all's 18. The `full` row: m 9 attempts then the full table,
  l2 55 then the predictor's suppression for good. Thrash's short prefix: drops 11 → 3 with lever
  3, and the sends never considered 17 933 → 19 989. The long loop: m 8 attempts, l2 and all
  800 of 800.

The single-lever builds read +0.9 to +1.8 % on the corpus row and both combinations −0.3 to −0.4 %:
at the edge of the row's spread, and m is another tree than the w builds. No build had every switch
off to give a same-tree baseline.

**The counts behind the corpus row** (the attribution, the whole suite under `--reference --level0`,
seed 1; data, not a measurement):

| configuration | candidates | suppressed | refused | attempts | accepted | dropped | rewinds |
|---|---:|---:|---:|---:|---:|---:|---:|
| main's behaviour | 2 653 319 | 1 054 104 | 1 512 642 | 86 573 | 65 813 | 20 760 | 19 535 |
| lever 1 alone | 1 266 318 | 1 004 867 | 176 862 | 84 589 | 64 876 | 19 713 | 18 504 |
| lever 2 alone | 2 022 982 | 939 513 | 983 530 | 99 939 | 75 375 | 24 564 | 23 056 |
| lever 3 alone | 1 790 251 | 542 077 | 1 166 982 | 81 192 | 64 835 | 16 357 | 15 426 |
| every lever but the second | 429 323 | 226 454 | 124 371 | 78 498 | 62 934 | 15 564 | 14 647 |
| every lever | 352 597 | 240 954 | 21 528 | 90 115 | 71 348 | 18 767 | 17 621 |

Lever 4 reads no clock under the reference executor and changes none of these. Under `--parallel
--level0` (timing-dependent, one run each): every lever, 147 677 attempts, 100 008 accepted (97 176
of them zero overlap) and 47 669 dropped; every lever but the fourth, 146 406, 98 448 and 47 958;
main's behaviour, 146 647, 92 427 and 54 220.

Lever 2 adds about 20 % drops and rewinds even inside the combination (18 767 against 15 564):
- a freed slot lets a drop-prone method try again where the full table had stopped it —
  `SystemChange class >> kind:behavior:selector:`, `Integer >> printOn:base:`,
  `SequenceableCollection >> replaceFrom:to:with:startingAt:`;
- lever 3's cap shortens each method's run of drops but does not take that back;
- the corpus row does not see it within its spread.

**The integrator's decisions** on Hold 1 (`final` = every lever, lever 4 against its 5 µs run
floor, the switches removed; l4b rejected):
- **Lever 1, kept.** Its count target falls 88 %. The `Plain` row alone reads 1.80 %, within G.5's
  2 %: the lever only removes work, about 45 000 candidacy tests or some 3 ms of the 3 s loop, and
  l1's flag-off loop moved too (3054 against 3074 ms), a layout reading. In the combination the row
  reads 0.42 %, under m's 0.52 %.
- **Lever 2, kept.** Its targets gain well outside the spread: the long loop 1.01× → 2.32× alone
  and 2.65× in `all`; the `full` row 2.35 % → −0.56 % alone and 0.14 % in `all`. The corpus row
  ties in the combination, which meets "costs no more".
- **Lever 3, kept.** The eight-way 10 µs kernel holds within its spread, where Hold 7's single cap
  gave 1.67×. Thrash drops 11 → 3 before a lasting suppression, every factor 1.00×.
- **Lever 4, kept.** The four-way 10 µs kernel goes 1.00× → 1.40× alone and 1.48× in `all`; the
  eight-way holds. Against 15 µs (l4b) it loses the eight-way's gain, 1.89× → 1.01×, as the
  derivation above predicts: rejected.

**Hold 2: the combination as it ships** (13:41–14:36, the integrator's window). The builds:
- `final`, 810bba16: every lever, the switches removed, a `git archive` at a path of main's
  length;
- m;
- `all-no-l4` (every lever but the fourth), beside them in the corpus row and the class 10 µs
  kernels, for lever 4's share as the refined rule asks.

The sections ran in the integrator's order. The `plain` row at 1 280 and 2 560 bytes, the order's
last but one, did not fit the 58 minutes and was skipped. The idle rows at pad 0 are all within 2 %,
and P2.3 measures the release candidate.

| row (G.1) | m | final |
|---|---:|---:|
| kernel, class, 10 µs, 4-way | 1.02× | **1.51×** (1.44–1.54) |
| kernel, class, 10 µs, 8-way | 1.87× | **1.94×** (1.93–1.97) |
| kernel, class, 100 µs, 4-way | 3.11× | 3.16× |
| kernel, class, 100 µs, 8-way | 5.11× | 5.12× |
| kernel, instance, 10 µs, 4-way | 1.00× | **1.46×** |
| kernel, instance, 10 µs, 8-way | 1.87× | **1.95×** |
| kernel, instance, 100 µs, 4-way | 3.18× | 3.16× |
| kernel, instance, 100 µs, 8-way | 5.02× | 5.03× |
| kernel, class, 10 µs, 8-way, reference executor | 0.91× | 0.90× |
| idle `plain` (reference; on − off) | 0.69 % | 0.86 % |
| idle `rejected` | 0.31 % | 0.91 % |
| idle `pure` | 0.60 % | 0.16 % |
| idle `suppressed` | 1.59 % | 0.69 % |
| idle `full` | 1.66 % | **−1.05 %** |
| thrash, reference executor (three rows) | 0.98, 1.00, 0.98× | 0.99, 0.99, 0.99× |
| thrash, 15 workers (three rows) | 0.99, 1.00, 0.99× | 0.98, 1.00, 0.98× |
| attempt (1 µs, 1 and 15 workers), handoff | 1.01–1.02× | 1.00–1.02× |
| the long loop | 1.01× | **2.34×** (2.26–2.42) |
| the corpus's tests under the flag, parallel (/ m) | 1.000× | 0.999× (0.994–1.020) |

Beside them, `all-no-l4`:
- 4-way 10 µs, 1.01×, and 8-way, 1.89×, against final's 1.51× and 1.94×;
- the corpus row 0.999× (0.992–1.007), final against `all-no-l4` 1.003× (0.996–1.016).

Lever 4's share is the 10 µs kernels' gain, at no corpus cost beyond the spread.

The reference executor's eight-way 10 µs kernel stays at 0.90× against 0.91×, with the same
68 162 attempts. None of the levers acts there: nothing is refused or dropped, its candidate
frames return, and the reference executor reads no clock. Its 0.89–0.91× is the cost of the
attempts the seed lets run beside nothing, and the slice leaves it alone, as the brief asks.

The thrash rows suppress after 3 drops instead of 11: the sends never considered go
17 933 → 19 989 of 20 000, and 3 of 2 000 with the long prefix.

**The flag-off checks on `final`** (`family_costs --only scaling --warm`, then
`tools/baseline_check.py --bench-output`):
- Cold: **10.07×, 8.99× and 5.59×**, against at least 8×, 7× and 5×. Warm: 10.76×, 8.74× and
  5.66×.
- The tool exits 1, for one reason only: its recorded section's commit, 9e0b819, is not this tree
  (183 files changed since), so it answers "re-measure the baseline on this tree", as its contract
  says it should. None of the three checks fails; P2.3 re-measures on the candidate.
- The bench marked its section: the closing reading was 8.6 %.

**The per-method attribution** (its own commit; for WS-C9.1's ranking). The feature
`level0-stats` of `mt-interp`, forwarded by `manytalk`, builds a measuring binary that is never
shipped, as `barrier-stats` is. It counts per candidate method what `RuntimeDiagnostics levelZero`
counts per session (N.1):
- `candidates` and `suppressed`, N.1's counters, a countdown under back-off included;
- `refused`, the candidacies the predictor let through that issued no attempt, by C.1's cause:
  `refused_process` (item 3), `refused_full` (item 5), `refused_receiver` and `refused_argument`
  (item 2), `refused_authority` (B.2), `refused_unscheduled`, `refused_inline` (H.3) and
  `refused_other`, the remainder (no attempt id left, a wrong arity), so that `candidates =
  suppressed + refused + attempts` for every method;
- `attempts`, `accepted` and of those `zero_overlap` (H.2's verdict), `dropped` and its causes as
  N.1 counts them, `rewinds` (C.7, C.8);
- `backoffs`, the lessons that lengthened the method's suppression;
- `attempt_us`, the accepted attempts' own runs (`note_started` to `note_done`), summed; 0 under
  the reference executor, which reads no clock.

Each worker counts into a table of its own (`mt_interp::level0_stats::Local`, a field of the
interpreter in this build only), keyed by the method's and its selector's identity hashes and
named `Class>>selector` (`Class class>>selector` on the class side) at the method's first event.
The default build compiles none of it: the module, the field and every recording statement are
`#[cfg(feature = "level0-stats")]`, and a refusal the default build answers with `?` is counted by
a look of its own before it. **The default binary's machine code is the same with and without the
attribution.** Built from the levers alone and from the levers with the attribution, at paths of
the same length (the trees of 97ddf26c), the two `manytalk` binaries' `__TEXT,__text` sections
are byte for byte equal: 3 667 516 bytes, the same SHA-1. Only `__DATA_CONST`'s panic locations
differ, by their line numbers.

How to build and read it:

```sh
cargo build --release -p manytalk --features level0-stats
export MANYTALK_LEVEL0_STATS=stats.tsv
target/release/manytalk test --image kernel.mtimage --level0
target/release/manytalk test --image kernel.mtimage --level0 --parallel
```

`MANYTALK_LEVEL0_STATS=1` (or `stderr`) prints the report to standard error; any other value names
a file the report is appended to, as the command returns. A report is a line `# level0-stats:
<the command line>`, a header row, one tab-separated row per method name — every worker's counts
summed; a method replaced by a code change summed with its predecessor under their one name —
sorted by `candidates`, then `refused`, then `attempts`, all descending, and a last line `#
totals:` with each column's sum. Any column ranks: `refused` for the candidacies that never pay,
`dropped` and `rewinds` for the attempts a guard undoes, `zero_overlap` for those that overlap
nothing, `attempt_us` over `accepted` for the bodies' length. A test of the measuring build
(`the_per_method_attribution_sums_to_the_session_counters`) checks that the reference executor's
per-method counts sum to the session's counters cause by cause; `scripts/check.sh` lints the
feature.

**What WS-C9.1 must know.**

- **The corpus's flag-on cost does not sit in refusals.** On `final` the corpus's tests under the
  flag cost what they cost on main: 0.999× (paired 0.994–1.020×, Hold 2). That holds although the
  suite's refusals fell 88 %, its candidacies 87 % and its drops about 10 %. The 10–12 % the flag
  costs the corpus (WS-P2.2) is elsewhere. As far as the counts and the attribution show, it sits
  in **attempts that overlap nothing**.

  Under `--parallel --level0` with every lever, the suite makes 147 677 attempts:
  - 100 008 accepted, 97 176 of them zero overlap;
  - 47 669 dropped, with 44 625 rewinds.

  So nearly every attempt in the corpus is observed at once. Its owner helps it or waits for it, so
  the attempt runs on the owner's own critical path in the guarded `Speculative` mode:
  - an accepted one adds the attempt's fixed cost (about 2.4 µs a round trip, WS-P2.2's `handoff`
    row) and the mode's checks to work the owner would have done anyway;
  - a dropped one is paid twice. The owner runs it until its guard, rewinds, then runs the send
    again inline.

  The accepted attempts' own runs sum to 5.18 s, about 52 µs each, against the suite's 33 s. If the
  dropped attempts ran as long before their guards, the 47 669 drops alone would waste about 2.5 s,
  most of the flag's 3–4 s.

  Where the drops come from:
  - compiler-like code and the change machinery (below);
  - re-learning after every code modification (the epoch point below).

  **What the attribution cannot see:**
  - the time spent in dropped attempts, since a drop records no completion (`note_done` is a
    completion's);
  - the owner's own time helping or waiting;
  - the rewind and the inline re-execution;
  - the `Speculative` mode's per-access checks against the `Plain` mode;
  - the resolutions at observations and barriers.

  A profile or an extension of the measuring build (a drop's elapsed time from the owner's clock;
  helped and waited per method) would close those gaps. These are rows for WS-L, not this slice's.

- **Rank on a binary with the levers that ship** (`cargo build --release --features level0-stats
  -p manytalk` on this slice or later). The levers change the ranking. On main the top of the
  suite's table (reference executor, seed 1) is refusals:
  - `HashedCollection >> scanFor:`, 341 943 candidacies;
  - `OrderedCollection >> at:`, 307 946;
  - `OrderedCollection >> do:`, 100 613;
  - `SequenceableCollection >> do:`, 99 938;
  - `Dictionary >> at:ifAbsent:`, 62 374;
  - `PackageManager >> literalsOf:include:`;
  - `Parser >> expression`, `skipPeriods`, `statement`, `keywordParts` and `literal`;
  - `Scanner >> indexOfByte:from:`;
  - `ToolSession >> takeSharedActors`.

  Each is refused at its receiver or an argument at every send, and lever 1 leaves a few hundred of
  each. A ranking built on main would send the review after costs that are gone.
- **What remains is drops and their rewinds** (`dropped`, `rewinds`). These are target 2's first
  rows:
  - the change machinery and compiler-like code: `SystemChange class >> kind:behavior:selector:`
    (every attempt dropped by a guard), `SequenceableCollection >> replaceFrom:to:with:startingAt:`,
    `Integer >> printOn:base:`, `SequenceableCollection >> hash`, `Parser >> pragmas` and
    `temporaries`, `String class >> withAll:`, `ClassDefinitionReader >> pairs:at:`;
  - collection iteration with blocks: `ValueSequence >> do:`, `SequenceableCollection >> select:`
    and `,`, `OrderedCollection >> collect:`;
  - `TestCase >> assert:equals:`.
- **Lever 2's extra drops are target 2's too.** A slot freed at its acceptance lets a drop-prone
  method attempt again where the full table had stopped it. The shipped levers drop about 20 % more
  than every lever but the second: 18 767 against 15 564 in the suite under the reference
  executor, rewinds 17 621 against 14 647. The methods behind those drops are the ones above. A
  rewrite that keeps such a method out of candidacy removes the drops at their source: the summary
  rejecting it, or its write moved out of the speculated callee.
- **The predictor forgets at every code modification** (H.2: a record lasts "until the epoch
  moves"). The corpus's tests compile and install code hundreds of times, so a drop-prone method is
  re-learnt after each modification: 3 drops before a lasting suppression with lever 3's cap, 11
  before it. With every lever, `SystemChange class >> kind:behavior:selector:` made 711 attempts,
  all dropped, with 738 back-offs, over a couple of hundred epochs. That cost belongs to
  code-modifying workloads, not to a program's steady state. Before calling a method expensive,
  rank by `dropped` against `backoffs` (about 3 back-offs per epoch under the cap), or run the
  workload without modifying code. Whether a record should survive a modification that leaves its
  own method untouched is a **mechanism question for later**, WS-L's and not this slice's: it
  would change H.2's "until the epoch moves".
- **The counts are per candidate method, not per call site.** A method sent from many sites sums
  them. The receiver's class is in the predictor's key but not in the table, which sums every
  class's sends under the defining class's `Class>>selector`.
- **Deterministic counts come from `--reference --level0`.** The parallel executor's counts move
  with timing — zero overlap, the floor, the table's fill — and only it fills `attempt_us`.

**H.2's stream defaults after the slice:**
- `LEVEL0_DROP_BACKOFF_MAX` 2 (new): drops and refusals.
- `LEVEL0_BACKOFF_MAX` 10: zero-overlap lessons only.
- `LEVEL0_RUN_FLOOR_NS` 5 µs (new): an attempt's own run.
- `LEVEL0_FLOOR_NS` 15 µs: an attempt without a recorded start.
- `LEVEL0_CREDIT_NS` 15 µs, `LEVEL0_ZERO_OVERLAP` 4, `LEVEL0_ELIGIBLE_SENDS` 4: unchanged.

H.2's, C.5's, C.6's and D.4's text carries a note pointing here.

**Departures.**
1. *Lever 4's floor.* The brief named the measure: the attempt's own run. The slice also gives the
   run a floor of its own, 5 µs (the derivation above). The integrator accepted it for measurement,
   with the run against 15 µs measured beside it, and the keep rule decided.
2. *The keep rule refined during Hold 1.* The integrator added a lever's share in the combination
   to the rule. Lever 2's corpus row ties in the combination (`all` against `all-no-l2`, 1.002×) and
   lever 4's (`final` against `all-no-l4`, 1.003×), both within the spread. "Costs no more" is met;
   "beats" would not have been.
3. *Hold 1 restarted once, its lock kept.* The refinement arrived one minute into the corpus
   section. That section's script was stopped by its pids and `all-no-l2` was built while nothing
   measured. The section then started again under the same lock, the hold's 58 minutes counted
   from the first taking.
4. *The zero cost of the attribution* is shown by the machine code, not by idle timings (the
   attribution above). The integrator took that as stronger evidence than a timing, which settles
   the brief's verify item 4.
5. *`a_full_table_runs_the_next_send_inline`* counts accepted attempts, at most eight. Its answer's
   `printString` now issues attempts of its own once the nine sends' slots are freed (lever 2).
6. *The Plain row at 1 280 and 2 560 bytes* was not measured on `final`, skipped by the
   integrator's order when Hold 2 ran short; the idle rows at pad 0 are all within 2 %.

**The slot protocol's model, extended for lever 2, and the second looks' fix** (after the
integrator's review). `level0_model` freed a `Resolved` slot only at the owner's `Return`, enabled
once no slot was pending, so it did not check the amended D.5. It now does.
- The acceptance frees the slot at once (`Done → Resolved → Free`).
- `Return` became a frame's return that resolves the later of two live slots alone (D.5), so the
  owner issues the freed slot again while the earlier slot is live.
- The bounded configuration issues the first slot once and the second twice, so that this
  re-issue falls inside it.

H10 as recorded holds. The bounded configuration reads 2 222 913 states and 71 of 83 kinds of step
(2 290 479 states and 69 of 80 before); the full bound reads 13 497 285 states (9 806 599 before);
every seeded defect is found.

The new seeded defect, `SecondLookAtCurrentGeneration`, is a helper's second look that drops the
slot's current attempt rather than its own. It breaks (T) in 18 steps, and it was the code's form
since slices L1.1 and L1.2. Both second looks — after `complete` in
`Executor::run_level0_attempt`, after `hand_back` in `Executor::level0_hold` — called the owner's
`Level0Table::abandon`, which moves the slot's current generation. Suppose a helper was delayed
after publishing, while the owner did three things:
- accepted the attempt and freed the slot;
- issued the slot again;
- requested the new attempt's drop, by a C.7 rewind of later slots or C.8's cancellation.

The helper's look could then drop the new attempt and discard only its own chunks, already
committed. The new attempt's chunks stayed undecided: a leak, and `Heap::open_attempt` never
cleared, which refuses an image save (A7). Lever 2 made it likelier, since the slot comes free at
the acceptance rather than at the issuing frame's return and a later sweep.

The fix is `Level0Table::abandon_at(reference, cause)`, the compare-and-swap at the reference's own
generation from `Issued`, `Preempted`, `Done` or `Held` to `Dropped`, with `abandon`'s effects.
Both second looks use it, and the owner keeps `abandon`. `mt-process`'s new test
`a_second_look_is_bound_to_its_own_generation` covers it: issue, complete, resolve and free a slot,
issue it again and request the new attempt's drop. Then the old reference's `abandon_at` answers
false, leaving the new attempt `Issued`, and the new one's answers true. The model's correct
configuration now matches the code, and `SecondLookAtCurrentGeneration` stays as the old code's
defect.

Verified with the fix:
- `mt-process`'s tests, 38;
- `mt-interp`'s Level 0 tests, 15 of 15;
- the model at both bounds and `level0_rows`;
- `Conformance-LevelZero` under `--level0`, 47 of 47 over reference seeds 1 to 300 and parallel
  seeds 1 to 100, and under GC stress 7 with each executor;
- the suite under `--parallel --level0`, 1771 passed and 44 skipped;
- clippy and the format check.

**Verification.** Every heavy job was started through a guard that waits while the measuring lock
exists. Before the holds, on the tree with every lever and its switches (97ddf26c):
- the suite under both executors with and without the flag, and the fault-injection build's: the
  counts below;
- `Conformance-LevelZero` over reference seeds 1 to 300 and parallel seeds 1 to 100, and under
  GC stress 7 with each executor;
- `level0_model` at its full bound, and `level0_rows`;
- `scripts/check.sh`, green;
- the Level 0 tests under each switch, and under `level0-stats`.

After the holds, on the final tree merged with main 1a28e49c (47a761e0, the code of 810bba16):
- **the suite**, 1815 tests: 1724 passed and 91 skipped under each executor without the flag; 1771
  passed and 44 skipped with it;
- **the fault-injection build**: 1768 passed and 47 skipped without the flag; all 1815 with it.
  These are main's counts; the slice adds no SUnit test;
- **`mt-interp`'s Level 0 tests**: 15 of 15, two of them new. With `level0-stats`, 16, the
  attribution's own test among them, and the module's unit test;
- **`Conformance-LevelZero`** under `--level0`: 47 of 47 over reference seeds 1 to 300 and
  parallel seeds 1 to 100. Under `MANYTALK_GC_STRESS=7` in the debug build, 47 of 47 with the
  reference executor and 47 of 47 with the parallel one (under `--timeout 300`);
- **`level0_model`** at its full bound, and **`level0_rows`**: 3 and 6 tests passed;
- **`scripts/check.sh`**: green (14:56–15:15). The workspace's tests: 1 189 passed, 5 ignored.
  Clippy with and without `barrier-stats` and `level0-stats`. The conformance matrix: 311
  requirements. `tools/docs_check.py`: 122 links in 81 files. The tools' tests: 307;
- **the stage-7 gate over 100 seeds**, a rehearsal (`scripts/stage7-gate.sh --seeds 100`,
  15:15–15:40): every step passed. That covers the stage-6 gate under both executors, the flag on
  under each executor, the soaks, GC stress, the differential check and the workloads, the exit
  tests, the model check, the stage plans and the matrix. Stage 7's 292 rows pass, every test of
  stages 1 to 7 over 100 seeds. It was a dry run, as below 1000 seeds, so nothing was recorded;
- **the image**: 580 classes and 6959 methods, as main's; runtime layout 10; version 0.1.0.

The attribution's builds — every lever configuration, `level0-stats` on — gave the suite's
outcomes under the flag with both executors, as the default builds give them.

No lock is held and no process of the slice is running at its end.

## Implementation notes of slice C9.1 (WS-C, round 3)

Slice WS-C9.1 (2026-10-31), on main 4e974f83 (slice WS-L1.5 merged with its rows), reviewed the
corpus for restricted Level 0 by the administrator's decision D48. The administrator set two targets
and one question:
- use Level 0's features where the corpus can gain;
- lower the flag's penalties where it cannot;
- would a language mechanism (a pragma's hints) or a better compiler (data-flow analysis) help
  further?

What landed:
- **step columns in the attribution** (`level0-stats`, the measuring build, never shipped);
- **three corpus rewrites** that sort only the classes a walk needs, with tests that compare their
  answers with the old computation;
- **these notes**: the ranking, the findings, the prototypes' numbers, the answer with its
  D-question, rows for WS-L and for the documents.

**The attribution's step columns** (step 1). L1.5's counts cannot tell a cheap drop from a dear
one. Four columns now count work in interpreter steps (`Process.steps`, one per bytecode or native
transition). They are exact under either executor, and under the reference executor the same run
after run:
- `steps_done`, `steps_preempted` and `steps_dropped`: the steps of an attempt's runs
  (`Executor::run_level0_attempt`), by how each run ended — a completion, a quantum's end, a drop;
- `steps_rewound`: the continuation's own steps from the issue to a rewind to the send (C.7, C.8),
  thrown away with the prefix (`level0_stats::note_issue` and `issued_at`, keyed by the owner's pid
  and the slot).

A method's **wasted steps** are its dropped and rewound steps, and, for a method none of whose
attempts was accepted, its preempted steps too (prorated by its share of drops otherwise). Every
recording statement is `#[cfg(feature = "level0-stats")]`. The default binary's machine code is
unchanged: built from main and from this slice's tree at paths of the same length, the two
`manytalk` binaries' `__TEXT,__text` sections are byte for byte equal (3 667 708 bytes, SHA-1
0b9c11ac…); only the panic locations' line numbers in `__DATA_CONST` differ. One pitfall: a shell
is reused, so its own `steps` count every attempt it ever ran; only a run's difference means
anything.

How to build and read it is L1.5's, with the four columns at the end of each row:

```sh
cargo build --release -p manytalk --features level0-stats
export MANYTALK_LEVEL0_STATS=stats.tsv
target/release/manytalk test --image kernel.mtimage --level0
target/release/manytalk test --image kernel.mtimage --level0 --parallel
```

**Where the flag's cost sat** (main's corpus, data from one run each: the per-test durations of
`--coverage` runs, the tests both settings pass, and the attribution; not measurements).
- *By test class.* Under the reference executor the flag cost 1.056× (+1.66 s). `Kernel-Tests.
  ClassDefinitionTest` carried 63 % of that, its own-header tests running 1.5–3× slower, and with
  `RecompilerTest`, `PackageManagerTest`, `BoundaryRulesTest`, `CorpusParseTest`, `ToolSessionTest`
  and `MethodCompilerTest` 95 %. Under the parallel executor: 1.109× (+3.18 s), the same classes
  with `CodeGeneratorTest` and `ClassDefinitionReaderTest`. The soak's selection over 10 seeds:
  1.183×, `PackageManagerTest` 51 % of it (1.84×).
- *By wasted steps.* The reference executor's attempts ran 108.6 M steps and threw 22.4 M away,
  70 % of them in two methods; the parallel executor's ran 265 M and threw 54.8 M away, 63 % in the
  same two:
  - `BoundaryRules class >> tableFromImage` computed `Smalltalk allClasses` — `Object
    withAllSubclasses` sorted by name, about 2 M steps — and then met its first
    `methodDictionary`, a primitive no attempt may run (`behaviorMethodDictionary`, a method
    dictionary being the class's mutable state). Each attempt threw 2.08 M steps away, which the
    inline run computed again: 3 attempts under the reference executor, 9 on 15 workers;
  - `ClassDefinitionTest >> assertOwnHeadersOfGroup:` computed `corpusClasses`, the same sort and
    a selection (2.7 M steps), then met `ToolSession >> definitionOf:extras:` →
    `ifNil:ifNotNil:` → `BlockClosure >> cull:` → `numArgs`, whose primitive `blockNumArgs` has
    no speculative column: 3.15 M steps an attempt. Its groups 1, 11 and 15 ran 3× slower with
    the flag.
- *By primitive.* A scratch build that printed each drop's frames and the refused primitive (never
  committed) found 4 377 of the suite's 18 089 drops at the primitive gate: `arrayAsReadOnlyCopy`
  931, `codeModificationState` 809, `blockNumArgs` 511, `actorCurrent` 444, `transactionIsActive`
  216, `allocationDomainCurrent` 214, `actorsSnapshot` 136, `exceptionSignal` 131,
  `escapeSchemaFor` 108, `behaviorMethodDictionary` 104. The rest were the barrier's guards: reads
  and writes of storage the process owns.
- *By mechanism.* Sample profiles of the suite under the reference executor, the flag on (data):
  the speculative runs took 10.7 % of the interpreter thread's samples on main's corpus and 11.8 %
  on this slice's. `Attempt::owns` — the guarded barrier's test whether an object is the attempt's
  own, a linear scan of its chunk ranges — took 2.5 % of the thread in its own code on main's
  corpus and 2.8 % on this slice's, more than the `Speculative` mode's bytecode loop itself (1.4
  and 1.7 %); in the own-header test, whose attempts ran millions of steps, 6.6 %. So an accepted
  attempt costs its fixed costs (the issue, the hand-off or the help, the acceptance) and the
  guarded mode's per-access tests, a dropped one those, its wasted steps and the rewind.
- *Counts are not costs.* `SystemChange class >> kind:behavior:selector:` dropped 711 times in the
  suite (its last argument reads `RuntimeDiagnostics codeModificationEpoch`), 16 K steps in all;
  `Integer >> printOn:base:` 527 times, 157 steps each. A ranking by `dropped` sends the review
  after cheap drops; the wasted steps rank by what they cost.

**The findings.** Wasted steps are the attribution's, the suite under the flag, main's corpus →
this slice's (reference executor / 15 workers; data). Which of the four would have found or fixed
each: (a) a corpus rewrite, (b) a pragma hint, (c) the compiler's analysis, (d) the runtime
predictor; (e) is WS-L's mechanism, the primitives' columns.

| # | methods | target | what the summary and the guard did | change, or why none | wasted steps | (a)–(e) |
|---|---|---|---|---|---|---|
| F1 | `BoundaryRules class >> tableFromImage` | 2 | `MAY_SPECULATE`, a class receiver; the gate at `behaviorMethodDictionary` after the 2 M-step sort | **kept**: the walk keeps the declaring classes and sorts them | 6.24 M / 18.67 M → 0 / 0 | (a), (b), (c) a selector table: `methodDictionary`'s one implementor is refused; (d) a cost-aware back-off, 1 drop in 3 |
| F2 | `ClassDefinitionTest >> assertOwnHeadersOfGroup:` | 2 | `NO_RECEIVER_READ` admits the test case; the gate at `blockNumArgs` after the 2.7 M-step selection | **kept**: `corpusClassesOfGroup:` selects, then sorts the group | 9.45 M / 15.74 M → 2.29 M / 3.10 M | (a) the prefix; (b); (e) the column lets it run on |
| F3 | `Recompiler class >> packageGroupsOfImage`, `classesOf:` | 2 | the same sort, then `Smalltalk packages` | **kept**: `Object withAllSubclasses`, each group sorted | — / 2.08 M → — / 0.82 M | (a), (b) |
| F4 | the change machinery: `PackageManager`'s `applyNewClass:definition:`, `compiled:for:superclass:package:`, `compiledAll:…`, `textOf:…`, `classificationOf:…`; `SystemChange class >> kind:behavior:selector:`; `Class >> classVarNamed:put:`; `ToolSession`'s replies | 2 | pure validation, then the effect: `Checkpoint reach:`, `primDefine:`, a reply's write; each modification moves the epoch, so no lesson lasts | none: refusing before effect is the order ADR-021 C.1 asks | 1.90 M / 2.75 M, unchanged | (b); (d) records that survive the epoch; not (c): the refusals return before the effect |
| F5 | tests that expect a signal: `TestCase >> should:raise:`, `PolicyRulesTest`, `ClassDefinitionReaderTest`, `BindingRulesTest` and `ParserTest` helpers, `WeakArray >> refuseValue:` | 2 | the signal is a guard (B.2), after the compile or the check | none: the signal is what the test tests | 1.21 M / 7.68 M → 1.25 M / 8.00 M | (b); (d) lessons shared by the workers |
| F6 | writers into an argument: `Integer >> printOn:base:`, `Symbol >> printOn:`, `Collection >> printElementsOn:`, `Json class >> render:on:`, `ByteWriter`, `Bytecodes class >> encode:a:b:into:`, `CodeGenerator >> emit:a:b:` | 2 | the first write into the argument | none: writing is the method's job; cheap drops of 150–900 steps | 0.34 M / 1.32 M, unchanged | (b); (c) the callee's effect on its argument; (d) shared lessons |
| F7 | parsers that keep their position in the receiver: `Json >> parse…`, `Parser`, `Scanner`, `ClassDefinitionReader` | 2 | `NO_RECEIVER_READ`: the reads go through `self next`, `self peek` | none: a rewrite reading the slots directly would turn 9 725 drops into refusals for little | 0.13 M / 0.36 M, unchanged | (c) sends to self as receiver reads |
| F8 | collections over a receiver the process owns: `do:`, `select:`, `collect:`, `hash`, `indexOf:ifAbsent:`, `replaceFrom:to:with:startingAt:`, `,`, `copyFrom:to:` | 2 | admitted (`NO_RECEIVER_READ`); accepted on a read-only receiver, dropped on an owned one at its first `at:` | none: B.2's reach; the predictor's key, the receiver's class, cannot tell the two | 0.37 M / 0.64 M, unchanged | (d) per-site records (M9) |
| F9 | attempts observed at once: 94 345 of 97 305 accepted (15 workers) — `Behavior >> inheritsFrom:`, `String >> compare:`, `indexOf:ifAbsent:`, `TestCase >> assert:equals:`, the parse nodes' constructors | 2 | accepted, zero overlap: 4 per back-off step, about 44 per method, epoch and worker | none in the corpus | the fixed costs of the attempts | (b) `#never`; (d) records that survive the epoch, shared lessons |
| F10 | target 1: G.3's shape | 1 | 3 % of the accepted attempts overlapped anything, all short: `MethodModel class >> printCode:…` (`instructionText:` beside `annotationFor:…`), `PackageManager >> classifyClassSideOf:…` beside the classification's next statements | none: no method issues several independent pure sends of 100 µs; a loop cannot hold deferred references (D.2), owned data cannot be read (B.2) | — | — |
| F11 | `TestCase >> should:raise:` builds its failure text before it knows it fails | 2, and the flag off | five sends: eligible | not changed: about 30 ms of the parallel suite; built lazily, as `assert:equals:` does, with the text in a helper, it would fall under the cost hint | 0.39 M / 1.04 M | (a) |

**The changes kept** (5f167c81): three walks that sorted every class of the image and then used
a few of them now sort only what they keep.
- `BoundaryRules class >> tableFromImage`: `addClassesOf:declaringTo:` walks the class tree depth
  first and keeps the classes that declare a boundary operation on either side (`declaresIn:`); only
  those are sorted by name and folded into the table as before.
- `Recompiler class >> packageGroupsOfImage` and `classesOf:`: `Object withAllSubclasses` in place
  of `Smalltalk allClasses`; each group was, and is, sorted by `sortedByName:`.
- `ClassDefinitionTest >> corpusClassesOfGroup:`: the own-header tests select their group from
  `Object withAllSubclasses` and sort it, in place of selecting it from every corpus class sorted.

*Why the answers are the same.* `Smalltalk allClasses` is defined as `Object withAllSubclasses
sorted: [ :a :b | a name <= b name ]` (`SystemDictionary >> allClasses`), so the rewrites walk
exactly its classes, by construction and whatever the image holds. Whether that walk is every
class is `allClasses`' own contract, unchanged here: the corpus declares one class without a
superclass, `Object`; `Behavior primDefine:` defines a class only under a class, never `Object`
itself; and the boot planner refuses a third direct subclass of `Object` (`BootErrorKind::Branch`;
Foundation §1, ADR-021 F.7, row `R-1-01`), though not a second class without a superclass, which
nothing here relies on (a row for WS-B below). `sorted:` is a stable merge sort
(`mergeSorted:with:using:` takes the left element on a tie), so sorting a subsequence taken in
`Object withAllSubclasses`' order orders it exactly as the sort of the whole orders those
elements, two classes of one name included; each filter depends on the
class alone, not on its position; and the depth-first walk of `addClassesOf:declaringTo:` visits
classes in `withAllSubclasses`' order (the argument `tableFromImageFor:` rests on since slice
WS-K7). Three tests fail should that stop holding, each computing the old answer beside the new:
- `BoundaryRulesTest >> testTheTableFromImageIsTheWalkOverEverySortedClass`: the table built over
  every class of `allClasses` and `tableFromImage`'s, entry by entry, and their shareable forms,
  whose pairs follow the order the declarations were made in;
- `RecompilerTest >> testThePackageGroupsAreAllClassesGroupedByPackage`: the groups computed over
  `allClasses` as the method computed them, and every recorded package's `classesOf:`;
- `ClassDefinitionTest >> testTheOwnHeaderGroupsCoverTheCorpus`, extended: every group of
  `corpusClassesOfGroup:` equals `corpusClasses`' selection of it, in order.

The fixpoint stays at 0 differences: the in-image compiler's output is untouched, and its
`fixpointReport` uses `tableFromImage` and `packageGroupsOfImage`, now cheaper.

*What they changed* (Hold A, below; the suite's 1 724 tests both trees pass, the parallel
executor, medians of 5): the suite runs **4.2 % faster without the flag** (0.958×, paired range
0.951–0.968×) and **6.4 % faster with it** (0.936×, 0.928–0.938×), and the flag's cost on it falls
from **10.6 % to 7.9 %** (base 1.106×, 1.094–1.112×; this tree 1.079×, 1.071–1.086×). Per test
class, flag off → on:
- `RecompilerTest`: 2 277 → 2 743 ms on main's corpus, 1 574 → 1 554 ms on this tree's (the
  fixpoint report's two walks: 31 % faster without the flag, the flag's cost gone);
- `ClassDefinitionTest`: 2 375 → 3 070 ms, now 2 010 → 2 423 ms (the flag's cost 1.29× → 1.21×);
- `BoundaryRulesTest`: 192 → 265 ms, now 150 → 177 ms;
- `MethodCompilerTest`: 1 206 → 1 280 ms, now 1 164 → 1 202 ms;
- the rest within a few ms, `PackageManagerTest` (416 → 609, now 404 → 608) and `ToolSessionTest`
  among them: their costs are F4's and F9's.

In the attribution (data) the wasted steps of the suite under the flag fell from 22.4 M to 9.0 M
(reference) and from 54.8 M to 22.7 M (15 workers). The three new tests, which compute the old
walks, add about 0.2 s to the suite without the flag; they are not among the common tests.

**Target 1: where the corpus could use Level 0.** The review looked for G.3's shape — several
independent pure sends of 100 µs or more inside one method — and for code a small restructuring
would give it, and found none worth a change:
- *What overlaps today.* Of the 97 305 attempts the suite's tests accepted on 15 workers, 2 960
  (3 %) overlapped anything, nearly all short: `MethodModel class >> printCode:…` sends
  `instructionText:` (92 µs on average) and `annotationFor:…` (14 µs) one after the other before
  it uses either; `PackageManager >> classifyClassSideOf:…` (36 µs) runs beside the next
  statements of the classification, which use no result of it. Both already gain what they can.
- *The long pure work* of the corpus is a chain — the compiler's parse, generation and
  verification, each step consuming the last — or a loop over owned collections, or already
  explicitly parallel (the fixpoint's `parallelCollect:`).
- *A loop cannot hold deferred references* (D.2: only the issuing frame's stack and temporaries),
  so a `collect:` of independent pure work, or a loop storing results into an Array, resolves each
  attempt at once; the 2-way kernel's shape needs separate temporaries.
- *An attempt cannot read storage the process owns* (B.2). Even `sorted:`, whose two recursive
  halves are independent sends in one frame, drops both at once: each half's receiver is a fresh
  Array the continuation made.

What would open the corpus to Level 0 is M9's, not a rewrite's: deferred references in owned
storage (D.2's alternative) and reads under validation (B.2's "in under validation").

**The administrator's question: hints, a better compiler, or the predictor.** Each remaining finding
is a method the static summary admits and something at run time drops or finds overlapping nothing.
The four ways to keep such a method out, each prototyped in a scratch tree on this slice's (never
merged; `git archive`s at paths of equal length; Hold B measures them):

- **(b) A method pragma**, `<levelZero: #never>` (and `#always`, which lifts the cost hint),
  standard syntax (D6). Prototype `prb1`: the runtime's summary reads the method's other pragmas
  (slot 8, where both compilers already keep a pragma they do not know), so the compilers, the
  layout and the fixpoint are untouched, and 60 corpus methods carry the pragma: the 40 that never
  had an attempt accepted and wasted the most, and the 20 most attempted whose every acceptance
  overlapped nothing. They covered 15.1 M of the 22.7 M wasted steps and 19 024 of the 144 608
  attempts on 15 workers.
- **(c) The compiler's analysis.** Prototype `prc1`: the summary treats a push of `self` as a read
  of the receiver, so a method that sends to `self` (a parser's `self next`, a collection's
  `self at:`) admits only a read-only receiver, a class or an immediate, and an owned receiver is
  refused at candidacy — a cheap refusal, which lever 1 of L1.5 then learns from — instead of an
  attempt dropped at its first read.
- **(d) The predictor.** Prototype `prd1`: a record survives a code modification (H.2's "until the
  epoch moves" becomes "until the method changes": the record's key holds the method's identity,
  so a recompiled method starts afresh anyway, and the guards keep soundness). Prototype `prd2`:
  `prd1` and a drop lesson that suppresses a method until the epoch moves on every worker at once.
- **(e) WS-L's mechanism**, the coordinator's addition. Prototype `pre1`: speculative columns for
  the three `ImmutableRead` rows without one, `blockNumArgs` (a closure's code slot is never
  written after its creation), `escapeSchemaFor` and `exportProjectionFor` (the argument a class
  the runtime protects, its descriptor read as `valueDescriptor`'s column reads it).

*What each would cost.*
- *(b) the pragma.* Language surface: one pragma, `<levelZero: #never>`, perhaps `#always` —
  standard syntax (D6), but an amendment of A.5, which says Level 0 adds no syntax, "no pragma, no
  annotation". Compile time: none; both compilers keep a pragma they do not know among the
  method's other pragmas, so the layout, the bytecode and the fixpoint are untouched. Run time: one
  read of the method's pragmas when its summary is computed, once per method, epoch and worker.
  The verifier: no rule, since soundness stays with the guards — a wrong `#never` loses a gain, a
  wrong `#always` costs time, and neither changes an answer. Upkeep: a hint goes stale as its
  method or its callees change, and only the attribution shows it; a lint can check the values,
  not the truth.
- *(c) the analysis.* The intraprocedural kind (`prc1`) is a few lines of `summary.rs`, computed
  where the summary is computed today (at the first candidacy; open question 9's runtime route), at
  no compile-time cost; its price is the candidates it refuses, a method that sends to `self` but
  reads nothing of it. The G.1 kernels keep their gain: their bodies push no `self`
  (`level0_costs`' `body_method`: `acc`, `i` and the argument), so the rule leaves them admitted on
  an ordinary receiver, which is why Hold B does not measure them. The
  interprocedural kind — a callee's effects — needs every implementor of every selector (dynamic
  dispatch), so it is a whole-image analysis, stale at every code modification, and it is either
  too wide or too narrow: nearly every method *may* reach a signal on an error path, so "may reach
  a guard" refuses most candidates, while "must reach" misses the change machinery, whose refusals
  return before the effect. Stored by the compiler (B.1's compiler route), the summary would need a
  slot the method object lacks: a layout change, an in-image mirror and the fixpoint comparing it.
- *(d) the predictor.* No language surface. `prd1` changes H.2's "until the epoch moves" to "until
  the method changes": a record is keyed by the method's identity, so a recompiled method starts
  afresh, and what the change keeps is the lesson of an unchanged method across other methods'
  modifications. Its risk is a missed gain, never a wrong answer: a method that dropped because a
  callee wrote, and whose callee a modification made pure since, stays suppressed. `prd2` consults
  a table every worker shares when a worker classifies a method — once per method, epoch and
  worker, off the send's path.
- *(e) the columns.* No surface; each column is a trusted read that WS-L's tests must justify, as
  L1.1's 37 rows are.

*What each gained* (Hold B; the suite's tests under the flag against this slice's tree, the
parallel executor, medians of 5, and the reference executor, 3 rounds):

| | the way | parallel | reference | the flag's cost on the suite, derived |
|---|---|---:|---:|---:|
| (a) | the corpus rewrites kept (Hold A, against main) | 0.936× | — | 1.106× → 1.079× |
| (b) | the pragma on 60 methods (`prb1`) | 0.983× | 0.970× | 1.061× |
| (c) | sends to `self` as receiver reads (`prc1`) | 0.970× | 0.969× | 1.047× |
| (d) | records that survive the epoch (`prd1`) | 0.966× | 0.961× | 1.042× |
| (d) | and drop lessons the workers share (`prd2`) | 0.959× | 0.961× | 1.035× |
| (e) | three primitive columns (`pre1`) | 1.008× | 0.997× | 1.088× |

- *The rewrites* took the costliest findings, F1 to F3, and made the code faster without the flag
  as well. What is left — F4 to F9 — has no rewrite that keeps the code's job: validation before
  an effect, a signal a test expects, a write into an argument, a parser's or a collection's read
  of its own receiver, a result used at once.
- *The pragma* gains 1.7 % on 15 workers and 3.0 % on one, from 60 hand-picked methods: less than
  (c) or (d), which need no annotation, and it costs A.5's amendment and an upkeep only the
  attribution can check.
- *The intraprocedural analysis* gains 3.0 % and 3.1 % at a few lines of the summary, with no
  surface; the G.1 kernels cannot lose by it (their bodies push no `self`).
- *The predictor's lessons kept* gain 3.4–3.9 %, and 4.1 % on 15 workers once the workers share
  them; no surface, but H.2's "until the epoch moves" changes, and three or four of
  `Conformance-LevelZero`'s tests need a way to start the predictor afresh.
- *The columns alone* gain nothing (1.008× and 0.997×): the attempts `blockNumArgs` used to stop
  run on to a later guard, or to an acceptance that overlaps nothing.
- *An interprocedural analysis* (the callees' effects) was not prototyped: under dynamic dispatch
  it is a whole-image analysis, stale at every code modification, either too wide or too narrow
  (above).

So the answer to the administrator's question is: **a better runtime, not a language mechanism**. Of
the two the administrator named, the cheap intraprocedural kind of "a better compiler" helps (3 %),
the hint pragma helps less (1.7–3 %) and costs language surface; the predictor that keeps what it
learnt helps most (4 %). Measured one at a time, (c) and (d) each remove about half of the flag's
remaining cost on the corpus's tests; together they overlap (a refusal (c) makes is a lesson (d)
keeps) and were not measured together. With the rewrites, the corpus's flag cost would fall from
10.6 % toward 3 % or less, the rest of it the fixed costs of attempts that overlap nothing.

**The D-question for the administrator** (D48's question; ADR-022 A.5 and open question 9): *should
restricted Level 0 gain a hint — a method pragma — or a richer static summary, or should the
runtime learn what a hint would say?*
1. **Recommended: no hint and no compiler analysis.** A.5 stands. A WS-L slice takes rows 3, 5
   and 2 below — the predictor's lessons kept across epochs and shared by the workers, the
   summary's `NO_RECEIVER_READ` cleared by sends to `self`, a constant-time `Attempt::owns` —,
   measured together before they are kept. When:
   - (i) in round 3, beside the Windows slices, which wait for the administrator's answers and the
     x86_64 machine, before P2.3 and 0.2.0's cut;
   - (ii) **recommended:** a 0.2.x slice after 0.2.0;
   - (iii) M9.

   Why (ii): the flag is off by default (D49), so no user of 0.2.0 pays for the rows' absence, and
   P2.3's baseline and the 1000-seed gate then measure the mechanism the administrator accepted as
   built. Row 3 changes H.2's rule and adds a diagnostics primitive and the mechanism tests' use of
   it, too much to fit between the Windows slices and the cut. The rows are small and measured, and
   need nothing of M9's redesign (per-site records, reads under validation), so M9 is later than
   they need. Should the administrator want a step inside 0.2.0, row 5 alone fits (i): a few lines,
   and it can only refuse.

   What the slice touches:
   - *Row 5*: `mt-bytecode/src/summary.rs` alone, with its unit tests, and B.3's text. The summary
     is stored nowhere (B.3), so the in-image compiler, the image and the fixpoint stay untouched.
     `manytalk inspect`'s census counts `MAY_SPECULATE`, which the row leaves alone.
     `level0_costs` prints the bit. `Conformance-LevelZero`'s fixtures on an ordinary receiver are
     to be checked: one that sends to `self` would now be refused.
   - *Row 3*: the predictor in `mt-interp/src/level0.rs` — the record's key without the epoch, and
     a table the workers share, consulted when a worker classifies a method — and H.2's text: "until
     the method changes". Also the reset its precondition names: a diagnostics primitive beside
     `withoutLevelZeroDo:` (N.1, `corpus/PRIMITIVES.md`, `RuntimeDiagnostics`' façade), called at
     the start of `Conformance-LevelZero`'s mechanism tests (WS-D8's package) or by the runner
     between tests and seeds (`crates/manytalk/src/test.rs`, the integrator's).
   - *`level0_model`* is untouched: it leaves the code epoch and the predictor out, "which decide
     whether a send is issued at all", so a record that survives the epoch changes no modelled
     step.
2. A pragma `<levelZero: #never>` besides, A.5 amended, for code its authors know never pays:
   1.7–3 % on the corpus's tests, at the price of a hint to keep true.
3. Neither now; the question returns with M9's design of broader Level 0, where cost classes might
   matter more.

*Decided on 2026-11-01 (D51):* option 1. Row 5 is slice WS-L1.6 in round 3, before P2.3. Rows 3
and 2 are slice WS-L1.7 after 0.2.0 ("The administrator's decisions (D51, 2026-11-01)").

**Rows for WS-L** (the mechanism is WS-L's; each row with the share of the corpus's flag cost it
would remove, measured in Hold B or estimated):
1. *The missing columns.* `blockNumArgs`, `escapeSchemaFor` and `exportProjectionFor` are
   `ImmutableRead` rows without a speculative column (PRIMITIVES.md's "none" list): 669 of the
   suite's gate drops, the own-header test's among them. `arrayAsReadOnlyCopy` (931 gate drops,
   the most) qualifies too, with a guarded instantiation: a receiver of tag 1 or in the attempt's
   chunks (any other a guard, which spares the local grants' resolution), its elements read
   plainly, the copy allocated under the attempt's label and tagged 1 — whether
   `Interpreter::new_runtime_array` allocates under the label is the point to check. *Share,
   measured (`pre1`, the three `ImmutableRead` rows): none* — 1.008× and 0.997× of this tree under
   the flag; the attempts they let through run on to a later guard or overlap nothing. Sound and
   cheap, but worth building only beside rows 3 and 5, or for a workload that needs them.
2. *`Attempt::owns`' linear scan.* Every guarded access to an object of the attempt's own scans
   its chunk ranges; an attempt of millions of steps holds many 256-word chunks. A binary search
   over the sorted ranges, or the last range hit first, makes it constant (open question 13's
   chunk size is the other lever). *Share, estimated*: its own code is 2.5–2.8 % of the
   interpreter thread under the flag (the reference executor's profiles), against the flag's
   4.5 % there, so up to about half of the reference executor's remaining cost; a counter of the
   ranges scanned per call would confirm it.
3. *Re-learning per epoch and per worker.* A record lasts until the epoch moves, and every worker
   keeps its own: a method that drops is tried 3 times per epoch on every worker that sends it,
   one that never overlaps about 44 times, and a method that modifies code — the change machinery
   — never keeps its lesson, its own call moving the epoch. The suite moves the epoch about 1 500
   times (1 449 sends of `SystemChange class >> kind:behavior:selector:`, one per method change),
   so its tests re-learn the corpus's hot methods hundreds of times. *Share, measured*: the
   records kept (`prd1`) 3.4 % of the suite's time under the flag on 15 workers and 3.9 % under
   the reference executor; shared by the workers too (`prd2`) 4.1 % — the flag's cost on the
   suite from 7.9 % to about 3.5 %.
   One cost the prototype found: with records that survive the epoch, three or four of
   `Conformance-LevelZero`'s tests fail, each asserting that its fixture attempted (a test of
   Level 0 is never vacuous) while a lesson an earlier test or seed taught still suppresses the
   fixture:
   - `Level0WorkloadTest`'s `testTheGuardedKernelsRewindTheLongPrefix` and
     `testTheThrashWorkloadIsSuppressedAndAnswersTheOraclesResult`;
   - `LevelZeroHashTest`'s `testTheHashObservedInsideAnAttemptIsTheHashAfterAcceptance`;
   - once, `Level0OperandTest`'s `testAnOuterTemporaryStoreIsResolvedFirst`.

   Over the soak's 10 seeds, 40 of `Conformance-LevelZero`'s tests fail or error, every one of the
   package: their schedule scripts wait for `#level0Issued`, which a lesson of an earlier seed now
   suppresses, and seven end deadlocked at the script's checkpoint. No other test changes its
   outcome, and the answers do not change; the row needs a way for a test, or the runner between
   seeds, to start the predictor afresh (a diagnostics primitive beside `withoutLevelZeroDo:`).
4. *A cost-aware back-off.* After a drop whose attempt ran long (50 000 steps, or 1 ms), suppress
   until the epoch moves at once: the first lesson costs the whole prefix, the next two cost it
   again. *Share, estimated from the attribution*: on main's corpus 42 % of the thrown-away steps
   on 15 workers, the long drops dominating; on this tree, whose rewrites removed most of them,
   11 % on 15 workers and 18 % under the reference executor (2.6 M and 1.7 M steps), about 0.2 %
   of the suite's time.
5. *The summary's `NO_RECEIVER_READ` cleared by a push of `self`* (B.3; the intraprocedural
   analysis, `summary.rs`): a method that sends to `self` admits only a receiver of tag 1, a class
   or an immediate, so a parser's or a collection's read of its own receiver is refused at
   candidacy rather than dropped at its first read, and a method observed at once on an ordinary
   receiver stops being tried. *Share, measured (`prc1`)*: 3.0 % of the suite's time under the
   flag on 15 workers, 3.1 % under the reference executor; the G.1 kernels cannot lose by it,
   their bodies pushing no `self`. Its price is a gain refused to a method that sends to `self`
   and reads nothing of it; none showed in the corpus.

**A row for WS-B (B8)**: the boot planner refuses a third direct subclass of `Object`
(`BootErrorKind::Branch`, `mt-boot`'s `plan.rs`, `Planner::resolve`), but not a second class
without a superclass: a class declared `#superclass : nil` plans at depth 0, a root beside
`Object`, and `Smalltalk allClasses` (`Object withAllSubclasses sorted: …`) would not list it,
nor would any walk from `Object`. Nothing in the corpus declares one (`Object` is its one class
without a superclass) and `Behavior primDefine:` never defines one at run time (its superclass is
a class, never `Object` itself). Foundation §1's two roots suggest refusing it as the third
subclass is refused; this slice's rewrites do not depend on it.

*Fixed by slice WS-K10* (2026-11-01): in a corpus that defines `Object`, the planner refuses every
other class without a superclass with the third subclass's kind and remedy, and the run-time paths,
`Behavior primDefine:` and `PackageManager`, are shown to refuse one before effect ("Implementation
notes of slice K10").

**Rows for the documents** (WS-H2's; the integrator applies them):
- `docs/maintain/development.md`, the `level0-stats` row, after "the accepted attempts' own runs": "and
  since slice WS-C9.1 the interpreter steps of the attempts' runs by how each ended
  (`steps_done`, `steps_preempted`, `steps_dropped`) and the continuation's steps a rewind threw
  away (`steps_rewound`) — a drop's cost, exact under either executor".
- `docs/learn/getting-started.md`, section 11, after "Code that only looks pure costs time": the corpus's
  tests now cost about 8 % under the flag (11 % before, slice WS-C9.1); and a rule the findings
  teach — *put the
  effect first*: a method that does long pure work and then reads mutable state, signals, or calls
  a primitive no attempt may run throws that work away at every first lesson, and a select before
  a sort keeps the pure prefix short (the corpus's costliest pattern was sorting every class
  before reading a method dictionary, ADR-022's notes of slice C9.1).

**Departures.**
1. *The attribution extended* (the brief allowed it for step 1): four step columns, every
   recording statement feature-gated; the default build's `__TEXT,__text` is byte for byte the
   same.
2. *A scratch build that printed every drop's frames and refused primitive* found the two costliest
   guards; it was never committed (`guards-and-steps.diff` in the slice's scratch directory).
3. *A rewrite of test code* (`ClassDefinitionTest`): the own-header tests were the largest single
   cost of the flag on the suite; their assertions check exactly what they checked.
4. *Prototype (e)*, the primitives' columns, added at the coordinator's request; it is WS-L's to
   build, as (d) is.
5. *F11 not changed*: about 30 ms of the parallel suite, in SUnit.
6. *Two guard tests narrowed after Hold A* (the integrator accepted it): the measured tree checked
   `classesOf:` for every package and the own-header comparison for all sixteen groups, about
   0.9 s of the suite; the final tree samples `classesOf:` at the first and the last recorded
   package and `Kernel-Compiler`, beside the whole `packageGroupsOfImage` comparison, and the
   groups at 1, 6, 11 and 16 — one code path each, sampled at its ends, as each comment says.
   The guards now cost about 0.4 s of the suite, the table's comparison 0.2 s of it.
7. *The integrator's control build* (main with this slice's new methods and main's bodies of the
   rewritten ones) was built and not measured: its rule asked for it only should `mine`'s 100 µs
   four-way kernel read lower again with its range apart, and the repeat's ranges overlapped.

**Verification** (before the holds, on 5f167c81; every heavy job through a guard that waits while
the measuring lock exists):
- **the suite**, 1817 tests — main's 1815 and this slice's two: 1726 passed and 91 skipped under
  each executor without the flag, 1773 passed and 44 skipped with it;
- **the fault-injection build**: 1770 passed and 47 skipped without the flag, all 1817 with it;
- **`Conformance-LevelZero`** under `--level0`: 47 of 47 over reference seeds 1 to 300 and parallel
  seeds 1 to 100;
- **`level0_model`** and **`level0_rows`**: green;
- **the fixpoint**: `manytalk verify corpus <image> --fixpoint --parallel`, 6964 methods and 7861
  blocks, 0 differences; the image built twice, byte for byte the same;
- **the default build's machine code**: main's and this tree's `__TEXT,__text`, built at paths of
  the same length, byte for byte the same (3 667 708 bytes);
- **`scripts/check.sh`**: green (17:29–17:48). The workspace's tests: 1 190 passed, 5 ignored.
  Clippy with and without `barrier-stats` and `level0-stats`. `Conformance-LevelZero` 47 of 47
  under each executor. The conformance matrix: 311 requirements. `tools/docs_check.py`: 122 links
  in 81 files. The tools' tests: 307;
- **the image**: 580 classes and 6964 methods (6959 and this slice's five); runtime layout 10;
  version 0.1.0.

**Hold A: the kept changes** (17:50:42–18:34:45, the integrator's window; the lock held
throughout, 44.1 minutes; every run bracketed by CPU readings, a run read at 5 % or more repeated
once; medians of 5; the ranges are the paired runs'). The builds were `git archive`s at paths of
the same length: `base`, main 4e974f83, and `mine`, 5f167c81. No section was left out.

| row | base | mine | mine / base |
|---|---:|---:|---:|
| the suite, 1 724 common tests, parallel, the flag off (ms) | 29 472 | 28 228 | **0.958×** (0.951–0.968) |
| the same, the flag on (ms) | 32 551 | 30 442 | **0.936×** (0.928–0.938) |
| the flag's cost on the suite, on / off | 1.106× (1.094–1.112) | **1.079×** (1.071–1.086) | |
| `RecompilerTest`, off → on (ms) | 2 277 → 2 743 | 1 574 → 1 554 | |
| `ClassDefinitionTest`, off → on (ms) | 2 375 → 3 070 | 2 010 → 2 423 | |
| `BoundaryRulesTest`, off → on (ms) | 192 → 265 | 150 → 177 | |
| `MethodCompilerTest`, off → on (ms) | 1 206 → 1 280 | 1 164 → 1 202 | |
| `PackageManagerTest`, off → on (ms) | 416 → 609 | 404 → 608 | |
| idle, the idle cost (on − off): `Plain` / rejected / pure / suppressed / full | 1.47 / −0.03 / −0.28 / −0.68 / 0.65 % | 0.03 / 1.05 / −0.19 / 0.22 / −0.45 % | flag-off loops within 1 % |
| kernel, 10 µs, 4-way, class, 15 workers | 1.47× (1.40–1.50) | 1.50× (1.47–1.55) | |
| kernel, 10 µs, 8-way | 1.93× (1.91–1.94) | 1.94× (1.92–1.97) | |
| kernel, 100 µs, 4-way | 3.19× (3.18–3.22) | 3.10× (3.07–3.15) | |
| kernel, 100 µs, 8-way | 5.15× (5.09–5.23) | 5.05× (5.01–5.11) | |
| the soak's selection, 902 common tests, 10 seeds, the flag off | | | 0.998× (0.993–1.016) |
| the same, the flag on | | | 1.001× (0.991–1.008) |
| the soak's flag cost, on / off | 1.191× (1.189–1.203) | 1.198× (1.180–1.203) | |
| the D38 checks, cold (at least 8×, 7×, 5×) | | **9.65×, 8.94×, 5.84×** | |
| the same, warm (reported) | | 10.82×, 9.03×, 5.60× | |

The brackets: the suite's 20 runs, 2 kept marked (a closing reading of 11.6 and 11.7 %, its
repeat marked again; their ratios 0.936× and 0.928×, among the others); idle's 100 runs, 9
repeated and 7 kept marked (readings 1.3–16.2 %); the kernels' 80, 7 repeated and 5 kept marked
(up to 14.3 %); the soak's 20, 1 marked; the checks' none. The 100 µs 4-way kernel reads 3 % lower
on `mine`, its paired ranges apart; the default build's machine code is byte for byte the same,
the kernels send none of the rewritten methods, and the row read 3.09–3.45× over main's earlier
holds (slice L1.5's 3.11× and 3.13× on main, P2.2's 3.14–3.45×): the image's layout, as P2.2 saw
a build path move a loop. `tools/baseline_check.py` over the checks: the three pass; its one
problem is its recorded section's commit (9e0b819, 186 files changed since), "re-measure the
baseline on this tree", P2.3's. The soak's selection runs none of the rewritten methods and does
not move; `PackageManagerTest` carries its flag cost (2.2 → 4.1 s), F4's and F9's.

**Hold B: the prototypes** (18:38:02–19:31:36, the integrator's window, the lock held throughout,
53.6 minutes; the method as Hold A's; no section left out). Builds `mine` (5f167c81), `pre1`,
`prb1`, `prc1`, `prd1`, `prd2`, each a
`git archive` of 5f167c81 at a path of the same length with its prototype's change (never
merged), and `base` for the integrator's first section.

*The 100 µs kernels again*, the integrator's first section, `mine` first this time (class
receivers, 15 workers): the four-way kernel `mine` **3.12×** (3.06–3.16×) against `base` **3.19×**
(3.15–3.26×), the paired ranges overlapping; the eight-way 5.08× (5.07–5.15×) against 5.08×
(4.78–5.12×). By the integrator's rule — a control build should `mine` read lower again with its
range apart — the control (main with this slice's new methods and main's bodies of the rewritten
ones, an image grown like `mine`'s) was not needed, and its script said so. `mine`'s flag-off loop
reads 1.7 % slower too (982 against 966 ms) on byte-identical machine code: the image's layout.
40 runs, 3 repeated, 2 kept marked.

*The suite under the flag*, parallel executor, the 1 767 tests every build passes:

| build | the prototype | common tests, ms | / `mine` (range) | the flag's cost on the suite, derived |
|---|---|---:|---:|---:|
| `mine` | — | 31 198 | 1.000× | 1.079× (Hold A) |
| `pre1` | (e) three columns | 31 432 | **1.008×** (1.002–1.011) | 1.088× |
| `prb1` | (b) the pragma on 60 methods | 30 837 | **0.983×** (0.979–0.997) | 1.061× |
| `prc1` | (c) sends to `self` as receiver reads | 30 383 | **0.970×** (0.967–0.978) | 1.047× |
| `prd1` | (d) records that survive the epoch | 30 202 | **0.966×** (0.960–0.981) | 1.042× |
| `prd2` | (d) and drop lessons the workers share | 30 019 | **0.959×** (0.957–0.966) | 1.035× |

The last column is Hold A's 1.079× times the ratio: the prototypes change no flag-off path but
`prb1`'s pragmas, and those cost nothing measurable without the flag (`prb1` against `mine`, the
flag off, 3 rounds: 1.003×, 0.995–1.012×). Under the reference executor (3 rounds, the flag on,
1 752 common tests): `pre1` 0.997× (0.993–1.008×), `prb1` 0.970× (0.969–0.981×), `prc1` 0.969×
(0.963–0.970×), `prd1` 0.961× (0.956–0.962×), `prd2` 0.961× (0.959–0.976×) — one worker, so the
shared lessons add nothing there; the four that remove attempts also take 0.6 s off
`CorpusParseTest` (10 871 → about 10 270 ms), the parse nodes' constructors observed at once
(corrected in the notes of slice L1.6: `classGroup:`'s zero-overlap attempts).
Per test class under the parallel executor, `mine` → the prototype, ms:
`PackageManagerTest` 603 → 606 / 584 / 533 / 439 / 426 (`pre1` to `prd2`), `ToolSessionTest` 5 384
→ 5 450 / 5 368 / 5 247 / 5 114 / 5 087, `ClassDefinitionTest` 2 390 → 2 376 / 2 220 / 2 180 /
2 177 / 2 177, `Kernel-Tests`' other classes 1 936 → 1 940 / 1 882 / 1 756 / 1 723 / 1 710,
`ClassDefinitionReaderTest` 301 → 303 / 261 / 257 / 292 / 259. 38 runs, 8 repeated, 5 kept marked
(readings 6–15 %).

*The soak's selection under the flag* (10 seeds, test budget 100, the tests every build passes):
`prd1` **0.870×** (0.869–0.895×) and `prd2` **0.868×** (0.861–0.884×) of `mine`, `prb1` 0.984×
(0.965–0.994×), `pre1` 0.999× (0.989–1.011×). `PackageManagerTest`, whose every change moves the
epoch, falls from 4 117 to 2 441 ms with the lessons kept: the soak's flag cost (Hold A, 1.198×)
would fall to about 1.04×. 4 runs marked.

No lock is held and no process of the slice is running at its end.

## Implementation notes of slice L1.6 (WS-L, round 3)

Slice WS-L1.6 (2026-11-01), on main f0083a22 (C9.1 merged, D51 and D52 recorded), builds C9.1's
row 5 by the administrator's decision D51: the summary counts a push of `self` as a read of the
receiver. It decides one point with tests — whether the method's own `^ self` counts too — and keeps
the rule by the brief's measurement. C9.1's rows 1 to 4 are WS-L1.7's, after the tag `v0.2.0`.

**The rule as built** (`mt-bytecode::summary`; B.3 and C.1 item 2 amended). A `PushSelf` 0x05 in
the method or any of its blocks clears `NO_RECEIVER_READ` unless a `ReturnMethod` 0x40 follows it
directly. So the bit now also goes for:
- a send to `self`;
- `self` passed on as an argument;
- `self` that a block answers (`ReturnBlock`) or returns non-locally (`ReturnNonLocal`).

Such a method stays `MAY_SPECULATE`, and C.1 item 2 admits it only on an immediate, a value or other
read-only object, or a class. An ordinary receiver is refused at candidacy. That refusal is cheap,
and L1.5's first lever teaches the method's predictor record from it. Before, the attempt was
issued, and then it was dropped at its first read of the receiver, or it ran the whole body in the
guarded `Speculative` mode while its caller waited.

The summary is computed only under the flag, at the method cache's first consideration (B.1), so
the path without the flag never runs the rule. It is stored nowhere, so the image and the fixpoint
are unchanged. The change is a few lines of `summary.rs` and its tests. The slice's measurement
switch, the feature `l16-every-self` of `mt-bytecode`, is removed with the form not kept.

**The decision: the method's own `^ self` does not count.** `pushSelf` followed directly by
`returnMethod` returns the receiver and reads nothing of it. It is the explicit `^ self`, the
implicit one of every method that ends without a return, and one in a branch the compiler inlines
(`flag ifTrue: [ ^ self ]`). The unit test
`a_push_of_self_reads_the_receiver_but_its_return_does_not` says exactly what the rule leaves
out: those returns, with every other bit unchanged, and nothing else. It also lists six pushes
that clear the bit:
- a send to `self`;
- `self` passed on;
- a send to `self` in a block;
- a block answering `self`;
- a send followed by `^ self`;
- a real block's `[ ^ self ]`, which compiles to `returnNonLocal` and counts, as both forms were
  measured.

The slice built both forms behind its switch: `every`, where each push counts, and `lean`, where
the method's own `^ self` does not. It keeps `lean`, which the hold reads at least as well:
- the corpus's tests under the flag: 0.966× of main under both forms with the parallel executor,
  0.993× (lean) against 0.997× (every) with the reference executor;
- the soak's selection: 0.930× against 0.931×.

The attribution's counts of the two forms differ only in the methods whose sole push of `self` is
that return: 23 under the reference executor, 57 under the parallel one. Among them:
- `ToolSession >> listKey:values:quoted:on:`, 123 attempts, 19 of them dropped;
- `PackageManager >> enter:under:in:`, 37 attempts, every one dropped;
- `PackageManagerTest >> tearDown`.

**Fixtures and benches.** No fixture changed: `Conformance-LevelZero`'s 47 tests pass unchanged
under either form, and no corpus method was rewritten. The benches ran as they are. Bench bodies
that push `self`:
- `oneVia:`, `zeroVia:` and `pure50Via:` send to it on class receivers, which C.1 admits under
  either summary;
- `loopedVia:` (`^ self looped: n`, on an ordinary receiver) sends to it too, but it stays under
  the cost hint (one send, no loop), so it never was a candidate.

G.1's kernel bodies push none. `level0_costs` prints its table of summaries from the
`mt-bytecode` it is built with, main's in the hold. On the merged tree, that table's `loopedVia:`
row will read `NO_RECEIVER_READ` "no" and "not admitted: it reads its ordinary receiver's slots
(C.1)". The row's numbers do not change; only the word "slots" no longer fits it.

**What the attribution counts** (`level0-stats`, the suite under `--level0`; data, not a
measurement). Main → lean, with every beside:

| count | reference executor | parallel executor |
|---|---:|---:|
| attempts | 89 227 → 69 845 (every 69 871) | 143 641 → 105 764 (99 671) |
| dropped | 18 777 → 6 942 (6 857) | 46 216 → 17 069 (15 851) |
| refused for the receiver | 10 404 → 24 584 (24 665) | 25 467 → 60 557 (57 487) |
| steps dropped | 1.10 M → 0.53 M (0.54 M) | 16.6 M → 4.6 M (4.6 M) |
| steps rewound | 0.33 M → 0.20 M (0.20 M) | 0.71 M → 0.31 M (0.32 M) |

The methods whose attempts fell most send to `self` on ordinary receivers. In main's reference
run, all now refused but where a count is left:
- `TestCase >> assert:equals:`, 3 704 attempts, 379 of them dropped;
- `SequenceableCollection >> replaceFrom:to:with:startingAt:`, 656 attempts, 595 dropped;
- `BytecodeVerifier >> checkOperands:enclosing:pc:decoded:deps:isBlock:`, 634 attempts;
- `Parser >> pragmas` and `Parser >> temporaries`, 489 and 335 attempts, every one dropped;
- `CodeGenerator >> checkSelector:kind:at:`, 400 attempts;
- `SequenceableCollection`'s `collect:`, `hash`, `,`, `sorted:` and `select:`, 330 to 590 attempts
  fewer each.

Every outcome of the suite is main's under both executors.

**Why the reference executor moved under 1 % while its dropped steps halved.** The dropped and
rewound steps are a small share of the work. Main's reference run drops and rewinds 1.44 M steps;
its attempts run 76 M steps in all. `testGroupsPartitionEveryClass` runs about 35 M steps in
0.82 s, 23 ns a step, so the suite's 29.4 s hold at most about 1.3 billion steps. At that rate the
0.7 M steps the rule stops dropping and rewinding are worth about 17 ms.

Under the reference executor nothing runs beside the caller, so an attempt can only cost, and
what it costs is every step it runs in the guarded mode, accepted or dropped. The rule refuses the
methods that ran more than 19 M such steps in main's run. Most were accepted with zero overlap:
- `ClassDefinitionTest >> corpusClassesOfGroup:`, 10.8 M steps;
- `ClassDefinitionTest >> assert:is:deciding:`, 1.7 M;
- `CodeGeneratorTest >> goldenCasesUnder:side:` and `ToolSession >> classNamed:identityHash:`,
  0.6 M each.

Others ran long before their drop: `ClassDefinitionTest >> assertOwnHeadersOfGroup:` (2.3 M),
`TestCase >> should:raise:` (0.4 M). That is where the time moved: `ClassDefinitionTest` −256 ms,
`PackageManagerTest` −44 ms.

Part of it comes back. The refusals change the predictor's records, and other attempts get
through:
- `Behavior >> allSubclasses`, which `Smalltalk allClasses` walks: 3 376 attempts against 2 594,
  2.6 M steps more;
- `WebSocketFrame >> encode`: its 20 attempts now run 30.8 M steps, a byte loop, against 0.13 M.

The test classes that lost most are `CorpusParseTest` (+130 ms) and `Web-Server` (+27 ms). Net, the
reference row reads 0.993×. With 15 workers the drops are dearer — 16.6 M dropped steps in main's
run, 4.6 M under the rule — and the parallel row reads 0.966×.

**The hold** (the integrator's window, 03:13:50–04:11:33, 57.7 minutes, the lock held
throughout). Other slices' jobs, started before the lock, kept the machine busy at first; the
runner's quiet wait absorbed them, and the first quiet reading came at 03:24:28. The builds, each
a `git archive` at a path of the same length:
- `main`, f0083a22;
- `lean`, the slice's 7f8c48c0 with the switch off;
- `every`, the same tree with the switch on.

The method is C9.1's:
- `suite_hold.py` sums the per-test durations of the tests every build passes, rounds rotated;
- `level0_costs`, `family_costs` and the long-loop doit time their rows;
- every run is bracketed by CPU readings.

The `attempt` row did not fit the window and was left out; the brief's rule does not name it.

The corpus rows count the 1 773 tests every build passes, under the flag: five rounds with the
parallel executor, three with the reference one. The soak's selection runs 10 seeds with a test
budget of 100, five rounds. The kernels, thrash and the long loop run on 15 workers; G.1's
kernels on class receivers.

| row | main | lean (kept) | every |
|---|---:|---:|---:|
| corpus, parallel | 1.000× | **0.966×** (0.956–0.973) | 0.966× (0.963–0.970) |
| corpus, reference | 1.000× | **0.993×** (0.985–0.996) | 0.997× (0.989–0.998) |
| the soak's selection | 1.000× | **0.930×** (0.922–0.931) | 0.931× (0.919–0.943) |
| kernel, 10 µs, 4-way and 8-way | 1.52×, 1.99× | 1.50×, 1.97× | — |
| kernel, 100 µs, 4-way and 8-way | 3.09×, 5.17× | 3.14×, 5.10× | — |
| thrash, three rows | 0.98, 0.99, 0.98× | 0.98, 0.99, 0.97× | — |
| the long loop | 2.23× (2.13–2.35) | 2.71× (2.27–2.73) | — |
| the flag-off checks, cold | — | 10.03×, 9.13×, 5.67× | — |
| the flag-off checks, warm | — | 10.97×, 9.04×, 5.73× | — |

| idle row (reference executor) | main, on − off | lean, on − off | lean's flag-off run / main's |
|---|---:|---:|---:|
| `plain` | −0.23 % | −1.58 % | +0.1 % |
| `rejected` | 0.83 % | −0.92 % | +0.4 % |
| `pure` | 0.87 % | −1.21 % | +0.2 % |
| `suppressed` | 0.66 % | 0.62 % | +0.7 % |
| `full` | 0.31 % | −0.53 % | +0.7 % |

About the rows:
- *The corpus*, by test class, parallel, main → lean, ms: `ClassDefinitionTest` 2 088 → 1 873,
  `Kernel-Tests`' other classes 1 969 → 1 757, `ToolSessionTest` 5 474 → 5 305,
  `PackageManagerTest` 608 → 541. In the soak's selection, `Conformance-LevelZero` 3 704 → 3 211.
- *The kernels*: lean's paired ranges overlap main's in every row (4-way 10 µs 1.48–1.55 against
  1.48–1.54; 8-way 1.94–1.99 against 1.98–2.00; 100 µs 3.02–3.19 against 3.07–3.22 and 5.09–5.19
  against 5.11–5.25). The bench read 5.3 % before the section and marked it; of its 80 runs, 14
  were repeated and 10 kept marked.
- *Idle*: lean's flag-off runs read within +0.1 to +0.7 % of main's (3 104 against 3 100 ms in
  `plain`, 3 581 against 3 556 in `full`). The two binaries differ only in `summary.rs`, which
  the path without the flag never calls.
- *Thrash*: suppression as main's: 19 989 of 20 000 sends never considered with the short prefix,
  1 989 of 2 000 with the long one.
- *The long loop*: the doit's sends go to SmallIntegers, admitted under either form; the
  difference is the row's spread. Three runs of the first pairs read 7.5 to 10.8 % and are kept
  marked; 800 attempts, all accepted, in both.
- *The flag-off checks*: `family_costs --only scaling --warm` on lean's binary, then
  `tools/baseline_check.py --bench-output`. The three checks pass (at least 8×, 7× and 5×). The tool
  exits 1 for one reason only: its recorded section's commit, 9e0b819, is not this tree (186 files
  changed since), so it answers "re-measure". It also names the bench's scaling section as marked
  (8.3 % before it).

**Kept**, by the brief's rule, as the integrator accepted on 2026-11-01:
- the corpus's tests under the flag run faster: 0.966× (parallel), 0.993× (reference);
- the soak's selection is no slower: 0.930×;
- no G.5 row loses: the 100 µs kernels 3.14× and 5.10× (G.5 asks 2× and 3×); the idle rows within
  2 %, the largest 0.62 %; thrash 0.97–0.99× with its suppression visible; the flag-off checks
  pass;
- L1.5's gains hold: the 10 µs kernels 1.50× and 1.97× (L1.5: 1.46–1.51× and 1.94×), the long loop
  2.71× (L1.5: 2.34×);
- the path without the flag is unchanged: the rule runs only under the flag, the idle rows'
  flag-off runs read as main's, and the checks pass.

**The reference gap to C9.1's Hold B** (the integrator's question). C9.1's Hold B read `prc1`,
row 5's prototype in the every form, at 0.969× under the reference executor; this hold reads every
at 0.997× and lean at 0.993×. In parallel the two holds agree: 0.970× and 0.966×. The cause is the
base:
- *not the method*: both holds sum the per-test durations of the common tests over rotated rounds,
  and the wall times give the same ratios (`prc1` 0.968×, every 0.995×);
- *not noise*: each round reads alike within each hold, and the test classes the rule leaves alone
  agree between the holds within 1 % (`Kernel-Compiler-Tests` 2 804 against 2 814 ms,
  `Web-Server` 2 392 against 2 402, `Kernel-Tests` 1 662 against 1 661).

C9.1 measured its tree at 5f167c81, which differs from f0083a22 only in two test classes that run
after `CorpusParseTest` (5501db81 sampled their walks); the runtime is the same.

On 5f167c81's image, `CorpusParseTest >> classGroup:` is a Level 0 candidate. It is attempted 16
times, each attempt accepted with zero overlap after about 2.1 M steps in the guarded mode, 33.2 M
in all. `CorpusParseTest` runs 0.6 s longer there: `testGroupsPartitionEveryClass` takes 1 156 ms
against 822, and the parse-group tests after it, which call `classGroup:` once each, take up to
about 50 ms more each. `prc1` refuses the method, which sends `self class`. `prb1`, `prd1` and
`prd2`, whose changes do not name it, ran the test as fast (their counts were not taken).

On f0083a22's image the method is never a candidate. When the test runs, the predictor's two-way
set for its class and selector is full of other methods' records with a history, so it gets no
record. H.2 does not try a method the predictor cannot follow. `classGroup:`'s own identity hashes
are the same in both images; what differs is which records hold its set by then, and that follows
the identity hashes the image hands out.

One binary shows it. Main's `level0-stats` build, run on an image built from 5f167c81's corpus,
counts 32 candidacies of `classGroup:`, 16 attempts and 33.2 M steps. On main's image it counts
none.

So about 2 of `prc1`'s 3.1 points were one method's attempts, which main's base no longer makes.
C9.1's notes put those 0.6 s on the parse nodes' constructors. Outside `CorpusParseTest` the holds
agree: the every form takes 1.4 % off the suite there in C9.1's hold and 1.2 % in this one
(`ClassDefinitionTest` −293 and −257 ms, `PackageManagerTest` −44 and −48 ms). Under the parallel
executor, whose workers keep predictors of their own, every build of both holds ran the test in
0.81 to 0.90 s, apart from two single runs (0.97 and 1.17 s).

**Verification.** Every heavy job was started through a guard that waits while the measuring lock
exists. Before the hold, on 7f8c48c0 (the lean rule with the switch):
- the suite under both executors with and without the flag, and the fault-injection build's: the
  counts below;
- `Conformance-LevelZero` over reference seeds 1 to 300 and parallel seeds 1 to 100, and under GC
  stress 7 with each executor;
- `level0_model` at its full bound, and `level0_rows`;
- `mt-interp`'s Level 0 tests under both forms;
- the fixpoint, `scripts/check.sh` and the stage-7 gate over 100 seeds: all green.

After the hold, on the final form, 10adaeed (the switch removed; the documents' later edits change
no code):
- **the suite**, 1817 tests: 1726 passed and 91 skipped under each executor without the flag; 1773
  passed and 44 skipped with it. These are main's counts; the slice adds no SUnit test;
- **the fault-injection build**: 1770 passed and 47 skipped without the flag; all 1817 with it;
- **`mt-interp`'s Level 0 tests**: 15 of 15. **The summary's unit tests**: 8 of 8, the new one
  among them;
- **`Conformance-LevelZero`** under `--level0`: 47 of 47 over reference seeds 1 to 300 and
  parallel seeds 1 to 100. Under `MANYTALK_GC_STRESS=7` in the debug build, 47 of 47 with the
  reference executor and 47 of 47 with the parallel one;
- **`level0_model`** at its full bound, and **`level0_rows`**: 3 and 6 tests passed;
- **the fixpoint** (`manytalk verify corpus <image> --fixpoint`): 6964 methods, 7861 blocks, 0
  differences;
- **`scripts/check.sh`**: green (ended 05:17). The workspace's tests: 1 191 passed, 5 ignored.
  Clippy with and without `barrier-stats` and `level0-stats`. The conformance matrix: 311
  requirements. `tools/docs_check.py`: 123 links in 81 files. The tools' tests: 307;
- **the stage-7 gate over 100 seeds**, a rehearsal (`scripts/stage7-gate.sh --seeds 100`,
  05:17–05:41): every step passed. Stage 7's 292 rows pass, every test of stages 1 to 7 over 100
  seeds. It was a dry run, as below 1000 seeds, so nothing was recorded;
- **the image**: 580 classes and 6964 methods, as main's.

No lock is held and no process of the slice is running at its end.

## Implementation notes of slice K10 (round 3's fix before P2.3)

Slice WS-K10 (2026-11-01), on main a4bc489b (round 3's merges: L1.6, N1.1, N1.2 and N1.3), builds
the row WS-C9.1's notes left for WS-B, "A row for WS-B (B8)": the boot planner refused a third
direct subclass of `Object`, but not a second class without a superclass.

**The defect, reproduced on main.** A scratch copy of the corpus with one more class, `SecondRoot`
(`#superclass : nil`, in `Examples-ProgrammingModel`): main's binary builds it with 0 errors and
lints it clean, and the image answers `#(nil false false 2)` to `{ SecondRoot superclass.
Smalltalk allClasses includes: SecondRoot. Object withAllSubclasses includes: SecondRoot. Object
subclasses size }`. The class exists, and no walk from `Object` sees it.

**The rule** (`mt-boot`'s `plan.rs`, `Planner::resolve`; Foundation §1, ADR-021 F.7 as amended).
In a corpus that defines `Object`, a class without a superclass that is not `Object` is a
`BootErrorKind::Branch` error, with the third subclass's remedy:

```text
`SecondRoot` has no superclass (`#superclass : nil`), a second root beside `Object`; §1 has
`Object` as the one root, every other class under `ValueObject` or `IdentityObject` (ADR-021 F.7:
declare `#superclass : #IdentityObject`, or `#superclass : #ValueObject` with `#kind : #value` or
`#kind : #abstract`)
```

(one line in the output). As for the third subclass, the class stays planned — at depth 0, its
subclasses and its methods with it — so its other problems are still reported, and the plan is
not ok. On the scratch corpus the slice's `manytalk build` writes no image ("1 error; no image
written") and `manytalk lint` exits 1 ("the corpus does not compile (1 errors); nothing
checked"), both printing the message; `cargo test -p mt-boot --test corpus` fails the same way.
`BootErrorKind::Branch`'s doc comment states the rule — every class but `Object` is under one of
the two roots — and `resolve`'s names both cases.

The unit test `a_second_class_without_a_superclass_is_refused`, beside
`a_third_direct_subclass_of_object_is_refused`, asserts:
- the message, the path and the kind;
- the root's compile error still reported;
- the root planned at depth 0 and its subclass at depth 1, with their layouts and methods;
- `IdentityObject` declared `#superclass : nil` refused too: only `Object` goes without one;
- a corpus without `Object` planning its classes without a superclass with no error.

With the rule switched off the test fails (a negative control, not committed).

**Departure: the rule's scope.** The brief says "refuses a class without a superclass unless it is
`Object`"; the rule adds "in a corpus that defines `Object`". Such a corpus alone has roots to be
under. WS-B7.1's test asserts that a corpus without `Object` has no Branch error (its `Root` and
`Leaf`), and the small corpora of other tests have no `Object` and declare their roots
`#superclass : nil`:
- `plan.rs`'s `methods_compile_under_their_package_policy` (`Counter`) and
  `var_declarations_follow_the_markers_and_the_package_policy` (`Fixture`);
- `crates/manytalk/tests/convert.rs`'s boundary fixture, whose `IdentityObject` declares
  `#superclass : nil` for `manytalk lint` and `manytalk build`.

Every corpus that builds a working image defines `Object`, so the scope closes the hole wherever
it mattered and changes none of those tests.

**The run-time paths** (the brief's item 2). None can make a class without a superclass: each
refuses one before effect. That was probed on main's image, and the new test
`no_run_time_definition_makes_a_class_without_a_superclass` (`crates/manytalk/tests/run.rs`; one
image and two doits, 2.7 s in a debug build) guards it from now on:
- *`Behavior primDefine:`* (`classDefine`, slice WS-A11.1; `parse_definition` in
  `mt-interp/src/primitives/system.rs`). `#superclass -> nil` is refused by `superclass_of`
  ("superclass: not a class or the name of one"), a definition without the key by "superclass: a
  class definition names its superclass", both `InvalidDeclaration`, nothing defined.
  `Class >> primUpdate:` takes no `#superclass` key ("unknown key #superclass in a class update").
- *`PackageManager`* (slice WS-C8.2). A `ClassSave` of a new class whose header declares
  `#superclass : nil` answers `#notFound` ("no class named nil to define #K10Root under";
  `boundClassNamed:` answers `nil`) before any compilation or `primDefine:`. A new version and a
  `ClassUpdate` with such a header are refused by the classifier, property `#superclass` ("no class
  named nil to be the superclass", `classifySuperclass:refused:changing:reasons:`). The test
  defines a class first and tries both on it: its superclass stays `IdentityObject`, and `Object
  subclasses` keeps its two.
- *The in-image class definition.* `Kernel-Compiler` holds no two-root refusal of its own:
  WS-B7.1's refusal is the planner's, the run-time ones are A11.1's (`classDefine`) and C8.2's
  (the classifier). `ClassDefinitionReader` reads `#superclass : nil` — `Object`'s header declares
  it, and `CorpusParseTest` reads every header — and defines nothing: what it reads is defined
  through `PackageManager`.

`Class new` answers an instance of `Class` that is no class: it has no class-table entry, its
`basicNew` and `primBind` fail, and `Smalltalk allClasses` does not list it. A corpus test, a
third leg of `ObjectBranchesTest`, would change the image, which this slice keeps; the guard lives
in Rust.

**Verification** (release binaries; every heavy job through a guard that looks for the measuring
lock, which never existed during the slice):
- **the image**: main's binary and the slice's build images with the same SHA-256,
  `2b22bdfad7517ad41fbfd821f9be0c73bb066bc8e181835df1f48bda80bccfa8`, 580 classes and 6964 methods;
- **the fixpoint** (`manytalk verify corpus <image> --fixpoint`): 6964 methods, 7861 blocks, 0
  differences (68.6 s, the reference executor);
- **the suite**, 1817 tests: 1726 passed and 91 skipped under each executor without the flag, 1773
  and 44 with `--level0`; the fault-injection build 1770 and 47 under each executor, all 1817
  with `--level0`. These are main's counts: the slice adds no SUnit test;
- **`mt-boot`'s planner tests**: 18 of 18, the new one among them;
- **`scripts/check.sh`**: green (06:54–07:14). The workspace's tests: 1 198 passed, 5 ignored,
  the slice's two among them. Clippy with and without `barrier-stats` and `level0-stats`, and for
  both Windows targets. The conformance matrix: 311 requirements. `tools/docs_check.py`: 121 links
  in 81 files. The tools' tests: 358.

**Rows for the documents** (the integrator's):
- `docs/maintain/development.md`, the crate table's `mt-boot` row: "its refusal of a third root of
  `Object`" becomes "its refusal of a class outside `Object`'s two roots — a third direct
  subclass, or since slice WS-K10 a second class without a superclass".
- `docs/maintain/development.md`, the conventions' bullet on the two roots: after "the boot planner refuses
  a third root from WS-B7.1 on", add "and a second class without a superclass from WS-K10 on".
- `docs/understand/architecture.md`, "The boot planner refuses a third direct subclass of `Object`
  (`BootErrorKind::Branch`, F.7).": add "and, since slice WS-K10, a second class without a
  superclass".
- `corpus/README.md`, the two roots' bullet: the development guide's addition.
- For the next slice that changes the image: `ObjectBranchesTest`'s class comment, "the boot
  planner refuses a third root from WS-B7.1 on", gains the second root.

No lock is held and no process of the slice is running at its end.

## Implementation notes of slice P2.3 (WS-P2, round 3)

Slice WS-P2.3 (G.6, L.6; L.9's row P2.3), on main 59d89fe3 — every slice of M8's three rounds,
WS-K10 the last — with two text-only commits of its own, the last slice before round 3's release
gate: the §34.4 baseline re-established on 0.2.0's release candidate with the flag off, restricted
Level 0's numbers beside it with the flag on, and the re-check on the release tree. It changes no
runtime code and no corpus; its measured binaries are 09ca93fc's, the release tree's re-check
d2be1fdf's. What landed:

- **`crates/mt-conformance/benches/RESULTS.md`**, three sections: - "ManyTalk 0.2: the §34.4
  baseline (release candidate 09ca93fc)": every category of ADR-021 E.1 as P1.3 and pass 1 measured
  them, pass 1's and P1.3's numbers beside each, M8.0 beside the candidate in the same runs where a
  row compares, and what moved since with the slice that explains it; - "ManyTalk 0.2: restricted
  Level 0 behind `--level0` (pass 3, the release candidate 09ca93fc)": G.1's seven rows, the flag on
  against the flag off in one binary, every run bracketed — the release's flag-on numbers (G.3); -
  "ManyTalk 0.2: the §34.4 baseline, re-checked on the release tree (d2be1fdf)": the three checks
  cold and warm, C.1's `Plain` loop at three sizes, `tools/baseline_check.py` with and without
  `--with-benches`, the rows of `level0_costs` whose printed text changed, the corpus's tests under
  the reference executor and the soak's selection on its common tests, and G.3's µs per attempt and
  per round trip beside a scratch `nosupzo`, on the final tree; every other row carried over with
  the reason; the section the release gate's step 5 reads.
- **`crates/mt-conformance/benches/level0_costs.rs`**, text only: - 09ca93fc, the brief's rows,
  measured on: the `full` idle row described as it measures since WS-L1.5's lever 2, and a send to
  `self` a read of the receiver since WS-L1.6 (C.1); - bd900061, the printed texts round 3 left
  stale, measured on the release tree in its re-check (the integrator's ruling): the `full` row's
  label and module documentation (its table no longer fills), `handoff`'s floor (5 µs of an
  attempt's own run, not 30 µs), `thrash`'s back-off (a cap of 2 after a drop, three drops before
  the suppression lasts, not eleven), `kernels`' 10 µs bodies (they speculate since lever 4).

**The method as run.** Holds of the measuring lock in the integrator's windows, each held by the
scratch `hold.py` (the lock taken with `O_EXCL`; a quiet reading — total CPU, user + sys of the
second sample of `top -l 2 -n 0 -s 2`, below 5 % — within 25 minutes, every command from a quiet
reading of its own, at most 60 minutes a hold — R2 at most 30 —, the lock released on every exit; a
command whose section was marked repeated within the hold). Twice the machine was not quiet when a
window opened, and this slice stopped its own hold rather than measure beside the load: L3 beside
another slice's `scripts/check.sh`, R1 beside `mediaanalysisd` at three cores, the second time after
a background wait without the lock for two quiet readings in a row. Every binary is a release build
of a `git archive` of its commit in a target directory of its own, at paths of the same length, over
the image it built: the candidate (09ca93fc; `manytalk` `cea117fe…`, its image `2b22bdfa…`), its
fault-injection and measuring builds, and pass 1's M8.0 (9e0b819) and e4b4bfb beside it; the release
tree d2be1fdf in the re-check. `level0_costs` brackets every run itself (P2.2's `Bracketer`); the
old benches' checks ran through P2.2's doits, every run bracketed; the corpus's tests through
WS-C9.1's scratch `suite_hold.py` (the flag off and on alternating run by run, every run bracketed,
the per-test durations summed over the tests both settings pass).

**The holds** (each one's commands, runs, repeats and readings in `RESULTS.md`'s holds tables):

| hold | the lock | what it measured |
|---|---|---|
| F1 | 2026-11-01 08:55:42–09:46:34 | the checks cold and warm and at three environment sizes, the candidate and M8.0 alternating; C.1's `Plain` loop at three sizes; `tx_costs`, `tm_costs` on both trees, `commit_clock`; the families' conflict, recovery, establishment, layers, members, reads and parks; a member beside M8.0 |
| F2 | 09:47:09–10:35:04 | `scaling --warm` again (quiet); `sched_costs`' programs, the strings and the subdivisions beside M8.0; `gc_costs`; the horizon; the soak's wall time; E.4 (a)'s counts |
| L1 | 10:35:44–10:59:14 | the decisive kernel rows over three sizes; `thrash`; `attempt`, `handoff`; `collect` |
| L2 | 11:00:15–11:44:57 | the five `idle` rows over three sizes; every 100 µs kernel row at 0 bytes |
| L3 | 11:50:54–12:02:54, stopped with nothing run (another slice's `scripts/check.sh`, begun in the gap after L2, kept the machine above 5 %); 12:05:17–12:57:45 | the corpus's tests both settings pass, under each executor (`suite_hold.py`); `level0_costs`' `corpus` |
| R1, stopped | 14:46:01–15:08:59 | the checks and `scaling --warm` under `mediaanalysisd`'s three cores, every run of `scaling` marked: stopped by this slice, quoted as data |
| R1 | 15:11:46–15:53:38 | the release tree: the three checks cold and warm against the candidate, `scaling --warm`, C.1's `Plain` loop at 0 bytes; `level0_costs`' decisive kernels at 0 bytes, `thrash`, `attempt`, `handoff` and the five `idle` rows over three sizes (bd900061's bench) |
| R2 | 15:55:28–16:14:31 | `tools/baseline_check.py --with-benches`; the soak's selection on the tests both settings pass; the reference executor's rounds; `attempt` and `handoff` beside `nosupzo`; the `Plain` loop at 1 280 and 2 560 bytes |

**The numbers at a glance** (15 workers unless named):

- *The flag-off checks* (D46; D38's row at least 5× cold): **10.28×, 8.80× and 5.60×** on the
  candidate (warm 10.62×, 8.76×, 5.69×), M8.0 beside it 9.79×, 8.27×, 5.59×, every check holding at
  three environment sizes; on the release tree d2be1fdf **10.13×, 9.18× and 5.83×** cold (warm
  10.82×, 9.33×, 5.88×), the candidate beside it 9.95×, 8.82× and 5.59×, `tools/baseline_check.py
  --with-benches` green, its rerun 10.32×, 9.41× and 5.78×. The release tree's inline loops run 5 %
  slower than the candidate's and its `Plain` loop 1.7 to 3.1 % at three sizes (8.9 to 9.3 % below
  e4b4bfb against 10.9 to 11.6 %) on the same runtime code — the binary's and the image's layout,
  the version's strings and two messages moving them, not located further —: G.4's explanation for
  the integrator to accept.
- *The flag-off categories* (`RESULTS.md`, "What moved since M8.0's base and 0.1.0"): a future under
  a literal plan 2.50 µs, one snapshot entry 2.75 µs (WS-B8.1); a park 1.0 to 1.5 µs a member at
  2 000 and 10 000 members (WS-A12.2); the tag budget's horizon a bound on the tags held at once,
  1.3 hours of allocating callbacks without a collection (WS-A12.3); the base pause 3.6 to 3.7 ms,
  the image grown to 580 classes and 6 964 methods, the pause per MB live unchanged at 0.32 to
  0.35 ms; an attempt's begin and read-only commit 0.8 ns dearer at the TM's level, not located;
  everything else within its noise of pass 1's and of M8.0's in the same runs.
- *The kernels*: 100 µs bodies, the 4-way **3.10–3.16×** and the 8-way **4.96–5.15×**, both
  receivers, three environment sizes, two holds; 10 µs bodies the 4-way **1.51–1.52×** and the
  8-way **1.98×** (WS-L1.5's lever 4); nothing overlaps under the reference executor or on one
  worker (0.92–1.01×, layouts).
- *The idle cost*: the five rows' medians of three sizes −1.30 to +0.38 % (the `full` row +0.03 %,
  no longer a full table since lever 2); every row within ±1.6 % at every size but one flag-off
  layout (the verbatim loop at 1 280 bytes, −3.39 %).
- *Fallback progress* (`thrash`): **0.98–1.00×**, three drops before the suppression lasts (lever
  3).
- *Speculative bookkeeping* (`attempt`, `handoff`): with the stream defaults a suppressed method's
  cost, 10 to 25 ns a send; with the zero-overlap lesson off (the release tree's `nosupzo`) **an
  attempt 0.89 µs on one worker and 1.36 µs on 15, a round trip 2.48 µs** (P2.2's on c28a66e 0.86,
  1.37 and 2.35).
- *`collect:`*: 0.99× and 1.00× (D.5).
- *The corpus*: on the 1 726 tests both settings pass the flag costs **4.7 %** (1.047×, 1.039–1.049,
  the parallel executor; under the reference executor 1.026× on the release tree, the candidate's
  1.043× marked) — the documents had derived about 4 %, P2.2 measured 10 to 12 % —; the fixpoint
  0.99×; the soak's selection 1.25× its wall time with its 47 flag-only tests on each seed, 1.093×
  on its common tests; the composed soak pass drops and rewinds 57 % less than P2.2's (5 658 drops,
  5 162 rewinds).

**The honest expectation G.3 asks the README and the CHANGELOG to state** (round 3's numbers, the
release candidate and its re-check): restricted Level 0 wins on several independent pure sends
inside one method — on 15 workers four sends of 100 µs bodies run 3.1× and eight 5.1× faster, four
of 10 µs bodies 1.5× and eight 2.0×, eight of 1 000 µs 6.4× (P2.2's) —, a send whose own run is
under 5 µs stays inline, and an attempt costs 0.89 µs on one worker and 1.36 µs on 15, a round trip
of a 0 µs send 2.48 µs; loops, collections and transaction-heavy code gain nothing (`collect:`
0.99–1.00×; nothing speculates inside `Transaction atomic:`); with nothing taken the flag costs
nothing measurable (the idle loop's rows −1.30 to +0.38 % of C.1's `Plain` loop; −2.33 to −0.94 % on
the release tree), and a workload whose every attempt a guard drops runs at 0.98–1.00× its flag-off
time, its method suppressed after three drops; and code the summary takes for pure but that reads
mutable state pays: the corpus's own tests run 4.7 % longer under the flag and the soak's selection
9.3 % on the tests both settings pass, from attempts dropped and their sends run again in
compiler-like code.

**What the release's documents should say** (rows sent to the integrator for WS-H2's files): the
README's paragraph after the milestone table and its M8 row (3.1× and 5.1×, 1.5× and 2.0×, the
corpus's 4.7 %, where they now carry P2.2's 3.15–3.45× and 5.10–5.53× and 10–12 %);
getting-started's section 11 (the same numbers, the 8-way kernel of 10 µs bodies about 2.0× where it
says 1.9×, the corpus's 4.7 % measured where it says about 4 % derived) and section 12 (unchanged:
the horizon's 1.3 hours and the predictor's defaults are this pass's); the architecture's section 7
(the same numbers, and its predictor sentence, which still gives the floor of 15 µs and an accepted
slot kept until its frame returns, as WS-L1.5 left them). Each row with its text now and the text
proposed is in the slice's report.

**What P2.2 left** (its notes, "For P2.3 and WS-H2.2"):
1. *The decisive kernels' layout groups.* Read from the paired runs over three sizes: on the
   candidate every flag-off run of the 100 µs rows falls in one band (968–993 ms, 60 runs), the two
   receivers agreeing within 1.6 % at every size; P2.2's class rows had run their flag-off loop in
   a group 8 % slower (1 046–1 057 against 965–967 ms), while the flag-on loops agreed, so its
   3.45× and 5.53× were that layout's — the release states 3.1× and 5.1×.
2. *The 4-way kernel's slower group.* It did not recur: 29 of 30 flag-on runs on 15 workers in
   Hold L1 within 307–320 ms, two slow outliers in 40 (533 and 405 ms), on 15 workers only, where
   the workers outnumber the performance cores, none on 8. That fits P2.2's reading, a helper on
   an efficiency core, but does not prove it: no CPU number was recorded (WS-A11.6's
   instrumentation was a scratch build).
3. *The member's 0.05 µs.* It does not survive on the candidate: 0.82 to 0.88 µs on one worker
   against M8.0's 0.87 to 0.91 beside it (window 0 and 16). Recorded; no profile, which a
   difference that small a member would not show cheaply.

**Departures**, each decided conservatively:
1. *A second text-only commit* (bd900061): the printed texts the brief's rows did not name but
   round 3 had made stale; measured on the release tree in the re-check (the integrator's ruling).
2. *The corpus row measured as WS-C9.1 and WS-L1.6 measured it* (`suite_hold.py`, the common tests'
   summed durations), beside `level0_costs`' own `corpus` section, whose commands' wall times
   compare different work (under the flag 47 more tests run).
3. *A scratch build of the release tree with the zero-overlap lesson off* (`nosupzo`, never
   committed; the integrator's approval): with the stream defaults a send observed at once is
   suppressed, so `attempt` and `handoff` give a suppressed method's cost, and G.3's µs per attempt
   and per round trip need every send attempted, as P2.2 measured them.
4. *Hold L3's first attempt stopped* (11:50:54–12:02:54, no command run): another slice's
   `scripts/check.sh`, begun at 11:44:58 in the gap after Hold L2, kept the machine above 5 %; the
   hold ran again from 12:05:17, when it had ended, in the same window. Hold R1's first attempt
   (14:46:01–15:08:59) stopped likewise, `mediaanalysisd` at three cores from 14:58 on: its checks
   and two marked `scaling` runs are quoted as data, the hold ran again from 15:11:46.
6. *Rows added to the re-check*: C.1's `Plain` loop at 0 bytes (the integrator's addition, the
   release tree's G.5 loop having moved) and, by G.2's rule for a row that moves on identical code,
   at 1 280 and 2 560 bytes; the soak's selection on its common tests and the reference executor's
   rounds again (the integrator's approval).
5. *The horizon's composition loses `ActorDiagnosticsTest`*: its
   `testKnownAndUnknownEdgesAreDistinguished` fails when run again in one image, on M8.0 too, and
   the candidate's `manytalk run` ends at that unhandled `TestFailure` where M8.0's answered; the
   soak and the suites pass it. Recorded, unfixed: a row for after 0.2.0 (the integrator's ruling).

**For the integrator and the slices after 0.2.0.** (1) `ActorDiagnosticsTest` above. (2) The
release's flag-on numbers are this section's: 3.1× and 5.1×, not P2.2's upper ends. (3)
`tools/baseline_check.py` reads the release tree's re-check, the last §34.4 section; any change to
`*.rs`, `Cargo.*`, `corpus/` or `web/` after d2be1fdf answers "re-measure", as its contract
means it to. (4) The release tree's `Plain` loop reads 1.7 to 3.1 % slower than the candidate's at
three sizes on the same runtime code (8.9 to 9.3 % below e4b4bfb against 10.9 to 11.6 %), its
checks' inline loops 5 %: the binary's and the image's layout, not located further — G.4 asks such a
row explained before the gate, and this is the explanation for the integrator to accept; a crossed
image, as pass 1 ran one, would tell the binary from the image.

**Re-checked after slice WS-K11** (main 8336b21f, a transfer endpoint's producer settling through
`Ledger::settle_endpoint`): the checks 10.07×, 9.20× and 5.73× cold, 10.83×, 8.88× and 5.62× warm —
the inline loops 3 to 5 % faster by the binary's layout, the operations, a transfer's claim and the
pending endpoints' roots unchanged; `RESULTS.md`, "ManyTalk 0.2: the §34.4 baseline, re-checked
after slice WS-K11 (8336b21f)".

**Verification.** `scripts/check.sh` green on the branch at its documents (2026-11-01 16:16–16:38):
the format, the build, the workspace's tests (1 200 passed, 5 ignored), clippy with and without
`barrier-stats` and `level0-stats` and for both Windows targets, rustdoc, the corpus lint (6 964
methods), `Conformance-LevelZero` under the flag 47 of 47 under each executor, the conformance
matrix (311 requirements), `tools/docs_check.py` (121 links in 81 files), the embedded assets and
the tools' 358 tests. The counts are main's, which this slice does not change: 1 817 tests, 1 726
passing and 91 skipped under each executor without the flag, 1 773 and 44 with it, in every run of
the holds' suites; 580 classes, 6 964 methods, runtime layout 10, version 0.2.0.
`tools/baseline_check.py` is green on the release tree's section with and without `--with-benches`
(Hold R2), and was green on the candidate's section at 09ca93fc (a temporary branch carrying the
section, removed). Every table's rows come from bracketed runs, every hold's readings are in
`RESULTS.md`, and no lock is held and no process of the slice runs at its end.

## Verification at M8's close (integrator, 2026-11-02)

Main 32857e12, pushed, on the release machine (Mac16,6: 12 performance and 4 efficiency cores, the
machine of ADR-021 E.6, whose checks bind by D39) and on the administrator's x86_64 Windows machine
(ADR-024, D52). It holds the merges of:
- this record (f5e4d390), its questions decided (D40, 48131c41) and slice M8.0 (9e0b819d);
- round 1: WS-H2.1, WS-D8.1, WS-E9.0 (the administrator's decision D42), WS-B8.1, WS-L1.1, WS-A12.2,
  WS-A12.1 and WS-P2.1, with D41 to D45 and ADR-023 merged Proposed (b6ca9734);
- round 2: WS-B8.2, WS-W1.1, WS-E9.1, WS-L1.2, WS-A12.3, WS-E9.2, WS-D8.2, WS-L1.3, WS-W2.1,
  WS-W2.2, WS-P2.2, WS-L1.4, WS-W2.3 and WS-H2.2, with D46 and D47 (cfc388f9);
- round 3: D48 to D50, ADR-024 merged Proposed (1a28e49c), WS-L1.5, WS-C9.1, D51 and D52,
  WS-L1.6, WS-N1.1 to WS-N1.3, WS-K10, WS-N2.1, WS-H2.3's version 0.2.0 (47e06a6b), WS-P2.3
  (70a0181d), WS-H2.3's CHANGELOG section of 0.2.0 — the release candidate, 4fe50c8b —, the gate's
  record of the two stage-7 rows (36c8d8e2), WS-K11 (8336b21f), WS-P2.3's re-check after it
  (b34b22df) and the release documents' numbers (32857e12, the release tree).

M8's exit is met:
- **The release gate on the release machine.** `scripts/release-gate.sh --seeds 1000
  --with-benches` (`MT_MEASURING_LOCK` the session's lock) passed every step on 32857e12 in 3 h
  22 min: step 0 the binaries and a fresh image; step 1 the stage-6 gate in 5 324 s — the soak's
  993 tests, 902 passing and 91 skipped, over parallel seeds 1..1000 on 15 workers in 3 541 s, the
  fault-injection soak's 234 tests in 260 s, the Rust rows, the exit tests, the model check, the
  interleavings and the plans: stage gate 5 with all 240 rows, stage gate 6 with all 290, every test
  over 1000 seeds —; step 1b the stage-7 gate in 4 725 s — the differential check of 3 259 test
  outcomes, 65 pass traces and 400 workload runs, none disagreeing with the reference executor
  without the flag, the soak under `--level0` (993 tests, 949 passing and 44 skipped, in 4 196 s),
  its fault-injection soak (234 tests in 262 s), the collector's stress and one worker under the
  flag, and stage gate 7 with all 292 rows of stages 1 to 7, the two stage-7 rows recorded by the
  first run already, so this run changed no row —; step 2 the fixpoint (6 964 methods, 7 861
  blocks, 0 differences, 18 s); step 3 the statement under both executors, with and without
  `--level0`; step 4 the thirteen browser legs (97 s, thirteen throw-away servers, each stopped by
  its `stop` line with status 0); step 5 the baseline, WS-P2.3's section of the re-check on
  8336b21f with its three checks (10.07×, 9.20× and 5.73× cold, 10.83×, 8.88× and 5.62× warm
  beside them), the bench's rerun reading 9.79×, 8.86× and 5.63×; step 6 the clean-machine
  quickstart (67 s); step 7 `scripts/check.sh` (1 626 s); step 8 the version; step 9 the archive
  (9 375 818 bytes, its smoke test passing). No log held a session token.
- **The release gate on the administrator's machine** (ADR-024's "verified", D52): a `git clone` of
  a bundle of 32857e12 into a fresh work directory, then the same command at 63 workers and 47 test
  threads, in 5 h 47 min (ADR-024 "Verification on the administrator's machine"). Every step passed
  but step 4: step 1 the stage-6 gate in 9 556 s, where the first run had failed; step 1b the
  stage-7 gate in 9 127 s, its differential check of 3 259 test outcomes, 65 traces and 400 workload
  runs disagreeing nowhere; the fixpoint at 0 differences, the statement, the baseline as
  information (the bench data 10.43×, 11.09× and 4.81×, not the release machine's, D39), the
  quickstart, `scripts/check.sh` (1 500 s), the version and the archive
  `manytalk-0.2.0-windows-x86_64.zip` (9 674 868 bytes). Step 4 failed on one of its thirteen legs:
  `--cancel` passed all six of its checks, but the page logged one console error, `Failed to load
  resource: net::ERR_NO_BUFFER_SPACE` (Windows' report of a passing shortage of socket resources),
  and any console error fails a leg. Step 4, rerun alone on the same clone, binary and image, passed
  all thirteen legs without a console error. The administrator counts D52's "verified" as met by the
  run and the rerun (D53).
- **The first runs.** The release gate's first runs over 1000 seeds, on the candidate 4fe50c8b,
  failed on both machines, each a finding fixed since. On the release machine step 7 failed alone:
  two tool tests pinned the stage-7 rows at `planned`, which the gate's own step 1b had just
  recorded `passing` (36c8d8e2 records the rows and updates the pins; the second run, on 36c8d8e2,
  passed every step in 3 h 17 min). On the administrator's machine steps 1 and 1b failed: at 63
  workers two `ParallelCollectionTest` tests found endpoint records an earlier test had left
  `Abandoned` for good, a window between a producer's endpoint step and its settlement that a
  terminating recipient could fall into (slice WS-K11; ADR-024 "Implementation notes of slice K11";
  ADR-011 "Fix notes (WS-K11, M8)"). WS-P2.3 re-checked the baseline's three checks after the fix
  (b34b22df), every one holding.
- **The suite.** 1817 SUnit tests, 1726 passing and 91 skipped, under each executor; 1773 passing
  and 44 skipped with `--level0`; the fault-injection build 1770 passing and 47 skipped, all 1817
  passing with the flag; a fresh image of 580 classes and 6 964 methods (runtime layout version
  10), its SHA-256 469685d6b76299dddf92782a8a2581e7fcd7a2eb71a65ada75b2348d72b9bfe8 on both
  machines.
- **The go/no-go** (G.5, D49): the flag kept, off by default, on WS-P2.2's table — on 15 workers
  the 4-way kernel of 100 µs bodies 3.15–3.45× and the 8-way 5.10–5.53× against 2× and 3×, the
  idle cost below zero against 2 %, the thrash workload within 1.02× against 1.5×, the flag-off
  rows and the three checks holding —, and WS-P2.3's numbers on the release candidate: 3.1× and
  5.1×, 1.5× and 2.0× for 10 µs bodies, an attempt 0.89 µs on one worker and 1.36 µs on 15, the
  idle cost −2.3 to +0.4 %, the thrash workload 0.97–1.00×, the corpus's own tests 4.7 % longer
  under the flag.
- **The archives** (M.1; ADR-024): `manytalk-0.2.0-macos-arm64.tar.gz` and
  `manytalk-0.2.0-windows-x86_64.zip`, each with its `.sha256`; the tag's archives are built again
  on the tagged commit, since they carry the documents this close changes.

The administrator's decisions at the close (D53; the administrator, 2026-11-02: "I consider D52 as
'verified' and accept ADR-022 to ADR-024 'as built'. You may clean up as you suggest."):

1. **This record and ADR-023** accepted as built, with the departures in their implementation notes
   and the amendments made at the merges, as D49 decided for M8's close; 0.2.0 released — the
   integrator tags the release commit `v0.2.0` and attaches both archives and their `.sha256` to it
   in the repository (`CONTRIBUTING.md`, "The release").
2. **ADR-024** accepted as built, with the departures in its implementation notes, ADR-007's
   amendment (`mt-platform`) and ADR-021's (the archive, the quickstart and the release gate on
   Windows) accepted with it; D52's "verified" met by the run on the administrator's machine and its
   step 4 rerun alone.
3. **M8's worktrees**: the slice worktrees of M8's three rounds and their branches removed once the
   tag and the archives are out.
4. **The administrator's machine**: the work directories of the gate's runs and slices there and the
   share's transfer folders removed by the integrator once the Windows archive of the tag is built.

Follow-ups recorded in the notes, none needed for 0.2:
- WS-L1.7: D51's rows 2 and 3, the runtime's next levers for restricted Level 0 (D51).
- On Windows: the workers spread over the processor groups (`SetThreadGroupAffinity`) and the
  default worker count taken from one group; a long parallel doit of `run --eval` exhausting its
  step budget, which counts the steps a helper ran (any platform); the quickstart's PowerShell
  progress records (CLIXML) on its error stream, cosmetic; the Windows quickstart test lines at
  42–45 s of their 60 s budget (ADR-024's notes of slice N2.1).
- WS-K11's rows: a transfer-mode child whose materialisation fault injection refuses leaves its
  endpoint `Pending` until its recipient terminates (fault-injection builds only); the
  termination's sweep reads the producer's child record inside the endpoint slab's lock, against
  ADR-018 D.1's order; `docs/maintain/conformance.md`'s slice A11 paragraph and `docs/maintain/development.md`'s
  "Ledger watch" could name the window.
- `ActorDiagnosticsTest` fails when it runs a second time in one image, as on M8.0 (WS-P2.3's
  notes); `ObjectBranchesTest`'s class comment could name the second root (WS-K10);
  `PackageManagerTest` grows slowly with the soak's seeds, 443 s of 1000 seeds on the
  administrator's machine.
- The browser check: a console error about a resource that failed to load could name the resource's
  path, without its token; step 4's on the administrator's machine named none.

## Amendment (ADR-028: `broad` beside `restricted`, the chain, the follow-ups placed, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: A.1's reserved value
`broad` is built (ADR-028 A.2), `World.level0` becoming the session's form; A.3's lists split as
ADR-028 A.4 says; C.6 and D.5 under `broad`: every resolution is whole-chain, the issuing frame's
return included (D.1); C.7's rewind is a recovery's step 4 (D.4); under `broad` an accepted slot is
held until its segment's release (D.1), slice L1.5's freeing at the acceptance applying after it;
E.1 row 11 is every `CreateBlock`, as built; C.8's cancellation rewinds to the earliest unreleased
live send (D.8); E.1 row 10 is logged or buffered under `broad` (I.1); E.3 holds; F.1's recorder is
built (K.2); H.2 gains per-site records, recovery lessons and lessons kept until the method changes
(J.4; WS-L1.7's row 3), and WS-L1.7's row 2 is slice WS-L2.2; D.2, B.2 and C.9 stand, their
alternatives deferred (ADR-028 H.2, I.3, I.4) — D40's placements of questions 10 to 12 changed by
D74, items 4 to 6 —; the follow-ups of "Verification at M8's close" are placed by ADR-028 M.

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* `--level0=broad`
parsed beside `--level0` (`RuntimeOptions.level0: Level0Form`, `World::level0_form` and
`World::set_level0_form`, `World::level0` answering "not `Off`"), `levelZeroMode`'s `#broad`; under
it `run_for` dispatches to the `Level0` mode as under `--level0`, so every send behaves as under
`restricted`; N.1's record goes on with the chain's fourteen counts and N.2's seven checkpoints are
followed by R.2's three; `Level0Issue.layer` and `Level0Table::frontier` are declared, read by
nothing. Restricted Level 0's paths are unchanged.

*Slice WS-K12 (2026-11-08; ADR-028's "Implementation notes of slice WS-K12"):* four of "Verification
at M8's close"'s follow-ups answered — `ActorDiagnosticsTest` runs twice in one image (its
checkpoint, and those of five other tests of the shape, named fresh per run), `ObjectBranchesTest`'s
comment names the second root, the browser check names a failed resource's path with the token
redacted, and `PackageManagerTest`'s growth is explained (each seed leaves the classes it removed
or superseded linked, as ADR-021 C.6 has it); and the processes page shows N.3's Level 0 line under
`--level0=broad` too.

*Slice WS-L2.3 (2026-11-08; ADR-028's "Implementation notes of slice WS-L2.3"):* H.2's predictor as
ADR-028 J.4 amends it, under both forms of the flag — a record keyed by the callee's identity, not
the code epoch, so a lesson lasts until its method changes; the workers' lessons shared through a
lock-free table in the session's `World`, merged in when a worker classifies a method; H.2's
"per-site records (method and pc)" built as a site table beside the methods' records, which holds
broader Level 0's recovery lessons while drops, refusals and zero-overlap runs stay the method's
(C9.1's F8 left open); and `RuntimeDiagnostics resetLevelZeroPredictor`, which `Level0Case >>
forgetPredictions` sends instead of moving the epoch and `manytalk test` calls before each seed.

## Amendment (ADR-036 D.4 (b): a Level 0 session runs no compiled code; slice WS-J4, 2026-12-05)

ADR-036 D.4 (b) as built, the administrator's decision D164 (question 3): every Level 0 mode stays
interpreted. With `--jit on` beside `--level0` or `--level0=broad` (under the parallel executor;
with the reference executor `--jit on` is a usage error) the session runs with no compiled code and
no notice of its own (where the system gives no code region, Linux for one, ADR-036 C.1's notice
that the JIT is off still appears): `run_for` gives each quantum of a Level 0 session's process to
`run_level0` — or a shell's, an attempt's mode — before it tests the JIT, and `run_jit` is the only
way into compiled code. The tests `mt-interp`'s `jit::a_level0_session_runs_no_compiled_code` and
`manytalk`'s `jit::a_level0_session_with_the_jit_on_runs_no_compiled_code` read the JIT's own counts
at zero, the first while Level 0 issues attempts (ADR-036's notes of slice WS-J4). ADR-036 D.4 (a),
the `Level0` continuation compiled, stays open for later.

## Amendment (slice WS-K69: the predictor places every candidate method, 2026-12-08)

H.2's method records are two-way sets, and the set is chosen by a hash of the class index and the
selector's identity hash. Since slice L1.1 a record with a history never yielded its way. A method
whose set held two other methods' histories got no record, and it was no candidate on that worker
until its cache entry was filled again. The method's candidacy therefore depended on which methods
shared its set. Those depend on the class table's size, since a metaclass's index is the class
count plus its class's index. The L1.6 notes saw it once (`CorpusParseTest >> classGroup:`) and the
release at 0.3.0 once (`Level0Fixture sumTo:`). Slice WS-K50 saw Example 20 fail under the flag on
one machine. At 654 classes it hung seven scripted tests of `Conformance-LevelZero` under
`--level0=broad`:

- `Level0Fixture class` had index 1186, and with `#slowPure:` that is set 108.
- After `forgetPredictions`, the harness's own sends taught two lessons in that set:
  `SequenceableCollection >> do:` sent to an `Array` was refused for its receiver, and
  `ArrayedCollection class >> with:with:with:with:` sent to `Array class` was accepted four times
  with zero overlap.
- So `slowPure:` was never a candidate, its chain never opened, and the script held the other
  process for a `#level0Validated` or `#level0Published` that never came.

No answer changed, since the send ran inline. A program loses the speculation; it cannot wait as
the scripts did.

**The rule since the slice** (`Predictor::place_evicting`, `Interpreter::level0_place_keyed`),
with the review round's changes: a method that may be a candidate — C.1 items 1 and 4, its summary
admitting speculation with a loop or at least four sends — finds its record at its classification
or candidacy, or it is placed in the first of these ways:

1. a way that is empty;
2. a way of another method of its class and selector (the method changed);
3. a way without a history;
4. else the way that comes first in `PredictorRecord::eviction_order`.

For rule 4 the ways compare as follows:

- A record not used since the set's last eviction goes first (the second chance). A record's
  `used` bit is set when it is placed and whenever a classification, a candidacy, a countdown or a
  lesson finds it. An eviction clears it on the set's other way. So a record whose method is no
  longer sent, its countdown frozen, cannot pin its way: it goes at the set's next eviction.
- Then the record that keeps least that nothing else keeps (`PredictorRecord::kept_alone`): a
  lasting suppression first, then the shorter countdown, then the shorter zero-overlap run. A
  lasting suppression costs the least to give. Its method cache entry's byte shows neither bit
  and never asks for the record again, and the shared table holds the lesson for the next
  classification. That table is advice, not a store (ADR-028 J.4 item 3): 4 096 words with
  collisions, and a publication that loses four compare-and-swaps gives up. A lasting lesson lost
  there costs the method its attempts again until it lasts again.
- Of two equal ways the first is given.

The placement reads the method's shared lesson first. A method whose shared lesson lasts takes ways
1 to 3 only: an eviction would store nothing, since its byte shows neither bit without a record.
Neither does a method that may never be a candidate (its record keeps nothing but its summary),
nor a worker that only observes an outcome or a site's lesson (`level0_observer_record`). Such a
worker may not send the method at all, and it learns on the method's shared lesson when it keeps
no record (`Interpreter::level0_apply`). An overlap, which only ends a run, places no record.

The evicted record's lesson goes to the shared table: its exponent, its lasting bit, its sites' bit
and, since the review round, its zero-overlap run, three bits of the lesson's word (ADR-028's
amendment of the slice). A placement merges the run back (`PredictorRecord::adopt_fresh`). A record
that is found keeps its own run, which reaches the table only at its eviction. A lesson learnt
without a record publishes its run as well. The newest publication's run stands, since an overlap
ends a run. So an eviction costs the evicted method its countdown on this worker and nothing else
the table keeps.

The slot of the evicted method still names the way. So a countdown checks that its record is still
its method's: the class index and the method's identity hash, one hash on the suppressed send's
path. Two methods of one class with equal identity hashes in one set are taken for each other,
advice that errs. If the record is another method's, the countdown leaves it alone and the entry is
a candidate again, its countdown gone with its record. A countdown that finds its record lasting
ends the entry's candidacy, as a lesson does.

A candidacy whose record has gone since the classification places the method afresh, with the
shared lesson (until the slice that candidacy ran inline). It places it from the byte's verdict
(`level0_summary_of_byte`): eligible, and `NO_RECEIVER_READ` as the byte says. It does not walk the
bytecodes again on the send's path. Only a classification reads a record's summary, to make the
byte again, and it makes the same byte from it. A method is now suppressed by its own lessons
alone, never by other methods' lessons in its set. The measuring build `level0-stats` counts the
evictions per placed method (`evictions`, the table's last column). The `level0-bound` census's case
(a), a candidate method classified without a record, cannot happen, so its count stays 0 in the
report.

**What remains.**

- Three live methods with a history whose sends meet in one set evict each other. With the run in
  the shared table each method's own observations still add up. So each reaches a lasting
  suppression after at most `LEVEL0_ZERO_OVERLAP` × (`LEVEL0_BACKOFF_MAX` + 1) = 44 zero-overlap
  attempts, or three drop lessons. That is the bound without evictions too; an eviction loses the
  countdown alone, so the attempts come sooner, not more of them. After that no candidacy of the
  three evicts.
- Methods that speculate profitably have no history, so they replace each other in a free way
  without an eviction. Each such placement at a candidacy costs a lookup, a placement and one load
  of the shared table, and walks no bytecodes.
- The bound holds per worker, with the shared table's words kept. A word another key overwrites,
  a publication that gives up, or a reset loses a lesson or a run, which is learnt again. A record
  placed on another worker takes a run published by this one; the workers learn together, as for
  the exponent. Under the parallel executor the newest publication's run can also shrink a run
  that another worker published longer, since the run is a count of consecutive observations and
  not merged. That is advice as well: it can delay a suppression, never undo one, since the
  exponent and the lasting bit are merged, never replaced, and each worker's records keep their
  own runs.
- An overlap ends the shared run as well (the re-review): a record without a history gives its
  way without publishing, so the overlap publishes the run's end when the table holds a run.

**Tests.** The following tests are new:

- `level0_predictor::tests::a_full_set_gives_a_new_method_the_way_that_keeps_least_alone`, beside
  `a_record_with_a_history_keeps_its_way_and_a_changed_method_frees_it`, which still holds for
  `place`.
- `a_record_unused_since_the_sets_last_eviction_goes_first_and_ties_go_to_the_first_way`, among
  the predictor's unit tests. A stale record whose frozen countdown outranks a live method's run
  goes first, and of two equal ways the first is given.
- `a_countdown_on_a_slot_whose_record_went_to_another_method_leaves_that_record_alone`, among
  `level0`'s unit tests, now with the lasting record's ending of the entry's candidacy.
- `three_zero_overlap_methods_whose_sends_meet_in_one_set_each_reach_a_lasting_suppression`, among
  `level0`'s unit tests. Each round issues the three before it observes them, so an observation
  may find its record gone. Each of the three reaches a lasting suppression after 44 attempts, at
  most the bound (43, 20 and 43 evictions in all), and none evicts afterwards. Without the run in
  the shared table none of them lasts.
- `a_lasting_shared_lesson_and_an_observation_evict_no_record`, among `level0`'s unit tests.
- `an_overlap_ends_the_shared_run_so_that_a_placement_does_not_bring_it_back`, among `level0`'s
  unit tests.
- `a_method_whose_predictor_set_other_methods_lessons_fill_is_still_a_candidate`, in
  `tests/level0.rs`. This test fills `slowPure:`'s set with two other methods' countdowns before
  its first send, whatever the class count, through the test hook
  `Interpreter::level0_crowd_predictor_set`. It then sees attempts under `--level0` and segments
  under `--level0=broad`. On the earlier rule it sees none: its candidacies read 0.

The counts before and after, on `Conformance-LevelZero` and the workloads, are in ADR-029's notes
of the slice.

## Amendment (slice WS-K79: queued turns are leftover turns, one entry per actor, 2026-12-10)

J row 8's leftover turns as amended, with WS-K77's knock-on rule (`crates/manytalk/src/test.rs`).
A message's turn has its pid from its acceptance on (`mt_ledger`'s `Queued`), and the runner read
only each actor's active turn. A passing test that ended while its actor's init turn still ran
(`newActorBehaviour:`) left the turn of the message it then sent queued behind it. The runner
recorded the init turn, which ended soon after; when the queued turn, now running, held a later
test to its limit, no recorded process was live or named, and the failure counted as the later
test's own. So it happened to 0.8.1's first check after its release, under load:
`what_a_test_leaves_never_reaches_the_next` (`manytalk/tests/test_cmd.rs`), its test8 beside
test7's spinning turn, `timeout after 1 s (process 6 running; process 9 runnable)`, the spin turn
named and not recorded. It is the race of `ActorTest>>testTurnParkedOnARequestKeepsExclusion`
(c41b28d8).

**The rule since the slice.** A leftover turn is a turn an actor accepted after the test's process
began (its pid the larger), active or still queued, once the `Transcript` service is drained
(`leftover_turns` reads `ActorRecord::active` and `queue`). Both count in the report — the summary's
`leftover turns: …` and the results' `leftover_turns` —, one by one, since a queued turn runs
inside a later test as an active one would. The reports name an actor's turns as **one entry**
(`LeftoverTurns`, with a `TurnSpan`: the actor's id, the smallest and largest of their pids and
their count): `an active turn of 'A' (process 42)`, `a queued turn of 'A' (process 43)`, `3 queued
turns of 'A' (processes 43 to 47)`, `an active turn and 1 queued turn of 'A' (processes 42 to
43)`, so that a test that sends many one-way messages to a slow actor is named in one line, and
the runner's record of what passing tests left (`outliving`) holds one entry per actor (the review
of the slice). The state named is the one read at the end of the test that left them, which the
reports say (`… left by P.C>>testX`). A passing test's leftover turns are knock-on suspects: the
entry is live while the actor's active turn or one of its queued turns — which has its pid but no
process yet — lies in the span (`span_is_live`, `outliving_is_live`), so the runner keeps it across
later passing tests until the last of its turns has run, and a failure names it when it names one
of the actor's turns still active or queued (`Outliving::holds`, `span_holds_turn`): pids are the
session's, so the span may also hold other actors' turns, processes a test began and the image
services' processes, and a failure naming one of them — a later test timing out beside a service's
process parked with a pid in the span, say, after the actor's turns ended — stays the test's own
(the review of the slice). The actor's id is a value: a reclaimed actor's id
names nobody, so the record keeps no actor alive (ADR-023 D.4). A failing test's queued turns end
with the session as its active ones do, its `leftovers` counting them one by one. Nothing is waited
for or cancelled, and the report is still never a failure.

**Tests.** `test_cmd.rs`' `turns_queued_behind_an_init_turn_are_a_knock_on_suspect` forces the
state under every executor. test1's actor's init turn lasts until test2's process is there, so
test1 passes with 1 002 turns queued behind it (a hold, a thousand ticks, a spin). test2 releases
the init turn and passes once it has ended: the hold turn is active and the rest queued, none of
them the pid test1's entry is keyed by, so the entry survives test2 only through its span's
liveness. test3 releases the hold turn; the ticks run, the spin turn spins, and test3's first run
ends at its limit beside it, a knock-on beside `an active turn and 1002 queued turns of
'probeLateSpinner' (processes …)`, with `leftover turns: 1003 …` and one entry in every line
(before the slice, test3's own failure, its timeout naming the spin turn's process; with the
retain asking the scheduler alone, the same).
`what_a_test_leaves_never_reaches_the_next` accepts its knock-on beside test7's turn active or
queued, and its first run ended at either limit: the time limit, or the step budget's cap of every
step (`SINCE_CAP`), which the spinning turn's steps reached first in 11 of 233 runs of the slice's
runner under the load below — a knock-on all the same, which the test had refused. The unit test
`an_actors_queued_turns_are_one_entry_however_many_wait` reads the four forms of the entry, an
actor with 100 000 queued turns as one entry counted 100 001 in a passing and in a failing test's
reports, and the knock-on rule over a span: a named pid in it that is not one of the actor's turns
is no knock-on.

**Under load** (untimed, the release machine shared, 2026-12-10). Twelve copies of
`what_a_test_leaves_never_reaches_the_next` side by side for four minutes, each run bounded: with
main's runner and the slice's tests 38 of 222 runs failed, every one with 0.8.1's line (`test8 …
ERROR: [seed 1] timeout after 1 s (process 6 running; process 9 runnable)`); with the slice's
runner none of 163 failed, nor any of 69 runs of the forcing test beside them. After the review's
rework (one entry per actor, the forcing test's three tests), nine copies of the test and three of
the forcing test for two and a half minutes: none of 99 and none of 41 runs failed.

**Amended by slice WS-WK (2026-12-23): the runner's own flush.** The runner drains the `Transcript`
service with a request, `Transcript flush`, whose turn the service accepts after the test's process
began. The parallel executor settles a request's reply before it ends the turn, so the runner could
still find that turn active and count it: a leftover turn of `'Transcript'` after tests that never
wrote to it. `leftover_turns` leaves the flush's turn out, active or — when the drain met its
deadline — queued. It is told by its message's sender (`actor_message::SENDER`), the flush's
process, which the runner made for this one request; so no turn a test caused can be taken for it,
not even the same request sent by a process the test left. The unit test
`the_turn_of_the_runners_own_flush_is_no_leftover_of_the_test` holds both.

## Amendment (slice WS-K82: H.2's records sized from the image, 2026-12-10)

H.2's method records were `PREDICTOR_ENTRIES` (1 024) per worker whatever the image, and with a
few thousand live candidate methods almost every record was evicted by another (the size audit's
F3). Since the slice the world sizes them when the session opens: a record per four of the image's
methods, rounded up to a power of two, between 1 024 and 2^18 (`Level0Sizes::for_methods`; 4 096
for today's image, 131 072 for 300 000 methods). The two ways, the set function — as many of the
mix's bits from bit 40 on as the table has sets — and WS-K69's replacement rule are unchanged.
ADR-029's notes of the slice give the rule, the memory and the shares.

B.1's record index, as ADR-026 B.5 amended it, is a `u32` a slot (`MethodCache.level0_record`,
2 048 of them, 8 KiB a worker; the arrays 10 KiB with the summary bytes, where they were 6), since
the records pass 65 536 from 262 145 methods on. The issue record's `cache_index` stays a `u16`:
it names the method cache's set, which the slice does not resize.

A record's `valid` flag became the stamp of the predictor that placed it, and the reset (ADR-028
R.1) moves the predictor's stamp instead of emptying the records, so that it costs the same at
every size; a record of another stamp is an empty way, and a countdown compares the stamp where it
tested the flag.

## Amendment (C.8: an error beside a live attempt, 2026-12-24)

An instruction may end in a fatal error (`Step::Error`): an allocation the heap can never satisfy, a
broken layout, a defect of the interpreter. It ends its process. Until this amendment it did so
while attempts lived too, and the process then ended with an error that the reference execution need
not meet (§21.4). Two ways lead there:

- A live send may signal (§25.4). In `[ 'abc' copyFrom: 5 to: 9. (Array new: SmallInteger maxVal)
  size ] on: SubscriptOutOfBounds do: [ … ]` the reference execution answers the handler's value.
  Under the flag the continuation came to the allocation first, and the process ended.
- The error may be speculation's own. A slot's snapshot (C.2) keeps alive what the program has let
  go since the issue, so that a heap may lack room it has without the flag.

**The rule.** An error met while an attempt lives rewinds the issuing frame to the earliest live
send, as an accepted cancellation does, and every live slot is dropped. From there the process
issues nothing until the frame that issued that slot has returned, by the suppression ADR-028 F.2
has for an exhaustion. An error met with no attempt live stands. So it is met again at most once, at
its own position: the frame of a live slot outlives the slot (D.5), so the error comes before that
frame's return. Without the suppression the replay would issue its sends again, and an error behind
many of them would be met, and rewound, once for each.

The arithmetic of large Integers answers no room as it answers a zero divisor, by a failure that the
method's body signals. The signal would stand, since it resolves the attempts and accepts them. So
such a failure counts as an error while an attempt lives, and is a failure again in the replay.

No error is told from another. One that is no property of the program is met again if it lasts and
then ends the process; one that does not last costs a replay. The rewind does not wait for the live
attempts, since the send runs inline and has its outcome then.

An attempt that a worker still runs outlives the rewind in its slot, whose sweep comes at the next
candidacy, and the replay has none. So the slot gives up its rewind point where it is abandoned, or
the array that the replay lets go would still be alive (the review's finding 1: a replay that ran
out of memory again). What the attempt itself holds, its receiver and arguments on its shell's
stack, goes when it finds the request at its next safepoint. The replay executes the same sends
before it comes to the place where it lacked room.

**What the failed instruction leaves behind** is nothing. C.7 rebuilds the frame's temporaries and
operands from the snapshot and drops the frames above. What the prefix allocated is garbage. No
quota was charged: a process with an allocation domain selected or a default lease issues nothing
(C.1 item 3), and selecting one is a barrier (E.1 row 5). An operation with an effect that cannot be
taken back is a barrier too: it resolves first, and its error stands.

**The form.** `Interpreter::level0_past_error`, at the end of a run of either Level 0 mode and in
`Interpreter::step`: one test of the step that ended the run, and `level0_error_met` out of line.
The step budget, a termination and a cancellation are no `Step::Error` and do not come there. An
attempt's own error drops the attempt as before (C.4).

**Under `broad`** the frontier's segment is recovered as for a barrier inside a primitive (ADR-028
D.4), its stores undone and its buffered writes discarded, and the released prefix stays. Both are
made again by the replay, so that what the process wrote before an error that stands is published.
It went with the process before.

**Tests.** `mt-interp`'s `tests/level0.rs`: the example under both forms; an error of the program
after three sends, with one rewind; every allocation of three programs failed once by the heap's
injection; one program for each thing the rewind restores (temporaries, operands, the frames above,
their handlers, a cleanup's mask, later sends, a block's variable and an array's element under a
chain); an array that only the rewind point keeps, in a heap that holds one of its size. In
`level0.rs` itself a running attempt that is abandoned. `Conformance-LevelZero`'s `Level0ErrorTest`
under both executors, one of its tests with a lease whose quota must have the room it has without the
statements after the send.

## Amendment (H.3: the bound of a live attempt, 2026-12-24)

§26.3: "If speculation prevents advancement, the runtime eventually suppresses or constrains it and
supplies a progress-capable path." Restricted Level 0 had no such path for a continuation that
observes nothing. An attempt was resolved at an observation, a barrier or its frame's return alone,
and a backward jump is none of them. So in

```smalltalk
[ | var i | i := 0. 'abc' copyFrom: 5 to: 9. [ i = 5 ] whileFalse: [ i := i + 0 ]. i ]
    on: SubscriptOutOfBounds do: [ :e | e return: #refused ]
```

the reference execution answers `#refused`, and under `--level0` the loop ran for ever: the copy had
been dropped long since, for the signal it was to raise, and nobody asked. No step budget ends a
task or a future. Broader Level 0 answered, since ADR-028 B.7 resolves any chain that has been open
for four times `LEVEL0_CHAIN_STEPS`.

**The rule.** Where a quantum of the `Level0` mode ends with an attempt live, and the owner has run
`LEVEL0_LIVE_STEPS` steps since the earliest live issue (262 144, B.7's bound for any chain, now one
constant for both), every live slot is resolved as a barrier resolves it: accepted where the
continuation stands, or rewound. An attempt that nobody runs is helped (C.5). One that a worker runs
or a script holds is not waited for, as it would be at a barrier: it comes to an outcome without the
owner, and the owner looks again at the end of its next quantum. So an attempt longer than the bound
keeps its overlap. A send that does not end holds the continuation up in the reference execution
too.

Soundness is that of any barrier: a resolution is permitted at every instruction boundary and only
shortens speculation.

**The form.** `Level0Issue::steps`, the owner's step count at the issue, and
`Interpreter::level0_bound`, asked by `run_level0` after `run_mode` has answered `Step::Yield`. The
cost is at a quantum's end alone: one load where no attempt lives; where one does, the eight slots'
state words, the earliest issue's record and one comparison. Not measured.

**Tests.** `mt-interp`'s `tests/level0.rs`: three loops that end in no execution, and an attempt
accepted by the bound in the middle of an expression, both under both forms.
`Conformance-LevelZero`'s `Level0ProgressTest >> testALoopWithoutEndDoesNotKeepASendFromSignalling`
under both executors.

## Amendment (H.3, E.1: an owner that waits, 2026-12-25)

The bound above counts the owner's steps, and an owner that waits takes none. Where it waited with
an attempt live, what it waited for could depend on the attempt:

```smalltalk
[ 'abc' copyFrom: 5 to: 9. lent at: 1 ]
    on: SubscriptOutOfBounds do: [ :e | flag at: 1 put: 1. e return: #refused ]
```

`lent` is a cell that a transaction has lent to a child, which holds it until `flag` is 1. The
reference execution signals at the copy, and the handler lets the child go on. Under either form of
the flag the owner had queued for the cell, the copy was dropped, and nobody asked: both waited for
ever. Under `broad` it was enough to write `flag` beside an attempt and to read `lent` then, since
the chain kept the write buffered while its owner waited.

**The rule.** A wait is a barrier. Before a process waits, whatever for, its live attempts are
resolved, and an open chain is released or recovered.

**The condition.** The rule asks for an attempt that the owner has not abandoned
(`Level0Table::earliest`) or for an open chain. The table's count of live slots does not serve: an
abandoned attempt stays in it for as long as a worker still runs it, and a barrier goes on beside
it. With the right question a wait behind a barrier never comes here, and its operation is not
issued again. That is needed. A host call, a sleep and the return of a lease know by `last_wait`
alone that they have waited (`WaitReason::known_by_last_wait`), and the wait has not set it yet: the
host call would be submitted twice, its bytes sent twice. Debug builds check that no such reason is
met beside a wanted attempt. A write that a transaction's mark holds back (§16.8.2) passes by
`last_wait` too, but is none of them: it has done nothing before it waits, keeps its registration in
a pending count, and issued without `last_wait` it looks at the marks again.

**The form.** Every wait ends a run of the continuation with `Step::Parked`, so the rule stands there
once and not at each place that parks: `Interpreter::level0_before_wait`, asked by `run_level0` and
`Interpreter::step`, one test of the step that ended the run, and `level0_wait_met` out of line. A
reason to wait that is added later is covered as well; whoever adds it says in `known_by_last_wait`
what its operation goes by. When the run ends the process is registered where it waits, under the
frame that issues the operation again:

- Every slot accepted, the operation is issued again at once. It finds its registration and waits on
  it, or it need not wait any more.
- After a rewind the wait is given up. The frames go and their hooks withdraw the registration, the
  pending count's with it (ADR-020 I.5), as where a cancellation ends a wait. A bound of steps that
  rewinds withdraws it too: the operation may have registered before it waited for the attempt.
- An attempt without an outcome is waited for in the operation's place (C.5). Its outcome issues the
  operation again, and the rule is asked again.

Two reasons are left out, both Level 0's own: the wait for an attempt, which the resolution itself
asks for, and a hold of a script at a checkpoint, which leaves the attempts as they are (N.2).

| Reason to wait | Who waits so | What resolves the attempts |
|---|---|---|
| `Future`, `Claim`, `Mailbox`, `Lease`, `Service`, `Sleep`, `LowSpace` | primitives of the categories suspension, authority, creation and external | the barrier before the primitive (E.1) |
| `Scope` | `join`, and the end of a structured operation's body | the barrier before the primitive that began the operation, and the return of the body's frames (D.5) |
| `Access` | an access or an allocation that a transaction's grant excludes (§4.16.6): a bytecode, a primitive that only reads, `at:` of a shared cell | this rule; under a chain the access is a barrier before it registers (ADR-028 I.1) |
| `Offer` | a supervised process whose exception nobody handles (ADR-041 I.2) | the barrier before `unhandledException`; so nothing is offered that the reference execution would not offer |
| `Turn` | members of a transaction's operation | none is live: a transaction issues no attempt (C.1 item 3) |
| `Precedence` | an ordinary write that a mark holds back; a transaction that asks for the token (§16.8.2) | the barrier before a store (E.1); inside a chain this rule, for an append to a shared `StringBuilder`; a transaction has no attempt |
| `Checkpoint` | a program's `Checkpoint` | the barrier before the primitive |
| `Level0` | the resolution | none is needed |

A pause of §16.8.2 is no wait. The executor sets the owner aside at the end of a quantum, and its
attempts stay as they are, while the owner's steps, which the bound counts, stand still with it.
Nobody waits for them meanwhile: the pause ends with its steps, or before the transaction that has it
waits for anybody outside its family, and the owner goes on.

`at:` of a shared cell had queued inside an open chain, against ADR-028 I.1; it is the barrier now
that the other accesses are there (`access_in` in `mt-facilities`).

**Tests.** `mt-interp`'s `tests/level0.rs`: a cell, a field by a bytecode, a field by a primitive,
and a write before the wait, under both forms. In `level0.rs` itself a wait of each kind beside an
abandoned attempt that a worker still runs. `manytalk`'s `tests/level0.rs`: a socket's writes beside
such an attempt, one long multiplication, their bytes counted at the other end.
`Conformance-LevelZero`'s `Level0WaitTest` under both executors, and there an attempt accepted while
its owner waits.

## Amendment (N.3: `liveAttempts` read while attempts begin and end, 2026-12-25)

`RuntimeDiagnostics levelZero` adds up the workers' parts one after the other, and the workers count
on meanwhile. `liveAttempts` is the only count that is ever lowered, and often on another worker than
the one that raised it: the issue counts where the owner runs then, the acceptance or the drop where
it runs later. An attempt that is issued on a worker already read and ends on one read later is in
the sum with its end alone. With no other attempt live the sum was -1; as an unsigned number it fits
no SmallInteger, and the worker thread that asked panicked: on the session's own thread the program
ended, on any other its process never went on.

- **The primitive answers a reading** (`SessionCounters::reading`): the gauge's sum is taken as a
  signed number and is never below 0. Beside workers that count it may be off by the attempts that
  began or ended meanwhile, in either direction. The other counts are only raised, so each lies
  between its value at the beginning of the reading and its value at the end. Two of them that are
  raised one after the other, as `dropped` and its cause are, may differ for a moment.
- **`SessionCounters::snapshot` keeps the plain sum**, which is exact while no worker counts. The
  tests that an attempt gives itself back to the gauge once ask it, so that a second lowering shows.
- The parts are not read under a stop of the world, nor is the gauge one word that all workers
  share: both would cost the sends that run ahead, for a number that is out of date when it is
  answered.

No other count of the runtime is raised on one worker, lowered on another and then summed.

**Test.** `a_reading_that_misses_an_attempts_issue_has_no_live_gauge_below_zero`, in `level0.rs`: the
attempt is issued and ends between the readings of two parts, without threads.

## Amendment (H10 step 4, D.5: a late second look and the slot's next attempt, 2026-12-31)

A helper's second look drops its attempt by one compare-and-swap at its own generation
(`Level0Table::abandon_at`, slice WS-L1.5). What follows the CAS had no such bond: the cause was stored, the
result cleared, and the caller emptied the slot's shell. From the CAS on the owner sees the slot `Dropped`; it may
free it and issue it again. Where all of that, and the new attempt's completion too, came between the look's CAS and its
stores, the stores fell into the new attempt. Its result was the null word then, the owner accepted it, and the process
ended with "oop without a class". A store of the cause alone dropped the new attempt, which only costs its replay.
It takes a drop request between a helper's first look and its publication, and a helper that is held up right after its
CAS. The release gate of 0.11 met it on Windows, once in 1,000 seeds of one test out of 2,076. It
was there since 0.2.0, under `--level0` alone, in either form.

- **The look holds the shell's lock over its CAS and its effects**, the emptied shell among them, and `Level0Table::free`
  takes that lock before it returns, as it always did. The owner issues a slot again only after it has freed it, so
  the look's last store comes before the next attempt's first. No path of an attempt that nobody drops takes a lock
  more. The two parties hold no other lock of the table then, and the look is at no safepoint, so no collection, which
  takes the shells' locks, comes between.
- **The discard of the attempt's chunks stays after the lock.** It names the attempt, never the slot, and no
  later attempt has that name.
- The owner's own drop (`Level0Table::abandon`) needs nothing: only the owner frees.

**The model** had the CAS and its effects in one step, and so held what the code did not. Now a look that won takes
two steps more, its effects and its discard, and the owner's `free` waits for the first of them. A new property, **(V)** an
accepted attempt has its result, and a fifteenth seeded defect, `LookClearsAfterTheFree`, whose trace is the fault above.
All properties hold: 2 491 706 states bounded, 15 524 696 at the full bound, 74 of 88 kinds of step in each.

**Tests.** `a_slot_is_issued_again_only_after_a_late_look_has_ended` in `mt-process` holds a look up right
after its CAS and lets the owner go on; without the lock it fails every time.

## Amendment (F.2: a traced test that has two processes, 2027-01-01)

`ConformanceRollbackTest>>testAllocationDomainRestoredAcrossARetry` leaves the list of compared pass traces
(`conformance/level0-trace-tests.toml`, F.2): 64 tests stay. In the gate of 0.11.1 its trace under the flag began with
`childAccepted`, and the oracle's with the region that the child makes. Its script orders neither.

The fork falls on the boundary of a quantum of 1 024 steps since the test case does a few steps more before the test
(`TestEnding`). Shown at seeds 1 to 4, both ways round: with one more round of a loop before the fork the library of 0.11.1
has the old order, and so has the library of 0.11.0 the new one; eleven longer loops leave the old order in both. Level 0
has no part in it: the program's own steps decide.
