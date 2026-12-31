#!/usr/bin/env python3
"""Validate the stage-2 conformance plan against the conformance matrix.

This is ``tools/stage_plan.py --stage 2`` under the name the stage-2 records and commands use
(docs/maintain/conformance.md, "Stage 2 plan"); ``tools/stage_plan.py`` documents the plan format and its
rules::

    tools/stage2_plan.py            report counts per form, package, facility and stream
    tools/stage2_plan.py --check    exit 1 when the plan and the matrix disagree or an entry is
                                    malformed (gate in tools/tests)

``--matrix`` and ``--plan`` override the repository paths. Standard library only.
"""

from __future__ import annotations

import sys
from pathlib import Path

import stage_plan
from matrixlib import load_matrix  # noqa: F401  (part of this module's interface)

STAGE = 2
VOCABULARY = stage_plan.vocabulary(STAGE)
PLAN = stage_plan.plan_path(STAGE)


def load_plan(path: Path = PLAN) -> list[dict]:
    """The ``[[row]]`` tables of the stage-2 plan in file order."""
    return stage_plan.load_plan(path)


def check_row(row: dict) -> list[str]:
    """Problems of one stage-2 plan entry."""
    return stage_plan.check_row(row, VOCABULARY)


def check_plan(rows: list[dict], stage_ids: list[str], tests_by_id: dict[str, list[str]] | None = None) -> list[str]:
    """Problems that make ``--check`` fail (``stage_plan.check_plan`` for stage 2)."""
    return stage_plan.check_plan(rows, stage_ids, VOCABULARY, tests_by_id)


def render_report(rows: list[dict]) -> str:
    """Counts per form, package, facility and stream, plus the ambiguous rows."""
    return stage_plan.render_report(rows, VOCABULARY)


def main(argv: list[str]) -> int:
    return stage_plan.main(["--stage", str(STAGE), *argv], prog="stage2_plan.py")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
