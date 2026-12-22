# Updating the bundled Rust dependency notices

`third-party-notices.txt` includes the upstream crate license and notice texts
for every registry dependency in `Cargo.lock`, across target, build and test
configurations. It is an inventory rather than a claim that every crate ships in
every binary. Hash Folderoo's own terms are in `license.md`.

After changing `Cargo.lock`, fetch the locked crates from crates.io with Cargo
(`cargo fetch --locked`), then regenerate from the registry archive cache:

```sh
python3 packaging/native/dependency_notices.py --archives \
  "$HOME/.cargo/registry/cache/<crates.io-cache-directory>"
python3 packaging/native/dependency_notices.py
python3 -m unittest discover -s packaging/native -q
```

The generator checks the archive checksums before reading published license
metadata or copying an upstream text. If a crate archive has no notice/license
text, obtain the exact upstream copy from its corresponding source revision
and record the provenance alongside it in `notice-supplements`. Do not
substitute a generic template for an upstream copyright notice.

The release packaging verifies the checked-in inventory against the lockfile,
then checks the notice is present byte-for-byte in portable archives and
installed/extracted native packages. Review installer toolchain components
separately; the registry notice inventory does not audit an NSIS launcher,
WiX custom action, toolchain runtime, or separately downloaded dependency.
