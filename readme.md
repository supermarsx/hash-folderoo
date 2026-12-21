# Hash Folderoo

A Rust command-line toolkit for answering **what changed in this folder?** Create a file inventory, compare two copies, or inspect a saved inventory without sharing your files with a service.

[![Download](https://img.shields.io/badge/download-latest%20release-297F79?style=flat-square)](https://github.com/supermarsx/hash-folderoo/releases/latest)
[![Documentation](https://img.shields.io/badge/docs-user%20guide-314155?style=flat-square)](https://supermarsx.github.io/hash-folderoo/)
[![CI](https://github.com/supermarsx/hash-folderoo/actions/workflows/ci.yml/badge.svg)](https://github.com/supermarsx/hash-folderoo/actions/workflows/ci.yml)

## Quick start

After installing, save an inventory to an explicit file or compare two folders without changing either one:

```sh
hash-folderoo hashmap --path ./example --output ./inventory.json
hash-folderoo compare --source ./before --target ./after
```

- **Inventory files** before or after a migration.
- **Compare two directories** without judging file contents by timestamps alone.
- **Inspect a saved inventory** for counts, duplicate content, or large files.

Start with read-only comparisons. Copy, rename and empty-directory cleanup can change files. Check the [user guide](https://supermarsx.github.io/hash-folderoo/) for command limits and use a disposable copy to try file-changing operations.

## More

[Use cases](https://supermarsx.github.io/hash-folderoo/use-cases.html) · [Command builder](https://supermarsx.github.io/hash-folderoo/playground.html) · [Development](https://supermarsx.github.io/hash-folderoo/development.html) · [License](license.md)
