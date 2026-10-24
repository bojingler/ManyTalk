**Closed children** (`family_costs`' `recovery`, its repeat at 19:23, CPU 2.9 / 3.4 — the first run,
18:36, marked at its opening reading, 6.0 %, agrees within 4 % —, and `conflict`, 18:43, CPU 3.8 /
3.5), WS-F4.3's in parentheses: a re-execution under window 16 costs 13.6 µs beyond window 0 (13.8)
with no redo entries, 20.5 (20.2) with 16 and 113.6 (108.6) with 256; a doom costs the work it
discards and nothing measurable beyond it (−1, −9 and 8 ms with no redo entries, 6, −14 and −2 ms
with 64, within the runs' spread as before). Under full conflict, 50 000 bodies of 10 µs each
incrementing one counter, window 0 / window 16 take 684 / 1 335 ms on one worker (659 / 1 301), 887 /
996 on 4 (872 / 982) and 968 / 1 132 on 15 (959 / 1 142), the inline loop 515 ms (520): unchanged.
The witness (`witness`, 19:24, CPU 3.4 / 3.5): a verdict entry recorded 15.6 ns (15.6), dropped as a
duplicate 13.8 (16.0), a datum 3.4 (3.3), dropped 2.5 (2.5), D.2's items 3 and 2 per entry 0.55 and 3.5
(0.5, 3.5).
