# ADR-007: Rust dependency policy

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to
005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks),
its transaction design stays Proposed until M5; open questions as recommended"); its amendment for
ADR-024, a third crate that may hold `unsafe`, `mt-platform` (D52), accepted as built on 2026-11-02
(D53); that crate's macOS and Linux functions by D94 (ADR-032 D.8; the note of 2026-11-12),
`signal` by D127 (ADR-035 C.3; the note of 2026-11-20), and its use by `manytalk serve` by D134
(ADR-035 D.3; the second note of 2026-11-21) — for `SIGHUP` too by D139 (slice WS-K38), no
function added (the note of 2026-11-24) —, and `mmap` and `munmap` by D130 (ADR-032 D.8; the note of
2026-11-21); and its amendment for ADR-036 by D164 (1) and (5) — a fourth crate that may hold
`unsafe`, `mt-jit`, `mt-core`'s stack type and `mt-platform`'s executable memory on macOS — built by
slice WS-J1a (the note of 2026-12-02), and on Windows by slice WS-J2a (the note of 2026-12-04);
and, its amendment for the first third-party crates of the shipped program,
those of the tooling crate `mt-trust`, by TESSERA's decisions T67 and T68 (2026-12-24)
Date: 2026-10-17

## Context

The VM is a long-lived runtime whose correctness is argued from a specification. Third-party
crates add supply-chain surface, compile time and semantics we do not control. Some tooling
(property testing, model checking, benchmarking) is nevertheless far better than anything we
would write ourselves.

## Decision

- **Toolchain**: stable channel pinned by `rust-toolchain.toml`; edition 2024; the workspace
  `rust-version` is the stable release current at project start (1.99) and is raised
  deliberately, never implicitly.
- **Runtime crates** (`mt-core`, `mt-heap`, `mt-values`, `mt-ledger`, `mt-authority`,
  `mt-process`, `mt-sched`, `mt-bytecode`, `mt-interp`, `mt-facilities`, `mt-tx`, since ADR-036
  (slice WS-J1a) `mt-jit`, and since ADR-024 `mt-platform`, a dependency of `mt-net` and
  `mt-sched` on Windows alone and, since ADR-032 D.8 (D94), of `mt-heap` and `manytalk` on every
  platform, and since the note of 2026-12-28 of `mt-core`):
  **std only** as normal dependencies. Work-stealing deques, atomics, hashing and the like are
  written in the repository with tests.
- **Tooling crates** (`mt-syntax`, `mt-compiler`, `mt-net`, `mt-boot`, `manytalk`): std by
  default; a third-party crate may be added by amending this ADR with the crate, version, reason
  and the alternative rejected. Candidates already anticipated: none for M0–M1 (the CLI parses
  its own arguments; the web server is written in ManyTalk over `mt-net`'s byte primitives).
  *Amended 2026-12-24 (TESSERA, slice tessera-hood-trust; T67, T68):* one more tooling crate,
  `mt-trust`, and the only one that names third-party crates: the last section.*
- **A crate of the tests** (2027-01-01): `mt-scratch`, std only, the directories that tests work in. It is named in
  `[dev-dependencies]` alone, so the program doesn't hold it and `deny.toml`'s list, which is the program's, doesn't name it.
- **Dev-dependencies** (tests, benches): allowed without amendment from this list —
  `proptest` (property tests), `loom` (concurrency model checking), `criterion` (benchmarks),
  `stateright` (model checking of protocols). Anything else requires an amendment.
- **`unsafe`**: denied workspace-wide by lint; `mt-core`, `mt-heap`, `mt-platform` and, since
  ADR-036 (slice WS-J1a), `mt-jit` opt in at crate level, and every `unsafe` block carries a
  `// SAFETY:` comment. Other crates may not use
  `unsafe`; they reach a platform's functions through `mt-platform`'s safe wrappers (the
  administrator's decision D52, ADR-024; the note of 2026-11-01 below).
  *Note 2026-10-17 (ADR-011 A.2):* no change in M2 — `mt-sched`'s work deque is a
  `Mutex<VecDeque<Pid>>` behind `push/pop/steal`; a Chase–Lev deque, if the 16-core soak shows
  the lock, needs an amendment of this record for the one `unsafe` module `mt-sched::deque`.*
  *Note 2026-10-17 (ADR-011 A.2, slice 2):* the shared heap keeps every new `unsafe` inside
  `mt-heap`, each block with its `// SAFETY:` comment:
  - the construction of `Box<[AtomicU64]>` from a zeroed `Box<[u64]>` (`space`; identical layout,
    one allocation, reconstructed once);
  - the atomic class table built the same way over five-word slots (`classes`);
  - the lent roots of the safepoint handshake (`handshake::Lent`): a raw `*mut dyn Roots` that
    a parked worker publishes and keeps valid by staying inside the lending call until the round
    is released;
  - the byte view (`SharedHeap::body_bytes`, `SharedHeap::byte_view`'s block until slice WS-T0):
    a byte object's body words read as the `&[u8]` of its length, which `SharedHeap::bytes` and,
    since slice WS-T0, `SharedHeap::bytes_there` answer (at a place whose stamp the call checks
    first: read in this heap while no round of the handshake was open, and none opened since).
    The block predates this list's later notes; slice WS-T0 named it here (2026-12-01) and added
    no `unsafe`.
  No other crate uses `unsafe`; the work deque is still a mutex.*
  *Note 2026-11-01 (ADR-024, the administrator's decision D52; slices WS-N1.1 and WS-N1.3):* a third
  crate opts in, `mt-platform`, which holds Windows' foreign calls behind safe wrappers and is
  empty off Windows but for its documentation. It stays std only, with hand-written declarations
  in `unsafe extern "system"` blocks linked with `kind = "raw-dylib"` (no import library, no
  `windows-sys`), so the policy gains no normal dependency. Its `unsafe` items, each with its
  `// SAFETY:` comment:
  - the six foreign functions it declares — `ProcessPrng` (`bcryptprimitives`), `GetFileType`,
    `VirtualAlloc` and `VirtualFree` (`kernel32`), `WSAPoll` and `WSAGetLastError` (`ws2_32`) —,
    each called in one block of a safe wrapper: `fill_random` (the entropy, ADR-024 B.1),
    `file_type` (standard input's kind, B.2), `wait_readable` (a socket's readability, B.12) and
    `Reservation` (`new`, `commit_to` and its drop: the heap's semispaces, B.6);
  - the slice `Reservation::committed_words` lends over the committed prefix of the reservation
    as `&[AtomicU64]` (aligned, committed, reached only as atomics while the reservation lives);
  - `Reservation`'s `Send` and `Sync`;
  - in a test, a socket borrowed as a handle for `GetFileType`.

  `mt-net`, `mt-heap` and `manytalk` depend on it for Windows alone and hold no Windows `unsafe`:
  `mt-heap`'s list above is unchanged, its Windows semispaces reaching their words through the
  reservation's slice (WS-N1.3). `timeBeginPeriod` joins the crate only if slice WS-N2.1's timer
  probe asks for it (ADR-024 B.8).*
  *Note 2026-11-02 (ADR-025 "Amendments", the platform study by the administrator's decision D54;
  slice WS-P3.1):* two foreign functions join `mt-platform` behind the measuring feature
  `timer-period` alone, compiled into no shipped build: `timeBeginPeriod` and `timeEndPeriod`
  (`winmm`, linked with `kind = "raw-dylib"` as the others are), each called in one block of the
  safe wrapper `TimerPeriod` — `begin` and its drop —, which asks Windows for a 1 ms system timer
  for the process that holds it, the study's variant V3. `manytalk` and, for its bench
  `platform_costs`, `mt-conformance` forward the feature and depend on the crate for Windows alone;
  no default build compiles it, and `scripts/check.sh` lints it with `--all-features` for both
  Windows targets. D52's condition for a shipped call — WS-N2.1's probe, which asked for none —
  stands.* *Note 2026-11-03 (ADR-025's amendment "placement", H.4 and H.10; slice WS-P3.7):* no
  foreign function joins `mt-platform`. Behind the measuring feature `placement` alone, compiled
  into no shipped build, its `Reservation` is a type of its own that lends its words from an offset
  past a 2 MiB boundary while one is set (`set_reservation_offset`): it reserves 2 MiB and the
  offset more with the same `VirtualAlloc` and `VirtualFree`, commits page by page from the lent
  start and lends its committed words as the default's do, each call and the lent slice in one block
  with its `// SAFETY:` comment; the default build's `Reservation` stays as it is, re-exported as
  `DefaultReservation` beside it in that build. `mt-heap`'s feature `placement` forwards to it on
  Windows and adds, behind the same feature, the zeroed arm's offset (`space/words.rs`): the lent
  slice built once from a leaked `Box<[AtomicU64]>` (a pointer `add` within the allocation and the
  slice's `as_ref`), the box rebuilt once in the drop, and the words' `Send` and `Sync`, each with
  its `// SAFETY:` comment. No default build compiles either; `scripts/check.sh` lints both, the
  Windows arm with `--all-features` for both Windows targets.*
  *Note 2026-11-04 (ADR-026 B.4, the administrator's decision D62, question 5; slice WS-N3.2):* six
  foreign functions join `mt-platform`'s shipped ones, all of `kernel32`, declared by hand and
  linked with `kind = "raw-dylib"` as the others are — `CreateWaitableTimerExW`, `CreateEventW`,
  `SetWaitableTimer`, `SetEvent`, `WaitForMultipleObjects` and `CloseHandle` —, each called in one
  block of the safe wrapper `HighResolutionTimer` (its module `windows/timer.rs`: `new`, `wait`,
  `signal` and its drop) with its `// SAFETY:` comment, and the wrapper's `Send` and `Sync` (kernel
  handles belong to the process, not to a thread): the wait of the scheduler's timer thread on
  Windows. `mt-sched` joins the crates that depend on `mt-platform` for Windows alone and holds no
  `unsafe` of its own. No normal dependency is added.*
  *Note 2026-11-06 (ADR-027 B.1 (ii), the administrator's decision D69; slice WS-N4.1):* one
  `unsafe` block joins `mt-platform`, no foreign function. The reservation carves the heap's chunks
  off a bump pointer of its own (`Reservation::carve`: the commit up to the carve's end and a step
  beyond, then one compare-and-swap of the pointer, retried as ADR-024 D.4 point 5 asks) and lends
  the words below it, `carved_words`, the block: its `// SAFETY:` comment states that every word
  below the pointer lies in the committed prefix — every value the pointer holds was stored by a
  carve's compare-and-swap after the carve's words were committed, or by a reset (zero) —, and
  committed pages stay until the drop. `committed` and `committed_words` are `#[inline]` (ADR-026
  B.1 (c)), and the measuring build `placement`'s reservation gains the same from its lent start.
  `mt-heap` reaches the carved words through a view on Windows alone, in safe code; its list above
  and the CLI's are unchanged, and no normal dependency is added.*
  *Amended 2026-11-12 (ADR-032 E.3; slice WS-R1P.3, the decommit WS-R1P.4 wrapped):* "committed
  pages stay until the drop" no longer holds for the pages above the bump pointer.
  `Reservation::decommit_from`, an `unsafe` method, gives them back (`VirtualFree` with
  `MEM_DECOMMIT`): it refuses carved words above its bytes and lowers the committed prefix by a
  release store before it decommits, so `carved_words` still lends committed words alone and
  `committed_words` names no decommitted page; its contract — no slice lent over the words above
  is used, and no other thread commits or carves, until they are committed again — is the
  caller's. `mt-heap` calls it in one `unsafe` block (`space.rs`'s `words::decommit`, through
  `Space::give_back`) for the idle semispace after its reset, between rounds: the mutators carve
  and store into the active semispace alone, only a collection's copy carves the idle one, no
  view of it lives between rounds, and a collection's leader cancels and joins the give-back
  (copy thread 0's work between rounds, `mt_heap`'s `background`) before it opens its round
  (the review's M2); the heap's drop joins it before the reservation is released. The comments of
  `carved_words`, `committed_words`, the `committed` field and the type say so. Off Windows the
  give-back is `madvise` (`mt_platform::give_back`), whose words read their value or zero
  afterwards, under the same argument.*
  *Note 2026-11-12 (ADR-032 D.8, the administrator's decision D94, question 13 "all"; slice
  WS-R1P.4):* `mt-platform` is no longer empty off Windows. The foreign functions D94 approved join
  it, each declared by hand, called in one `unsafe` block of a safe wrapper with its `// SAFETY:`
  comment, and each optional — where a call fails, the wrapper answers D.8's `std`-only fallback:
  - macOS (`unsafe extern "C"`, from `libSystem`, which every executable links): `sysctlbyname`
    (`hw.memsize` for `physical_memory`, `hw.physicalcpu` and `hw.perflevel0.physicalcpu` for
    `topology`; else `/usr/sbin/sysctl -n` run as a process), `pthread_set_qos_class_self_np`
    (a copy thread's `QOS_CLASS_USER_INTERACTIVE`, `ThreadPlacement`; else the system places it)
    and `madvise` (`give_back`'s `MADV_FREE_REUSABLE`, `take_back`'s `MADV_FREE_REUSE`; else
    the pages stay);
  - Linux (`unsafe extern "C"`, from the C library): `sched_setaffinity` (a copy thread pinned to
    its processor; else placement `none`) and `madvise` (`MADV_DONTNEED`); the memory, the
    cgroup's limit, the processors allowed and the cores by L3 slice are read from `/proc` and
    `/sys` as files, no foreign function;
  - Windows (`kernel32`, `kind = "raw-dylib"`): `GlobalMemoryStatusEx` and
    `QueryInformationJobObject` (the physical memory and a Job Object's limit),
    `GetLogicalProcessorInformationEx` and `GetActiveProcessorCount` (the cores, L3 slices and
    groups; else a count over `available_parallelism`), `SetThreadGroupAffinity` (a copy thread in
    either processor group, through its `JoinHandle`'s handle) and `VirtualFree` with
    `MEM_DECOMMIT` (`Reservation::decommit_from`, and the measuring build `placement`'s, an
    `unsafe fn` whose contract — no slice lent over the words above the bound is used and no other
    thread commits or carves until they are committed again — its caller keeps: slice WS-R1P.3
    states the heap's argument and amends the note of 2026-11-06).

  No slice is lent and no `Send` or `Sync` is added. The crate stays `std` only — no `libc`, no
  `windows-sys` —, `mt-heap` and `manytalk` depend on it on every platform and hold no new
  `unsafe` for it, and no normal dependency is added. The Linux module is compiled where it runs:
  the release machine has no Linux target installed (adding one is the administrator's to approve),
  so its text was type-checked and linted there in a copy with the `cfg`s swapped, then built,
  linted (`cargo clippy --workspace --all-targets`) and tested on the administrator's Linux machine
  by the same slice on 2026-11-12; the parsers it leans on are portable and tested on fixtures
  everywhere.* *Note 2026-11-13 (ADR-032 D.3, D.4, D.8; the administrator's decision D97; slice
  WS-R1P.4):* Linux's `madvise` takes a second advice, `MADV_HUGEPAGE`, over the count-up's scratch
  heap alone (`advise_huge_pages`, called before anything touches its two semispaces; never the
  session's heap): the same function D94 approved, so no function is added, and a refusal leaves the
  pages small (D.8's fallback); elsewhere it advises nothing. `current_processor` reads the calling
  thread's processor from `/proc/thread-self/stat` as a file on Linux, for the copy threads' order
  around the leader (ADR-032 D.3's amendment), and answers `None` elsewhere: Windows' answer,
  `GetCurrentProcessorNumberEx`, is not among the functions approved. `topology` no longer reads
  macOS's `hw.perflevel0.physicalcpu` (the review's m3: nothing counted the performance cores).
  *Note 2026-11-13 (ADR-032 D.3, D.8; the administrator's decision D98; slice WS-R1P.6):* the
  administrator: "Ok for GetCurrentProcessorNumberEx on Windows." One foreign function joins
  `mt-platform`'s shipped ones on Windows: `GetCurrentProcessorNumberEx` (`kernel32`, declared by
  hand and linked with `kind = "raw-dylib"` as the others are), called in one block of the safe
  wrapper behind `current_processor` with its `// SAFETY:` comment. It fills a `PROCESSOR_NUMBER` on
  the caller's frame (4 bytes, its size asserted in a test) and cannot fail; its group and number
  are the processor's in the topology's records. So `current_processor` answers on Windows too, and
  the copy threads' order is made around the leader's processor there as on Linux; the previous
  note's "Windows' answer … is not among the functions approved" no longer holds. Without the
  function the order would be the plain one (ADR-032 D.8's row). No other function, no slice, no
  `Send` or `Sync` and no dependency is added.*
  *Note 2026-11-18 (ADR-033 B.4, B.8, the administrator's decision D101; slice WS-Z0):* one `unsafe`
  block joins `mt-heap`'s list, in the never-shipped test build `barrier-verify` alone
  (`barrier_verify::record`): the store site's recorder dereferences the `*const WorkerSlot` its
  thread-local holds beside the heap's number (a raw pointer and a number, so that the site's
  access neither allocates nor registers a destructor; B.4: the out-of-line path may not
  allocate), and only when that number is the storing heap's: numbers are never reused and a heap
  keeps every slot it made until it drops, so the slot is alive while the heap is borrowed. The
  shipped build compiles none of it; no function, no `Send` or `Sync` and no dependency is added.*
  *Note 2026-11-19 (ADR-034 A.9, C.4, C.5; slice WS-RC3):* no foreign function joins
  `mt-platform`. `ReservedTable<T: Atomics>` holds a `Reservation` and lends its committed prefix
  as whole elements of `T`, never as words: two `unsafe` items, each with its `// SAFETY:` comment —
  the slice `committed_elements` lends (aligned for `T`, inside the committed bytes, reached only
  as `T`'s atomics, each valid at zero, `Atomics`' contract) and `decommit_from`, an `unsafe fn`
  whose contract is `Reservation::decommit_from`'s; its `Send` and `Sync` are derived. In
  `mt-heap`, on Windows' reservation arm, the compaction's side tables decommit through it in one
  block (`compact::Table::decommit`, an `unsafe fn`), and `SideTables::give_back` became an
  `unsafe fn` on every platform — inside a collection's pause, no other thread using the tables,
  no borrow of them used after the call —, its callers' blocks stating that argument. No
  dependency is added.*
  *Note 2026-11-19 (ADR-024's section "Windows' processor groups for the workers", B.0's amendment;
  slice WS-N5):* `SetThreadGroupAffinity`, approved by D94 for the copy threads, also gives a
  parallel executor's worker its whole processor group, in the measuring build `worker-groups` alone
  (the administrator's decision D123, 2026-11-20): no `unsafe` block is added — `pin_thread`'s
  call moved into the safe wrapper `set_group_affinity`, which `pin_thread` now calls too, with its
  `// SAFETY:` comment (the handle the `JoinHandle` keeps open, a `GROUP_AFFINITY` on the caller's
  frame); the Windows system module has seven blocks before and after. No function, no
  slice, no `Send` or `Sync` and no dependency is added; macOS and Linux set nothing.*
  *Note 2026-11-20 (ADR-035 C.3, the administrator's decision D127; slice WS-MC1b):* the
  administrator chose "Approve `signal` (Recommended)". One foreign function joins `mt-platform`'s
  shipped ones on macOS and Linux: `signal` (`unsafe extern "C"`, from `libSystem` and the C
  library, which every Unix executable links already), behind the safe wrapper `on_termination`
  (`signals.rs`), so that `SIGINT` and `SIGTERM` set a flag of the caller's and `manytalk mcp`
  stops cleanly within Claude Code's window. Two `unsafe` blocks, each with its `// SAFETY:`
  comment: the call of `signal`, which takes a signal number and the address of an `extern "C"`
  handler that lives for the process and reads no memory of this process; and the handler's store,
  through a pointer an `AtomicPtr` holds — null, or the address of the `'static AtomicBool` the
  wrapper was given, which lives for the rest of the process —, an atomic load and an atomic
  store, neither allocating, locking nor calling the C library, so async-signal-safe. `signal`
  has BSD semantics on macOS and on glibc and musl: the handler stays installed, and an
  interrupted read is restarted. Nothing is added on Windows, where Claude Code closes a stdio
  server's standard input instead (the wrapper answers `false`). No slice, no `Send` or `Sync` and
  no dependency is added.*
  *Note 2026-11-21 (ADR-032 D.8, the administrator's decision D130; slice WS-K30):* the
  administrator chose "Allow mmap/munmap (Recommended)". Two foreign functions join
  `mt-platform`'s shipped ones on macOS and Linux: `mmap` (anonymous, private, readable and
  writable) and `munmap` (`unsafe extern "C"`, from `libSystem` and the C library), behind the safe
  type `Mapping` (`mapping.rs`): `n` fresh words, zero until written, lent as `AtomicU64`s and
  returned when the value is dropped — the heap's semispaces alone, and the loader's from-space,
  a space too; on other systems, Windows among them, the type is the global allocator's zeroed
  allocation (D.8's fallback), which only the measuring build `zeroed-semispaces` takes there. A
  mapping the system refuses is an error, the caller's refused reservation (ADR-032 E.9), never a
  fallback. The `unsafe` items, each with its `// SAFETY:` comment: the call of `mmap` (an
  anonymous mapping at an address the system chooses, which replaces nothing), the call of
  `munmap` (an `unsafe fn` whose contract — the range a call of `mmap` made, not yet returned and
  reached by nothing afterwards — the drop keeps), the slice the type lends through `Deref` (its
  own words until the drop, atomics read through shared borrows alone), the plain `&mut [u64]`
  view `words_mut` lends while the value is borrowed alone (the loader's decode), and `Send` and
  `Sync`, as `Box<[AtomicU64]>`'s; the fallback's `alloc_zeroed` and `dealloc` calls. The
  declarations hold on macOS and on Linux's x86-64 and AArch64 (`MAP_ANONYMOUS` 0x20, a 64-bit
  `off_t`), the systems the type maps on; Linux elsewhere takes the fallback (the review's n3). A
  failed `munmap` is ignored, never a panic in the drop: the pages stay mapped and nothing reaches
  them (n2). In `mt-heap` the default arm adds no `unsafe`; the measuring build `placement` lends
  its offset words from a `Mapping` (its blocks were the allocator's before), with one new block,
  `plain_mut`'s view of its lent words as `u64`s for the loader's decode, its drop's block that
  rebuilt a box gone; and on Windows' reservation arm one block views the loader's plain words as
  `u64`s for its decode, where `Space::over`'s cast of the loader's vector stood. No dependency is
  added.*
  *Note 2026-11-21 (ADR-035 D.3, the administrator's decision D134; slice WS-MC3b):* the
  administrator chose "Remove files on signal (Recommended)". No foreign function joins
  `mt-platform`: `manytalk serve` uses D127's `signal` too, so that `SIGINT` and `SIGTERM` remove
  the token files it wrote before the process ends as the signal ended it before. `signals.rs`
  gains three uses of the same function, each its own `unsafe` block with its `// SAFETY:`
  comment: `signal(sig, SIG_IGN)` and then the handler, unless the answer was `SIG_IGN`
  (`on_termination_unless_ignored`: a signal the process started ignoring stays ignored), and
  `signal(sig, SIG_DFL)` (`end_by`, which then sends the signal to the process by `/bin/kill`, a
  process, not a foreign call — `kill` and `raise` stay undeclared); each takes a signal number
  and a disposition or the address of the `extern "C"` handler that lives for the process. The
  handler now makes two atomic stores, the signal's number and the flag, still allocating,
  locking and calling nothing. Nothing is added on Windows, where a console's Ctrl-C still ends
  the process (`SetConsoleCtrlHandler` would be a new foreign function, outside D127's scope). No
  slice, no `Send` or `Sync` and no dependency is added.*
  *Note 2026-11-24 (ADR-035 C.3, C.5, D.3; the administrator's decision D139, "Approve SIGHUP
  (Recommended)"; slice WS-K38):* no foreign function and no `unsafe` block joins `mt-platform`.
  D127's `signal` is called for a third signal, `SIGHUP` (1 on macOS and Linux, a closed
  terminal), beside `SIGINT` and `SIGTERM`, which D127's and D134's rows name. The calls of
  `install` and `install_unless_ignored` are now one helper's, `catch`, which both share for the
  three numbers — `signal(sig, SIG_IGN)` first where an ignored signal stays ignored (every signal
  for `serve`, `SIGHUP` for `mcp` too: D139's "`nohup` keeps it ignored"), then the handler —,
  two blocks where there were three, their `// SAFETY:` comments as before — a signal number and
  the address of the same handler, or `SIG_IGN` —; `restore_default`'s block takes `SIGHUP`'s
  number too, and the handler still makes its two atomic stores. `manytalk mcp` stops cleanly on
  `SIGHUP`; `manytalk serve` removes its token files and ends by `SIGHUP` (`end_by`, `/bin/kill
  -HUP`); in both an ignored one stays ignored. On Windows
  nothing changes yet: D139 also approved `SetConsoleCtrlHandler` (`kernel32`) for a console's
  Ctrl-C, Ctrl-Break and closed window, its handler only setting the host loop's flag, to be built
  and tested in slice WS-MC4's Windows visit (its design in ADR-035's notes of slice WS-K38); that
  slice adds it to this list with its note.*
  *Note 2026-11-25 (ADR-035 C.5, D.3; slice WS-RJ3):* no foreign function and no `unsafe` block
  joins `mt-platform`. `descriptor_limit`, the soft limit on the process's open descriptors that
  bounds the connections a served port lets wait for their request, reads the `Max open files`
  row of `/proc/self/limits` as a file on Linux and runs `/bin/sh -c 'ulimit -n'` as a process on
  macOS and the other POSIX systems (a child inherits its parent's limits) — `getrlimit` stays
  undeclared —; on Windows, which counts no socket against such a limit, it answers `None`. The
  tests set a limit the same way, through `/bin/sh`. No dependency is added.*
  *Note 2027-01-02:* `make_room_for_descriptors` adds none either. Linux enlarges a process's table
  of open descriptors at 64, 128, 256, 512 and 1,024, and where the process has several threads,
  each that needs a place then waits until every processor of the machine has passed a quiet state.
  On a machine with 128 processors at a load of 325 that took up to 5.3 s; with one thread, or with
  a table made large before, it took nothing. So the program makes it large before its first thread,
  for what may hold many connections: `serve`, `mcp`, and `run`, which a TESSERA node is. The safe
  `try_clone_to_owned` of the standard input does it, in 0.1 ms at the usual limit of 1,024, and in
  0.2 ms at a higher one.*
  *Note 2026-11-25 (ADR-035 C.3, C.5, D.3; the administrator's decision D139; slice WS-MC4):* one
  foreign function joins `mt-platform`'s shipped ones on Windows, `SetConsoleCtrlHandler`
  (`kernel32`), declared by hand in an `unsafe extern "system"` block linked `kind = "raw-dylib"`
  in the Windows module's `console.rs`, behind the Windows arms of `on_termination` and
  `on_termination_unless_ignored`. Two `unsafe` blocks, each with its `// SAFETY:` comment: the
  call, once per process, with the address of an `extern "system" fn(u32) -> i32` that lives for
  the process and TRUE; and the handler's store through the `AtomicPtr` that holds null or the
  `'static` flag's address, as the POSIX handler's. The handler, on the thread the system makes for
  each event, makes the same two atomic stores — Ctrl-C and Ctrl-Break meaning `SIGINT`, the window
  closed `SIGHUP` —, answers TRUE for those three and FALSE for logging off and shutting down, and
  for a closed window sleeps up to 4 s for the host's own exit before it answers; it allocates
  nothing, takes no lock, writes nothing and never panics. `end_by`'s Windows arm exits with
  `0xC000013A`, no foreign call. No slice, no `Send` or `Sync` and no dependency is added.*
  *Note 2026-11-27 (ADR-035 J.8; slice WS-W2):* no foreign function and no `unsafe` block joins
  `mt-platform`. `make_owner_only_dir`, which makes the change journal's directory its user's
  alone wherever a project lies, sets mode 0700 through std on POSIX; on Windows it runs the
  system's programs as processes, from `%SystemRoot%\System32`, without a console window (std's
  `creation_flags`) and under a time limit, as `descriptor_limit` runs `ulimit -n`:
  `whoami /user /fo csv /nh`, whose output names the user's SID; `icacls` to read the DACLs
  (`/save`, SDDL whatever the language), to set the directory's exactly (`/inheritance:r /grant:r`
  with the user, `SYSTEM` and the Administrators, full control each, inherited by what it holds,
  then `/remove` and `/remove:d`, or `/restore` of the three entries' SDDL where a SID cannot be
  named), to make the user the owner of it all (`/setowner /T`, never `/C`, under which a failure
  answers 0) and to reset what inside holds an entry of its own (`/reset /T`), links as links
  (`/L`), once no link or junction inside is found by std's directory walk; and, only when
  setting the ACL fails, Windows PowerShell's `System.IO.DriveInfo` for the file system's name
  (FAT and exFAT hold no ACL). `SetNamedSecurityInfoW`, `GetVolumeInformationW` and the token's
  calls stay undeclared. `dacl_of` and `security_of` (`Get-Acl`, the owner too) read them back for
  the tests. No dependency is added.*

  *Amended 2026-12-03 (TESSERA, slice tessera-hood-clock, H13; T43, T46):* the administrator chose
  "Approve all three (Recommended)". Three foreign functions join `mt-platform`'s shipped ones, in
  a module of their own, `clock.rs`, behind one safe wrapper, `continuous_micros`: microseconds
  since the machine's boot on a monotonic clock that keeps counting while the machine sleeps, a
  lease holder's timer (ADR-T01 F row H13; TESSERA's Appendix A), which Rust's `Instant` is not
  on macOS (`CLOCK_UPTIME_RAW`) nor on Linux (`CLOCK_MONOTONIC`). On macOS `clock_gettime` with
  `CLOCK_MONOTONIC` (6), and on Linux the same function with `CLOCK_BOOTTIME` (7), one declaration
  in an `unsafe extern "C"` block, from `libSystem` and the C library — on 64-bit Linux alone,
  whose `timespec` is two 64-bit fields, as macOS's is; on Windows `QueryInterruptTime` from the
  api set `api-ms-win-core-realtime-l1-1-1`, linked with `kind = "raw-dylib"` as the others are —
  not from `kernel32`, which Microsoft's page names but whose Windows 11 build does not export it
  (on the administrator's Windows machine, 2026-12-03, every binary linking it failed to load,
  `STATUS_ENTRYPOINT_NOT_FOUND`; `KernelBase.dll` and the api sets `-l1-1-1` and `-l1-1-2` export
  it). The slice adds two `unsafe` blocks, both in `clock.rs`, one per arm, each with its
  `// SAFETY:` comment — the call with a `timespec`, the call with a `u64`, each on the caller's
  frame and lent for the call alone —, apart from `code_region.rs`'s five (ADR-036's notes of slice
  WS-J1a). A failed call (`clock_gettime`'s -1), 32-bit Linux and every other system answer
  `None`, and the primitive `clockContinuousMicros` fails: T46's safe direction, no lease granted
  on a clock that is not there. `QueryInterruptTime` cannot fail; `GetTickCount64`, which counts
  sleep too, stays undeclared. "A dependency of `mt-net` and `mt-sched` on Windows alone" (the
  runtime crates' item above) no longer holds for `mt-net`: it depends on `mt-platform` on every
  platform — no cycle, `mt-platform` depending on nothing internal — and still holds no `unsafe`;
  `mt-sched` alone depends on it for Windows alone. Both foreign arms have run: on the
  administrator's Linux machine (2026-12-03 00:37, the slice's d95fb647, whose Linux arm is
  unchanged since) and on the administrator's Windows machine (02:07, 9266fdb9, linking the api
  set), the clock's tests in `mt-platform` and `mt-net`, `mt-net`'s `sync_net`, clippy and
  `SystemClockTest` under both executors passed (ADR-T01's notes of slice tessera-hood-clock). No
  slice is lent; no `Send` or `Sync` and no dependency is added.*

  *Amended 2026-12-24 (TESSERA, slice tessera-hood-nofollow; T48):* the data directory's files are
  opened without following a link at any moment, which `std` cannot do: it opens by whole paths, and
  its `fs::Dir` is unstable (issue 120426) and lists nothing. Eight foreign functions join
  `mt-platform`'s shipped ones on macOS and 64-bit Linux, from the C library, in a module of their
  own, `dir.rs`, behind the safe type `Dir`: `openat`, `mkdirat`, `renameat`, `unlinkat`,
  `fdopendir`, `readdir`, `closedir` and the address of `errno` (`__error`, `__errno_location`),
  which alone tells the end of a listing from its failure. The module holds eleven `unsafe` blocks,
  each with its `// SAFETY:` comment; descriptors are owned by `std`'s `OwnedFd`, and no pointer
  leaves the module. Unlike the wrappers before it, `Dir` has no `std`-only fallback: a call that
  fails is the operation's failure, since the fallback would be the gap it closes. On Windows no
  function is added: `std` opens a directory as itself (`FILE_FLAG_OPEN_REPARSE_POINT`) and refuses
  others its removal while it is open. On other systems nothing opens. The alternative, `rustix`,
  has the Unix half in safe Rust; it would be a dependency of a crate that has none, for eight
  declarations.*

  *Amended 2026-12-24 (TESSERA, slice tessera-hood-trust; T69):* a ninth function joins them in
  `dir.rs`, `geteuid`, the process's effective user, which `std` does not answer: a key directory is
  refused unless it is that user's own. It takes nothing and cannot fail, so it is declared
  `safe fn` in the `unsafe extern "C"` block and adds no `unsafe` block. The owner and the mode come
  from `std`'s `metadata` of the open directory. On Windows `standing` answers that it does not
  know.*

  *Amended 2026-12-24 (TESSERA, slice tessera-carrier; ADR-T01 F row H7):* one wait for the first of
  many sockets, which `std` cannot do: it waits on one socket at a time, under that socket's own
  timeout. One foreign function joins `mt-platform` on macOS, Linux and the other Unixes, `poll` from
  the C library, in the module `sockets.rs` behind the safe type `SocketSet`, in one `unsafe` block
  with its `// SAFETY:` comment. A set borrows its sockets, so none is closed while the system looks
  at it, and `poll` keeps no pointer. `nfds_t` is `unsigned long` on Linux and `unsigned int`
  elsewhere; the structure and the two events asked for are the same on every Unix. On Windows no
  function is added: `WSAPoll`, declared since D52, now takes a table of any length
  (`poll_sockets`), and `wait_readable` calls it with one entry, so the number of blocks there stays.
  `kqueue` and `epoll` were not taken: their cost does not grow with the sockets that are idle, but
  they are two mechanisms, each with a state in the system to be kept in step with the handle table.
  ADR-T01's notes of the slice hold what a pass over 1,024 idle connections costs. No `Send` or
  `Sync` and no dependency is added.*

  *Amended 2027-01-01 (ADR-036 C.6; slice WS-JL):* the JIT's region on Linux on x86-64, in `code_region.rs` beside macOS's and Windows'. Seven functions of the C
  library join `mt-platform` there: `memfd_create`, `ftruncate`, `fallocate`, `getrlimit`, `mmap`, `munmap` and `madvise`, each in one `unsafe` block with its `// SAFETY:` comment; the file's
  descriptor is `std`'s `OwnedFd`. Where one fails, the region is refused and the session runs interpreted. No `Send` or `Sync` and no dependency is added.*

  *Note 2026-12-02 (ADR-036 B.10, C.4; the administrator's decision D164, questions 1 and 5; slice
  WS-J1a):* the JIT adds `unsafe` in three places, and no dependency:
  - **`mt-jit`**, a fourth crate that opts in at crate level (a runtime crate, std only, over
    `mt-core`, `mt-bytecode`, `mt-heap`, `mt-authority`, `mt-process` and `mt-platform`): the entry
    into compiled code (`Jit::run`: the session's trampoline taken as an `unsafe extern "C"`
    function and called, one block; the runtime's trait object's lifetime erased for the shim, one
    block) and the `extern "C"` shim compiled code calls for `createBlock`
    (`helper_create_block`, an `unsafe fn` whose contract compiled code keeps: the context's raw
    pointer, then the process's and the runtime's, turned back into references, two blocks); in its
    tests, five blocks — published code called, a record's tag byte read, and the store into the
    published region that must fault (W^X, in a child process). The entry is sound whatever the
    runtime does: `Jit::run` enters only where the top frame is a method or block activation with
    the code's temporaries at the entry's `pc` and exactly the operand depth the code's analysis
    gives there, after reserving the code's deepest point; compiled code reaches an object's words
    only through `rt_slot`'s check and below the space's allocated top, whatever the word in hand;
    after the runtime's call the shim checks the frame and its operands, reserves the value stack's
    room again and takes the addresses afresh, the heap's view borrowing the heap it names (the
    independent review's must-fixes of 2026-12-02, each with its test). `mt-interp` implements the
    crate's safe trait `Runtime` and holds no `unsafe`;
  - **`mt-core`** uses its allowance for the first time, in one module, `stack` (`Stack<T: Copy>`,
    the stacks' type): a `Vec`'s parts taken back (`Vec::from_raw_parts`), the element `push`
    writes and `pop` reads, `extend_from_slice`'s copy, the slices `Deref` lends, six blocks, and
    `Send` and `Sync` as a `Vec<T>`'s, each with its `// SAFETY:` comment, one block more in a test;
  - **`mt-platform`**'s executable memory on macOS on arm64 (`code_region.rs`, `CodeRegion`): five
    foreign functions of `libSystem`, declared by hand in an `unsafe extern "C"` block — `mmap`
    (readable, writable and executable with `MAP_JIT`, beside D130's readable and writable
    mapping), `munmap`, `pthread_jit_write_protect_supported_np`, `pthread_jit_write_protect_np` and
    `sys_icache_invalidate` —, five blocks, each in a safe wrapper whose contract keeps W^X (a write
    only above the published part, the calling thread's protection off for the copy alone, the
    copy the standard library's) and coherence (a publication makes its range coherent). Elsewhere
    the region is refused, no function declared: Windows' (`CreateFileMappingW`, `MapViewOfFileEx`,
    `UnmapViewOfFile`, `FlushInstructionCache`, `GetProcessMitigationPolicy`) are slice J2's note
    (built by slice WS-J2a: the note of 2026-12-04).
  `mt-heap` adds no `unsafe`: its `JitView` takes the addresses compiled code reads by safe code,
  as `mt-interp` and `mt-process` do. No other `Send` or `Sync` and no normal dependency is
  added.*
  *Note 2026-12-02 (ADR-036 B.6, B.10, A.4; slice WS-J1b):* compiled sends and returns, the code
  table shared by the workers and the region's flush add `unsafe` in the two places J1a opened,
  and no dependency:
  - **`mt-jit`**: the entry (`Jit::run`, the same two blocks); the shims' common part (`parts`, an
    `unsafe fn` whose contract compiled code keeps: the context's raw pointer, then the process's,
    the runtime's and the worker's JIT's, turned back into references, two blocks) and the two
    shims compiled code calls through the helper trampoline, `helper_create_block` and
    `helper_send` (`unsafe extern "C" fn`s, one block each); the flush's rewind of the region
    (`Region::try_rewind`, one block, taken only when every worker's flag "executing compiled
    code" reads clear after the flush count advanced, both sides sequentially consistent, so that no
    thread runs or will run the bytes it takes back). Seven blocks and three `unsafe fn`s where J1a
    had four and one; its tests keep their five. The entry stays sound whatever the runtime does:
    compiled code jumps only to addresses of the crate's own tables (the code table's records,
    the worker's inline caches, its continuations — a frame record names a continuation by the
    send site's ordinal, never by an address), pushes a frame record only within the capacity it
    checks, returns only after checking the caller's length and room against its continuation's,
    and reads the code table's methods through a borrow of the weak array's words
    (`mt_heap::Heap::jit_body`, safe code);
  - **`mt-platform`**: `CodeRegion::rewind`, an `unsafe fn` without a block (its contract: no
    thread executes the bytes it takes back until they are written and published anew), two blocks
    in its test.
  `mt-core`, `mt-heap`, `mt-process`, `mt-interp` and `manytalk` add none.*
  *Note 2026-12-04 (ADR-036 C.3, C.4, B.7, J2; slice WS-J2a):* the x86-64 half adds `unsafe` in
  `mt-platform` alone, and no dependency:
  - **`mt-platform`**'s executable memory on Windows (`code_region.rs`): seven foreign functions of
    `kernel32`, declared by hand with `raw-dylib` as ADR-024's are — `GetCurrentProcess`,
    `GetProcessMitigationPolicy` (the ACG test), `CreateFileMappingW`, `MapViewOfFileEx` (twice:
    the writable and the executable view), `CloseHandle`, `FlushInstructionCache` and
    `UnmapViewOfFile` —, nine blocks in the safe wrappers J1a's macOS arm has, under the same
    contract: W^X by views (written through the writable view alone, above the published part;
    executed through the other, never writable), coherence at each publication. Windows on arm64
    compiles them and refuses the region before any call (B.9). Two Windows tests add a block each:
    one reads the executable view back, the other, in a child process, turns the process's
    Arbitrary Code Guard on (`SetProcessMitigationPolicy`, declared in the test alone) before
    asking for a region;
  - **`mt-jit`** adds no block: the x86-64 templates and the encoder are safe code writing bytes,
    entered through J1a's entry and shims unchanged (Microsoft's x64 convention is what
    `extern "C"` means on `x86_64-pc-windows-msvc`); its Windows test of the special selectors
    calls published code as the arm64 test does (its two blocks). `Reservation::carved_address`
    gives `mt-heap`'s safe `JitView` the address of the reservation's bump pointer as an integer,
    so that `mt-heap` adds none.*
  *Note 2026-12-04 (ADR-036's notes of slice WS-J2b; the review of b404578b):* the region's
  unwind data on Windows on x86-64 adds two `kernel32` functions to `mt-platform`'s
  `code_region.rs`, `RtlAddFunctionTable` and `RtlDeleteFunctionTable` (`raw-dylib`, x86-64
  alone), in three blocks: `CodeRegion::register_unwind`, an `unsafe fn` (its caller vouches that
  the table describes the region's frames truly, as Windows' unwinder trusts it), calls the
  registration's wrapper, itself an `unsafe fn` around the import; the drop removes the table
  before unmapping. `mt-jit` adds one block, `Region::new`'s call of `register_unwind` with the
  table `compile_x64::unwind_data` built (safe code writing bytes), and three in its Windows
  test, which walks the stack as Windows' unwinder does — `RtlCaptureContext`,
  `RtlLookupFunctionEntry`, `RtlVirtualUnwind`, declared in the test alone. The ACG test's second
  path (error 1655) adds none. No dependency.*
  *Note 2026-12-29 (ADR-003's amendment "the storage of large stacks comes from the system"; the
  administrator's decision D261):*
  `Mapping`, which D130 allowed for the semispaces, serves the storage of a process's large stacks as well, on
  macOS and Linux, and `mt-core` depends on `mt-platform` for it, its first dependency on another crate.
  `mt-platform` depends on none, so no cycle arises. No foreign function is added. The `unsafe` items, each
  with its `// SAFETY:` comment: in `mt-platform`, `Mapping::from_raw`, an `unsafe fn` without a block (its
  contract: the words that `into_raw` answered, given once); in `mt-core`'s `stack.rs`, the mapping made whole
  again in the drop, and the copy of the elements into new storage.*
- **Auditing**: `cargo tree` is reviewed when a dependency changes; a `cargo deny` configuration
  is added once the first third-party normal dependency lands. *It landed on 2026-12-24 (the last
  section): `deny.toml`.*

## Consequences

- Early milestones write a few things by hand (argument parsing, a Chase–Lev deque, SHA-1 for
  the WebSocket handshake lives in the corpus) in exchange for a fully auditable runtime.
- Dependency decisions are visible in version control as ADR amendments.

## Note (ADR-035; slice WS-MC1a, 2026-11-20): the MCP endpoint adds no dependency

The image's MCP endpoint (`corpus/Mcp-Server`, ADR-035 C.1) is corpus code over the corpus's own
`Json`: JSON-RPC, both eras of the protocol, the tool table and the workspaces are Smalltalk, and
no crate, no MCP SDK and no JSON library is added. The carriers that follow (WS-MC1b's standard
input and output, WS-MC3's HTTP) move lines and bytes in the host's existing crates.

## Note (ADR-033; slice WS-FC1, 2026-11-22): the frozen code region adds no dependency

The frozen code region (ADR-033 stage C, `--gc-frozen-code on`) is a mapping of the region's words
taken from `mt_platform::Mapping`, the semispaces' own since the administrator's decision D130
(slice WS-K30), and Rust code in `mt-heap`: no crate and no foreign function is added. Windows'
arm (slice WS-FC2) will take the reservation the semispaces take there (ADR-024 B.6).

## Amendment (TESSERA's decisions T67 and T68; slice tessera-hood-trust, 2026-12-24): the trust suite's crates

TESSERA's security layer (its §6.5, suite `TS-1`; ADR-T01 F row H8) needs post-quantum and classical
signatures, a hybrid key exchange, authenticated encryption and TLS 1.3. Writing these ourselves would
be the greater risk, so third-party crates enter the shipped program for the first time. The
administrator decided which (T67) and that every `manytalk` links them, rather than a build of its
own behind a feature that every check would build twice (T68).

**One crate names them.** `crates/mt-trust` alone depends on third-party crates; `manytalk` depends
on it, and no crate of the runtime does. The interpreter's `trustVerify` reaches the algorithms
through the host (`mt_interp::Host::trust_verify`) and `mt-net`'s pool runs the rest as functions
the host hands it, so both stay `std`-only. `mt-trust` forbids `unsafe`.

**The direct dependencies**, each with `default-features = false`:

| Crate | Features | What for |
|---|---|---|
| `rustls` 0.23.49 | `std` | the TLS 1.3 carrier (TESSERA §6.5.4), over a provider of our own |
| `ml-kem` 0.3.8 | `zeroize` | the post-quantum half of the group X25519MLKEM768 (FIPS 203) |
| `ml-dsa` 0.1.3 | `alloc`, `rand_core`, `zeroize` | the post-quantum half of the composite signature (FIPS 204) |
| `slh-dsa` 0.2.0 | `zeroize` | the trust root's signature, SLH-DSA-SHA2-192s (FIPS 205) |
| `x25519-dalek` 3.0.0 | `static_secrets`, `zeroize` | the classical half of the group |
| `ed25519-dalek` 3.0.0 | `fast`, `zeroize` | the classical half of the composite, and the carrier's certificate |
| `aes-gcm` 0.11.1 | `aes`, `zeroize` | the carrier's one cipher suite |
| `hkdf` 0.13.0, `hmac` 0.13.0, `sha2` 0.11.3 | `zeroize` where there is one | the key schedule and the enrollment code (edition 16, R9.5) |
| `zeroize` 1.9.2 | `alloc` | private keys and secrets overwritten after use |

**What was refused.**

- *`rustls` over `aws-lc-rs`*, better proven: it needs a C compiler on every target and a C cross
  toolchain for the Windows lints; its pages show no SLH-DSA; and signing with a context, which the
  composite needs, is in its unstable part. *`ring`*: C and assembly as well.
- *`libcrux`*, partly formally verified: versions 0.0.x, and four advisories against its ML-DSA in
  2026. *`graviola`*: no ML-DSA.
- *`rustls-rustcrypto`* as the provider: a pre-release that warns against production use. Ours is one
  module of `mt-trust`. *`rcgen`* for the certificate: `ring` by default, for a page of DER.
- *`getrandom`*: entropy is `mt_net::entropy`'s, the operating system's by ADR-007's own wrappers.

**The weak point.** The pages of `ml-kem`, `ml-dsa` and `slh-dsa` each say that they were never
independently audited. A forged machine signature or a broken channel key needs the classical half
broken as well, so a flaw in one of the first two does not open the system by itself. The trust root's
signature has no second half; its key signs seldom and is kept off the machines. Known answers of the
standards run in `mt-trust`'s tests, and TESSERA's test peer over OpenSSL is a second implementation.

**The closed list.** Beside those eleven these are linked, all from crates.io, and nothing else may
be: `aead` 0.6.1, `aes` 0.9.4, `block-buffer` 0.12.3, `cfg-if` 1.0.5, `cipher` 0.5.3, `cmov` 0.5.4,
`const-oid` 0.10.3, `cpubits` 0.1.1, `cpufeatures` 0.3.2, `crypto-common` 0.2.2, `ctr` 0.10.1,
`ctutils` 0.4.9, `curve25519-dalek` 5.1.0, `der` 0.8.3, `digest` 0.11.3, `ed25519` 3.0.0,
`ghash` 0.6.0, `hybrid-array` 0.4.16, `inout` 0.2.6, `keccak` 0.2.4, `kem` 0.3.0, `libc` 0.2.191 (of
our targets on arm64 macOS alone), `module-lattice` 0.2.7, `num-traits` 0.2.19, `once_cell` 1.21.4,
`pkcs8` 0.11.0, `polyval` 0.7.3, `rand_core` 0.10.1, `rustls-pki-types` 1.16.0,
`rustls-webpki` 0.103.17, `sha3` 0.12.0, `shake` 0.1.0, `signature` 3.0.0, `spki` 0.8.1,
`sponge-cursor` 0.1.0, `subtle` 2.6.1, `typenum` 1.20.1, `universal-hash` 0.6.1, `untrusted` 0.9.0
and `zerocopy` 0.8.63. The build alone runs `autocfg` 1.5.2, `curve25519-dalek-derive` 0.1.1 (on
x86-64 alone), `proc-macro2` 1.0.107, `quote` 1.0.47, `rustc_version` 0.4.1, `semver` 1.0.28,
`syn` 2.0.119, `unicode-ident` 1.0.27 and `zerocopy-derive` 0.8.63. No crate holds or builds C code.
All are under MIT, ISC or BSD-3-Clause, or offer MIT; `unicode-ident` asks for Unicode-3.0 as well.

**Where the list is kept, and what holds it.**

- `Cargo.lock` holds the exact versions and checksums.
- `tools/third_party_crates.toml` lists the crates of each release target with their licence texts.
  `tools/third_party_notices.py crates` writes it, and `combined --check`, in `scripts/check.sh`,
  fails while it differs from `cargo tree`; so no dependency changes unseen.
- `deny.toml` is `cargo deny`'s configuration: licences, sources, the crates by name, advisories. A
  test of the tools keeps its names equal to the recorded ones.

**The rule for a change and for advisories.** A crate added, removed or updated is an amendment of
this section, in the same commit as `Cargo.lock`, the recorded crates, `deny.toml` and the notices.
Versions do not move by themselves. The advisories (RustSec, through `cargo deny check advisories`)
are read before every release and when one is published against a crate of the list. A fix that
concerns us is a new `Cargo.lock` and a release of ManyTalk, since a shipped binary cannot be mended
otherwise; an advisory that does not concern us is entered in `deny.toml` with its reason.

**What it costs**, measured 2026-12-24 on an Apple M-series Mac with other work running: the release
binary grows from 7 728 496 to 8 034 800 bytes (4 %), and a clean `cargo build --release -p manytalk`
from 40 s to 52 s. `cargo tree -p manytalk -e normal,build` names 59 third-party crates on arm64
macOS, x86-64 Linux and x86-64 Windows and 58 on arm64 Windows, where it named none; a clean machine
downloads about 5 MB of them before its first build.
