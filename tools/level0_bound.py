#!/usr/bin/env python3
"""The Level 0 levers' census (ADR-029 A.2 to A.4, slice WS-P7.1).

`tools/level0_bound.py run --manytalk BIN --image IMG --out DIR [--programs NAME,...]`
    runs A.4's programs under a `--features level0-bound` binary: one JSON report per program
    and mode into DIR (`census-<program>.json`, under the reference executor, seed 1; K row 6's
    `no-record-<program>-<form>.json` under `--level0` and `--level0=broad`). The modes are
    `--mode census,no-record` by default; `--mode timing` adds the timed runs for pi, one run per
    verdict program, each on a quiet machine: `--timing-only` runs nothing else (the hold's
    runs, under the measuring lock the caller holds).

`tools/level0_bound.py report --dir DIR`
    reads the reports back into A.3's table per lever and program (W, f, C, pi, the close rule's
    value, the distribution of admitted D, the N shares, the effect bits), the no-record counts
    of K row 6 (whose bar of 1 % of candidacies slice WS-K69 found met, and whose replacement rule
    it built), and the verdict by A.3's rule, lever by lever.
    The tables go to standard output, in Markdown, for `RESULTS.md`'s section; exit status 0.

A note on the numbers (A.1): every number is a ceiling in interpreter steps over a program's
work, never a bound on elapsed time; a lever A.3's rule closes is only named closed by that rule.
"""

import argparse
import json
import math
import os
import re
import subprocess
import sys
from pathlib import Path

# A.2's levers: the five the close rule reads, then the two information rows.
RULE_LEVERS = ["heap", "heap-blocks", "owned", "heap-owned", "borrowed"]
INFO_LEVERS = ["broad"]
OTHER_ROWS = ["pure", "borrowed-any-n"]
VERDICT_PROGRAMS = ["suite", "soak"]
NO_RECORD_FORMS = {"restricted": "--level0", "broad": "--level0=broad"}
# The levers' order in a report's per-method `admitted` array (`level0_bound.rs`, LEVER_NAMES).
LEVER_ORDER = [
    "broad",
    "heap",
    "heap-blocks",
    "owned",
    "heap-owned",
    "borrowed",
    "pure",
    "borrowed-any-n",
]
N_CLASSES = ["store", "temp", "push", "drop", "ret", "seen", "root"]
CLOSE_LIMIT = 1.10


def body_source(selector, iterations):
    """G.5's pure body (ADR-018 G.5), the 100 µs bodies' shape in `level0_costs`."""
    return (
        f"{selector} x | var acc | acc := 0. 1 to: {iterations} do: [ :i | acc := acc + (i * 2) ]."
        " ^ acc + x"
    )


def bench_prelude():
    """The doit prefix defining `Level0Bench` with a 100 µs class-side `body:`."""
    return (
        "| d b bench | d := Behavior primDefine: { #name -> #Level0Bench. #superclass -> "
        "#IdentityObject. #instVars -> #(). #classInstVars -> #(). #category -> "
        "#'Level0-Bench' }. d privateSealDefined. b := d primBind. "
        f"b class addSelector: #body: withMethod: (Compiler compile: '{body_source('body:', 500)}'"
        " in: b class classified: #bench). bench := b. "
    )


def doit_c1():
    """A.4's C1: `inject:into:`, no lever opens it."""
    return bench_prelude() + "(1 to: 1000) inject: 0 into: [ :a :x | a + (bench body: x) ]"


def doit_c2():
    """A.4's C2: `select:`."""
    return bench_prelude() + "((1 to: 1000) select: [ :x | (bench body: x) even ]) size"


def doit_c3():
    """A.4's C3: `OrderedCollection add:`."""
    return (
        bench_prelude().replace("| d b bench |", "| d b bench c |")
        + "c := OrderedCollection new. 1 to: 1000 do: [ :i | c add: (bench body: i) ]. c size"
    )


def doit_k1():
    """A.4's K1: G.1's `collect` row (1000 x 100 µs): `heap-blocks`'s target."""
    return bench_prelude() + "((1 to: 1000) collect: [ :x | bench body: x ]) size"


def doit_k2():
    """A.4's K2: the inlined `to:do:` store (`heap`'s target)."""
    return (
        bench_prelude().replace("| d b bench |", "| d b bench r |")
        + "r := Array new: 1000. 1 to: 1000 do: [ :i | r at: i put: (bench body: i) ]. r size"
    )


def soak_filters(repo):
    """The stage-6 soak's selection, read from `scripts/stage6-gate.sh`'s `soak_filters`."""
    text = (repo / "scripts" / "stage6-gate.sh").read_text()
    match = re.search(r"soak_filters=\(\n(.*?)\n\)", text, re.S)
    if not match:
        raise SystemExit("level0_bound: soak_filters not found in stage6-gate.sh")
    args = []
    for token in match.group(1).split():
        args.append(token.strip("'"))
    # The list is `--filter X --filter Y ...`, one filter a pair.
    return args


def programs(image, repo):
    """A.4's programs as (name, group, argv after the binary)."""
    image = str(image)
    test = ["test", "--image", image, "--reference", "--seed", "1"]
    return [
        ("suite", "verdict", test),
        ("soak", "verdict", test + soak_filters(repo)),
        ("fixpoint", "information", ["verify", "corpus", image, "--fixpoint"]),
        ("c1-inject", "control", ["run", "--image", image, "--reference", "--eval", doit_c1()]),
        ("c2-select", "control", ["run", "--image", image, "--reference", "--eval", doit_c2()]),
        ("c3-add", "control", ["run", "--image", image, "--reference", "--eval", doit_c3()]),
        ("k1-collect", "target", ["run", "--image", image, "--reference", "--eval", doit_k1()]),
        ("k2-store", "target", ["run", "--image", image, "--reference", "--eval", doit_k2()]),
    ]


def run_one(binary, name, argv, env_var, out_dir, suffix, timeout, cwd):
    """Runs one program and returns its report's path."""
    report = out_dir / f"{suffix}-{name}.json"
    if report.exists():
        report.unlink()
    env = dict(os.environ)
    env[env_var] = str(report)
    command = [str(binary)] + argv
    log = out_dir / f"{suffix}-{name}.log"
    with open(log, "w") as output:
        status = subprocess.run(
            command, env=env, stdout=output, stderr=subprocess.STDOUT, timeout=timeout, cwd=cwd
        ).returncode
    # A program that fails a test still reports; the report's existence is what counts here.
    print(f"level0_bound: {suffix} {name}: exit {status}, report {report.exists()}")
    return report


def cmd_run(args):
    repo = Path(args.repo).resolve()
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    binary = Path(args.manytalk).resolve()
    image = Path(args.image).resolve()
    all_programs = programs(image, repo)
    selected = args.programs.split(",") if args.programs else [p[0] for p in all_programs]
    modes = args.mode.split(",")
    for name, group, argv in all_programs:
        if name not in selected:
            continue
        for mode in modes:
            if mode == "census":
                run_one(binary, name, argv, "MANYTALK_LEVEL0_BOUND", out_dir, "census",
                        args.timeout, str(repo))
            elif mode == "no-record":
                for form, flag in NO_RECORD_FORMS.items():
                    # The flag follows the program's own arguments: the options parser takes
                    # them in any position, and the doits' `--eval EXPR` stays a pair.
                    flagged = argv + [flag]
                    run_one(binary, name, flagged, "MANYTALK_LEVEL0_BOUND", out_dir,
                            f"no-record-{form}", args.timeout, str(repo))
            elif mode == "timing":
                if group == "verdict":
                    run_one(binary, name, argv, "MANYTALK_LEVEL0_BOUND_TIMING", out_dir, "timing",
                            args.timeout, str(repo))
            else:
                raise SystemExit(f"level0_bound: unknown mode {mode!r}")
    return 0


def read_report(path):
    """The last JSON report in `path`, or `None` when the file is missing."""
    if not path.exists():
        return None
    last = None
    with open(path) as handle:
        for line in handle:
            line = line.strip()
            if line:
                last = json.loads(line)
    return last


def rule_value(f, pi):
    """A.3's close rule: 1 / (1 - f(L,p) - pi(p)), infinity when f + pi reaches 1."""
    denominator = 1.0 - f - pi
    return math.inf if denominator <= 0 else 1.0 / denominator


def ceiling(f):
    """C(L,p) = 1 / (1 - f(L,p))."""
    return math.inf if f >= 1 else 1.0 / (1.0 - f)


def fmt_ceiling(value):
    return "∞" if math.isinf(value) else f"{value:.2f}"


def lever_row(report, lever, pi):
    """The numbers of A.3's table for one lever on one program's census report."""
    data = report["levers"][lever]
    w = report["W"]
    f = data["F"] / w if w else 0.0
    return {
        "W": w,
        "F": data["F"],
        "f": f,
        "C": ceiling(f),
        "rule": rule_value(f, pi) if pi is not None else None,
        "buckets": data["buckets"],
        "count": data["count"],
        "n": data["n"],
    }


def pi_of(timing):
    """The timed run's pi: the sampler's readings inside primitives and collections over all."""
    if not timing or not timing.get("samples"):
        return None
    return (timing["prim_samples"] + timing["gc_samples"]) / timing["samples"]


def markdown_tables(reports, timings, no_records):
    """A.3's report as Markdown: one table per program, then the no-record table and verdicts."""
    lines = []
    for program, report in reports.items():
        timing = timings.get(program)
        pi = pi_of(timing)
        lines.append(
            f"**{program}**: W = {report['W']:,} steps, "
            f"{report['activations']:,} activations ({report['kinds']['block']:,} blocks by "
            f"`value:`), {report['dropped']:,} not returned, {report['processes']:,} processes, "
            f"{report['collections']:,} collections"
            + (f"; π = {pi:.3f} (timed run)" if pi is not None else "; π: no timed run")
            + "."
        )
        lines.append("")
        lines.append(
            "| lever | f | C | close rule | admitted activations | D < 200 (count, steps) "
            "| 200–2 000 | > 2 000 |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|")
        for lever in INFO_LEVERS + RULE_LEVERS + OTHER_ROWS:
            row = lever_row(report, lever, pi)
            value = "—" if row["rule"] is None else fmt_ceiling(row["rule"])
            b = row["buckets"]
            label = lever
            if lever in INFO_LEVERS:
                label += " (information)"
            if lever in OTHER_ROWS:
                label += " (information)"
            lines.append(
                f"| {label} | {row['f']:.4f} | {fmt_ceiling(row['C'])} | {value} "
                f"| {row['count']:,} | {b[0][0]:,}, {b[0][1]:,} | {b[1][0]:,}, {b[1][1]:,} "
                f"| {b[2][0]:,}, {b[2][1]:,} |"
            )
        lines.append("")
        pure = report["levers"]["pure"]["n"]
        total = sum(pure.values()) or 1
        shares = ", ".join(f"{name} {pure[name] / total:.1%}" for name in N_CLASSES)
        lines.append(f"N shares of the pure work (`E` empty; maximal): {shares}.")
        effects = report["effects"]
        all_activations = sum(v[0] for v in effects.values()) or 1
        top = sorted(effects.items(), key=lambda kv: -kv[1][0])[:8]
        hist = ", ".join(
            f"{name or 'none'} {value[0] / all_activations:.1%}" for name, value in top
        )
        lines.append(f"Effect bits (by exact set, share of returned activations): {hist}.")
        lines.append("")
    for program in VERDICT_PROGRAMS:
        report = reports.get(program)
        if report:
            for lever in ("heap-blocks", "owned"):
                lines.extend(attribution_lines(report, program, lever))
    lines.append(no_record_table(no_records))
    return "\n".join(lines)


def attribution_lines(report, program, lever, limit=8):
    """A.7's per-method attribution: the methods carrying `lever`'s admitted steps on `program`."""
    index = LEVER_ORDER.index(lever)
    methods = report.get("methods", {})
    total = report["levers"][lever]["F"] or 1
    rows = sorted(methods.items(), key=lambda kv: -kv[1]["admitted"][index])[:limit]
    lines = [
        f"Where `{lever}`'s admitted work is on `{program}` (top {limit}, A.7's attribution: "
        "admitted steps, share of F, calls, E-OR):",
        "",
        "| method | admitted steps | share of F | calls | E-OR |",
        "|---|---:|---:|---:|---|",
    ]
    for name, row in rows:
        admitted = row["admitted"][index]
        if admitted == 0:
            continue
        bits = "".join(
            letter for b, letter in enumerate("wolsg") if row["eor"] & (1 << b)
        )
        lines.append(
            f"| `{name}` | {admitted:,} | {admitted / total:.1%} | {row['calls']:,} "
            f"| {bits or 'none'} |"
        )
    lines.append("")
    return lines


def no_record_table(no_records):
    """K row 6, per program and form, its two cases apart: (a) a candidate method classified
    without a predictor record, whose sends are never considered — a lost candidacy each; (b) a
    record replaced after its method was classified, which `level0_consider` no longer finds.
    Shares of all candidacies. Since slice WS-K69 the predictor places every candidate method, so
    (a) reads 0, and (b)'s candidacies are placed afresh rather than run inline: a placement
    each, no loss, so the lost share is (a)'s alone."""
    lines = [
        "| program | form | candidacies | (a) no record at classification | (a) share, lost "
        "| (b) record replaced, placed afresh | (b) share |",
        "|---|---|---:|---:|---:|---:|---:|",
    ]
    for key in sorted(no_records):
        program, form = key
        report = no_records[key]
        sends = report["no_record_sends"]
        gone = report["no_record_consider"]
        candidates = report["candidates"] + sends
        share = (lambda n: n / candidates if candidates else 0.0)
        lines.append(
            f"| {program} | {form} | {candidates:,} | {sends:,} | {share(sends):.2%} "
            f"| {gone:,} | {share(gone):.2%} |"
        )
    return "\n".join(lines)


def verdicts(reports, timings):
    """A.3's rule, lever by lever: closed only when the rule's value is below 1.10 on both
    verdict programs (the suite and the soak's selection); nothing else closes a lever."""
    results = {}
    for lever in RULE_LEVERS:
        values = {}
        complete = True
        for program in VERDICT_PROGRAMS:
            report = reports.get(program)
            pi = pi_of(timings.get(program))
            if report is None or pi is None:
                complete = False
                continue
            row = lever_row(report, lever, pi)
            values[program] = (row["f"], pi, row["rule"])
        if complete and len(values) == len(VERDICT_PROGRAMS):
            closed = all(rule < CLOSE_LIMIT for _, _, rule in values.values())
            results[lever] = ("closed" if closed else "open", values)
        else:
            results[lever] = ("no verdict (a timed run or a report is missing)", values)
    return results


def verdict_lines(results):
    lines = [
        "| lever | f (suite) | π (suite) | rule (suite) | f (soak) | π (soak) | rule (soak) "
        "| verdict |",
        "|---|---:|---:|---:|---:|---:|---:|---|",
    ]
    for lever, (verdict, values) in results.items():
        cells = []
        for program in VERDICT_PROGRAMS:
            if program in values:
                f, pi, rule = values[program]
                cells += [f"{f:.3f}", f"{pi:.3f}", fmt_ceiling(rule)]
            else:
                cells += ["—", "—", "—"]
        lines.append(f"| {lever} | " + " | ".join(cells) + f" | {verdict} |")
    return "\n".join(lines)


def load_dir(out):
    """Every report in a run's directory, by program."""
    out = Path(out)
    reports, timings, no_records = {}, {}, {}
    for path in sorted(out.glob("census-*.json")):
        name = path.stem[len("census-") :]
        reports[name] = read_report(path)
    for path in sorted(out.glob("timing-*.json")):
        name = path.stem[len("timing-") :]
        timings[name] = read_report(path)
    for form in NO_RECORD_FORMS:
        for path in sorted(out.glob(f"no-record-{form}-*.json")):
            name = path.stem[len(f"no-record-{form}-") :]
            no_records[(name, form)] = read_report(path)
    return reports, timings, no_records


def cmd_report(args):
    reports, timings, no_records = load_dir(args.dir)
    # A.4's order: the verdict programs first.
    order = {p: i for i, p in enumerate(
        ["suite", "soak", "fixpoint", "c1-inject", "c2-select", "c3-add", "k1-collect", "k2-store"]
    )}
    reports = dict(sorted(reports.items(), key=lambda kv: order.get(kv[0], 99)))
    print(markdown_tables(reports, timings, no_records))
    print()
    print("A.3's rule, lever by lever (closed: below 1.10 on the suite and the soak's selection):")
    print()
    print(verdict_lines(verdicts(reports, timings)))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run", help="run A.4's programs under a level0-bound binary")
    run.add_argument("--manytalk", required=True)
    run.add_argument("--image", required=True)
    run.add_argument("--out", required=True)
    run.add_argument("--repo", default=".")
    run.add_argument("--programs", help="comma-separated names (default all)")
    run.add_argument("--mode", default="census,no-record")
    run.add_argument("--timeout", type=int, default=3600)
    run.set_defaults(func=cmd_run)
    report = sub.add_parser("report", help="print A.3's tables from a run's directory")
    report.add_argument("--dir", required=True)
    report.set_defaults(func=cmd_report)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
