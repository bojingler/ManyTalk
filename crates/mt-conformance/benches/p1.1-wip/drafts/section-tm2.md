**Reads at 1, 4 and 16 threads** (`tm_costs`' `readers`; the first run's section and its repeat
were marked at their opening reading, 8.5 and 6.0 %; from the second repeat, 19:46, after the
`ordinary` section, CPU 3.6 / 3.2), ns per read per thread, 78b3f1b's in parentheses:

| locations | 1 thread | 4 threads | 16 threads | 16 readers of one location |
|---|---:|---:|---:|---:|
| 1 000 bindings' `VALUE`, one SeqCst load | 5.01 (4.99) | 6.36 (6.42) | 21.90 (23.44) | 10.36 (10.02) |
| 1 000 `var` bindings, inline `OREC` | 7.10 (7.02) | 9.52 (9.16) | 27.16 (27.54) | 13.67 (12.41) |
| 125 region-0 objects × 8 slots, stripes | 7.25 (7.13) | 7.74 (7.47) | 15.01 (14.45) | 14.34 (14.18) |
| 1 000 `SharedStorage` cells | 20.05 (19.82) | 21.61 (20.45) | 40.48 (39.35) | 39.88 (38.69) |

Unchanged (an ordinary read, no attempt). **The false-sharing probe** (`false-sharing`, 18:17, CPU
3.5 / 3.5; `fixtures` 4.1 / 4.0), unchanged too: neighbouring `var` bindings 7.3, 55.3, 47.9, 108.5
and 154.0 ns per write at 1, 2, 4, 8 and 15 writers (7.6, 55.1, 47.5, 106.3, 158.5), on lines of
their own 6.7 to 12.8 (6.7 to 12.2); one class's neighbouring class-side slots 7.1 to 1 546.3 (7.2 to
1 536.7), separate objects 7.0 to 13.1 (7.2 to 12.9); the kernel image's fixtures 7.8 → 50.4 ns for
three writers of `TransactionRegionZeroBindings` (7.5 → 69.1) and 7.9 → 121.7 for
`TransactionRegionZeroClassSide`'s slots (7.8 → 129.9).
