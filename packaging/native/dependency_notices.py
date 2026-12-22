"""Render exact upstream Rust notices from a directory of locked .crate files."""
import argparse
import hashlib
import io
import pathlib
import re
import tarfile
import tomllib

P = pathlib.Path
MATCH = re.compile(
    r"(?:^|/)(?:licen[cs][es][a-z]*|copying|notice|copyright|unlicense|authors)(?:[^a-z]|$)",
    re.I,
)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_lockfile(lockfile):
    return lockfile.read_bytes().replace(b"\r\n", b"\n")


def render(lockfile, archive_dir, supplement_dir):
    lock = read_lockfile(lockfile)
    packages = [item for item in tomllib.loads(lock.decode())["package"] if "source" in item]
    manifest = [
        "Hash Folderoo: third-party Rust dependency notices\n",
        f"Cargo.lock SHA-256: {digest(lock)}\n",
        "This inventory covers every registry crate in Cargo.lock, including target-specific,",
        "build and test dependencies. Not every listed crate ships in every binary.",
        "Crate-declared license expressions are shown as published. Project code",
        "is separately covered by license.md. Native installer toolchains are not",
        "part of this Cargo inventory.\n",
        "CRATE INVENTORY",
    ]
    blocks = {}
    for item in packages:
        if item["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Unrecognized source: {item['source']}")
        package = f"{item['name']}-{item['version']}"
        archive = (archive_dir / f"{package}.crate").read_bytes()
        if digest(archive) != item["checksum"]:
            raise ValueError(f"Wrong registry archive bytes: {package}")
        known = {}
        with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as payload:
            info = tomllib.loads(
                payload.extractfile(f"{package}/Cargo.toml").read().decode()
            )["package"]
            reported = info.get("license") or f"License file: {info['license-file']}"
            manifest.append(f"\n{package}: {reported}")
            for entry in sorted(payload.getmembers(), key=lambda x: x.name):
                if not entry.name.startswith(f"{package}/") or not entry.isfile():
                    continue
                name = entry.name[len(package) + 1:]
                if MATCH.search(name) or name == info.get("license-file"):
                    known[name] = payload.extractfile(entry).read()
            supplement = supplement_dir / package
            if supplement.is_dir():
                source = (supplement / "source.txt").read_text(encoding="utf-8").strip()
                for path in sorted(supplement.iterdir()):
                    if path.name != "source.txt":
                        known[f"{path.name} ({source})"] = path.read_bytes()
            # Upstream r-efi points to AUTHORS for its license and copyrights.
            author_license = package == "r-efi-5.3.0" and b"LICENSE:" in known.get(
                "AUTHORS", b""
            )
            if not author_license and not any(
                not n.lower().startswith("authors") for n in known
            ):
                raise ValueError(f"Missing license/notice text for {package}")
            for name, content in known.items():
                ref = digest(content)
                blocks.setdefault(ref, content)
                manifest.append(f"  {name} [sha256:{ref}]")
    result = bytearray(("\n".join(manifest) + "\n\nLICENSE AND NOTICE TEXTS\n").encode())
    for ref, content in blocks.items():
        result.extend((f"\n--- sha256:{ref} ---\n").encode())
        result.extend(content)
        if not content.endswith(b"\n"):
            result.extend(b"\n")
    return bytes(result)


def verify(lockfile, notices):
    expected = f"Cargo.lock SHA-256: {digest(read_lockfile(lockfile))}".encode()
    if expected not in notices.read_bytes().splitlines()[:4]:
        raise ValueError("Third-party dependency notices do not match Cargo.lock")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lockfile", type=P, default=P("Cargo.lock"))
    parser.add_argument("--notices", type=P, default=P("third-party-notices.txt"))
    parser.add_argument("--archives", type=P)
    parser.add_argument(
        "--supplements", type=P, default=P("packaging/native/notice-supplements")
    )
    args = parser.parse_args()
    if args.archives is None:
        verify(args.lockfile, args.notices)
    else:
        args.notices.write_bytes(render(args.lockfile, args.archives, args.supplements))


if __name__ == "__main__":
    main()
