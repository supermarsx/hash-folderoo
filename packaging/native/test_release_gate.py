import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from release_gate import inventory, stage, verify_upload


class ReleaseGateTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / 'input'
        self.output = self.root / 'release'
        self.version = '1.0.2'
        for group, names in inventory(self.version).items():
            folder = self.source / group
            folder.mkdir(parents=True)
            for name in names:
                (folder / name).write_bytes(name.encode())

    def stage(self):
        stage(self.source, self.output, self.version)

    def test_exact_package_matrix_and_checksums(self):
        self.stage()
        self.assertEqual(len(list(self.output.iterdir())), 17)
        manifest = (self.output / 'SHA256SUMS.txt').read_text().splitlines()
        self.assertEqual(len(manifest), 16)
        for line in manifest:
            digest, name = line.split('  ')
            self.assertEqual(digest, hashlib.sha256((self.output / name).read_bytes()).hexdigest())

    def test_missing_package_and_unexpected_group(self):
        path = self.source / 'native-linux-x64' / 'hash-folderoo-1.0.2-linux-x64.deb'
        path.unlink()
        with self.assertRaises(ValueError):
            self.stage()
        self.assertFalse(self.output.exists())
        path.write_text('fixture')
        (self.source / 'native-other').mkdir()
        with self.assertRaises(ValueError):
            self.stage()

    def test_empty_package(self):
        path = self.source / 'native-windows-arm64' / 'hash-folderoo-1.0.2-windows-arm64.msi'
        path.write_bytes(b'')
        with self.assertRaises(ValueError):
            self.stage()
        self.assertFalse(self.output.exists())

    def test_draft_confirmation_requires_matching_digest(self):
        self.stage()
        file = self.root / 'receipt.json'
        data = {
            'isDraft': True, 'assets': [
                {'name': p.name, 'size': p.stat().st_size,
                 'digest': 'sha256:' + hashlib.sha256(p.read_bytes()).hexdigest()}
                for p in self.output.iterdir()
            ],
        }
        def verify():
            file.write_text(json.dumps(data))
            verify_upload(self.output, file)
        verify()
        data['assets'][0]['digest'] = None
        with self.assertRaises(ValueError):
            verify()
        data['isDraft'] = False
        with self.assertRaises(ValueError):
            verify()

if __name__ == '__main__':
    unittest.main()
