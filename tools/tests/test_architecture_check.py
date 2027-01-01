"""Tests for tools/architecture_check.py (the administrator's decision D194; slice WS-D4): the map
is read from the parts' ``**Modules:**`` paragraphs and the index's exemptions, the "Tests" rows
apart; a file belongs to a part that names it exactly, else to the test rows, else to its most
specific entries; a tracked file in no entry, a part's entry matching no file, a part without its
paragraph and an exemption without a reason fail; a commit that changes a part's module changes
that part or carries ``Architecture: unchanged (reason)``, judged against its own map and its
parent's — tests, exempt paths and changes inside a Rust file's ``#[cfg(test)]`` modules need
neither; commits that neither descend from the rule's base nor were committed after it are left
out, a merge is judged whole only when it brings in such a commit, and one that takes origin/main
in is left out; the default range is the one since origin/main's merge-base, skipped with its
reason where none exists; and the repository's own map is complete and current. The trees are
temporary git repositories with a clock of their own."""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import tempfile
from pathlib import Path

from helpers import REPO, ToolCase

import architecture_check
from architecture_check import Entry

INDEX = '''
# Architecture

The parts.

## Contents

### 1. [Layers](architecture/layers.md)

## What no part describes

### Tests

| Paths | Why |
|---|---|
| `crates/*/tests` · `**/*_tests.rs` | Tests |

### Other paths

| Paths | Why |
|---|---|
| `**/*.md` · `Cargo.lock` | Documents; generated |
| `tools` | The development's tools |
'''

HEAP = '''
# 5. The heap

**Modules:** `crates/mt-heap` · `crates/mt-interp/src/gc*.rs` ·
`crates/mt-core`

The heap.

## Semispaces

Not a modules line: `crates/elsewhere`.
'''

LAYERS = '''
# 1. Layers

**Modules:** `crates/mt-interp` · `crates/mt-core` · `tools/level0_diff.py`

The crates.
'''

FILES = {
    "docs/understand/architecture.md": INDEX,
    "docs/understand/architecture/heap.md": HEAP,
    "docs/understand/architecture/layers.md": LAYERS,
    "crates/mt-heap/src/lib.rs": "// the heap\n",
    "crates/mt-heap/src/copy_tests.rs": "// tests\n",
    "crates/mt-heap/tests/gc.rs": "// tests\n",
    "crates/mt-interp/src/lib.rs": "// the interpreter\n",
    "crates/mt-interp/src/gc_roots.rs": "// the roots\n",
    "crates/mt-core/src/lib.rs": "// the core\n",
    "tools/architecture_check.py": "# the rule's tool\n",
    "tools/level0_diff.py": "# the differential\n",
    "README.md": "# ManyTalk\n",
    "Cargo.lock": "# generated\n",
}

RUST = """pub fn f() -> char {
    '{'
}

#[cfg(test)]
mod tests {
    use super::*;
    // a } in a comment
    /* and { in /* a nested */ block */
    #[test]
    fn t() {
        let s = "}\\"}";
        let r = r#"}"#;
        let c = '\\'';
        let d = '}';
        let l: &'static str = "x";
        assert_eq!(f(), '{');
    }
}

pub fn after() {}
"""

# git for the fixtures: an empty configuration for the user's (GIT_CONFIG_GLOBAL, set per test),
# none of the system's, a fixed identity.
GIT_ENV = {"GIT_CONFIG_NOSYSTEM": "1",
           "GIT_AUTHOR_NAME": "Test", "GIT_AUTHOR_EMAIL": "test@example.invalid",
           "GIT_COMMITTER_NAME": "Test", "GIT_COMMITTER_EMAIL": "test@example.invalid"}


class TreeCase(ToolCase):
    def setUp(self) -> None:
        super().setUp()
        for rel, content in FILES.items():
            self.write(rel, content)
        config = tempfile.TemporaryDirectory()
        self.addCleanup(config.cleanup)
        self.git_config = Path(config.name) / "gitconfig"
        self.git_config.write_text("", encoding="utf-8")
        # The fixtures' clock: every commit a minute after the one before, so that "committed
        # after the rule's base" never depends on the machine's speed.
        self.clock = 1_800_000_000

    def edit(self, rel: str, old: str, new: str) -> None:
        path = self.root / rel
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")

    def git(self, *args: str) -> str:
        date = f"@{self.clock} +0000"
        return subprocess.run(["git", "-C", str(self.root), *args], check=True, capture_output=True,
                              stdin=subprocess.DEVNULL, text=True, env={**os.environ, **GIT_ENV,
                                              "GIT_CONFIG_GLOBAL": str(self.git_config),
                                              "GIT_AUTHOR_DATE": date,
                                              "GIT_COMMITTER_DATE": date}).stdout

    def commit(self, message: str) -> str:
        self.clock += 60
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD").strip()

    def merge(self, branch: str, message: str) -> str:
        self.clock += 60
        self.git("merge", "-q", "--no-ff", "-m", message, branch)
        return self.git("rev-parse", "HEAD").strip()

    def init(self) -> str:
        self.git("init", "-q")
        self.git("checkout", "-q", "-b", "main")
        return self.commit("base")

    def run_main(self, *args: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = architecture_check.main(["--root", str(self.root), *args])
        return status, out.getvalue()


class MapTests(TreeCase):
    def test_the_map_is_read_from_the_parts_and_the_index(self):
        the_map = architecture_check.read_map(self.root)
        self.assertEqual(the_map.errors, [])
        self.assertEqual(the_map.parts,
                         ["docs/understand/architecture/heap.md", "docs/understand/architecture/layers.md"])
        self.assertEqual([(e.pattern, e.part) for e in the_map.part_entries], [
            ("crates/mt-heap", "docs/understand/architecture/heap.md"),
            ("crates/mt-interp/src/gc*.rs", "docs/understand/architecture/heap.md"),
            ("crates/mt-core", "docs/understand/architecture/heap.md"),
            ("crates/mt-interp", "docs/understand/architecture/layers.md"),
            ("crates/mt-core", "docs/understand/architecture/layers.md"),
            ("tools/level0_diff.py", "docs/understand/architecture/layers.md"),
        ])
        # The paragraph ends at its blank line: a code span of a section is no entry.
        self.assertNotIn("crates/elsewhere", [e.pattern for e in the_map.entries])
        self.assertEqual([(e.pattern, e.reason, e.tests) for e in the_map.exemptions], [
            ("crates/*/tests", "Tests", True), ("**/*_tests.rs", "Tests", True),
            ("**/*.md", "Documents; generated", False),
            ("Cargo.lock", "Documents; generated", False),
            ("tools", "The development's tools", False),
        ])

    def test_a_file_belongs_to_its_most_specific_entries(self):
        entries = architecture_check.read_map(self.root).entries

        def parts(path: str) -> set[str]:
            return {p.rsplit("/", 1)[-1] for p in architecture_check.place(entries, path).parts}

        # A pattern that names the file before the directory above it.
        self.assertEqual(parts("crates/mt-interp/src/gc_roots.rs"), {"heap.md"})
        self.assertEqual(parts("crates/mt-interp/src/lib.rs"), {"layers.md"})
        # Equal entries of two parts share the file.
        self.assertEqual(parts("crates/mt-core/src/lib.rs"), {"heap.md", "layers.md"})
        # A part's file entry before the exemption's directory.
        self.assertEqual(parts("tools/level0_diff.py"), {"layers.md"})
        # A deeper directory, a file pattern and ** before the parts' directories; a test row
        # before a part's pattern however specific.
        for exempt in ("crates/mt-heap/tests/gc.rs", "crates/mt-heap/src/copy_tests.rs",
                       "README.md", "crates/mt-heap/NOTES.md", "tools/architecture_check.py",
                       "crates/mt-interp/src/gc_tests.rs", "crates/mt-interp/src/deep/a_tests.rs"):
            placement = architecture_check.place(entries, exempt)
            self.assertTrue(placement.exempt, exempt)
        self.assertFalse(architecture_check.place(entries, "crates/mt-new/src/lib.rs").mapped)
        # A pattern's component never spans a directory.
        self.assertFalse(architecture_check.place(
            entries, "crates/mt-interp/src/gc/inner.rs").parts - {"docs/understand/architecture/layers.md"})

    def test_an_exact_part_entry_beats_a_test_row_and_a_long_pattern_beats_documents(self):
        entries = [Entry("crates/x/src/a_tests.rs", "p.md"),
                   Entry("**/*_tests.rs", None, "Tests", tests=True),
                   Entry("claude-code/plugins/*/skills/*/SKILL.md", "p10.md"),
                   Entry("claude-code", "p10.md"),
                   Entry("**/*.md", None, "Documents")]
        place = architecture_check.place
        self.assertEqual(place(entries, "crates/x/src/a_tests.rs").parts, {"p.md"})
        self.assertTrue(place(entries, "crates/x/src/b_tests.rs").exempt)
        self.assertEqual(place(entries, "claude-code/plugins/m/skills/s/SKILL.md").parts,
                         {"p10.md"})
        self.assertTrue(place(entries, "claude-code/plugins/m/skills/s/references/r.md").exempt)

    def test_a_complete_map_passes_and_gaps_fail(self):
        the_map = architecture_check.read_map(self.root)
        files = sorted(FILES)
        report = architecture_check.check_map(the_map, files)
        self.assertEqual((report.unmapped, report.stale), ([], []))
        # A new crate no part names; an entry whose module went.
        self.edit("docs/understand/architecture/layers.md", "`tools/level0_diff.py`",
                  "`tools/level0_diff.py` · `crates/mt-gone`")
        the_map = architecture_check.read_map(self.root)
        report = architecture_check.check_map(the_map, files + ["crates/mt-new/src/lib.rs"])
        self.assertEqual(report.unmapped, ["crates/mt-new/src/lib.rs"])
        self.assertEqual([e.pattern for e in report.stale], ["crates/mt-gone"])
        # An exemption may name a path the tree does not hold yet (a project a merge brings).
        self.edit("docs/understand/architecture.md", "| `tools` |", "| `tools` · `tessera` |")
        report = architecture_check.check_map(architecture_check.read_map(self.root), files)
        self.assertEqual([e.pattern for e in report.stale], ["crates/mt-gone"])

    def test_a_part_without_its_paragraph_and_an_exemption_without_a_reason_fail(self):
        self.edit("docs/understand/architecture/layers.md", "**Modules:**", "Modules:")
        self.edit("docs/understand/architecture.md", "| `tools` | The development's tools |", "| `tools` | |")
        self.write("docs/understand/architecture/empty.md", "# 11. Empty\n\n**Modules:** none yet\n")
        self.write("docs/understand/architecture/late.md", "# 12. Late\n\n## A section\n\n**Modules:** `x`\n")
        self.edit("docs/understand/architecture/heap.md", "`crates/mt-core`", "`crates/../mt-core`")
        errors = architecture_check.read_map(self.root).errors
        self.assertEqual(errors, [
            "docs/understand/architecture/empty.md's **Modules:** paragraph names no module",
            "docs/understand/architecture/heap.md names `crates/../mt-core`, which has an empty, . or .. "
            "component",
            "docs/understand/architecture/late.md has no **Modules:** paragraph under its title",
            "docs/understand/architecture/layers.md has no **Modules:** paragraph under its title",
            "docs/understand/architecture.md: the exemption `tools` gives no reason",
        ])
        self.edit("docs/understand/architecture.md", "## What no part describes", "## Elsewhere")
        self.assertIn('docs/understand/architecture.md has no section "What no part describes"',
                      architecture_check.read_map(self.root).errors)

    def test_the_main_entry_reports_the_map(self):
        self.init()
        status, out = self.run_main("--map-only")
        self.assertEqual(status, 0, out)
        self.assertIn("2 parts, 6 entries, 5 exemptions, 13 files; commits not checked", out)
        self.write("crates/mt-new/src/lib.rs", "// new\n")
        self.git("add", "-A")
        status, out = self.run_main("--map-only")
        self.assertEqual(status, 1, out)
        self.assertIn("crates/mt-new/src/lib.rs is in no part and no exemption", out)
        (self.root / "docs" / "understand" / "architecture.md").unlink()
        status, out = self.run_main("--map-only")
        self.assertEqual(status, 2)
        self.assertIn("is missing", out)


class TestModuleTests(ToolCase):
    def test_a_test_module_runs_from_its_attribute_to_its_closing_brace(self):
        # Braces in comments, strings, raw strings and character literals are not the module's.
        self.assertEqual(architecture_check.test_regions(RUST), [(5, 19)])
        # An attribute on something else, or a module whose end is not found, is no region.
        self.assertEqual(architecture_check.test_regions("#[cfg(test)]\nfn helper() {}\n"), [])
        self.assertEqual(architecture_check.test_regions("#[cfg(test)]\nmod tests {\n"), [])
        # Another attribute between, and a module inside another.
        nested = ("mod outer {\n    #[cfg(test)]\n    #[allow(dead_code)]\n    mod tests {\n"
                  "    }\n}\n")
        self.assertEqual(architecture_check.test_regions(nested), [(2, 5)])

    def test_only_a_change_that_leaves_the_code_outside_the_test_modules_is_a_tests(self):
        tests_only = architecture_check.changes_tests_only
        self.assertTrue(tests_only(RUST, RUST.replace("let d = '}';", "let d = '}'; // more")))
        self.assertTrue(tests_only(RUST, RUST.replace("    #[test]\n",
                                                      "    #[test]\n    fn more() {}\n")))
        self.assertFalse(tests_only(RUST, RUST.replace("pub fn after() {}",
                                                       "pub fn after() { f(); }")))
        # The attribute removed: the module's lines are code in the new file.
        self.assertFalse(tests_only(RUST, RUST.replace("#[cfg(test)]\n", "")))
        # The closing brace moved past the code after the module: that code became a test's.
        moved = RUST.replace("    }\n}\n\npub fn after() {}\n", "    }\n\npub fn after() {}\n}\n")
        self.assertFalse(tests_only(RUST, moved))
        # A file's first test module added, or its last one removed.
        code = "pub fn f() -> u8 {\n    1\n}\n"
        with_tests = code + "\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"
        self.assertTrue(tests_only(code, with_tests))
        self.assertTrue(tests_only(with_tests, code))
        # A file added or deleted that holds tests alone.
        self.assertTrue(tests_only("", "#[cfg(test)]\nmod tests {\n}\n"))
        self.assertFalse(tests_only("", code))


class CommitTests(TreeCase):
    def setUp(self) -> None:
        super().setUp()
        self.base = self.init()
        self.rule_base = self.base  # the fixtures' D194: every later commit descends from it

    def run_main(self, *args: str) -> tuple[int, str]:
        if "--rule-base" not in args:
            args = (*args, "--rule-base", self.rule_base)
        return super().run_main(*args)

    def findings(self, revision_range: str | None = None, all_commits: bool = False) -> list[str]:
        the_map = architecture_check.read_map(self.root)
        commits = architecture_check.commits_of(self.root, revision_range or f"{self.base}..HEAD",
                                                None if all_commits else self.rule_base)
        return [f.describe() for f in architecture_check.check_commits(self.root, the_map, commits)]

    def test_a_module_change_without_its_part_fails(self):
        self.write("crates/mt-heap/src/lib.rs", "// the heap, changed\n")
        sha = self.commit("the heap changes")
        (finding,) = self.findings()
        self.assertIn(f"commit {sha[:10]} (\"the heap changes\")", finding)
        self.assertIn("crates/mt-heap/src/lib.rs (`crates/mt-heap`) but not "
                      "docs/understand/architecture/heap.md", finding)
        self.assertIn("carries no line `Architecture: unchanged (reason)`", finding)
        status, out = self.run_main("--range", f"{self.base}..HEAD")
        self.assertEqual(status, 1)
        self.assertIn("1 commits judged", out)
        self.assertIn("1 failing", out)

    def test_the_part_or_the_line_keeps_the_rule(self):
        self.write("crates/mt-heap/src/lib.rs", "// one\n")
        self.edit("docs/understand/architecture/heap.md", "The heap.", "The heap, described anew.")
        self.commit("the heap and its part")
        self.write("crates/mt-heap/src/lib.rs", "// two\n")
        self.commit("a fix\n\nThe body.\n\n"
                    "Architecture: unchanged (a bug fix; the CHANGELOG says it)")
        # Tests and exempt paths alone need neither.
        self.write("crates/mt-heap/tests/gc.rs", "// more tests\n")
        self.write("crates/mt-heap/src/copy_tests.rs", "// more tests\n")
        self.write("README.md", "# ManyTalk, the README\n")
        self.commit("tests")
        # A file two parts name alike: either part keeps it.
        self.write("crates/mt-core/src/lib.rs", "// the core, changed\n")
        self.edit("docs/understand/architecture/layers.md", "The crates.", "The crates, again.")
        self.commit("the core and the layers")
        self.assertEqual(self.findings(), [])
        self.assertEqual(self.run_main("--range", f"{self.base}..HEAD")[0], 0)

    def test_a_change_inside_a_test_module_needs_no_part(self):
        self.write("crates/mt-heap/src/lib.rs", RUST)
        self.edit("docs/understand/architecture/heap.md", "The heap.", "The heap, with f.")
        start = self.commit("the heap's f and its tests")
        self.write("crates/mt-heap/src/lib.rs", RUST.replace("let d = '}';", "let d = '}'; // x"))
        self.commit("a test changes")
        self.write("crates/mt-heap/src/lib.rs",
                   self.root.joinpath("crates/mt-heap/src/lib.rs").read_text(encoding="utf-8")
                   .replace("pub fn after() {}", "pub fn after() { f(); }"))
        after = self.commit("the code after the test module changes")
        self.write("crates/mt-heap/src/lib.rs", RUST.replace("#[cfg(test)]\n", ""))
        bare = self.commit("the tests become code")
        findings = self.findings(f"{start}..HEAD")
        self.assertEqual(len(findings), 2, findings)
        self.assertIn(f"commit {after[:10]}", findings[0])
        self.assertIn(f"commit {bare[:10]}", findings[1])

    def test_the_wrong_part_and_a_line_without_reason_fail(self):
        self.write("crates/mt-interp/src/gc_roots.rs", "// roots, changed\n")
        self.edit("docs/understand/architecture/layers.md", "The crates.", "The crates, again.")
        self.commit("roots, the wrong part")
        self.write("crates/mt-heap/src/lib.rs", "// three\n")
        self.commit("empty reason\n\nArchitecture: unchanged ()")
        self.write("crates/mt-heap/src/lib.rs", "// four\n")
        self.commit("no parentheses\n\nArchitecture: unchanged")
        self.write("crates/mt-heap/src/lib.rs", "// five\n")
        self.commit("wrapped\n\nArchitecture: unchanged (a reason that goes on\nto a second line)")
        first, second, third, fourth = self.findings()
        self.assertIn("crates/mt-interp/src/gc_roots.rs (`crates/mt-interp/src/gc*.rs`) but not "
                      "docs/understand/architecture/heap.md", first)
        self.assertIn('its line "Architecture: unchanged ()" is not the form', second)
        self.assertIn('its line "Architecture: unchanged" is not the form', third)
        self.assertIn('its line "Architecture: unchanged (a reason that goes on" is not the form',
                      fourth)

    def test_each_commit_is_judged_against_its_own_map_and_its_parents(self):
        # Its own map: the layers keep lib.rs, which a later commit gives to the heap.
        self.write("crates/mt-interp/src/lib.rs", "// the interpreter, changed\n")
        self.edit("docs/understand/architecture/layers.md", "The crates.", "The crates, again.")
        self.commit("the interpreter and the layers")
        self.edit("docs/understand/architecture/heap.md", "`crates/mt-core`",
                  "`crates/mt-core` · `crates/mt-interp/src/lib.rs`")
        self.commit("the heap describes the interpreter's lib.rs from now on")
        # Its parent's map: the roots move to mt-heap, and the heap drops its pattern for them;
        # the path that went is the heap's in the parent's map.
        self.git("mv", "crates/mt-interp/src/gc_roots.rs", "crates/mt-heap/src/roots.rs")
        self.edit("docs/understand/architecture/heap.md", " · `crates/mt-interp/src/gc*.rs`", "")
        self.commit("the roots move into the heap")
        self.assertEqual(self.findings(), [])
        # With the checked tree's map alone, both would fail.
        the_map = architecture_check.read_map(self.root)
        commits = architecture_check.commits_of(self.root, f"{self.base}..HEAD", self.rule_base)
        heads_only = [f for c in commits for f in architecture_check.check_commit(the_map, c)]
        self.assertEqual(len(heads_only), 2, [f.describe() for f in heads_only])
        # A tree without the map takes the checked tree's.
        empty = self.git("hash-object", "-t", "tree", "-w", str(self.git_config)).strip()
        maps = architecture_check.Maps(self.root, the_map)
        bare = self.git("commit-tree", empty, "-m", "no documents").strip()
        self.assertIs(maps.at(bare), the_map)
        self.assertIsNot(maps.at("HEAD"), the_map)

    def test_a_tree_whose_parts_name_no_module_takes_the_checked_trees_map(self):
        # The trees between the split into parts and the map: the parts without paragraphs.
        self.edit("docs/understand/architecture/heap.md", "**Modules:**", "Modules:")
        self.edit("docs/understand/architecture/layers.md", "**Modules:**", "Modules:")
        self.rule_base = self.commit("the parts before their map")
        self.write("crates/mt-heap/src/lib.rs", "// a heap change, no line\n")
        heap = self.commit("the heap changes")
        self.edit("docs/understand/architecture/heap.md", "Modules:", "**Modules:**")
        self.edit("docs/understand/architecture/layers.md", "Modules:", "**Modules:**")
        self.commit("the map")
        (finding,) = self.findings()
        self.assertIn(f"commit {heap[:10]}", finding)
        self.assertIn("but not docs/understand/architecture/heap.md", finding)

    def test_commits_before_the_rule_are_left_out(self):
        self.write("crates/mt-heap/src/lib.rs", "// before the rule\n")
        old = self.commit("an old change")
        self.write("README.md", "# D194\n")
        self.rule_base = self.commit("the rule")
        self.write("crates/mt-heap/src/lib.rs", "// after the rule\n")
        self.edit("docs/understand/architecture/heap.md", "The heap.", "The heap, after the rule.")
        self.commit("a slice keeps the rule")
        self.assertEqual(self.findings(), [])
        status, out = self.run_main("--range", f"{self.base}..HEAD")
        self.assertEqual(status, 0, out)
        self.assertIn("2 commits judged in", out)
        self.assertIn("(1 before the rule; 0 merges judged whole, 0 left out), 0 failing", out)
        # A dry run over the history before the rule finds the old change.
        (finding,) = self.findings(all_commits=True)
        self.assertIn(f"commit {old[:10]}", finding)
        self.assertEqual(self.run_main("--range", f"{self.base}..HEAD", "--all-commits")[0], 1)
        # A base the tree does not hold (a shallow checkout): skipped with the reason.
        status, out = self.run_main("--range", f"{self.base}..HEAD", "--rule-base", "0" * 40)
        self.assertEqual(status, 0, out)
        self.assertIn("is not in this tree (a shallow checkout): no commit can be judged", out)

    def test_a_branch_from_before_the_rule_is_judged_from_the_rule_on(self):
        self.git("checkout", "-q", "-b", "branch")
        self.write("crates/mt-heap/src/lib.rs", "// an old branch commit\n")
        old = self.commit("before the rule, on the branch")
        self.git("checkout", "-q", "main")
        self.write("README.md", "# D194\n")
        self.rule_base = self.commit("the rule")
        self.git("checkout", "-q", "branch")
        self.write("crates/mt-heap/src/lib.rs", "// a new branch commit\n")
        new = self.commit("after the rule, on the branch")
        self.merge("main", "take main in")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        (finding,) = self.findings("main..HEAD")
        self.assertIn(f"commit {new[:10]}", finding)
        self.assertNotIn(old[:10], finding)
        status, out = self.run_main("--range", "main..HEAD")
        self.assertEqual(status, 1, out)
        self.assertIn("1 commits judged in main..HEAD (1 before the rule; 0 merges judged whole, "
                      "1 left out), 1 failing", out)

    def test_a_slice_merged_whole_is_judged_by_its_commits(self):
        self.git("checkout", "-q", "-b", "side")
        self.write("crates/mt-heap/src/lib.rs", "// on the side\n")
        self.commit("a fix on the side\n\nArchitecture: unchanged (a bug fix)")
        self.git("checkout", "-q", "main")
        self.write("README.md", "# on main\n")
        self.commit("main goes on")
        self.merge("side", "merge the side")
        # The side's commits were judged one by one: the merge needs no line of its own.
        self.assertEqual(self.findings(), [])
        status, out = self.run_main("--range", f"{self.base}..HEAD")
        self.assertEqual(status, 0, out)
        self.assertIn("2 commits judged", out)
        self.assertIn("0 merges judged whole, 1 left out", out)

    def test_a_merge_that_brings_in_older_history_is_judged_whole(self):
        self.git("checkout", "-q", "-b", "older")
        self.write("crates/mt-heap/src/lib.rs", "// a branch's public history\n")
        self.commit("before the rule, on the branch")
        self.git("checkout", "-q", "main")
        self.write("README.md", "# D194\n")
        self.rule_base = self.commit("the rule")
        merge = self.merge("older", "merge the branch")
        (finding,) = self.findings()
        self.assertIn(f"merge {merge[:10]} (\"merge the branch\") changes "
                      "crates/mt-heap/src/lib.rs", finding)
        self.clock += 60
        self.git("commit", "-q", "--amend", "-m",
                 "merge the branch\n\nArchitecture: unchanged (the branch's own design record)")
        self.assertEqual(self.findings(), [])
        status, out = self.run_main("--range", f"{self.base}..HEAD")
        self.assertEqual(status, 0, out)
        self.assertIn("1 merges judged whole, 0 left out", out)

    def test_a_merge_that_takes_main_in_is_left_out(self):
        self.write("crates/mt-heap/src/lib.rs", "// before the rule, on main\n")
        self.commit("an old change on main")
        self.write("README.md", "# D194\n")
        self.rule_base = self.commit("the rule")
        self.git("checkout", "-q", "-b", "branch", self.base)
        self.write("docs/branch.md", "# on the branch\n")
        self.commit("the branch goes on")
        self.merge("main", "take main in")
        # Without origin/main the merge brings in a commit before the rule: it is judged whole.
        self.assertEqual(len(self.findings("main..HEAD")), 1)
        self.git("update-ref", "refs/remotes/origin/main", "main")
        self.assertEqual(self.findings("main..HEAD"), [])

    def test_the_default_range_starts_at_origin_mains_merge_base(self):
        self.write("crates/mt-heap/src/lib.rs", "// changed\n")
        self.commit("the heap changes")
        status, out = self.run_main()
        self.assertEqual(status, 0, out)
        self.assertIn("commits skipped: no origin/main in this tree", out)
        self.git("update-ref", "refs/remotes/origin/main", self.base)
        status, out = self.run_main()
        self.assertEqual(status, 1, out)
        self.assertIn(f"1 commits judged since the merge-base of origin/main and HEAD, "
                      f"{self.base[:10]}", out)
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        status, out = self.run_main()
        self.assertEqual(status, 0, out)
        self.assertIn("0 commits judged", out)
        # An unrelated history: no merge-base, skipped with the reason.
        self.git("checkout", "-q", "--orphan", "other")
        self.commit("another root")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        status, out = self.run_main()
        self.assertEqual(status, 0, out)
        self.assertIn("have no merge-base here", out)

    def test_a_bad_range_is_refused(self):
        self.assertEqual(self.run_main("--range", "HEAD")[0], 2)
        self.assertEqual(self.run_main("--range", "no-such..HEAD")[0], 2)


class NoGitTests(TreeCase):
    def test_a_tree_without_git_checks_the_map_text_and_skips_the_rest(self):
        probe = subprocess.run(["git", "-C", str(self.root), "rev-parse", "--is-inside-work-tree"],
                               capture_output=True, text=True)
        if probe.returncode == 0:
            self.skipTest("the temporary directory lies inside a git work tree")
        status, out = self.run_main()
        self.assertEqual(status, 0, out)
        self.assertIn("is no git work tree", out)
        self.edit("docs/understand/architecture/layers.md", "**Modules:**", "Modules:")
        self.assertEqual(self.run_main()[0], 1)


class RepositoryTests(ToolCase):
    def test_the_repository_map_is_complete_and_current(self):
        if not architecture_check.is_work_tree(REPO):
            self.skipTest("the repository is no git work tree here")
        the_map = architecture_check.read_map(REPO)
        self.assertEqual(the_map.errors, [])
        report = architecture_check.check_map(the_map, architecture_check.tracked_files(REPO))
        self.assertEqual((report.unmapped, [e.pattern for e in report.stale]), ([], []))
        self.assertEqual(len(the_map.parts), 12)

        def parts(path: str) -> set[str]:
            placement = architecture_check.place(the_map.entries, path)
            return {p.rsplit("/", 1)[-1] for p in placement.parts}

        # Every crate is in a part, and the spans of mt-interp go where their parts are.
        for crate in sorted((REPO / "crates").iterdir()):
            if (crate / "Cargo.toml").is_file():
                self.assertTrue(parts(f"crates/{crate.name}/Cargo.toml"), crate.name)
        self.assertEqual(parts("crates/mt-heap/src/gc.rs"), {"heap-and-collector.md"})
        self.assertEqual(parts("crates/mt-interp/src/level0_chain.rs"), {"level0.md"})
        self.assertEqual(parts("crates/mt-interp/src/exec.rs"), {"layers.md"})
        self.assertEqual(parts("corpus/Kernel-Transactions/package.st"), {"transactions.md"})
        # The header's files are the header part's alone.
        for header in ("crates/mt-core/src/header.rs", "crates/mt-core/src/oop.rs",
                       "crates/mt-core/src/layout.rs", "crates/mt-values/src/layout.rs"):
            self.assertEqual(parts(header), {"object-header.md"}, header)
        self.assertEqual(parts("claude-code/plugins/manytalk/skills/workflow/SKILL.md"),
                         {"web-tools-and-mcp.md"})
        # The server of the tools and their protocol are parts of their own beside the tools'.
        self.assertEqual(parts("corpus/Web-Server/HttpServer.class.st"), {"web-server-and-sessions.md"})
        self.assertEqual(parts("corpus/Web-Tools/ToolSession.class.st"),
                         {"web-tools-and-mcp.md", "web-server-and-sessions.md", "web-protocol.md"})
        for exempt in ("crates/mt-heap/tests/x.rs", "tools/architecture_check.py",
                       "crates/mt-jit/src/tests.rs", "crates/mt-interp/src/level0_tests.rs",
                       "tessera/project.st"):
            self.assertTrue(architecture_check.place(the_map.entries, exempt).exempt, exempt)


if __name__ == "__main__":
    import unittest
    unittest.main()
