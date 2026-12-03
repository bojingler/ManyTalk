#!/usr/bin/env python3
"""Export the histories of TESSERA's simulated gate runs for the checker written apart.

The image runs its simulated scenarios (``TesseraGroupTest exportHistories``) and writes each
run's history to the Transcript between a line ``>>> tessera-history <name>`` and a line
``<<< tessera-history``, in the format of ``tessera/docs/history-format.md``; this script builds
the project's image, runs that in it, and writes each history to ``<out>/<name>.jsonl``, for
``TESSERA_HISTORIES`` (TESSERA section 7.1; the branch's decision T27). With ``--every`` the image
runs every test of every simulated group case instead (``exportHistoriesOfEveryCase``), without
the step budget, which takes some minutes; a test that failed is named with ``-failed``.

Usage, from the repository's root:
    python3 tessera/tools/export_histories.py [--manytalk PATH] [--out DIR] [--every]
"""

import argparse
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


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manytalk", default="target/release/manytalk")
    parser.add_argument("--out", default="tessera/build/histories")
    parser.add_argument("--every", action="store_true",
                        help="every simulated group case, not the six scenarios")
    args = parser.parse_args()
    subprocess.run([args.manytalk, "build", "--project", "tessera", "--kernel", "corpus"],
                   check=True, stdout=subprocess.DEVNULL)
    command = [args.manytalk, "run", "--image", "tessera/build/Tessera.mtimage"]
    if args.every:
        command += ["--no-step-limit", "--eval", "TesseraGroupTest exportHistoriesOfEveryCase"]
    else:
        command += ["--eval", "TesseraGroupTest exportHistories"]
    run = subprocess.run(command, check=True, capture_output=True, text=True)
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


if __name__ == "__main__":
    main()
