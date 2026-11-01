#!/usr/bin/env python3
"""The Windows archive's zip and its digest (ADR-024 E.1, C.2 item 2; slice WS-N1.2), written by
the standard library where macOS's ``scripts/package.sh`` uses bsdtar and ``shasum``, neither of
which Git Bash offers in that form (GNU tar refuses bsdtar's flags; ``shasum`` may be absent).

- ``zip``: the directory ``ROOT/NAME`` and everything in it as ``ARCHIVE`` — one top directory of the
  archive's name, the entries in sorted order, deflated, each file's modification time and mode
  kept (the executable's bits travel for an unzip on macOS or Linux; Windows ignores them), no
  comment and no extra field beyond the format's.
- ``sha256``: ``ARCHIVE.sha256`` beside it in the macOS file's format, ``shasum -a 256``'s:
  ``<hex>  <name>`` and a newline (LF on every platform).
- ``unzip``: ``ARCHIVE`` into ``DEST`` for the smoke test — a name that would leave ``DEST`` is
  refused (absolute, a drive, ``..``) — with each file's mode restored on POSIX.
- ``list``: the archive's entries, one per line, a directory's with its trailing ``/``, as ``tar
  -t`` lists them.

Usage:
    tools/package_zip.py zip --root DIR --name NAME --out ARCHIVE
    tools/package_zip.py sha256 ARCHIVE
    tools/package_zip.py unzip ARCHIVE DEST
    tools/package_zip.py list ARCHIVE

Exit codes: 0; 1 a failure (named on standard error); 2 a bad argument.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import stat
import sys
import zipfile
from pathlib import Path, PurePosixPath


def entries(root: Path, name: str) -> list[tuple[str, Path]]:
    """``(archive name, path)`` of ``root/name`` and everything below it, directories with their
    trailing ``/``, in sorted order of the archive names."""
    top = root / name
    if not top.is_dir():
        raise FileNotFoundError(f"{top} is not a directory")
    found = [(f"{name}/", top)]
    for directory, dirnames, filenames in os.walk(top):
        dirnames.sort()
        base = Path(directory)
        relative = base.relative_to(root).as_posix()
        for dirname in dirnames:
            found.append((f"{relative}/{dirname}/", base / dirname))
        for filename in filenames:
            found.append((f"{relative}/{filename}", base / filename))
    return sorted(found, key=lambda pair: pair[0])


def write_zip(root: Path, name: str, archive: Path) -> int:
    """Writes the archive; answers the number of files in it."""
    files = 0
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9,
                         strict_timestamps=False) as out:
        for arcname, path in entries(root, name):
            out.write(path, arcname)
            files += 0 if arcname.endswith("/") else 1
    return files


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            digest.update(chunk)
    return digest.hexdigest()


def write_digest(archive: Path) -> Path:
    """``ARCHIVE.sha256``: ``<hex>  <name>`` and LF, as ``shasum -a 256`` writes it."""
    target = archive.with_name(archive.name + ".sha256")
    target.write_bytes(f"{sha256_of(archive)}  {archive.name}\n".encode("ascii"))
    return target


def safe_name(name: str) -> bool:
    """Whether an entry's name stays inside the directory it is extracted into."""
    path = PurePosixPath(name.replace("\\", "/"))
    return not (path.is_absolute() or ".." in path.parts or (path.parts and ":" in path.parts[0]))


def extract(archive: Path, dest: Path) -> int:
    """Extracts the archive into ``dest``; answers the number of files. A name that would leave
    ``dest`` refuses the whole archive before anything is written."""
    with zipfile.ZipFile(archive) as source:
        infos = source.infolist()
        bad = [info.filename for info in infos if not safe_name(info.filename)]
        if bad:
            raise ValueError(f"{archive.name} names entries outside the directory it unpacks into: {bad[:3]}")
        dest.mkdir(parents=True, exist_ok=True)
        files = 0
        for info in infos:
            target = Path(source.extract(info, dest))
            mode = (info.external_attr >> 16) & 0o7777
            if os.name != "nt" and mode and not info.is_dir():
                target.chmod(mode)
            files += 0 if info.is_dir() else 1
    return files


def names(archive: Path) -> list[str]:
    with zipfile.ZipFile(archive) as source:
        return [info.filename for info in source.infolist()]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="The Windows archive's zip, its digest, its smoke test's unpacking "
                                                 "and its listing (ADR-024 E.1).")
    sub = parser.add_subparsers(dest="command", required=True)
    zip_ = sub.add_parser("zip", help="write ROOT/NAME as the archive")
    zip_.add_argument("--root", required=True, help="the directory holding NAME")
    zip_.add_argument("--name", required=True, help="the archive's top directory")
    zip_.add_argument("--out", required=True, help="the archive to write")
    digest = sub.add_parser("sha256", help="write ARCHIVE.sha256 beside it")
    digest.add_argument("archive")
    unzip = sub.add_parser("unzip", help="extract ARCHIVE into DEST")
    unzip.add_argument("archive")
    unzip.add_argument("dest")
    listing = sub.add_parser("list", help="the archive's entries, one per line")
    listing.add_argument("archive")
    args = parser.parse_args(argv)
    try:
        if args.command == "zip":
            files = write_zip(Path(args.root), args.name, Path(args.out))
            print(f"package_zip: {args.out}: {files} files under {args.name}/, deflated, in sorted order")
        elif args.command == "sha256":
            target = write_digest(Path(args.archive))
            print(f"package_zip: {target}")
        elif args.command == "unzip":
            files = extract(Path(args.archive), Path(args.dest))
            print(f"package_zip: {files} files unpacked into {args.dest}")
        else:
            for name in names(Path(args.archive)):
                print(name)
    except (OSError, ValueError, zipfile.BadZipFile) as error:
        print(f"package_zip: FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
