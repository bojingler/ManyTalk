"""Tests for scripts/own-tmp.sh, the temporary directory of a run's own that the check and the gates
give everything they start: where it lies and that it is removed after a run that passed; that it stays,
and is named in the last line, after one that failed or was stopped by a signal; and what the next run
removes of earlier ones, which is a directory of this name alone, a day old, whose process has ended.
And that no Rust test makes a directory in the system's temporary directory by itself: mt-scratch's
goes when the test has passed."""

from __future__ import annotations

import os
import re
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from helpers import BASH, REPO

import proctree

# Where Rust code names the temporary directory itself, and why it may; the benches remove their own.
NAMES_IT = {
    "crates/mt-scratch/src/lib.rs": "the one that does it for the tests",
    "crates/manytalk/src/host.rs": "the program's: the data directory of a run of `manytalk test`",
    "crates/manytalk/src/session.rs": "a path alone, nothing is made there",
    "crates/manytalk/src/token_holders.rs": "a path alone, nothing is made there",
    "crates/mt-platform/src/owner_only.rs": "the program's on Windows: a file for icacls, removed after it",
    "crates/mt-net/src/data.rs": "opened as it is, nothing is made there",
    "crates/mt-net/src/pool.rs": "opened as it is, nothing is made there",
    "crates/manytalk/tests/tessera_harness/mod.rs": "a deployment that several cases share, removed by its last one",
}
DAY = 24 * 60 * 60
OLD = 2 * DAY


class OwnTmpTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        # The system's temporary directory, as these runs are told.
        self.system = Path(tmp.name).resolve() / "system"
        self.system.mkdir()

    def run_script(self, body: str, **variables: str) -> subprocess.CompletedProcess:
        environment = {name: value for name, value in os.environ.items() if not name.startswith("MT_")}
        environment.update({name: str(self.system) for name in ("TMPDIR", "TMP", "TEMP")}, **variables)
        program = f". '{(REPO / 'scripts' / 'own-tmp.sh').as_posix()}'\n{body}\n"
        return subprocess.run(proctree.args([BASH, "-c", program]), env=environment, capture_output=True, text=True,
                              timeout=60)

    def there(self) -> list[str]:
        return sorted(path.name for path in self.system.iterdir())

    def earlier(self, name: str, age: float) -> Path:
        directory = self.system / name
        directory.mkdir()
        (directory / "kernel.mtimage").write_text("an image", encoding="utf-8")
        then = time.time() - age
        os.utime(directory, (then, then))
        return directory

    def test_a_run_that_passes_leaves_nothing(self):
        done = self.run_script('own_tmp a-check || exit 9\n'
                               'echo "$TMPDIR|$TMP|$TEMP"; mktemp "$TMPDIR/left-XXXXXX" > /dev/null\n'
                               'mkdir "$TMPDIR/shut"; : > "$TMPDIR/shut/file"; chmod 500 "$TMPDIR/shut"\n'
                               'own_tmp_end 0; echo passed')
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        said, first, left, last = done.stdout.splitlines()
        places = first.split("|")
        self.assertEqual(len(set(places)), 1, "the three variables name one place")
        self.assertEqual(Path(places[0]).parent, self.system)
        self.assertRegex(Path(places[0]).name, r"^mtt\d+\.[A-Za-z0-9]{4}$")
        self.assertEqual(said, f"a-check: what the tests write goes into {places[0]}, removed when they have passed")
        self.assertRegex(left, r"^a-check: left in the temporary directory, removed with it: 2: left-\w{6} shut$")
        self.assertEqual(last, "passed")
        self.assertEqual(self.there(), [])
        done = self.run_script("own_tmp a-check || exit 9\nown_tmp_end 0")
        self.assertEqual(len(done.stdout.splitlines()), 1, "nothing left, nothing said")
        done = self.run_script('own_tmp a-check || exit 9\ntouch "$TMPDIR"/{1,2,3,4,5,6}\nown_tmp_end 0')
        self.assertTrue(done.stdout.endswith(" removed with it: 6: 1 2 3 4 5 …\n"), done.stdout)

    def test_a_run_that_fails_or_is_stopped_says_where_it_stays(self):
        for how in ("exit 1", "set -e; false", "exit 0"):
            with self.subTest(how=how):
                done = self.run_script(f'own_tmp a-check || exit 9\n: > "$TMPDIR/left"\n{how}')
                stays = re.search(r"^a-check: what the tests wrote stays in (\S+); a run after a day removes it$",
                                  done.stderr.splitlines()[-1])
                self.assertIsNotNone(stays, done.stderr)
                self.assertTrue((Path(stays.group(1)) / "left").is_file())
                self.assertEqual(done.returncode, 0 if how == "exit 0" else 1)

    @unittest.skipIf(proctree.WINDOWS, "a signal ends no native program there")
    def test_a_run_that_a_signal_ends_has_said_it_at_the_start(self):
        done = self.run_script('own_tmp a-check || exit 9\n: > "$TMPDIR/left"\nkill -KILL $$')
        self.assertEqual(done.returncode, -9)
        said = re.match(r"a-check: what the tests write goes into (\S+), removed when they have passed$", done.stdout)
        self.assertTrue((Path(said.group(1)) / "left").is_file())

    def test_the_next_run_removes_what_ended_a_day_ago_and_nothing_else(self):
        ended = subprocess.run([BASH, "-c", "echo $$"], capture_output=True, text=True, check=True).stdout.strip()
        gone = [self.earlier(f"mtt{ended}.abCD", OLD), self.earlier(f"mtt{ended}.0123", DAY + 600)]
        stay = [
            self.earlier(f"mtt{ended}.youn", DAY - 600),           # not a day old
            self.earlier(f"manytalk-data-{ended}-0", OLD),        # another name, as the programs of earlier days have
            self.earlier(f"manytalk-cli-build-{ended}", OLD),
            self.earlier("mttrule.abcd", OLD),                     # no process id
            self.earlier(f"mtt{ended}.toolong", OLD),
            self.earlier(f"mtt{ended}.ab-d", OLD),
        ]
        body = "own_tmp a-check || exit 9\nown_tmp_end 0"
        if not proctree.WINDOWS:
            outside = self.system.parent / "outside"
            outside.mkdir()
            (outside / "file").write_text("another's", encoding="utf-8")
            link = self.system / f"mtt{ended}.link"
            link.symlink_to(outside)
            stay.append(link)
        # A run that goes on, two days old: this shell's own.
        body = 'mkdir "$TMPDIR/mtt$$.aaaa"; touch -t 202601010000 "$TMPDIR/mtt$$.aaaa"\n' + body
        done = self.run_script(body)
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertEqual(done.stdout.splitlines()[0],
                         "a-check: removed the temporary directories of 2 earlier runs that left theirs")
        for path in gone:
            self.assertFalse(path.exists(), path)
        for path in stay:
            self.assertTrue(path.exists(), path)
        if not proctree.WINDOWS:
            self.assertTrue((outside / "file").is_file())
        self.assertEqual(len([name for name in self.there() if name.endswith(".aaaa")]), 1, "one that runs stays")

    def test_a_script_that_another_started_uses_the_others(self):
        own = (REPO / "scripts" / "own-tmp.sh").as_posix()
        done = self.run_script("own_tmp a-gate || exit 9\n"
                               f"\"$BASH\" -c \". '{own}'; own_tmp a-check; echo \\$TMPDIR; : > \\$TMPDIR/inner; own_tmp_end 0\"\n"
                               f"\"$BASH\" -c \". '{own}'; own_tmp a-check; exit 3\"\n"
                               'echo "$? $TMPDIR"; [[ -f $TMPDIR/inner ]] && echo "kept until the end"; own_tmp_end 0')
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        _, inner, outer, kept, _ = done.stdout.splitlines()
        self.assertEqual(outer, f"3 {inner}")
        self.assertEqual(kept, "kept until the end")
        self.assertEqual(self.there(), [])


class RustTests(unittest.TestCase):
    def test_every_rust_test_asks_mt_scratch(self):
        found = {path.relative_to(REPO).as_posix() for path in (REPO / "crates").glob("*/**/*.rs")
                 if "/benches/" not in path.as_posix() and "env::temp_dir()" in path.read_text(encoding="utf-8")}
        self.assertEqual(found - set(NAMES_IT), set(), "ask mt_scratch::directory, which removes it")
        self.assertEqual(set(NAMES_IT) - found, set(), "no longer there: out of the list")


if __name__ == "__main__":
    unittest.main()
