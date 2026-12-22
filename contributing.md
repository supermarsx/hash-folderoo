# Contributing

Open an issue for larger behavior changes. For bugs, provide a minimal example using invented paths and small disposable files. Never attach a real file inventory, backup, or directory tree with sensitive names.

Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. For file-changing commands, include the original fixtures, expected outputs, errors, and proof that unrelated data survives. See the [development guide](https://supermarsx.github.io/hash-folderoo/site/development.html).
