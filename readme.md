# Hash Folderoo

A Rust CLI for figuring out **what changed in a folder**. Inventory files by content, compare folders or saved maps, and preview copy and cleanup actions before committing to them. Everything runs locally.

[![Docs](https://img.shields.io/badge/docs-handbook-314155?style=flat-square)](https://supermarsx.github.io/hash-folderoo/site/)
[![Downloads](https://img.shields.io/badge/downloads-releases-297F79?style=flat-square)](https://github.com/supermarsx/hash-folderoo/releases)
[![License](https://img.shields.io/badge/license-MIT-314155?style=flat-square)](license.md)

## Install

Choose your OS and architecture on [GitHub Releases](https://github.com/supermarsx/hash-folderoo/releases). The [installation guide](https://supermarsx.github.io/hash-folderoo/site/installation.html) covers portable builds, installers, checksums and Linux package managers. If no release is listed, follow the [source build guide](https://supermarsx.github.io/hash-folderoo/site/development.html).

## Quick start

```sh
hash-folderoo hashmap --path ./before --output ./before.json
hash-folderoo compare --source ./before --target ./after
hash-folderoo report --input ./before.json --include entries --top-n 10
hash-folderoo copydiff --source ./before --target ./after --dry-run
```

Use a new inventory filename outside the scanned folder. The copy command above only previews; `--execute` changes the destination. Rename and empty-directory cleanup need an explicit `--dry-run` for preview. Keep reports private if they contain sensitive filenames.

[Command reference](https://supermarsx.github.io/hash-folderoo/site/commands.html) · [Use cases](https://supermarsx.github.io/hash-folderoo/site/use-cases.html) · [Command builder](https://supermarsx.github.io/hash-folderoo/site/playground.html) · [Architecture](https://supermarsx.github.io/hash-folderoo/site/architecture.html)
