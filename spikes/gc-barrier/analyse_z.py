#!/usr/bin/env python3
"""Reads the `A` (shape `z-store`), `B` (`z.handin.*`), `S`, `ZC`, `SC` and `META` lines of
`gc-barrier --part zs` runs and prints the tables of RESULTS.md section 12 and the costs that
ADR-033 D.1 needs (slice WS-Z2, ADR-033 D.3).

    analyse_z.py --machine NAME [--layout L0 DIR] [--layout L1 DIR] [--tsv FILE] [--header] [FILE...]

FILE: a run's output, named `<layout>-<qos>-<run>.<try>.txt` by the hold drivers (L0-p-1.1.txt); the
last try of each run is kept. Every Δ is computed per run (the lane's median round minus its
baseline's, divided by the stores) and then the median over the runs is taken, the range of the
runs beside it. `--tsv` appends the costs, one row each, tab-separated, to FILE (`--header` writes
the header line first).
"""
import argparse
import collections
import re
import statistics
import sys
from pathlib import Path

NOTES = {
    "none": "no barrier: the loop's own cost",
    "f-off": "the marking flag's test alone, clear (B.6's pre-write half)",
    "g-old": "filter, value first: the value not young (an old reference)",
    "g-yh": "filter, value first: a young value into a young holder",
    "g-rec": "filter, value first: recorded, one word, through the thread-local, one-entry filter",
    "g-rec2": "the same, a holder of more than 256 slots: two words",
    "g-rep": "the same, repeated stores into one old slot: the one-entry filter hits",
    "gh-old": "filter, holder first: the value not young",
    "gh-yh": "filter, holder first: a young holder",
    "gh-rec": "filter, holder first: recorded",
    "g1-old": "filter as one comparison: the value not young",
    "g1-yh": "filter as one comparison: a young holder",
    "g1-rec": "filter as one comparison: recorded",
    "gn-rec": "no one-entry filter: recorded, one word",
    "gn-rec2": "no one-entry filter: two words",
    "gn-rep": "no one-entry filter: repeated stores into one old slot (each appends)",
    "gr-rec": "context in a register (B.7): recorded, one word",
    "gr-rec2": "context in a register: two words",
    "gr-rep": "context in a register: repeated stores, the filter hits",
    "cc-old": "conditional card mark: the value not young",
    "cc-yh": "conditional card mark: a young holder",
    "cc-mark": "conditional card mark: a card byte stored",
    "ck-mark": "checked card mark: the card tested, stored only when clean",
    "cu": "unconditional card mark, for scale",
    "gf-old": "combined site (flag clear, filter): the value not young",
    "gf-yh": "combined site: a young holder",
    "gf-rec": "combined site: recorded",
}
ORDER = list(NOTES)
SHARE = ["none", "g-rec", "g-rec-own", "cc-mark", "ck-mark", "cu"]
# Records a buffer of 1 024 words holds before its hand-in (`idx + 2 > 1024`): 1 023 one-word
# records, 512 two-word ones.
PER_BUFFER = {1: 1023, 2: 512}


def load(paths):
    """{layout: {run: {'A': {lane: (med, n)}, 'S': {(k, lane): (med, max, min)}, 'B': {...}, ...}}}"""
    runs = collections.defaultdict(dict)
    for path in paths:
        m = re.match(r"(?:.*/)?([A-Z]\d)-([pe])-(\d+)\.(\d)\.txt$", str(path))
        if not m:
            print(f"skipped {path}", file=sys.stderr)
            continue
        layout, _qos, run, attempt = m.groups()
        one = {"A": {}, "S": {}, "B": {}, "ZC": {}, "SC": {}, "META": {}, "try": int(attempt)}
        for line in Path(path).read_text(errors="replace").splitlines():
            f = line.split("\t")
            if f[0] == "A" and len(f) > 11 and f[1] == "z-store":
                one["A"][f[2]] = (float(f[4]), int(f[9]))
            elif f[0] == "S" and len(f) > 8:
                one["S"][(int(f[1]), f[2])] = (float(f[4]), float(f[5]), float(f[6]))
            elif f[0] == "B" and f[1].startswith("z.handin"):
                one["B"][f[1]] = dict(k=int(f[2]), n=int(f[3]), p50=int(f[4]), p90=int(f[5]), p99=int(f[6]),
                                      p999=int(f[7]), max=int(f[8]), mean=float(f[9]), extra=f[10] if len(f) > 10 else "")
            elif f[0] == "ZC":
                one["ZC"][f[1]] = " ".join(f[2:])
            elif f[0] == "SC":
                one["SC"][int(f[1])] = " ".join(f[2:])
            elif f[0] == "META":
                one["META"][f[1]] = f[2]
        if not one["A"] and not one["S"]:
            print(f"no part z or s in {path}", file=sys.stderr)
            continue
        prev = runs[layout].get(int(run))
        if prev is None or prev["try"] < one["try"]:
            runs[layout][int(run)] = one
    return runs


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def delta(runs, lane, base="none"):
    """Per run (lane − base) ns per store; (median, min, max, median ns/store of the lane)."""
    ds, ns = [], []
    for one in runs.values():
        a, b = one["A"].get(lane), one["A"].get(base)
        if a is None or b is None:
            continue
        ds.append((a[0] - b[0]) / a[1])
        ns.append(a[0] / a[1])
    if not ds:
        return None
    return med(ds), min(ds), max(ds), med(ns)


def diff(runs, x, y):
    """Per run (x − y) ns per store, median, min, max."""
    ds = []
    for one in runs.values():
        a, b = one["A"].get(x), one["A"].get(y)
        if a is not None and b is not None:
            ds.append((a[0] - b[0]) / a[1])
    return (med(ds), min(ds), max(ds)) if ds else None


def handin(runs):
    """(median p50, median p90, median p99, median mean) ns per hand-in, over the runs."""
    rows = []
    for one in runs.values():
        for name, b in one["B"].items():
            unit = float(one["META"].get("ns_per_unit", "1.0"))
            rows.append((b["p50"] * unit / b["k"], b["p90"] * unit / b["k"], b["p99"] * unit / b["k"],
                         b["mean"] * unit / b["k"]))
    if not rows:
        return None
    return tuple(med([r[i] for r in rows]) for i in range(4))


def share(runs, k, lane):
    """(median over runs of the threads' median, of the maximum, Δ of the median against `none`)."""
    m, x, d = [], [], []
    for one in runs.values():
        s, b = one["S"].get((k, lane)), one["S"].get((k, "none"))
        if s is None:
            continue
        m.append(s[0])
        x.append(s[1])
        if b is not None:
            d.append(s[0] - b[0])
    return (med(m), med(x), med(d)) if m else None


def share_diff(runs, k, x, y):
    """Per run (x − y) of the threads' median ns per store at k: (median, min, max)."""
    ds = []
    for one in runs.values():
        a, b = one["S"].get((k, x)), one["S"].get((k, y))
        if a is not None and b is not None:
            ds.append(a[0] - b[0])
    return (med(ds), min(ds), max(ds)) if ds else None


def fmt(v, sign=True):
    if v is None or v != v:
        return ""
    return f"{v:+.3f}" if sign else f"{v:.3f}"


def tables(all_runs, machine):
    lays = [l for l in ("L0", "L1") if l in all_runs]
    r0 = all_runs.get("L0") or next(iter(all_runs.values()))
    meta = next(iter(r0.values()))["META"]
    print(f"### Tight store loop, {machine} ({', '.join(f'{l}: {len(all_runs[l])} runs' for l in lays)}; "
          f"{meta.get('arch', '?')}, {meta.get('logical_cpus', '?')} logical processors)\n")
    print("| lane: what it is | L0 ns/store | L0 Δ | range L0 | L1 Δ | range L1 |")
    print("|---|---:|---:|---|---:|---|")
    for lane in ORDER:
        c = {l: delta(all_runs[l], lane) for l in lays}
        if c.get("L0") is None:
            continue
        d0 = c["L0"]
        d1 = c.get("L1")
        r1 = f"{d1[1]:+.3f} to {d1[2]:+.3f}" if d1 else ""
        print(f"| {lane}: {NOTES[lane]} | {d0[3]:.3f} | {d0[0]:+.3f} | {d0[1]:+.3f} to {d0[2]:+.3f} | "
              f"{fmt(d1[0]) if d1 else ''} | {r1} |")
    print("\nWhat each slot did in the last run (`ZC`, L0):\n")
    last = r0[max(r0)]
    for lane in ORDER:
        if lane in last["ZC"]:
            print(f"- `{lane}`: {last['ZC'][lane]}")
    print(f"\n### The hand-in alone, {machine} (batches of 64; ns per hand-in)\n")
    print("| layout | p50 | p90 | p99 | mean |")
    print("|---|---:|---:|---:|---:|")
    for l in lays:
        h = handin(all_runs[l])
        if h:
            print(f"| {l} | {h[0]:.2f} | {h[1]:.2f} | {h[2]:.2f} | {h[3]:.2f} |")
    ks = sorted({k for runs in all_runs.values() for one in runs.values() for (k, _) in one["S"]})
    if ks:
        print(f"\n### Sharing shape, {machine}: k threads into neighbouring holders (ns per store, per thread)\n")
        print("| k | form | L0 median thread | L0 Δ against `none` at k | L0 slowest thread | L1 median thread | L1 Δ |")
        print("|---:|---|---:|---:|---:|---:|---:|")
        for k in ks:
            for lane in SHARE:
                s0 = share(all_runs.get("L0", {}), k, lane)
                s1 = share(all_runs.get("L1", {}), k, lane) if "L1" in all_runs else None
                if not s0:
                    continue
                d0 = "" if lane == "none" else fmt(s0[2])
                d1 = "" if (lane == "none" or not s1) else fmt(s1[2])
                print(f"| {k} | {lane} | {s0[0]:.3f} | {d0} | {s0[1]:.3f} | {fmt(s1[0], False) if s1 else ''} | {d1} |")
        print("\nCores seen (`SC`, the last L0 run):\n")
        for k in ks:
            if k in last["SC"]:
                print(f"- k = {k}: {last['SC'][k]}")


def costs(all_runs, machine):
    """The rows D.1 reads: (machine, layout, cost, ns, unit, range, derivation)."""
    out = []
    for lay, runs in sorted(all_runs.items()):
        def row(cost, v, unit, how):
            if v is None:
                return
            rng = f"{v[1]:+.3f}..{v[2]:+.3f}" if len(v) > 2 and v[1] == v[1] else ""
            out.append((machine, lay, cost, f"{v[0]:.3f}", unit, rng, how))
        n = delta(runs, "none")
        if n:
            out.append((machine, lay, "store.baseline", f"{n[3]:.3f}", "ns/store", "", "none: the loop's own cost"))
        for lane, cost in [("g-old", "site.value_not_young"), ("g-yh", "site.holder_young"),
                           ("g-rec", "site.recorded"), ("g-rec2", "site.recorded_two_words"),
                           ("g-rep", "site.repeat_filtered"), ("gh-old", "site.holder_first.value_not_young"),
                           ("gh-yh", "site.holder_first.holder_young"), ("gh-rec", "site.holder_first.recorded"),
                           ("g1-old", "site.one_compare.value_not_young"), ("g1-yh", "site.one_compare.holder_young"),
                           ("g1-rec", "site.one_compare.recorded"), ("gf-old", "combined.value_not_young"),
                           ("gf-yh", "combined.holder_young"), ("gf-rec", "combined.recorded"),
                           ("f-off", "flag_test_alone"), ("cc-old", "card.conditional.value_not_young"),
                           ("cc-yh", "card.conditional.holder_young"), ("cc-mark", "card.conditional.marked"),
                           ("ck-mark", "card.checked.marked"), ("cu", "card.unconditional")]:
            d = delta(runs, lane)
            row(cost, d[:3] if d else None, "ns/store", f"{lane} - none")
        row("record", diff(runs, "g-rec", "g-yh"), "ns/record", "g-rec - g-yh (hand-in amortised, 1/1023)")
        row("record.two_words", diff(runs, "g-rec2", "g-yh"), "ns/record", "g-rec2 - g-yh (hand-in amortised, 1/512)")
        row("record.no_one_entry_filter", diff(runs, "gn-rec", "g-yh"), "ns/record", "gn-rec - g-yh")
        row("record.repeat_no_filter", diff(runs, "gn-rep", "g-yh"), "ns/record", "gn-rep - g-yh")
        row("record.repeat_filter_hit", diff(runs, "g-rep", "g-yh"), "ns/store", "g-rep - g-yh")
        row("thread_local_lookup", diff(runs, "g-rec", "gr-rec"), "ns/record", "g-rec - gr-rec")
        row("record.context_in_register", diff(runs, "gr-rec", "g-yh"), "ns/record", "gr-rec - g-yh")
        h = handin(runs)
        if h:
            out.append((machine, lay, "handin", f"{h[0]:.3f}", "ns/hand-in", "", "z.handin.k64 p50 / 64"))
            out.append((machine, lay, "handin.mean", f"{h[3]:.3f}", "ns/hand-in", "", "z.handin.k64 mean / 64"))
            r = diff(runs, "g-rec", "g-yh")
            if r:
                out.append((machine, lay, "record.without_handin", f"{r[0] - h[0] / PER_BUFFER[1]:.3f}", "ns/record", "",
                            "record - handin / 1023"))
        ks = sorted({k for one in runs.values() for (k, _) in one["S"]})
        for k in ks:
            for lane in SHARE:
                s = share(runs, k, lane)
                if s:
                    out.append((machine, lay, f"share.k{k}.{lane}", f"{s[0]:.3f}", "ns/store", "",
                                f"median thread; slowest {s[1]:.3f}; vs none at k {s[2]:+.3f}"))
            row(f"share.k{k}.shared_stack", share_diff(runs, k, "g-rec", "g-rec-own"), "ns/store",
                "g-rec - g-rec-own at k: one stack of full buffers for the heap against one a thread")
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="*")
    ap.add_argument("--layout", nargs=2, action="append", default=[], metavar=("LAYOUT", "DIR"))
    ap.add_argument("--machine", required=True)
    ap.add_argument("--tsv")
    ap.add_argument("--header", action="store_true")
    a = ap.parse_args()
    paths = [Path(f) for f in a.files]
    for layout, d in a.layout:
        paths += sorted(Path(d).glob(f"{layout}-*-*.?.txt"))
    all_runs = load(paths)
    if not all_runs:
        print("no runs", file=sys.stderr)
        return 1
    tables(all_runs, a.machine)
    rows = costs(all_runs, a.machine)
    if a.tsv:
        with open(a.tsv, "a", encoding="utf-8") as f:
            if a.header:
                f.write("machine\tlayout\tcost\tns\tunit\trange_over_runs\tderivation\n")
            for r in rows:
                f.write("\t".join(r) + "\n")
    else:
        print("\n```tsv")
        print("machine\tlayout\tcost\tns\tunit\trange_over_runs\tderivation")
        for r in rows:
            print("\t".join(r))
        print("```")
    return 0


if __name__ == "__main__":
    sys.exit(main())
