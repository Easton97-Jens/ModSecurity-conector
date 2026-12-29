#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build the Rust HTX filter into the exact contract-selected HAProxy source.

No connector C overlay is copied or patched. Output is task-local and must be
outside both source checkouts. This is a build receipt, not HTTP qualification.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import tarfile
from pathlib import Path


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(1024 * 1024):
            value.update(chunk)
    return value.hexdigest()


def command(args, *, root, environment=None):
    return subprocess.run(list(map(str, args)), cwd=root,
        env=environment, check=True, text=True, capture_output=True).stdout


def rust_sources(root: Path) -> str:
    # Bind the complete selected workspace, including untracked task files.
    names = subprocess.check_output(["git", "ls-files",
        "--cached", "--others", "--exclude-standard", "-z", "--", "*.rs",
        "Cargo.toml", "Cargo.lock", "rust-toolchain*", ".cargo/*"], cwd=root)
    value = hashlib.sha256()
    for raw in sorted(set(names.split(b"\0")) - {b""}):
        relative = Path(os.fsdecode(raw))
        if relative.is_absolute() or ".." in relative.parts:
            raise ValueError("Rust source path escapes the checkout")
        path = root / relative
        if path.is_symlink() or not path.is_file():
            raise ValueError("Rust source is not a regular file")
        value.update(raw + b"\0" + digest(path).encode() + b"\0")
    return value.hexdigest()


def verify_source(source: Path, archive: Path, contract: dict):
    if archive.stat().st_size > 16 * 1024 * 1024 or digest(archive) != contract["sha256"]:
        raise ValueError("HAProxy archive differs from the selected contract")
    if (source / "VERSION").read_text().strip() != contract["version"]:
        raise ValueError("HAProxy source version differs")
    total = 0
    with tarfile.open(archive, "r:gz") as packed:
        members = packed.getmembers()
        if len(members) > 5000:
            raise ValueError("HAProxy archive exceeds member bound")
        prefix = f"haproxy-{contract['version']}"
        seen = set()
        for member in members:
            relative = Path(member.name)
            if relative.is_absolute() or ".." in relative.parts or relative.parts[0] != prefix:
                raise ValueError("HAProxy archive path is invalid")
            relative = Path(*relative.parts[1:])
            if relative in seen:
                raise ValueError("HAProxy archive repeats a member")
            seen.add(relative)
            path = source / relative
            if member.isdir():
                if path.is_symlink() or not path.is_dir():
                    raise ValueError("HAProxy source directory differs")
            elif member.isfile():
                total += member.size
                if total > 128 * 1024 * 1024 or member.size > 16 * 1024 * 1024:
                    raise ValueError("HAProxy source exceeds extraction bound")
                if path.is_symlink() or not path.is_file() or path.stat().st_size != member.size:
                    raise ValueError("HAProxy source file differs")
                expected = packed.extractfile(member)
                if expected is None or hashlib.sha256(expected.read()).hexdigest() != digest(path):
                    raise ValueError("HAProxy source bytes differ from the archive")
            elif member.issym():
                if not path.is_symlink() or os.readlink(path) != member.linkname or \
                        not path.resolve().is_relative_to(source):
                    raise ValueError("HAProxy source symlink differs")
            else:
                raise ValueError("unsupported HAProxy archive member type")
        actual = {p.relative_to(source) for p in source.rglob("*")}
        if actual != seen - {Path(".")}:
            raise ValueError("HAProxy source contains unreviewed extra files")


def build(args):
    root = Path(__file__).resolve().parents[3]
    # This first native ABI contract selects the host's default native C ABI.
    # Reject overrides rather than generating declarations with a different
    # target, packing or enum width from the actual C object compilation.
    for key in ("CC", "LD", "CFLAGS", "CPPFLAGS", "OPT_CFLAGS", "ADDINC",
                "DEFINE", "SILENT_DEFINE", "MAKEFLAGS", "MAKEOVERRIDES", "CARGO_BUILD_TARGET"):
        if os.environ.get(key):
            raise ValueError(f"custom {key} is outside the selected native ABI contract")
    source = args.source.resolve(strict=True)
    archive = args.archive.resolve(strict=True)
    output = args.build_root
    if not output.is_absolute() or output.is_symlink():
        raise ValueError("build root must be an explicit absolute path")
    output = output.resolve()
    # Upstream Make expands ADDLIB into a shell recipe. Select paths that can
    # be represented there literally; subprocess argv quoting alone is not
    # sufficient for that second boundary.
    if re.fullmatch(r"/[A-Za-z0-9_./-]+", str(output)) is None:
        raise ValueError("native Make build path contains unsupported characters")
    allowed = Path(os.environ["BUILD_ROOT"]).resolve(strict=True)
    if not output.is_relative_to(allowed) or output == allowed or \
            output.is_relative_to(root) or output.is_relative_to(source) or output.exists():
        raise ValueError("select a fresh task-owned external build directory")
    contract_path = root / "connectors/haproxy/htx-overlay/version-contract.json"
    contract = json.loads(contract_path.read_text())
    verify_source(source, archive, contract)
    sdk_include = Path(os.environ["MODSECURITY_INCLUDE_DIR"]).resolve(strict=True)
    if not (sdk_include / "modsecurity/modsecurity.h").is_file():
        raise ValueError("select the native SDK headers")
    sdk_directory = Path(os.environ["MODSECURITY_LIB_DIR"]).resolve(strict=True)
    if re.fullmatch(r"/[A-Za-z0-9_./-]+", str(sdk_directory)) is None:
        raise ValueError("native SDK Make path contains unsupported characters")
    sdk = (sdk_directory / "libmodsecurity.so").resolve(strict=True)
    if not sdk.is_file() or sdk.stat().st_mode & 0o022:
        raise ValueError("select a protected native SDK shared library")
    native_sdk = {"path": str(sdk), "sha256": digest(sdk)}
    native_link = f" -L{sdk_directory} -Wl,-rpath,{sdk_directory} -lmodsecurity"
    binding = rust_sources(root)
    lock = digest(root / "Cargo.lock")
    output.mkdir(mode=0o700)
    host_source = output / "host-source"
    shutil.copytree(source, host_source, symlinks=True)
    # Verify the materialized copy as well, so compilation never relies only
    # on an earlier observation of a mutable input directory.
    verify_source(host_source, archive, contract)
    make_arguments = ["TARGET=linux-glibc", "USE_OPENSSL=1"]
    dry = command(["make", "-n", "--no-print-directory", *make_arguments,
        "V=1", "src/filters.o"], root=host_source)
    lines = [shlex.split(line) for line in dry.splitlines()
        if " -c -o src/filters.o src/filters.c" in line]
    if len(lines) != 1:
        raise ValueError("cannot identify the selected native compile command")
    flags = []
    for argument in lines[0][1:]:
        if argument.startswith(("-D", "-U")):
            flags.append(argument)
        elif argument.startswith("-I"):
            flags.append("-I" + str((host_source / argument[2:]).resolve(strict=True)))
    if "-DUSE_THREAD" not in flags or "-DUSE_OPENSSL" not in flags:
        raise ValueError("selected native build lacks required capabilities")
    argfile = output / "clang-args.txt"
    argfile.write_text("\n".join(flags) + "\n")
    environment = dict(os.environ, HAPROXY_HTX_SOURCE_DIR=str(host_source),
        HAPROXY_HTX_CLANG_ARGS=str(argfile), CARGO_TARGET_DIR=str(output / "rust-target"))
    compiler = command(["rustc", "--version", "--verbose"], root=root, environment=environment)
    stages = [
        ("rust-build", ["cargo", "build", "--locked", "-p", "modsecurity-connector-haproxy",
            "--lib", "--no-default-features", "--features",
            "native-htx,native-engine"]),
        ("host-build", ["make", "-C", host_source, *make_arguments, "-j", str(args.jobs),
            "ADDLIB=-Wl,--whole-archive " + str(output / "rust-target/debug/libmodsecurity_connector_haproxy.a")
            + " -Wl,--no-whole-archive -ldl -lpthread -lm -lrt -lutil" + native_link, "haproxy"]),
    ]
    for name, argv in stages:
        # Preserve bounded task-local raw compiler output for failure triage.
        with (output / (name + ".log")).open("w") as log:
            result = subprocess.run(list(map(str, argv)), cwd=root,
                env=environment, stdout=log, stderr=subprocess.STDOUT, check=False)
        if result.returncode:
            raise ValueError(f"{name} failed; inspect task-local build log")
    if rust_sources(root) != binding or digest(root / "Cargo.lock") != lock:
        raise ValueError("selected Rust sources changed during build")
    if digest(Path(native_sdk["path"])) != native_sdk["sha256"]:
        raise ValueError("selected native SDK changed during build")
    host = host_source / "haproxy"
    native = output / "rust-target/debug/libmodsecurity_connector_haproxy.a"
    version = command([host, "-vv"], root=root, environment=environment)
    if not version.startswith(f"HAProxy version {contract['version']}"):
        raise ValueError("built HAProxy reports another release")
    receipt = {"schema_version": 1, "version": contract["version"],
        "native_engine_feature": True, "native_sdk": native_sdk,
        "source_url": contract["source_url"], "archive_sha256": contract["sha256"],
        "version_contract_sha256": digest(contract_path), "rust_source_sha256": binding,
        "cargo_lock_sha256": lock, "builder_sha256": digest(Path(__file__)),
        "rust_compiler": compiler.strip(), "build_source": str(host_source),
        "compiler_argv": lines[0], "clang_args": flags, "clang_args_sha256": digest(argfile),
        "make_arguments": make_arguments, "host_version": version.splitlines()[0],
        "c_plugin_copied": False, "source_patched": False, "http_executed": False,
        "artifacts": {"haproxy": {"path": str(host), "sha256": digest(host)},
            "rust_staticlib": {"path": str(native), "sha256": digest(native)}}}
    review = output / "build-review.json"
    review.write_text(json.dumps(receipt, indent=2) + "\n")
    review.chmod(0o600)
    print(json.dumps({"build_review": str(review), "sha256": digest(review),
        "version": contract["version"], "http_executed": False}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--build-root", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--direct-engine", action="store_true", default=True,
        help="compatibility alias: every build links the direct HTX engine and selected native SDK")
    args = parser.parse_args()
    if not 1 <= args.jobs <= (os.cpu_count() or 1):
        parser.error("jobs must fit available logical CPUs")
    try:
        build(args)
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f"native HTX build failed: {error}\n")


if __name__ == "__main__":
    main()
