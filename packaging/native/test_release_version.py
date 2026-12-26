from datetime import datetime, timezone
from pathlib import Path
import tempfile
import tomllib
import unittest

from dependency_notices import digest, read_lockfile, verify
from release_version import allocate, stamp


def row(sha, year):
    return f"{sha} {int(datetime(year, 1, 1, tzinfo=timezone.utc).timestamp())}"


class ReleaseVersionTests(unittest.TestCase):
    def test_increments_and_resets_without_a_tag_lookup(self):
        older = [row("second", 2026), row("first", 2026), row("base", 2026)]
        self.assertEqual(allocate(older[1:], "base"), "0.26.1")
        self.assertEqual(allocate(older, "base"), "0.26.2")
        self.assertEqual(allocate([row("third", 2027), *older], "base"), "0.27.1")

    def test_missing_baseline_and_regressing_year_fail(self):
        with self.assertRaises(ValueError):
            allocate([row("first", 2026)], "base")
        with self.assertRaises(ValueError):
            allocate([row("head", 2026), row("next", 2027), row("base", 2026)], "base")

    def test_stamp_only_root_and_preserve_line_endings(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            manifest = root / "Cargo.toml"
            lock = root / "Cargo.lock"
            manifest.write_bytes(b'[package]\r\nname = "hash-folderoo"\r\nversion = "0.26.1"\r\n')
            lock.write_bytes(b'[[package]]\nname = "hash-folderoo"\nversion = "0.26.1"\n'
                             b'[[package]]\nname = "other"\nversion = "0.26.1"\n')
            notices = root / "third-party-notices.txt"
            header = f"Cargo.lock SHA-256: {digest(read_lockfile(lock))}".encode()
            body = b"\n\nUpstream license text, unchanged\r\n"
            notices.write_bytes(b"Notices\r\n" + header + body)
            stamp(root, "0.26.2")
            verify(lock, notices)
            self.assertTrue(notices.read_bytes().endswith(body))
            before = manifest.read_bytes(), lock.read_bytes()
            notices.write_bytes(b"Stale or unknown inventory")
            with self.assertRaises(ValueError):
                stamp(root, "0.26.3")
            self.assertEqual((manifest.read_bytes(), lock.read_bytes()), before)
            self.assertIn(b'version = "0.26.2"\r\n', manifest.read_bytes())
            self.assertEqual([x["version"] for x in tomllib.loads(lock.read_text())["package"]],
                             ["0.26.2", "0.26.1"])
