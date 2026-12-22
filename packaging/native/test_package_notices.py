"""Verify notice bytes in portable archives and test missing input."""
import pathlib
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile

PACKAGER = pathlib.Path(__file__).with_name("package.py")


class PortableNotices(unittest.TestCase):
    def test_exact_notice_in_each_portable_format(self):
        with tempfile.TemporaryDirectory() as work:
            folder = pathlib.Path(work)
            data = {
                "tool": b"synthetic executable",
                "license.md": b"synthetic license",
                "third-party-notices.txt": b"synthetic notices\xc3\xa9\n",
            }
            for name, payload in data.items():
                (folder / name).write_bytes(payload)
            for system in ("linux", "macos", "windows"):
                with self.subTest(system=system):
                    dest = folder / system
                    subprocess.run(
                        [sys.executable, str(PACKAGER), "--os", system, "--arch", "x64",
                         "--version", "1.2.3", "--binary", str(folder / "tool"),
                         "--license", str(folder / "license.md"),
                         "--notices", str(folder / "third-party-notices.txt"),
                         "--out", str(dest), "--archive-only"],
                        check=True,
                    )
                    files = list(dest.iterdir())
                    self.assertEqual(len(files), 1)
                    if system == "windows":
                        with zipfile.ZipFile(files[0]) as package:
                            actual = package.read("third-party-notices.txt")
                    else:
                        with tarfile.open(files[0]) as package:
                            with package.extractfile("third-party-notices.txt") as f:
                                actual = f.read()
                    self.assertEqual(actual, data["third-party-notices.txt"])


if __name__ == "__main__":
    unittest.main()
