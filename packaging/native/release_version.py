"""Allocate deterministic, year-local versions from main's first-parent history."""
import argparse
from datetime import datetime, timezone
from pathlib import Path
import re
import subprocess
import tomllib

from dependency_notices import digest, read_lockfile, verify

# Last SHA-tagged build. Never move this when rerunning or retrying releases.
BASELINE = "c335a355b2d7107709c23c3066d040929ee84474"
VERSION = re.compile(r"0\.[1-9][0-9]\.[1-9][0-9]*")


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def allocate(rows, baseline):
    stamp_years = []
    for row in rows:
        sha, stamp = row.split()
        if sha == baseline:
            break
        stamp_years.append(datetime.fromtimestamp(int(stamp), timezone.utc).year)
    else:
        raise ValueError("Version baseline is not in this commit's first-parent history")
    if not stamp_years:
        raise ValueError("This commit predates calendar releases")
    year = stamp_years[0]
    if not 2010 <= year <= 2099 or year < max(stamp_years):
        raise ValueError("Unsupported or regressing release year")
    sequence = stamp_years.count(year)
    if sequence > 65535:
        raise ValueError("Annual sequence exceeds the MSI/Setup version field")
    return f"0.{year % 100:02d}.{sequence}"


def stamp(root, version):
    if not VERSION.fullmatch(version) or int(version.split(".")[-1]) > 65535:
        raise ValueError("Expected a valid 0.YY.N release version")
    manifest = root / "Cargo.toml"
    lock = root / "Cargo.lock"
    raw_manifest, raw_lock = manifest.read_bytes(), lock.read_bytes()
    package = tomllib.loads(raw_manifest.decode())["package"]
    if package["name"] != "hash-folderoo":
        raise ValueError("Unexpected root package")
    versions = [
        row["version"] for row in tomllib.loads(raw_lock.decode())["package"]
        if row["name"] == package["name"] and "source" not in row
    ]
    if versions != [package["version"]]:
        raise ValueError("Cargo manifests disagree")
    old = re.escape(package["version"].encode())
    target = version.encode()
    # Restrict edits to the root package table and the exact local lock stanza.
    manifest_pattern = rb'(\[package\]\r?\n(?:(?!\[)[^\r\n]*\r?\n)*?version\s*=\s*")' + old + rb'(")'
    lock_pattern = rb'(\[\[package\]\]\r?\nname = "hash-folderoo"\r?\nversion = ")' + old + rb'(")'
    m, m_count = re.subn(manifest_pattern, lambda match: match[1] + target + match[2], raw_manifest)
    lock_bytes, lock_count = re.subn(lock_pattern, lambda match: match[1] + target + match[2], raw_lock)
    if (m_count, lock_count) != (1, 1):
        raise ValueError("Unexpected Cargo manifest structure")
    # Only the local package version changed. Validate the original inventory
    # binding, then update just its header for this build copy of Cargo.lock.
    notices = root / "third-party-notices.txt"
    verify(lock, notices)
    before = notices.read_bytes()
    old_header = f"Cargo.lock SHA-256: {digest(read_lockfile(lock))}".encode()
    normalized_lock = lock_bytes.replace(b"\r\n", b"\n")
    new_header = f"Cargo.lock SHA-256: {digest(normalized_lock)}".encode()
    if before.count(old_header) != 1:
        raise ValueError("Unexpected notice checksum header")
    manifest.write_bytes(m)
    lock.write_bytes(lock_bytes)
    notices.write_bytes(before.replace(old_header, new_header, 1))
    verify(lock, notices)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    plan = sub.add_parser("plan")
    plan.add_argument("--commit", required=True)
    apply = sub.add_parser("stamp")
    apply.add_argument("--version", required=True)
    args = parser.parse_args()
    if args.action == "stamp":
        stamp(Path("."), args.version)
    else:
        if not re.fullmatch(r"[a-f0-9]{40}", args.commit):
            parser.error("Expected an exact commit SHA")
        print(allocate(git("log", "--first-parent", "--format=%H %ct", args.commit).splitlines(), BASELINE))


if __name__ == "__main__":
    main()
