import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from release_gate import inventory
from release_recipes import render


class ReleaseRecipesTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.version = '0.1.0'
        self.repo = 'supermarsx/hash-folderoo'
        self.tag = f'v{self.version}-sha.' + 'a' * 40
        self.sums = {
            name: hashlib.sha256(name.encode()).hexdigest()
            for group in inventory(self.version).values() for name in sorted(group)
        }
        self.write_sums()

    def write_sums(self):
        (self.root / 'SHA256SUMS.txt').write_text(
            ''.join(f'{digest}  {name}\n' for name, digest in self.sums.items()),
            encoding='ascii',
        )

    def test_recipes_pin_all_six_native_archives(self):
        output = render(self.root, self.repo, self.tag, self.version, '17')
        scoop = json.loads(output['hash-folderoo.json'])
        self.assertEqual(set(scoop['architecture']), {'64bit', 'arm64'})
        for label, arch in (('64bit', 'x64'), ('arm64', 'arm64')):
            filename = f'hash-folderoo-{self.version}-windows-{arch}.zip'
            self.assertTrue(scoop['architecture'][label]['url'].endswith(f'/{self.tag}/{filename}'))
            self.assertEqual(scoop['architecture'][label]['hash'], self.sums[filename])
        homebrew = output['hash-folderoo.rb']
        for platform in ('linux', 'macos'):
            for arch in ('x64', 'arm64'):
                filename = f'hash-folderoo-{self.version}-{platform}-{arch}.tar.gz'
                self.assertIn(f'/{self.tag}/{filename}', homebrew)
                self.assertIn(self.sums[filename], homebrew)

    def test_missing_native_digest_blocks_recipe_generation(self):
        self.sums.pop(f'hash-folderoo-{self.version}-linux-arm64.tar.gz')
        self.write_sums()
        with self.assertRaises(KeyError):
            render(self.root, self.repo, self.tag, self.version, '17')

    def test_moving_or_short_tags_are_not_allowed(self):
        for tag in ('latest', 'v0.1.0-sha.aaaa'):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                render(self.root, self.repo, tag, self.version, '17')
