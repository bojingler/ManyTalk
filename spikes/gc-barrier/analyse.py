#!/usr/bin/env python3
"""Reads the `A`, `B`, `CORES` lines of `gc-barrier` runs and prints the tables of RESULTS.md.

    analyse.py [--e-cores 0-3] [--layout L0 DIR ...] FILE...

FILE: a run's output, named `<layout>-<qos>-<run>.N.txt` by the hold driver (L0-p-1.1.txt), or use
--layout LAYOUT DIR to read every matching file of DIR. Part A: per lane the median over the runs
of the lane's median round, the difference per run against a baseline lane, and the range of that
difference over the runs. Part B: per distribution the median over the runs of each percentile,
the largest maximum, the mean of the means.
"""
import argparse
import collections
import re
import statistics
import sys
from pathlib import Path

STORE_FORMS = {"h0-load", "k-l1", "k-global", "k-cycle", "h-clear", "h-set", "h-cycle", "f-off", "f-imm", "f-new", "f-rec",
               "fi-off", "fi-imm", "fi-new", "fi-rec", "fence", "cas-ar", "cas-rlx"}
ACCESS_FORMS = {"c-off", "c-on", "c-hit", "v-no", "v-hit", "auth"}
ORDER = ["none", "h0-load", "k-l1", "k-global", "k-cycle", "h-clear", "h-set", "h-cycle", "f-off", "f-imm", "f-new", "f-rec",
         "fi-off", "fi-imm", "fi-new", "fi-rec", "c-off", "c-on", "c-hit", "v-no", "v-hit", "auth", "fence", "cas-ar", "cas-rlx"]
NOTES = {
    "none": "no barrier", "h0-load": "H0 loaded, no test (the interpreter's already-loaded word)",
    "k-l1": "K: kind byte, holder L1, test passes", "k-global": "K: holder global, slow path, no cycle",
    "k-cycle": "K: holder global, cycle on, record old+new",
    "h-clear": "H: H0 bit 6 clear (loads H0)", "h-set": "H: bit set, slow path, no cycle", "h-cycle": "H: bit set, cycle on, record",
    "f-off": "F: flag clear", "f-imm": "F: flag set, slow path, old immediate (early exit)", "f-new": "F: flag set, old ref, line New (filtered)",
    "f-rec": "F: flag set, old ref, recorded",
    "fi-off": "FI: flag clear", "fi-imm": "FI: flag set, old immediate", "fi-new": "FI: flag set, old ref, New line", "fi-rec": "FI: flag set, recorded",
    "c-off": "C: RELOC clear", "c-on": "C: RELOC set, target not selected", "c-hit": "C: selected, translated",
    "v-no": "V: value bit, not stale", "v-hit": "V: stale, translated", "auth": "ADR-002 check (hit)",
    "fence": "fence(SeqCst) per store", "cas-ar": "CAS AcqRel per store", "cas-rlx": "CAS Relaxed per store",
}
BASELINES = {"h-clear": "h0-load", "h-set": "h0-load", "h-cycle": "h0-load"}


def load(paths):
    """{(layout, qos): {run: {'A': {(shape, lane): (...)}, 'B': {name: (...)}, 'cores': ...}}}"""
    runs = collections.defaultdict(dict)
    for path in paths:
        m = re.match(r"(?:.*/)?([A-Z]\d)-([pe])-(\d+)\.(\d)\.txt$", str(path))
        if not m:
            print(f"skipped {path}", file=sys.stderr)
            continue
        layout, qos, run, _try = m.groups()
        one = {"A": {}, "B": {}, "CORES": {}, "META": {}}
        for line in Path(path).read_text().splitlines():
            f = line.split("\t")
            if f[0] == "A":
                shape, lane, form, med, p25, p75, ops, rd, wr, sum_, rounds = f[1:12]
                one["A"][(shape, lane)] = dict(form=int(form), med=float(med), p25=float(p25), p75=float(p75), ops=int(ops),
                                               rd=int(rd), wr=int(wr), sum=sum_)
            elif f[0] == "B":
                one["B"][f[1]] = dict(k=int(f[2]), n=int(f[3]), p50=int(f[4]), p90=int(f[5]), p99=int(f[6]), p999=int(f[7]),
                                      max=int(f[8]), mean=float(f[9]), extra=f[10] if len(f) > 10 else "")
            elif f[0] == "CORES":
                one["CORES"][f[2]] = f[3]
            elif f[0] == "META":
                one["META"][f[1]] = f[2]
        runs[(layout, qos)].setdefault(int(run), []).append(one)
    # Keep the last try of each run.
    return {k: {r: v[-1] for r, v in rs.items()} for k, rs in runs.items()}


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def part_a_table(runs, shape, lanes):
    """Rows: lane, its median over runs of ns per op, delta vs baseline (per the relevant count)."""
    cols = []
    for lane in lanes:
        vals = [one["A"].get((shape, lane)) for one in runs.values() if (shape, lane) in one["A"]]
        if not vals:
            continue
        ops, rd, wr = vals[0]["ops"], vals[0]["rd"], vals[0]["wr"]
        cols.append((lane, ops, rd, wr))
    if not cols:
        return ""
    out = ["| form and state | ns/op | Δ ns/op | Δ % | Δ per store or access (range over runs) | |", "|---|---:|---:|---:|---:|---|"]
    for lane, ops, rd, wr in cols:
        base = BASELINES.get(lane, "none")
        ns, base_ns, deltas = [], [], []
        for r, one in runs.items():
            a, b = one["A"].get((shape, lane)), one["A"].get((shape, base))
            if a is None or b is None:
                continue
            ns.append(a["med"] / a["ops"])
            base_ns.append(b["med"] / b["ops"])
            if lane in ACCESS_FORMS:
                denom = a["rd"] + a["wr"]
            elif lane in STORE_FORMS:
                denom = a["wr"]
            else:
                denom = a["ops"]
            deltas.append((a["med"] - b["med"]) / denom)
        m, mb, d = med(ns), med(base_ns), med(deltas)
        rng = f"{min(deltas):+.3f} to {max(deltas):+.3f}" if deltas else ""
        unit = "per access" if lane in ACCESS_FORMS else "per store" if lane in STORE_FORMS else ""
        pct = f"{(m - mb) / mb * 100:+.1f} %" if lane != base else ""
        ref = "" if base == "none" else f" (vs {base})"
        out.append(f"| {lane}: {NOTES.get(lane, lane)}{ref} | {m:.3f} | {m - mb:+.3f} | {pct} | {d:+.3f} {unit} ({rng}) | |")
    return "\n".join(out)


def part_a(all_runs, shapes):
    print("## Part A")
    for (layout, qos), runs in sorted(all_runs.items()):
        for shape, lanes in shapes:
            table = part_a_table(runs, shape, lanes)
            if table:
                print(f"\n### {layout}, QoS {qos}, {shape} ({len(runs)} runs)\n")
                print(table)
                cores = [one["CORES"].get(shape, "") for one in runs.values()]
                print(f"\nCores seen per run: {'; '.join(cores)}")


def part_b(all_runs):
    print("\n## Part B")
    for (layout, qos), runs in sorted(all_runs.items()):
        first = next(iter(runs.values()))
        names = list(first["B"])
        ns_unit = float(first["META"].get("ns_per_unit", "1.0"))
        quantum = float(first["META"].get("quantum_ns", "41.67"))
        print(f"\n### {layout}, QoS {qos} ({len(runs)} runs): readings are counter differences, "
              f"{ns_unit:.4f} ns per unit, in steps of the {quantum:.2f} ns quantum\n")
        print("| distribution | k | n per run | p50 | p90 | p99 | p99.9 | max (largest) | mean | p50 ns/event | p99 ns/event | p99.9 ns/event | max ns/event | extras |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|")
        for name in names:
            rows = [one["B"][name] for one in runs.values() if name in one["B"]]
            if not rows or rows[0]["n"] == 0:
                print(f"| {name} | {rows[0]['k'] if rows else '?'} | 0 | | | | | | | | | | | {rows[0]['extra'] if rows else ''} |")
                continue
            k = rows[0]["k"]
            p = lambda f: med([r[f] for r in rows])  # noqa: E731
            mx = max(r["max"] for r in rows)
            mean = med([r["mean"] for r in rows])
            per = (lambda v: v * ns_unit / k) if k > 1 else (lambda v: v * ns_unit)
            extra = rows[0]["extra"].replace("|", "/")
            print(f"| {name} | {k} | {rows[0]['n']} | {p('p50'):.0f} | {p('p90'):.0f} | {p('p99'):.0f} | {p('p999'):.0f} | {mx} | {mean:.2f} "
                  f"| {per(p('p50')):.1f} | {per(p('p99')):.1f} | {per(p('p999')):.1f} | {per(mx):.1f} | {extra[:60]} |")
        if len(names) > 3:
            print("\n(For k > 1 the ns columns are per event: batch ticks x tick / k; see What this does and does not say.)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="*")
    ap.add_argument("--layout", nargs=2, action="append", default=[], metavar=("LAYOUT", "DIR"))
    a = ap.parse_args()
    paths = [Path(f) for f in a.files]
    for layout, d in a.layout:
        paths += sorted(Path(d).glob(f"{layout}-*-*.?.txt"))
    all_runs = load(paths)
    store = ORDER
    load_side = ["none", "c-off", "c-on", "c-hit", "v-no", "v-hit", "auth"]
    part_a(all_runs, [("tight-store", store), ("tight-load", load_side), ("interp-tiled", store), ("interp-random", store)])
    part_b(all_runs)


if __name__ == "__main__":
    main()
