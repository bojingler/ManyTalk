#!/usr/bin/env python3
"""Assemble the RESULTS.md section of slice P1.1 from the drafts, in E.1's order of categories."""
import re

D = "/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1/"


def read(name):
    return open(D + name).read().rstrip("\n") + "\n"


main = read("section.md")
parts = re.split(r"(?m)^(?=### )", main)
intro = parts[0]
by = {}
for p in parts[1:]:
    title = p.splitlines()[0]
    by[title.split("(")[0].strip("# ").strip()] = p


def part(key):
    for k, v in by.items():
        if k.startswith(key):
            return v
    raise KeyError(key)


def insert_after_heading(p, text):
    head, _, rest = p.partition("\n\n")
    return head + "\n\n" + text.rstrip("\n") + "\n\n" + rest


out = [intro.rstrip("\n") + "\n\n" + read("section-runs.md")]
out.append(read("section-glance.md"))
out.append(insert_after_heading(part("Explicit scheduling overhead"), read("section-demo.md")))
out.append(part("Context establishment"))
out.append(part("Ownership checks"))
out.append(part("Transaction tracking").rstrip("\n") + "\n\n" + read("section-tm2.md"))
out.append(part("Speculative bookkeeping"))
out.append(part("Conflict recovery").rstrip("\n") + "\n\n" + read("section-famrec.md"))
out.append(read("section-fallback.md"))
out.append(insert_after_heading(part("Result and failure publication"), read("section-fail.md")))
out.append(part("Garbage collection"))
out.append(read("section-horizon.md"))
out.append(part("The two ratified numbers"))
out.append(read("section-moved.md"))
text = "\n".join(x.rstrip("\n") + "\n" for x in out)
open(D + "full-section.md", "w").write(text)
print(len(text.splitlines()), "lines")
