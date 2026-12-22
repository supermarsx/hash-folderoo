"""Small deterministic tests for lock checking and lossless notice extraction."""
import hashlib
import io
import pathlib
import tarfile
import tempfile
import unittest

import dependency_notices


class DependencyNotices(unittest.TestCase):
    def test_exact_bytes_and_archive_checksum(self):
        with tempfile.TemporaryDirectory() as work:
            folder = pathlib.Path(work)
            crate = folder / "demo-1.0.0.crate"
            raw = b"demo terms\r\nNon-ASCII: \xc3\xa9\n"
            with tarfile.open(crate, "w:gz") as payload:
                for name, content in (
                    ("Cargo.toml", b'[package]\nlicense = "MIT"\n'),
                    ("LICENSE", raw),
                ):
                    item = tarfile.TarInfo(f"demo-1.0.0/{name}")
                    item.size = len(content)
                    payload.addfile(item, io.BytesIO(content))
            lock = folder / "Cargo.lock"
            lock.write_text(
                '[[package]]\nname = "demo"\nversion = "1.0.0"\n'
                'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                f'checksum = "{hashlib.sha256(crate.read_bytes()).hexdigest()}"\n',
                encoding="utf-8",
            )
            notices = folder / "third-party-notices.txt"
            output = dependency_notices.render(lock, folder, folder / "supplements")
            self.assertIn(b"demo-1.0.0: MIT", output)
            self.assertIn(raw, output)
            notices.write_bytes(output)
            dependency_notices.verify(lock, notices)
            lock.write_bytes(lock.read_bytes().replace(b"\n", b"\r\n"))
            dependency_notices.verify(lock, notices)
            crate.write_bytes(b"not the registry crate")
            with self.assertRaisesRegex(ValueError, "Wrong registry archive bytes"):
                dependency_notices.render(lock, folder, folder / "supplements")
            lock.write_bytes(lock.read_bytes() + b"\n# changed")
            with self.assertRaisesRegex(ValueError, "do not match Cargo.lock"):
                dependency_notices.verify(lock, notices)


if __name__ == "__main__":
    unittest.main()
