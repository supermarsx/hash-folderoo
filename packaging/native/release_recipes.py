"""Generate checksum-pinned direct-install recipes for one release."""
import hashlib
import json
import os
from pathlib import Path
import re
import sys


def render(root, repo, tag, version, run):
    if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', repo):
        raise ValueError('Invalid repository name')
    if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', version):
        raise ValueError('Expected a stable three-component package version')
    if not re.fullmatch(r'v' + re.escape(version) + r'-sha\.[0-9a-f]{40}', tag):
        raise ValueError('Expected a full-commit release tag')
    if not re.fullmatch(r'[0-9]+', run):
        raise ValueError('Invalid workflow run number')
    url = f'https://github.com/{repo}/releases/download/{tag}'
    sums = {}
    for line in (root / 'SHA256SUMS.txt').read_text(encoding='ascii').splitlines():
        digest, name = line.split('  ', 1)
        if not re.fullmatch(r'[0-9a-f]{64}', digest) or name in sums:
            raise ValueError('Invalid package digest list')
        sums[name] = digest

    def archive(system, arch, ext):
        name = f'hash-folderoo-{version}-{system}-{arch}.{ext}'
        return f'{url}/{name}', sums[name]

    manifest = {
        'version': f'{version}.{run}',
        'homepage': f'https://github.com/{repo}',
        'description': 'Cross-platform folder hashing and comparison CLI',
        'license': 'MIT',
        'architecture': {},
        'bin': 'hash-folderoo.exe',
    }
    for key, arch in [('64bit', 'x64'), ('arm64', 'arm64')]:
        package_url, digest = archive('windows', arch, 'zip')
        manifest['architecture'][key] = {'url': package_url, 'hash': digest}

    formula = [
        'class HashFolderoo < Formula',
        '  desc "Cross-platform folder hashing and comparison CLI"',
        f'  homepage "https://github.com/{repo}"',
        f'  version "{version}.{run}"',
        '  license "MIT"',
    ]
    for system, os_selector in [('macos', 'on_macos'), ('linux', 'on_linux')]:
        formula.append(f'  {os_selector} do')
        for arch, cpu in [('x64', 'on_intel'), ('arm64', 'on_arm')]:
            package_url, digest = archive(system, arch, 'tar.gz')
            formula.extend([f'    {cpu} do', f'      url "{package_url}"',
                            f'      sha256 "{digest}"', '    end'])
        formula.append('  end')
    formula.extend(['', '  def install', '    bin.install "hash-folderoo"',
                    '  end', '', '  test', '    system bin/"hash-folderoo", "--version"',
                    '  end', 'end', ''])
    return {'hash-folderoo.rb': '\n'.join(formula),
            'hash-folderoo.json': json.dumps(manifest, indent=2) + '\n'}


def main():
    root = Path(sys.argv[1])
    recipes = render(root, os.environ['GITHUB_REPOSITORY'], os.environ['RELEASE_TAG'],
                     os.environ['RELEASE_VERSION'], os.environ['GITHUB_RUN_NUMBER'])
    with (root / 'SHA256SUMS.txt').open('a', encoding='ascii', newline='\n') as checksums:
        for name, recipe in recipes.items():
            body = recipe.encode('ascii')
            with (root / name).open('xb') as output:
                output.write(body)
            checksums.write(f'{hashlib.sha256(body).hexdigest()}  {name}\n')


if __name__ == '__main__':
    main()
