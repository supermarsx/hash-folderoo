# Hash Folderoo

**Find out what actually changed in a folder.** Hash Folderoo is a local Rust CLI that inventories file contents, compares folders or saved inventories, and previews file operations before you apply them.

[![Download](https://img.shields.io/badge/download-latest%20release-297F79?style=flat-square)](https://github.com/supermarsx/hash-folderoo/releases/latest)
[![Docs](https://img.shields.io/badge/docs-handbook-314155?style=flat-square)](https://supermarsx.github.io/hash-folderoo/)
[![CI](https://img.shields.io/github/actions/workflow/status/supermarsx/hash-folderoo/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/supermarsx/hash-folderoo/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-314155?style=flat-square)](license.md)

## What it does

- **Inventory files by content.** Save a JSON or CSV map so you can compare it later without rescanning the original folder.
- **Compare two trees.** Spot changed, missing, moved and identical files when checking a backup, migration or release staging folder.
- **Preview copy, rename and cleanup.** Review what would happen before changing files. Preview and apply are separate steps.
- **Read and share reports selectively.** Filter a saved JSON inventory or generate an HTML sidecar. A filtered report can still reveal filenames.

## Use cases

- **Check a backup or restore.** Compare the restored folder with the original without copying anything.
- **Verify a migration.** Save a JSON inventory before the move, then compare it against the destination using the same hash settings.
- **Stage a selective copy.** Preview missing and changed files, review the plan, then apply only when the destination is backed up.
- **Tidy a working tree.** Preview empty-directory removal or a batch rename before changing files.

The [use-case guide](https://supermarsx.github.io/hash-folderoo/use-cases.html) has more examples.

## Download and install

Use the download button above to pick the build for your OS and CPU. The [installation guide](https://supermarsx.github.io/hash-folderoo/installation.html) lists supported packages for each platform.

Verify what you download against the release's `SHA256SUMS.txt`. On Linux, install a downloaded DEB with `apt` or an RPM with `dnf` or `zypper`, where compatible. Releases also include a release-pinned Homebrew formula for macOS/Linux and a Scoop manifest for Windows. These are direct-install recipes, not listings in public package repositories. See the [installation guide](https://supermarsx.github.io/hash-folderoo/installation.html) for platform requirements, package-manager commands and checksums.

## Quick start

With two folders named `before` and `after` in your working directory:

```sh
hash-folderoo --version
hash-folderoo hashmap --path ./before --format json --output ./before.json
hash-folderoo compare --source ./before --target ./after
hash-folderoo report --input ./before.json --include entries --top-n 10
hash-folderoo copydiff --source ./before --target ./after --dry-run
```

The inventory command writes a file: choose a **new output path outside the scanned tree**. The comparison and report above print to the terminal. The last line previews copying without applying changes; keep `--save-plan` and `--git-diff-output` off if you don't want preview files written.

### Preview cleanup and renames

Try these on a disposable copy first:

```sh
hash-folderoo removempty --path ./example --dry-run --min-empty-depth 2
hash-folderoo renamer --path ./example --regex --pattern '^draft-' --replace 'final-' --dry-run
```

Keep `--dry-run` when you only want a preview. Removing it allows the cleanup and rename commands to change the tree. For copy, `--execute` applies changes to the destination.

## How releases are numbered

Current releases use `0.YY.N`: `YY` is the UTC commit year and `N` is the automatic sequence for that year. The same number appears in the CLI and packages. Failed builds can leave a gap; reruns use the original number.

## Handbook and source

[Command reference](https://supermarsx.github.io/hash-folderoo/commands.html) · [Common tasks](https://supermarsx.github.io/hash-folderoo/use-cases.html) · [Command builder](https://supermarsx.github.io/hash-folderoo/playground.html) · [Architecture](https://supermarsx.github.io/hash-folderoo/architecture.html) · [Build and test](https://supermarsx.github.io/hash-folderoo/development.html) · [GitHub](https://github.com/supermarsx/hash-folderoo)

## License

Hash Folderoo is [MIT licensed](license.md). Bundled dependencies retain their respective licenses; see [third-party notices](third-party-notices.txt).
