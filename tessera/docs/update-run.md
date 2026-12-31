# The update run

For whoever prepares a release of ManyTalk. An operator finds how a group is updated in
[deploying.md](deploying.md#updating-to-a-newer-version).

`tessera/tools/update_run.py` updates running groups of three nodes from one version of ManyTalk to another, one process
after another, and sees that they lose nothing. **Run it before every release, on macOS and on Windows, with the last
published version as the old one.** It runs on Linux too. All cases together take about two minutes.

## Run it

1. Unpack the last published download in a new folder, and put the directory `tessera` of the same version into it, as
   [tessera/README.md](../README.md#with-the-download) says.
2. Build this version: `cargo build --release -p manytalk`.
3. From the repository:

   ```sh
   python3 -B tessera/tools/update_run.py --old <that folder>
   ```

The last line must begin `update_run: 12 cases, 0 failed`, and the exit code is 0. A case may say `ok, but not every log was
shortened before the update`: it lost nothing, and did not try what its name says. From 0.11 the cases of two homes often say so, since that
version seldom shortens the logs of a group with several homes. From a later version it is worth a look. To try a package in place of the
repository's own build, set it up as in step 1 and name its folder with `--new`.

| Option | What it does |
|---|---|
| `--only added` | runs only the cases with that text in their name |
| `--jobs 1` | runs one case at a time; three, unless told. Each has five processes and wants some 2 GB of memory |
| `--limit 600` | gives a case more than its 300 seconds, on a slow machine |
| `--keep <dir>` | leaves the cases' directories there, to look at. They hold private keys: delete them afterwards |
| `--report <file>` | writes every case's lines as JSON |

## What it shows

Each case sets up an identity authority, three nodes and a caller with the old version, and commits a request. Then it
ends one process, starts it over the same directories with the new version, and goes on to the next. After every step

- a caller of each version repeats the first request, and must get the same receipt;
- a new request must commit, on the state that is there.

The twelve cases are every combination of these:

- one home, two homes, or a second home that is added after the update;
- the nodes first, or the identity authority first;
- with the log as it is, or once the old version has shortened every node's log.

In the end one node is started with the old version again. The line that begins `for your information` says what became of it.
It does not count, since not every version has a way back. **Compare it with what the guide says** under "Updating to a newer
version", and mend the guide where the two differ.

## What it does not show

- How fast either version is.
- A group that runs with both versions for longer than some seconds, or under load.
- An update with several machines, or of an application's own classes.

## When a case fails

Its lines are printed, with `NOT AS IT SHOULD BE` before what was wrong. A process that does not start names its error there. Run the
case alone with `--only` and `--keep`: each machine's directories stand under the case's name then.
