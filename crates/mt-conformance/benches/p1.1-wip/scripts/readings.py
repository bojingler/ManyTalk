#!/usr/bin/env python3
"""The runs table of RESULTS.md from measure.sh's logs: per log its start, quiet reading, command and
every section's CPU readings before and after, marked ones in bold.

    readings.py LOG ...
"""
import re
import sys


def short(section):
    section = section.strip("_")
    return section.split(":")[0][:70]


for path in sys.argv[1:]:
    text = open(path).read()
    label = re.search(r"^# (\S+)", text, re.M).group(1)
    quiet = re.search(r"quiet reading after the lock was held: CPU usage: ([0-9.]+)% user, ([0-9.]+)% sys", text)
    q = float(quiet.group(1)) + float(quiet.group(2)) if quiet else float("nan")
    started = re.search(r"# started (\S+ \S+)", text).group(1)
    command = re.search(r"# command: (.*)", text).group(1)
    secs = []
    for m in re.finditer(r"^_(.*?): CPU usage \(user \+ sys\) ([0-9.]+) % before, ([0-9.]+) % after; load ([0-9.]+) before, ([0-9.]+) after; ([0-9.]+) s(.*)_$", text, re.M):
        b, a = float(m.group(2)), float(m.group(3))
        fmt = lambda x: f"**{x:.1f}**" if x >= 5 else f"{x:.1f}"
        secs.append(f"{short(m.group(1))}: {fmt(b)} / {fmt(a)} ({float(m.group(6)):.0f} s)")
    print(f"{started[11:16]} | {label} | {q:.1f} | `{command}`")
    for s in secs:
        print(f"    {s}")
