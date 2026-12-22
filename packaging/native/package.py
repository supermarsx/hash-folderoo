"""Pack an already built and locally smoke-tested Hash Folderoo executable."""
import argparse
import pathlib
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile
import zipfile

import dependency_notices

P = pathlib.Path
NAME = "hash-folderoo"

def run(*args):
    subprocess.run([str(x) for x in args], check=True)

def pack_zip(path, contents):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, file in contents.items():
            z.write(file, name)
    with zipfile.ZipFile(path) as z:
        if sorted(z.namelist()) != sorted(contents) or z.testzip():
            raise ValueError(f"Bad ZIP inventory: {path}")
        for name, file in contents.items():
            if z.read(name) != file.read_bytes():
                raise ValueError(f"Wrong ZIP payload: {name}")

def pack_tar(path, contents):
    with tarfile.open(path, "w:gz") as t:
        for name, file in contents.items():
            t.add(file, arcname=name)
    with tarfile.open(path, "r:gz") as t:
        if sorted(t.getnames()) != sorted(contents):
            raise ValueError(f"Bad tar inventory: {path}")
        for name, file in contents.items():
            entry = t.getmember(name)
            with t.extractfile(entry) as handle:
                if not entry.isfile() or handle.read() != file.read_bytes():
                    raise ValueError(f"Wrong tar payload: {name}")

def copy(src, dst, mode):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dst)
    dst.chmod(mode)

def deb(package_dir, version, arch, exe, license_file, notices, dest):
    deb_arch = {"x64": "amd64", "arm64": "arm64"}[arch]
    tree = package_dir / "deb"
    copy(exe, tree / "usr/bin" / NAME, 0o755)
    copy(license_file, tree / "usr/share/doc" / NAME / "copyright", 0o644)
    copy(notices, tree / "usr/share/doc" / NAME / notices.name, 0o644)
    control = tree / "DEBIAN/control"
    control.parent.mkdir()
    control.write_text(
        f"Package: {NAME}\nVersion: {version}\nArchitecture: {deb_arch}\n"
        "Maintainer: supermarsx\nSection: utils\nPriority: optional\n"
        "Description: Folder inventory and comparison CLI\n", encoding="utf-8"
    )
    run("dpkg-deb", "--root-owner-group", "-Zgzip", "-z3", "--threads-max=1", "--build", tree, dest)
    unpack = package_dir / "deb-check"
    run("dpkg-deb", "--extract", dest, unpack)
    check_notice(unpack / "usr/share/doc" / NAME / notices.name, notices)
    check_executable(unpack / "usr/bin" / NAME, exe, version)

def rpm(package_dir, version, arch, exe, license_file, notices, dest):
    rpm_arch = {"x64": "x86_64", "arm64": "aarch64"}[arch]
    top = package_dir / "rpm"
    for path in ["BUILD", "BUILDROOT", "RPMS", "SOURCES", "SPECS", "SRPMS"]:
        (top / path).mkdir(parents=True)
    copy(exe, top / "SOURCES" / NAME, 0o755)
    copy(license_file, top / "SOURCES/license.md", 0o644)
    copy(notices, top / "SOURCES" / notices.name, 0o644)
    spec = top / "SPECS/hash-folderoo.spec"
    spec.write_text(f"""Name: {NAME}
Version: {version}
Release: 1
Summary: Folder inventory and comparison CLI
License: MIT
Source0: {NAME}
Source1: license.md
Source2: {notices.name}
%global debug_package %{{nil}}
%global __brp_strip /bin/true
%description
Build and compare directory inventories.
%install
install -Dpm0755 %{{SOURCE0}} %{{buildroot}}%{{_bindir}}/{NAME}
install -Dpm0644 %{{SOURCE1}} %{{buildroot}}%{{_datadir}}/licenses/{NAME}/license.md
install -Dpm0644 %{{SOURCE2}} %{{buildroot}}%{{_datadir}}/licenses/{NAME}/{notices.name}
%files
%license %{{_datadir}}/licenses/{NAME}/{notices.name}
%{{_bindir}}/{NAME}
%license %{{_datadir}}/licenses/{NAME}/license.md
""", encoding="utf-8")
    run("rpmbuild", "-bb", "--define", f"_topdir {top}", "--target", rpm_arch, spec)
    built = list((top / "RPMS").rglob("*.rpm"))
    if len(built) != 1:
        raise ValueError("Unexpected RPM inventory")
    shutil.copyfile(built[0], dest)
    with tempfile.TemporaryFile() as cpio:
        subprocess.run(["rpm2cpio", str(dest)], check=True, stdout=cpio)
        cpio.seek(0)
        unpack = package_dir / "rpm-check"
        unpack.mkdir()
        subprocess.run(["cpio", "-id", "--no-absolute-filenames"], cwd=unpack, stdin=cpio, check=True)
    check_notice(unpack / "usr/share/licenses" / NAME / notices.name, notices)
    check_executable(unpack / "usr/bin" / NAME, exe, version)

def mac_package(package_dir, version, exe, license_file, notices, dest):
    tree = package_dir / "mac"
    copy(exe, tree / "bin" / NAME, 0o755)
    copy(license_file, tree / "share/doc" / NAME / "license.md", 0o644)
    copy(notices, tree / "share/doc" / NAME / notices.name, 0o644)
    run("pkgbuild", "--root", tree, "--identifier", "io.github.supermarsx.hash-folderoo",
        "--version", version, "--install-location", "/usr/local", dest)
    expanded = package_dir / "pkg-check"
    run("pkgutil", "--expand-full", dest, expanded)
    candidates = [p for p in expanded.rglob(NAME) if p.is_file()]
    if len(candidates) != 1:
        raise ValueError("Unexpected macOS payload")
    check_executable(candidates[0], exe, version)
    packaged = list(expanded.rglob(notices.name))
    if len(packaged) != 1:
        raise ValueError("Unexpected macOS notice inventory")
    check_notice(packaged[0], notices)

def check_notice(actual, wanted):
    if not actual.is_file() or actual.read_bytes() != wanted.read_bytes():
        raise ValueError(f"Unexpected notice bytes in {actual}")

def check_executable(actual, wanted, version):
    if actual.read_bytes() != wanted.read_bytes():
        raise ValueError(f"Unexpected executable bytes in {actual}")
    if not actual.stat().st_mode & stat.S_IXUSR:
        raise ValueError("Packaged executable isn't executable")
    out = subprocess.check_output([str(actual), "--version"], text=True).strip()
    if out != f"{NAME} {version}":
        raise ValueError(f"Unexpected version output: {out}")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--os", required=True, choices=["linux", "windows", "macos"])
    parser.add_argument("--arch", required=True, choices=["x64", "arm64"])
    parser.add_argument("--version", required=True)
    parser.add_argument("--binary", required=True, type=P)
    parser.add_argument("--license", required=True, type=P)
    parser.add_argument("--notices", type=P)
    parser.add_argument("--out", required=True, type=P)
    parser.add_argument("--archive-only", action="store_true")
    args = parser.parse_args()
    version = args.version
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", version):
        parser.error("Expected a stable three-component version")
    exe = args.binary.resolve(strict=True)
    license_file = args.license.resolve(strict=True)
    if not exe.is_file() or exe.stat().st_size == 0:
        parser.error("Expected nonempty executable")
    root = P(__file__).resolve().parents[2]
    if args.notices is None:
        notices = root / "third-party-notices.txt"
        dependency_notices.verify(root / "Cargo.lock", notices)
    else:
        notices = args.notices.resolve(strict=True)
    if not notices.is_file() or notices.stat().st_size == 0:
        parser.error("Expected nonempty third-party notices")
    output = args.out.resolve()
    output.mkdir()
    name = f"{NAME}-{version}-{args.os}-{args.arch}"
    contents = {NAME+(".exe" if args.os=="windows" else ""): exe, "license.md": license_file, "third-party-notices.txt": notices}
    if args.os == "windows":
        pack_zip(output / f"{name}.zip", contents)
    else:
        pack_tar(output / f"{name}.tar.gz", contents)
    if args.archive_only:
        return
    with tempfile.TemporaryDirectory(prefix="folderoo-native-") as tmp:
        folder = P(tmp)
        if args.os == "linux":
            deb(folder, version, args.arch, exe, license_file, notices, output / f"{name}.deb")
            rpm(folder, version, args.arch, exe, license_file, notices, output / f"{name}.rpm")
        elif args.os == "macos":
            mac_package(folder, version, exe, license_file, notices, output / f"{name}.pkg")

if __name__ == "__main__":
    main()
