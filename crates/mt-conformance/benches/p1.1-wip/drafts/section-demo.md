**ADR-011's futures demo** (`sched_costs --runs 5 --only futures-demo`, the repeat at 19:46 over the
image the first run built, CPU 4.4 / 3.3; the first run, 18:44, was marked at its opening reading,
5.0 %, and agrees within 3 %): K independent futures from one producer, in batches, against the same
loops inline; medians of 3, the executors alternating run by run. In parentheses the M2 exit's
"after" column (ADR-011 Evidence) and, for the 10 µs futures, slice A7.3's re-run (ADR-018).

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 1 036 | 1 460 | 0.71× (0.71×) | 4.24 |
| | 1 worker | 1 013 | 1 425 | 0.71× (0.73×) | 4.12 (A7.3: 4.04) |
| | 2 workers | 1 024 | 771 | 1.33× (1.36×) | |
| | 4 workers | 1 028 | 438 | 2.35× (2.41×) | |
| | 8 workers | 1 024 | 511 | 2.00× (2.00×) | |
| | 15 workers | 1 013 | 525 | 1.93× (1.95×; A7.3 2.02×) | |
| 100 µs (10 000, 10 000) | reference | 1 023 | 1 069 | 0.96× (0.94×) | 4.6 |
| | 1 worker | 1 012 | 1 061 | 0.95× (0.94×) | 4.9 |
| | 4 workers | 1 015 | 271 | 3.75× (3.69×) | |
| | 8 workers | 1 018 | 149 | 6.83× (6.62×) | |
| | 15 workers | 1 013 | 96 | 10.55× (10.25×) | |
| 1 ms (1 000, 1 000) | reference | 1 035 | 1 024 | 1.01× (1.01×) | |
| | 1 worker | 1 023 | 1 020 | 1.00× (1.00×) | |
| | 4 workers | 1 027 | 261 | 3.93× (3.95×) | |
| | 8 workers | 1 035 | 136 | 7.61× (7.58×) | |
| | 15 workers | 1 041 | 86 | 12.10× (11.99×) | |

Unchanged since M2's exit: a future's explicit scheduling overhead — creation, settlement, one
`value` — is 4.1 µs on one worker and 4.2 µs on the reference executor (the 100 µs and 1 ms rows'
figures, a few ms over 10 000 and 1 000 futures, are within their clocks' noise), and 10 µs futures
from one producer peak near 2.4× on 4 workers: one producer creates a future every 4 µs.
