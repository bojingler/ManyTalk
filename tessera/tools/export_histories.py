#!/usr/bin/env python3
"""Export the histories of TESSERA's simulated gate runs for the checker written apart.

The image runs its simulated scenarios (``TesseraGroupTest exportHistories``) and writes each
run's history to the Transcript between a line ``>>> tessera-history <name>`` and a line
``<<< tessera-history``, in the format of ``tessera/docs/history-format.md``; this script builds
the project's image, runs that in it, and writes each history to ``<out>/<name>.jsonl``, for
``TESSERA_HISTORIES`` (TESSERA section 7.1; TESSERA's decision T27). It runs under the reference
executor, so that a history is the same each time. With ``--every`` it runs
every test of every simulated group case instead (``printEveryCase``), each in a process of its
own (``exportHistoryOf:selector:``), as the test runner does: a case leaves its world's actors
behind, and in one process they would pile up. A case that failed is named with ``-failed``; one
that ran past ``--limit`` seconds writes nothing and is named at the end, and the script then
exits with an error. With ``--chance N`` it adds the first N schedules by chance of a group
restored from its backup (``TesseraRestorationByChanceTest exportSeeds:to:``).

Usage, from the repository's root:
    python3 tessera/tools/export_histories.py [--manytalk PATH] [--out DIR]
                                              [--every [--jobs N] [--limit SECONDS]] [--chance N]
"""

import argparse
import concurrent.futures
import pathlib
import subprocess
import sys

BEGIN = ">>> tessera-history "
END = "<<< tessera-history"


def split(text):
    """The framed histories of the image's output, as (name, lines) pairs."""
    histories = []
    name = None
    lines = []
    for line in text.splitlines():
        if line.startswith(BEGIN):
            name, lines = line[len(BEGIN):].strip(), []
        elif line.strip() == END and name is not None:
            histories.append((name, lines))
            name = None
        elif name is not None:
            lines.append(line)
    return histories


IMAGE = "tessera/build/Tessera.mtimage"


def cases_of(manytalk):
    """Every simulated group case, as (its name, the expression that writes its history)."""
    listing = subprocess.run([manytalk, "run", "--image", IMAGE, "--eval",
                              "TesseraGroupTest printEveryCase"],
                             check=True, capture_output=True, text=True)
    cases = [line.split()[1:3] for line in listing.stdout.splitlines()
             if line.startswith("case ")]
    return [("-".join(case),
             f"TesseraGroupTest exportHistoryOf: '{case[0]}' selector: '{case[1]}'")
            for case in cases]


def chance_of(count):
    """The first count schedules by chance, as cases_of names them."""
    return [(f"TesseraRestorationByChanceTest-{seed}",
             f"TesseraRestorationByChanceTest exportSeeds: {seed} to: {seed}")
            for seed in range(1, count + 1)]


def every_one(cases, manytalk, jobs, limit):
    """The history of each of the cases, each run in a process of its own: the histories as
    (name, lines) pairs, and the cases that ran past the limit."""
    def one(case):
        source = case[1]
        try:
            run = subprocess.run([manytalk, "run", "--reference", "--image", IMAGE,
                                  "--no-step-limit", "--eval", source],
                                 capture_output=True, text=True, timeout=limit)
        except subprocess.TimeoutExpired:
            return case, None
        return case, split(run.stdout)

    histories, late = [], []
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        for case, written in pool.map(one, cases):
            if written is None:
                late.append(case[0])
            else:
                histories.extend(written)
    return histories, late


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manytalk", default="target/release/manytalk")
    parser.add_argument("--out", default="tessera/build/histories")
    parser.add_argument("--every", action="store_true",
                        help="every simulated group case, not the six scenarios")
    parser.add_argument("--chance", type=int, default=0, metavar="N",
                        help="the first N schedules by chance of a restored group as well")
    parser.add_argument("--jobs", type=int, default=4, help="cases run at once (--every)")
    parser.add_argument("--limit", type=int, default=180, help="seconds a case may take (--every)")
    args = parser.parse_args()
    subprocess.run([args.manytalk, "build", "--project", "tessera", "--kernel", "corpus"],
                   check=True, stdout=subprocess.DEVNULL)
    late = []
    cases = (cases_of(args.manytalk) if args.every else []) + chance_of(args.chance)
    if cases:
        histories, late = every_one(cases, args.manytalk, args.jobs, args.limit)
    else:
        run = subprocess.run([args.manytalk, "run", "--reference", "--image", IMAGE,
                              "--eval", "TesseraGroupTest exportHistories"],
                             check=True, capture_output=True, text=True)
        histories = split(run.stdout)
    if not histories:
        sys.exit("export_histories: the image wrote no history")
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    for name, lines in histories:
        (out / f"{name}.jsonl").write_text("\n".join(lines) + "\n")
    failed = [name for name, _ in histories if name.endswith("-failed")]
    print(f"export_histories: {len(histories)} histories in {out}")
    if failed:
        print(f"export_histories: {len(failed)} from failed tests: {', '.join(failed)}")
    if late:
        sys.exit(f"export_histories: {len(late)} cases ran past {args.limit} s: {', '.join(late)}")


if __name__ == "__main__":
    main()
