# ManyTalk's releases

A line for each. The [CHANGELOG](../../CHANGELOG.md) has what changed and the known limits, and
[SECURITY.md](../../SECURITY.md#supported-versions) which versions are supported: the latest series alone. The archives are on
[GitHub](https://github.com/bojingler/ManyTalk/releases), for macOS and Windows, and from 0.12 on
[for Linux](installing.md#the-archive-for-linux) too.

| Release | Date | What it brought |
|---|---|---|
| 0.1 | 2026-10-28 | The reference language (M0 to M7): processes on many cores over one heap, actors, structured execution, transactions, the in-image compiler and the browser |
| 0.2 | 2026-11-02 | Windows; restricted Level 0 behind `--level0` (M8); weak references |
| 0.2.1, 0.2.2 | 2026-11-06, 2026-11-07 | The platform levers: a faster release build; Windows' timer and heap access |
| 0.3 | 2026-11-10 | Broader Level 0 behind `--level0=broad` (M9) |
| 0.4 | 2026-11-17 | The parallel copying collector |
| 0.5 | 2026-11-21 | Sliding compaction; application projects |
| 0.6 | 2026-11-26 | The frozen code region; the MCP commands as a preview |
| 0.7 | 2026-11-29 | [Claude Code with a running image](claude-code.md), the MCP commands released |
| 0.8 | 2026-12-07 | A baseline JIT under the parallel executor ([ADR-036](../maintain/adr/ADR-036-jit.md)) |
| 0.8.1 | 2026-12-09 | The kernel library's first round (`ScaledDecimal`, `Bag`, `SortedCollection`, `Random`, `Point`); the size audit's fixes |
| 0.8.2 | 2026-12-18 | A process-local young space behind `--low-latency`; the idle trigger; builds and loads at application size |
| 0.9 | 2026-12-23 | Large images: the symbol table and the method dictionaries hashed (image format 2, [ADR-038](../maintain/adr/ADR-038-symbol-interning.md), [ADR-039](../maintain/adr/ADR-039-method-cache-and-hashed-method-dictionaries.md)); a low-space signal |
| 0.9.1 | 2026-12-23 | Cleanups run whole and a cancelled process stays cancelled; time limits answer beside a cleanup that never ends; rare memory defects of earlier releases fixed |
| 0.9.2 | 2026-12-24 | Regions refuse allocation once sealed or handed over; a transaction stays consistent when a borrow returns; comparing deep or shared values neither crashes nor stalls |
| 0.9.3 | 2026-12-25 | A `^` in a nested block of a parallel task signals an error instead of ending the task as succeeded; shared storage lent on returns to its lender alone; waiting accesses are woken and keep their turn |
| 0.10 | 2026-12-27 | The new Foundation Specification, as a draft: restarts and answer plans, supervised children, a task scope that its owner cancels; stricter rules for transactions, cleanups and cancellations ([ADR-040](../maintain/adr/ADR-040-restarts-and-their-transfers.md), [ADR-041](../maintain/adr/ADR-041-restart-offers.md)); image format 3 |
| 0.10.1 | 2026-12-28 | Repairs of 0.10.0: nothing of an unfinished transaction or of another process gets out by a name or a restart; a method's name may begin with any letter; very large projects start |
| 0.10.2 | 2026-12-28 | Repairs of 0.10.1: a recursion without an end and a number too large for the heap end their own process, and no longer the whole program |
| 0.11 | 2026-12-31 | [TESSERA](../../tessera/README.md), objects that three machines keep together, as an experiment in the repository; a part of a shared collection can be lent; secured connections to other machines for `run`; many repairs; image format 4 |
| 0.11.2 | 2027-01-01 | Four repairs. With Claude Code, files that were changed outside come into the image only after your yes, and Claude asks before it replaces a method that came with a new class. A process no longer loses, very rarely, what the runtime knows of its storage. And a TESSERA home stays usable, and carries no request out twice, where the lead changes or a node runs out of memory within a request |
| 0.11.3 | 2027-01-02 | What you save in the browser, or what Claude saves, is in a file afterwards, and in one alone, or the save says that it isn't. In the earlier versions a method could be gone after the next start, or stand in two files so that the project did not start: with categories that name another package, packages whose names begin alike, a class whose name differs from another's in capitals alone, and after a crash. And projects with thousands of classes start in seconds |
| 0.11.1 | 2027-01-01 | Repairs of 0.11.0: a unit of which a part is lent no longer goes to an actor; a TESSERA group no longer falls silent after its leading machine has changed; `run` and the browser lose no output, no warning and no result |
