"""Refuse incomplete or renamed native release assets."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tomllib

def inventory(version):
    extensions = {
        'linux': ('.tar.gz', '.deb', '.rpm'),
        'macos': ('.tar.gz', '.pkg'),
        'windows': ('.zip', '.msi', '-setup.exe'),
    }
    return {
        f'native-{system}-{arch}': {
            f'hash-folderoo-{version}-{system}-{arch}{suffix}' for suffix in suffixes
        }
        for system, suffixes in extensions.items() for arch in ('x64', 'arm64')
    }

def stage(source, destination, version):
    required = inventory(version)
    if {p.name for p in source.iterdir()} != set(required):
        raise ValueError('Missing or unexpected native artifact groups')
    paths = []
    for group, names in required.items():
        group_paths = list((source / group).iterdir())
        if {p.name for p in group_paths} != names:
            raise ValueError(f'Asset inventory mismatch for {group}')
        for path in group_paths:
            if not path.is_file() or path.is_symlink() or path.stat().st_size <= 0:
                raise ValueError(f'Missing or empty package: {path.name}')
            paths.append(path)
    destination.mkdir()
    with (destination / 'SHA256SUMS.txt').open('x', encoding='ascii', newline='\n') as checksums:
        for path in sorted(paths, key=lambda x: x.name):
            with path.open('rb') as f:
                checksum = hashlib.file_digest(f, 'sha256').hexdigest()
            shutil.copyfile(path, destination / path.name)
            checksums.write(f'{checksum}  {path.name}\n')

def verify_upload(source, receipt):
    local = {p.name: p.stat().st_size for p in source.iterdir()}
    data = json.loads(receipt.read_text(encoding='utf-8'))
    assets = data['assets']
    if not data['isDraft'] or len(assets) != len(local) or {a['name']: a['size'] for a in assets} != local:
        raise ValueError('Upload does not match the draft file inventory')
    for asset in assets:
        with (source / asset['name']).open('rb') as f:
            expected = 'sha256:' + hashlib.file_digest(f, 'sha256').hexdigest()
        if asset.get('digest') != expected:
            raise ValueError(f"Upload digest missing or different: {asset['name']}")

if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--version')
    p.add_argument('--check-upload', action='store_true')
    p.add_argument('source', type=Path)
    p.add_argument('destination', type=Path)
    a = p.parse_args()
    if a.check_upload:
        verify_upload(a.source, a.destination)
    elif a.version:
        stage(a.source, a.destination, a.version)
    else:
        with Path('Cargo.toml').open('rb') as f:
            stage(a.source, a.destination, tomllib.load(f)['package']['version'])
