#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Seal and apply a fixed documentation projection as data, without candidate imports."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import stat
import subprocess
import sys


PATHS = (
    "examples/apache/configuration-reference.md",
    "examples/apache/configuration-reference.de.md",
    "reports/connector-configuration-inventory.json",
)
DESIGN_PATHS = ("common/docs/design.md", "common/docs/design.de.md")
DESIGN_LIMIT = 65536
COMMON_REPLACEMENTS = {
    "examples/common/common-connector-configuration.md": (
        "of the Envoy ext_authz and Traefik ForwardAuth services",
        "of the shared C HTTP authorization services", 9),
    "examples/common/common-connector-configuration.de.md": (
        "der Dienste Envoy ext_authz und Traefik ForwardAuth",
        "der gemeinsamen C-HTTP-Autorisierungsdienste", 9),
    "examples/common/modsecurity-directives.md": (
        "Apache, NGINX, HAProxy, Envoy, Traefik, or lighttpd",
        "Apache, NGINX, HAProxy, or lighttpd", 1),
    "examples/common/modsecurity-directives.de.md": (
        "Apache-, NGINX-, HAProxy-, Envoy-, Traefik- oder lighttpd",
        "Apache-, NGINX-, HAProxy- oder lighttpd", 1),
}
COMMON_PATHS = (*DESIGN_PATHS, *COMMON_REPLACEMENTS)
NATIVE_ROUTES = {
    "Apache": "native-httpd-module",
    "NGINX": "native-nginx-http-module",
    "HAProxy": "native-htx-filter",
    "lighttpd": "patched-native-lighttpd",
}
RETIRED_ROUTES = {"Envoy": "ext_proc", "Traefik": "native-traefik-middleware"}
MANIFEST = "manifest.json"
MAX_FILE_SIZE = 4 * 1024 * 1024
MAX_MANIFEST_SIZE = 16384
SHA1 = re.compile(r"[0-9a-f]{40}\Z")
SHA256 = re.compile(r"[0-9a-f]{64}\Z")
RUN_ID = re.compile(r"[1-9]\d*-[1-9]\d*\Z", re.ASCII)
DIRECTORY_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC
FILE_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def identity(parent_sha: str, candidate_sha: str, run_id: str) -> dict[str, object]:
    require(isinstance(parent_sha, str) and SHA1.fullmatch(parent_sha) is not None, "invalid Parent revision")
    require(isinstance(candidate_sha, str) and SHA1.fullmatch(candidate_sha) is not None, "invalid candidate revision")
    require(isinstance(run_id, str) and RUN_ID.fullmatch(run_id) is not None, "invalid workflow run identity")
    return {"schema_version": 1, "parent_sha": parent_sha, "candidate_sha": candidate_sha, "run_id": run_id}


def open_directory(path: Path) -> int:
    value = os.fspath(path)
    require(path.is_absolute() and os.path.normpath(value) == value, "directory must be absolute and normalized")
    descriptor = os.open(path.anchor, DIRECTORY_FLAGS)
    try:
        for part in path.parts[1:]:
            child = os.open(part, DIRECTORY_FLAGS, dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        return descriptor
    except BaseException:
        os.close(descriptor)
        raise


def open_parent(root: int, relative: str, *, create: bool = False) -> tuple[int, str]:
    require(relative in (*PATHS, *COMMON_PATHS, MANIFEST), "unregistered document path")
    parts = relative.split("/")
    descriptor = os.dup(root)
    try:
        for part in parts[:-1]:
            if create:
                try:
                    os.mkdir(part, mode=0o700, dir_fd=descriptor)
                except FileExistsError:
                    pass
            child = os.open(part, DIRECTORY_FLAGS, dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        return descriptor, parts[-1]
    except BaseException:
        os.close(descriptor)
        raise


def regular_file(metadata: os.stat_result, limit: int) -> None:
    require(stat.S_ISREG(metadata.st_mode), "document must be a regular file")
    require(metadata.st_nlink == 1, "document hardlinks are forbidden")
    require(metadata.st_mode & (0o111 | stat.S_ISUID | stat.S_ISGID | stat.S_ISVTX) == 0, "executable or special document mode")
    require(0 <= metadata.st_size <= limit, "document size limit exceeded")


def read_file(root: int, relative: str, limit: int = MAX_FILE_SIZE) -> bytes:
    parent, name = open_parent(root, relative)
    try:
        descriptor = os.open(name, FILE_FLAGS, dir_fd=parent)
        try:
            before = os.fstat(descriptor)
            regular_file(before, limit)
            chunks = []
            remaining = limit + 1
            while remaining:
                chunk = os.read(descriptor, min(65536, remaining))
                if not chunk:
                    break
                chunks.append(chunk)
                remaining -= len(chunk)
            data = b"".join(chunks)
            after = os.fstat(descriptor)
            require(len(data) <= limit and len(data) == before.st_size, "document changed or exceeds size limit")
            fields = ("st_dev", "st_ino", "st_mode", "st_nlink", "st_size", "st_mtime_ns", "st_ctime_ns")
            require(all(getattr(before, field) == getattr(after, field) for field in fields), "document changed during read")
            current = os.stat(name, dir_fd=parent, follow_symlinks=False)
            require(all(getattr(before, field) == getattr(current, field) for field in fields), "document replaced during read")
            return data
        finally:
            os.close(descriptor)
    finally:
        os.close(parent)


def unique_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON object key")
        result[key] = value
    return result


def reject_json_constant(value: str) -> object:
    raise ValueError("non-finite JSON value")


def json_data(data: bytes | str) -> object:
    text = data.decode("utf-8") if isinstance(data, bytes) else data
    return json.loads(text, object_pairs_hook=unique_object,
                      parse_constant=reject_json_constant)


def manifest_data(data: bytes) -> dict[str, object]:
    payload = json_data(data)
    if not isinstance(payload, dict):
        raise ValueError("invalid manifest fields")
    return payload


def validate_document(relative: str, data: bytes) -> None:
    text = data.decode("utf-8")
    if relative == PATHS[2]:
        payload = json_data(text)
        require(isinstance(payload, dict) and type(payload.get("schema_version")) is int
                and payload["schema_version"] == 1 and isinstance(payload.get("options"), list), "invalid inventory JSON schema")


def validate_tree(root: int, *, artifact: bool) -> None:
    allowed_files = set(PATHS) | ({MANIFEST} if artifact else set())
    allowed_directories = {"examples", "examples/apache", "reports"}
    found = set()

    def visit(directory: int, prefix: str = "") -> None:
        # Open a fresh directory stream: the root descriptor can predate file
        # creation, and duplicate descriptors share directory iteration state.
        stream = os.open(".", DIRECTORY_FLAGS, dir_fd=directory)
        try:
            names = os.listdir(stream)
        finally:
            os.close(stream)
        for name in names:
            relative = f"{prefix}/{name}" if prefix else name
            metadata = os.stat(name, dir_fd=directory, follow_symlinks=False)
            if relative in allowed_directories:
                require(stat.S_ISDIR(metadata.st_mode), "unsafe document directory")
                child = os.open(name, DIRECTORY_FLAGS, dir_fd=directory)
                try:
                    visit(child, relative)
                finally:
                    os.close(child)
            elif relative in allowed_files:
                regular_file(metadata, MAX_MANIFEST_SIZE if relative == MANIFEST else MAX_FILE_SIZE)
                found.add(relative)
            else:
                raise ValueError("unexpected projection path")
    visit(root)
    require(found == allowed_files, "incomplete document projection")


def write_new(root: int, relative: str, data: bytes) -> None:
    parent, name = open_parent(root, relative, create=True)
    try:
        descriptor = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=parent)
        try:
            with os.fdopen(descriptor, "wb", closefd=False) as stream:
                stream.write(data)
                stream.flush()
                os.fsync(descriptor)
        finally:
            os.close(descriptor)
    finally:
        os.close(parent)


def seal(projection_root: Path, artifact_root: Path, parent_sha: str, candidate_sha: str, run_id: str) -> None:
    manifest = identity(parent_sha, candidate_sha, run_id)
    source = open_directory(projection_root)
    try:
        validate_tree(source, artifact=False)
        documents = {relative: read_file(source, relative) for relative in PATHS}
        for relative, data in documents.items():
            validate_document(relative, data)
        validate_tree(source, artifact=False)
    finally:
        os.close(source)
    manifest["files"] = [{"path": relative, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
                         for relative, data in documents.items()]
    require(artifact_root.is_absolute() and os.path.normpath(os.fspath(artifact_root)) == os.fspath(artifact_root), "artifact root must be absolute and normalized")
    parent = open_directory(artifact_root.parent)
    try:
        os.mkdir(artifact_root.name, mode=0o700, dir_fd=parent)
        output = os.open(artifact_root.name, DIRECTORY_FLAGS, dir_fd=parent)
        try:
            for relative, data in documents.items():
                write_new(output, relative, data)
            write_new(output, MANIFEST, (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode("utf-8"))
            validate_tree(output, artifact=True)
        finally:
            os.close(output)
    finally:
        os.close(parent)


def admitted_documents(artifact_root: Path, parent_sha: str, candidate_sha: str, run_id: str) -> dict[str, bytes]:
    expected = identity(parent_sha, candidate_sha, run_id)
    source = open_directory(artifact_root)
    try:
        validate_tree(source, artifact=True)
        manifest = manifest_data(read_file(source, MANIFEST, MAX_MANIFEST_SIZE))
        if set(manifest) != {*expected, "files"}:
            raise ValueError("invalid manifest fields")
        require(type(manifest["schema_version"]) is int and all(manifest[key] == value for key, value in expected.items()), "manifest workflow identity mismatch")
        entries = manifest["files"]
        require(isinstance(entries, list) and len(entries) == len(PATHS), "invalid manifest document count")
        seen = set()
        documents = {}
        for entry in entries:
            require(isinstance(entry, dict) and set(entry) == {"path", "size", "sha256"}, "invalid manifest document entry")
            relative = entry["path"]
            require(isinstance(relative, str) and relative in PATHS and relative not in seen, "unregistered or duplicate manifest document")
            seen.add(relative)
            require(type(entry["size"]) is int and 0 <= entry["size"] <= MAX_FILE_SIZE, "invalid manifest document size")
            require(isinstance(entry["sha256"], str) and SHA256.fullmatch(entry["sha256"]) is not None, "invalid manifest document digest")
            data = read_file(source, relative)
            require(len(data) == entry["size"] and hashlib.sha256(data).hexdigest() == entry["sha256"], "manifest document bytes mismatch")
            validate_document(relative, data)
            documents[relative] = data
        require(seen == set(PATHS), "incomplete manifest document set")
        validate_tree(source, artifact=True)
        return documents
    finally:
        os.close(source)


def _file_identity(metadata: os.stat_result) -> tuple[int, ...]:
    return tuple(getattr(metadata, field) for field in (
        "st_dev", "st_ino", "st_mode", "st_nlink", "st_size", "st_mtime_ns", "st_ctime_ns"))


def _replace_document(target: int, relative: str, data: bytes, expected: bytes | None) -> None:
    parent, name = open_parent(target, relative)
    temporary = ".submodule-document-" + secrets.token_hex(16)
    descriptor = -1
    try:
        existing = os.stat(name, dir_fd=parent, follow_symlinks=False)
        regular_file(existing, MAX_FILE_SIZE)
        if expected is not None:
            require(read_file(target, relative) == expected, "destination content changed before publication")
        require(_file_identity(existing) == _file_identity(os.stat(name, dir_fd=parent, follow_symlinks=False)),
                "destination changed before publication")
        descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o644, dir_fd=parent)
        with os.fdopen(descriptor, "wb", closefd=False) as stream:
            stream.write(data)
            stream.flush()
            os.fsync(descriptor)
        current = os.stat(name, dir_fd=parent, follow_symlinks=False)
        require(_file_identity(existing) == _file_identity(current), "destination changed during publication")
        os.replace(temporary, name, src_dir_fd=parent, dst_dir_fd=parent)
    finally:
        if descriptor >= 0:
            os.close(descriptor)
        try:
            os.unlink(temporary, dir_fd=parent)
        except FileNotFoundError:
            pass
        os.close(parent)


def _publish_documents(repo_root: Path, documents: dict[str, bytes],
                       expected: dict[str, bytes] | None = None) -> None:
    require(set(documents) in (set(PATHS), set(COMMON_PATHS)), "unregistered document set")
    target = open_directory(repo_root)
    try:
        for relative in documents:
            current = read_file(target, relative)
            if expected is not None:
                require(current == expected[relative], "destination content changed before publication")
        for relative, data in documents.items():
            _replace_document(target, relative, data, None if expected is None else expected[relative])
    finally:
        os.close(target)


def apply(artifact_root: Path, repo_root: Path, parent_sha: str, candidate_sha: str, run_id: str) -> None:
    documents = admitted_documents(artifact_root, parent_sha, candidate_sha, run_id)
    _publish_documents(repo_root, documents)


def _route_row(line: str) -> tuple[str, str] | None:
    if not line.startswith("|"):
        return None
    cells = line.split("|", 3)
    if len(cells) != 4:
        return None
    route = cells[2].strip()
    tick = chr(96)
    if len(route) < 3 or not route.startswith(tick) or not route.endswith(tick):
        return None
    value = route[1:-1]
    if tick in value:
        return None
    return cells[1].strip(), value


def project_route_rows(data: bytes) -> bytes:
    require(len(data) <= DESIGN_LIMIT, "design document size limit exceeded")
    lines = data.decode("utf-8").splitlines(keepends=True)
    parsed = [_route_row(line) for line in lines]
    rows = [row for row in parsed if row is not None]
    routes = dict(rows)
    require(len(routes) == len(rows), "duplicate selected-route row")
    require(routes in (NATIVE_ROUTES, NATIVE_ROUTES | RETIRED_ROUTES),
            "unrecognized selected-route contract")
    return "".join(line for line, row in zip(lines, parsed, strict=True)
                   if row is None or row[0] not in RETIRED_ROUTES).encode("utf-8")


def project_common_document(relative: str, data: bytes) -> bytes:
    require(len(data) <= DESIGN_LIMIT, "Common document size limit exceeded")
    if relative in DESIGN_PATHS:
        return project_route_rows(data)
    require(relative in COMMON_REPLACEMENTS, "unregistered Common document")
    old, new, count = COMMON_REPLACEMENTS[relative]
    old_bytes, new_bytes = old.encode("utf-8"), new.encode("utf-8")
    observed = (data.count(old_bytes), data.count(new_bytes))
    require(observed in ((count, 0), (0, count)), "unrecognized Common prose contract")
    return data.replace(old_bytes, new_bytes)


def _parent_common_blob(repo_root: Path, parent_sha: str, relative: str) -> bytes:
    if SHA1.fullmatch(parent_sha) is None or relative not in COMMON_PATHS:
        raise ValueError("unregistered Parent design reference")
    reference = parent_sha + ":" + relative
    metadata = subprocess.check_output(
        ["git", "ls-tree", parent_sha, "--", relative], cwd=repo_root,
        stderr=subprocess.DEVNULL).decode("ascii").split()
    require(len(metadata) == 4 and metadata[0:2] == ["100644", "blob"]
            and metadata[3] == relative, "invalid committed design document mode")
    size = subprocess.check_output(
        ["git", "cat-file", "-s", reference], cwd=repo_root,
        stderr=subprocess.DEVNULL).strip()
    require(size.isdigit() and int(size) <= DESIGN_LIMIT, "design document size limit exceeded")
    return subprocess.check_output(
        ["git", "show", reference], cwd=repo_root, stderr=subprocess.DEVNULL)


def project_common_documents(repo_root: Path, parent_sha: str, *, restore: bool = False) -> None:
    require(SHA1.fullmatch(parent_sha) is not None, "invalid Parent revision")
    target = open_directory(repo_root)
    try:
        actual_root = subprocess.check_output(
            ["git", "rev-parse", "--show-toplevel"], cwd=repo_root,
            stderr=subprocess.DEVNULL).decode("utf-8").rstrip("\n")
        require(actual_root == os.fspath(repo_root), "Parent root must be the exact repository root")
        current = {relative: read_file(target, relative, DESIGN_LIMIT) for relative in COMMON_PATHS}
        baseline = {relative: _parent_common_blob(repo_root, parent_sha, relative) for relative in COMMON_PATHS}
        projected = {relative: project_common_document(relative, data) for relative, data in baseline.items()}
        for relative in COMMON_PATHS:
            require(current[relative] in (baseline[relative], projected[relative]),
                    "design document differs from the committed projection")
    finally:
        os.close(target)
    desired = baseline if restore else projected
    if desired != current:
        _publish_documents(repo_root, desired, current)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for command in ("seal", "apply"):
        subparser = commands.add_parser(command)
        subparser.add_argument("--artifact-root", type=Path, required=True)
        subparser.add_argument("--parent-sha", required=True)
        subparser.add_argument("--candidate-sha", required=True)
        subparser.add_argument("--run-id", required=True)
        subparser.add_argument("--projection-root" if command == "seal" else "--repo-root", type=Path, required=True)
    for command in ("project-common-documents", "restore-common-documents"):
        common = commands.add_parser(command)
        common.add_argument("--repo-root", type=Path, required=True)
        common.add_argument("--parent-sha", required=True)
    args = parser.parse_args(argv)
    try:
        if args.command in ("project-common-documents", "restore-common-documents"):
            project_common_documents(args.repo_root, args.parent_sha,
                                     restore=args.command == "restore-common-documents")
        elif args.command == "seal":
            seal(args.projection_root, args.artifact_root, args.parent_sha, args.candidate_sha, args.run_id)
        else:
            apply(args.artifact_root, args.repo_root, args.parent_sha, args.candidate_sha, args.run_id)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"submodule document projection: FAIL: {error}", file=sys.stderr)
        return 1
    print(f"submodule document projection: {args.command} PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
