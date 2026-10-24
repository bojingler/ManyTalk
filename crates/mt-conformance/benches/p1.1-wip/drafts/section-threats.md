- **A bench's first section** (pass 1): its opening reading met, again and again, the system's
  bustle after `cargo bench` started the bench and after the bench wrote its image (5 to 10 % for
  two seconds) — the repeats passed the image the bench had built (`--image`), and since this
  slice every bench settles before its first section (`support::settle`: the readings polled until
  one is below 5 %, at most 60 s; `sched_costs` and `gc_costs` again after their image). A
  section's closing reading can likewise meet the kernel reclaiming what a large process held:
  `gc_costs`' heap runs its largest graph first.
- **Other agents** (pass 1): WS-A11.1 and WS-B6.3 built, tested and measured beside this slice under
  the same lock; a group waited up to 25 minutes for a quiet reading, and one debug test started
  during a held lock (19:56–20:20, the `contexts` repeat's closing reading, marked).
- **`gc_costs`' heaps** are built by the invoker alone and collected with the other workers idle:
  the rows measure the copy and the stop of idle workers, not a stop under load (ADR-011: 4.9 µs
  for 16 allocating workers); the objects are 144 bytes because `manytalk run`'s step budget (200
  million) bounds what one worker can build, and a pause per MB depends on the objects' size.
- **`gc_costs`' roots** are traced outside a collection, each source alone, with a visitor that
  counts; inside a collection the visitor copies, so the trace's share of a pause is its walk plus
  the copy of what it reaches, which the pause column holds.
- **`sched_costs`' establishments** are the creator's loop while the children run and settle on
  three other workers: the creator's cost under that contention (the ledger's, the scheduler's
  locks), not an establishment in isolation.
