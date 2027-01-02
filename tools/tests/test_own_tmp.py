"""Tests for scripts/own-tmp.sh, the temporary directory of a run's own that the check and the gates
give everything they start: where it lies and that it is removed after a run that passed; that it stays,
and is named in the last line, after one that failed or was stopped by a signal; and what the next run
removes of earlier ones, which is a directory of this name with the mark in it, whose process has ended
and in which nothing was written for a day.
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
    "crates/manytalk/src/serve.rs": "a path alone, nothing is made there",
    "crates/manytalk/src/session.rs": "a path alone, nothing is made there",
    "crates/manytalk/src/token_holders.rs": "a path alone, nothing is made there",
    "crates/mt-platform/src/owner_only.rs": "the program's on Windows: a file for icacls, removed after it",
    "crates/mt-net/src/data.rs": "opened as it is, nothing is made there",
    "crates/mt-net/src/pool.rs": "opened as it is, nothing is made there",
    "crates/manytalk/tests/tessera_harness/mod.rs": "a deployment that several cases share, removed by its last one",
}
# The function, by its whole name or imported, and the directory itself written out.
NAMED = re.compile(r'\btemp_dir\(\)|"(/private)?(/var)?/tmp["/]')
DAY = 24 * 60 * 60
OLD = 2 * DAY


class OwnTmpTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        # The system's temporary directory, as these runs are told.
        self.system = Path(tmp.name).resolve() / "system"
        self.system.mkdir()

    def run_script(self, body: str, system: str | None = "") -> subprocess.CompletedProcess:
        """``body`` after the script, the system's directory named as ``system`` (None: not at all)."""
        environment = {name: value for name, value in os.environ.items()
                       if not name.startswith("MT_") and name not in ("TMPDIR", "TMP", "TEMP")}
        if system is not None:
            environment.update({name: system or str(self.system) for name in ("TMPDIR", "TMP", "TEMP")})
        program = f". '{(REPO / 'scripts' / 'own-tmp.sh').as_posix()}'\n{body}\n"
        return subprocess.run(proctree.args([BASH, "-c", program]), env=environment, capture_output=True, text=True,
                              timeout=60)

    def there(self) -> list[str]:
        return sorted(path.name for path in self.system.iterdir())

    def earlier(self, name: str, age: float, *, inside: float | None = None, mark: bool = True) -> Path:
        """A directory ``age`` seconds old with a file deep in it, which is ``inside`` seconds old."""
        directory = self.system / name
        (directory / "a" / "b").mkdir(parents=True)
        deep = directory / "a" / "b" / "kernel.mtimage"
        deep.write_text("an image", encoding="utf-8")
        if mark:
            (directory / ".own-tmp").write_text("", encoding="utf-8")
        for path in (*directory.rglob("*"), directory):
            then = time.time() - (inside if path == deep and inside is not None else age)
            os.utime(path, (then, then))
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
            self.earlier(f"mtt{ended}.deep", OLD, inside=600),     # somebody has just written in it
            self.earlier(f"mtt{ended}.hand", OLD, mark=False),     # made by hand
        ]
        body = "own_tmp a-check || exit 9\nown_tmp_end 0"
        if not proctree.WINDOWS:
            outside = self.system.parent / "outside"
            outside.mkdir()
            (outside / "file").write_text("another's", encoding="utf-8")
            link = self.system / f"mtt{ended}.link"
            link.symlink_to(outside)
            stay.append(link)
            if os.geteuid() != 0:
                shut = self.earlier(f"mtt{ended}.shut", OLD)       # nobody knows what is in there
                (shut / "a").chmod(0)
                self.addCleanup((shut / "a").chmod, 0o700)
                stay.append(shut)
        # A run that goes on, two days old: this shell's own.
        body = ('mkdir "$TMPDIR/mtt$$.aaaa"; : > "$TMPDIR/mtt$$.aaaa/.own-tmp"\n'
                'touch -t 202601010000 "$TMPDIR/mtt$$.aaaa/.own-tmp" "$TMPDIR/mtt$$.aaaa"\n' + body)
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

    @unittest.skipIf(proctree.WINDOWS, "links and modes are POSIX's")
    def test_a_file_with_another_name_outside_keeps_its_mode(self):
        outside = self.system.parent / "outside"
        outside.write_text("another's", encoding="utf-8")
        outside.chmod(0o440)
        done = self.run_script(f'own_tmp a-check || exit 9\nmkdir "$TMPDIR/shut"; ln "{outside}" "$TMPDIR/shut/linked"\n'
                               'chmod 500 "$TMPDIR/shut"\nown_tmp_end 0')
        self.assertEqual((done.returncode, done.stderr, self.there()), (0, "", []))
        self.assertEqual(outside.stat().st_mode & 0o777, 0o440)

    @unittest.skipIf(proctree.WINDOWS, "Windows names it with TMP, always from a drive on")
    def test_the_systems_directory_however_it_is_named(self):
        show = 'own_tmp a-check || exit 9\necho "$TMPDIR"\ncd /\n[[ -d $TMPDIR ]] || exit 8\nown_tmp_end 0'
        # Relative: the same place after a change of the directory.
        done = self.run_script(f'cd "{self.system.parent}"\n{show}', system="system")
        self.assertEqual((done.returncode, done.stderr, self.there()), (0, "", []))
        self.assertEqual(Path(done.stdout.splitlines()[1]).parent, self.system)
        # Not named: /tmp.
        done = self.run_script(show, system=None)
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        place = Path(done.stdout.splitlines()[-1])
        self.assertEqual(place.parent, Path("/tmp"))
        self.assertFalse(place.exists())
        # The root, where a user may make nothing.
        done = self.run_script(show, system="/")
        if os.geteuid() == 0:
            self.assertEqual((done.returncode, Path(done.stdout.splitlines()[-1]).parent), (0, Path("/")))
        else:
            self.assertEqual(done.returncode, 9)
            self.assertEqual(done.stderr.splitlines()[-1], "a-check: no temporary directory can be made in /")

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
                 if "/benches/" not in path.as_posix() and NAMED.search(path.read_text(encoding="utf-8"))}
        self.assertEqual(found - set(NAMES_IT), set(), "ask mt_scratch::directory, which removes it")
        self.assertEqual(set(NAMES_IT) - found, set(), "no longer there: out of the list")


if __name__ == "__main__":
    unittest.main()
