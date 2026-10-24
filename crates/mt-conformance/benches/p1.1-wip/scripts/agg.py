#!/usr/bin/env python3
"""Aggregate a pads.sh log: every markdown table row printed once per environment size, its numeric
cells' median and range over the sizes, keyed by the section and the row's text cells. Prints the
section's CPU readings per size too.

    agg.py LOG
"""
import re
import statistics
import sys

NUM = re.compile(r"^-?[0-9]+(\.[0-9]+)?$")


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def number(cell):
    c = cell.replace("×", "").replace("%", "").replace(" ", "").strip()
    c = re.sub(r"\(.*\)$", "", c)
    return float(c) if NUM.match(c) else None


def main():
    text = open(sys.argv[1]).read()
    blocks = re.split(r"^=== P11_PAD (\d+) bytes$", text, flags=re.M)
    rows = {}
    order = []
    readings = {}
    for i in range(1, len(blocks), 2):
        pad = int(blocks[i])
        section = ""
        for line in blocks[i + 1].splitlines():
            if line.startswith("## "):
                section = line[3:].strip()
            elif line.startswith("_") and "CPU usage" in line:
                m = re.search(r"CPU usage \(user \+ sys\) ([0-9.]+) % before, ([0-9.]+) % after", line)
                if m:
                    readings.setdefault(section[:60], []).append((pad, m.group(1), m.group(2)))
            elif line.startswith("|") and not line.startswith("|---"):
                cs = cells(line)
                nums = [number(c) for c in cs]
                if all(n is None for n in nums):
                    continue
                key = (section[:60], tuple(c for c, n in zip(cs, nums) if n is None))
                if key not in rows:
                    rows[key] = []
                    order.append(key)
                rows[key].append((pad, [n for n in nums if n is not None]))
    for key in order:
        samples = rows[key]
        width = min(len(v) for _, v in samples)
        out = []
        for j in range(width):
            vals = [v[j] for _, v in samples]
            out.append(f"{statistics.median(vals):.2f} ({min(vals):.2f}–{max(vals):.2f})")
        print(f"[{key[0]}] {' | '.join(key[1])} | n={len(samples)} | " + " | ".join(out))
    print()
    for section, rs in readings.items():
        marked = [f"{p}:{b}/{a}" for p, b, a in rs if float(b) >= 5 or float(a) >= 5]
        print(f"[{section}] readings over {len(rs)} sizes; marked: {', '.join(marked) or 'none'}")


if __name__ == "__main__":
    main()
