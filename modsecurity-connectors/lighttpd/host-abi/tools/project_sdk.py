#!/usr/bin/env python3
"""Project a verified Lighttpd release into an ABI-2 declarations-only source tree.

This offline source step does not configure, compile, link, or run a host. The
CLI reads the Parent version contract and the adjacent reviewed header patch;
its JSON receipt belongs outside the projected source tree.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import sys
import tarfile
from pathlib import Path, PurePosixPath

HEADERS = frozenset(
    {
        "src/http_chunk.h",
        "src/plugin.h",
        "src/plugins.h",
        "src/request.h",
    }
)
MAX_ARCHIVE_BYTES = 16 * 1024 * 1024
MAX_MEMBER_BYTES = 16 * 1024 * 1024
MAX_SOURCE_BYTES = 128 * 1024 * 1024
MAX_MEMBERS = 5000
MAX_PATCH_BYTES = 64 * 1024
HUNK = re.compile(rb"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@[^\r\n]*\n?\Z")
NO_NEWLINE = b"\\ No newline at end of file\n"


class ProjectionError(ValueError):
    """The selected release, patch, or fresh output does not match the contract."""


def _read_bounded(path: Path, limit: int) -> bytes:
    if not path.is_file():
        raise ProjectionError("selected input is not a regular file")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ProjectionError("selected input exceeds its byte bound")
    return data


def _digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _output_path(path: Path) -> None:
    if not path.is_absolute() or ".." in path.parts:
        raise ProjectionError(
            "output must be an absolute path without parent components"
        )
    if path.exists() or path.is_symlink():
        raise ProjectionError("output must be fresh and must not already exist")
    for parent in path.parents:
        if parent.is_symlink():
            raise ProjectionError("output parents must not be symbolic links")
    if not path.parent.is_dir():
        raise ProjectionError("output parent must be an existing directory")
    repository = Path(__file__).resolve().parents[4]
    if path.is_relative_to(repository):
        raise ProjectionError(
            "release source output must be outside the product checkout"
        )


def _release(data: bytes, version: str) -> tuple[dict, dict]:
    prefix = f"lighttpd-{version}"
    files = {}
    directories = {}
    seen = set()
    total = 0
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:*") as archive:
        for count, member in enumerate(archive, 1):
            if count > MAX_MEMBERS:
                raise ProjectionError("release archive exceeds the member bound")
            parts = member.name.rstrip("/").split("/")
            if (
                not parts
                or parts[0] != prefix
                or any(part in {"", ".", ".."} for part in parts)
                or not (member.isdir() or member.isfile())
            ):
                raise ProjectionError("release archive contains an invalid member")
            relative = PurePosixPath(*parts[1:]).as_posix()
            if relative in seen or (relative == "." and not member.isdir()):
                raise ProjectionError(
                    "release archive contains a repeated or invalid path"
                )
            seen.add(relative)
            if member.size < 0 or member.size > MAX_MEMBER_BYTES:
                raise ProjectionError("release archive member exceeds its byte bound")
            total += member.size
            if total > MAX_SOURCE_BYTES:
                raise ProjectionError("release archive exceeds the source byte bound")
            if member.isdir():
                directories[relative] = member.mode & 0o777
                continue
            stream = archive.extractfile(member)
            if stream is None:
                raise ProjectionError("release archive file has no readable bytes")
            with stream:
                content = stream.read(MAX_MEMBER_BYTES + 1)
            if len(content) != member.size:
                raise ProjectionError(
                    "release archive file size differs from its member"
                )
            files[relative] = (content, member.mode & 0o777)
    for name in (*files, *directories):
        for parent in PurePosixPath(name).parents:
            if parent.as_posix() in files:
                raise ProjectionError(
                    "release archive has a file/directory path conflict"
                )
    if not HEADERS <= files.keys():
        raise ProjectionError(
            "release archive is missing a required declaration header"
        )
    return files, directories


def _hunk(
    lines: list[bytes], position: int, original: list[bytes], cursor: int
) -> tuple:
    match = HUNK.fullmatch(lines[position])
    if match is None:
        raise ProjectionError("declaration patch has an invalid hunk header")
    old_line, old_count, new_line, new_count = (
        int(value) if value is not None else 1 for value in match.groups()
    )
    if (old_count and old_line == 0) or (new_count and new_line == 0):
        raise ProjectionError("declaration patch has an invalid hunk position")
    start = old_line - 1 if old_count else old_line
    if not cursor <= start <= len(original):
        raise ProjectionError(
            "declaration patch hunk does not match its original position"
        )
    result = original[cursor:start]
    position += 1
    consumed = added = 0
    cursor = start
    while consumed < old_count or added < new_count:
        if position == len(lines) or lines[position][:1] not in {b" ", b"-", b"+"}:
            raise ProjectionError("declaration patch hunk is incomplete")
        line = lines[position]
        prefix, content = line[:1], line[1:]
        position += 1
        if position < len(lines) and lines[position] == NO_NEWLINE:
            if not content.endswith(b"\n"):
                raise ProjectionError("declaration patch has an invalid newline marker")
            content = content[:-1]
            position += 1
        if prefix != b"+":
            if cursor >= len(original) or original[cursor] != content:
                raise ProjectionError("declaration patch original context differs")
            cursor += 1
            consumed += 1
        if prefix != b"-":
            result.append(content)
            added += 1
        if consumed > old_count or added > new_count:
            raise ProjectionError("declaration patch hunk line counts differ")
    return position, cursor, result


def _project(files: dict, patch: bytes) -> dict:
    lines = patch.splitlines(keepends=True)
    projected = dict(files)
    changed = set()
    position = 0
    while position < len(lines):
        old = lines[position]
        if not old.startswith(b"--- a/") or position + 1 == len(lines):
            raise ProjectionError("declaration patch has an invalid original filename")
        name = old[6:].removesuffix(b"\n").decode("ascii")
        if lines[position + 1] != b"+++ b/" + name.encode("ascii") + b"\n":
            raise ProjectionError(
                "declaration patch must preserve each header filename"
            )
        if name not in HEADERS or name in changed:
            raise ProjectionError(
                "declaration patch must change each of exactly four headers"
            )
        original = files[name][0].splitlines(keepends=True)
        position += 2
        cursor = 0
        result = []
        hunks = 0
        while position < len(lines) and lines[position].startswith(b"@@ "):
            position, cursor, content = _hunk(lines, position, original, cursor)
            result.extend(content)
            hunks += 1
        result.extend(original[cursor:])
        content = b"".join(result)
        if not hunks or content == files[name][0]:
            raise ProjectionError("declaration patch must change every required header")
        projected[name] = (content, files[name][1])
        changed.add(name)
    if changed != HEADERS:
        raise ProjectionError("declaration patch is missing a required header change")
    return projected


def _write_source(path: Path, files: dict, directories: dict) -> dict:
    path.mkdir(mode=0o700)
    for name in sorted(directories, key=lambda value: (value.count("/"), value)):
        if name != ".":
            (path / name).mkdir(mode=0o700, parents=True, exist_ok=True)
    for name, (content, mode) in sorted(files.items()):
        target = path / name
        target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with target.open("xb") as stream:
            stream.write(content)
        target.chmod(mode)
    for name, mode in sorted(directories.items(), reverse=True):
        if name != ".":
            (path / name).chmod(mode)
    actual = {
        item.relative_to(path).as_posix(): _digest(item.read_bytes())
        for item in path.rglob("*")
        if item.is_file()
    }
    expected = {name: _digest(row[0]) for name, row in files.items()}
    if actual != expected:
        raise ProjectionError("written SDK source differs from the verified projection")
    return actual


def project_sdk(
    archive_path: Path,
    expected_sha256: str,
    patch_path: Path,
    output_path: Path,
    *,
    version: str = "1.4.85",
) -> dict:
    """Verify all inputs, then write one fresh, complete source projection.

    Callers may pass fixture digests and patches to exercise the pure source
    contract. The product CLI always selects the checked-in version contract
    and declaration patch. Invalid input is rejected before output creation.
    Only regular release files/directories are accepted; links and renames are
    rejected. Hunks use exact original positions/bytes, without fuzz or offset.
    The receipt proves source bytes only, with no build or runtime acceptance.
    """
    try:
        archive_path, patch_path, output_path = map(
            Path, (archive_path, patch_path, output_path)
        )
        _output_path(output_path)
        if not re.fullmatch(r"[0-9a-f]{64}", expected_sha256):
            raise ProjectionError("expected archive SHA-256 must be a lowercase digest")
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
            raise ProjectionError("release version must have three numeric components")
        archive = _read_bounded(archive_path, MAX_ARCHIVE_BYTES)
        if _digest(archive) != expected_sha256:
            raise ProjectionError("release archive differs from the selected SHA-256")
        files, directories = _release(archive, version)
        patch = _read_bounded(patch_path, MAX_PATCH_BYTES)
        projected = _project(files, patch)
        hashes = _write_source(output_path, projected, directories)
        return {
            "schema": "lighttpd-abi2-sdk-source-projection/v1",
            "status": "SOURCE_PROJECTION_VERIFIED",
            "version": version,
            "archive_sha256": expected_sha256,
            "declarations_patch_sha256": _digest(patch),
            "source_root": str(output_path),
            "changed_headers": sorted(HEADERS),
            "release_file_count": len(files),
            "release_file_sha256": {
                name: _digest(row[0]) for name, row in sorted(files.items())
            },
            "projected_file_sha256": hashes,
            "build_executed": False,
            "host_executed": False,
        }
    except (OSError, tarfile.TarError, UnicodeError, EOFError) as error:
        raise ProjectionError(f"SDK source projection failed: {error}") from error


def _contract(path: Path) -> dict:
    result = {}
    for line in _read_bounded(path, MAX_PATCH_BYTES).decode("ascii").splitlines():
        if not line or line.startswith("#"):
            continue
        key, separator, value = line.partition("=")
        if (
            not separator
            or not re.fullmatch(r"[A-Z0-9_]+", key)
            or key in result
            or not value
            or any(ord(char) < 32 for char in value)
        ):
            raise ProjectionError(
                "Parent version contract has an invalid or repeated entry"
            )
        result[key] = value
    if not {"LIGHTTPD_VERSION", "LIGHTTPD_SHA256"} <= result.keys():
        raise ProjectionError(
            "Parent version contract is missing release identity fields"
        )
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--archive", required=True, type=Path, help="existing release archive"
    )
    parser.add_argument(
        "--output", required=True, type=Path, help="fresh absolute external source root"
    )
    args = parser.parse_args(argv)
    try:
        root = Path(__file__).resolve().parents[4]
        contract = _contract(root / "connectors/lighttpd/lighttpd-version.contract")
        patch = Path(__file__).resolve().parents[1] / "bindgen/declarations-only.patch"
        receipt = project_sdk(
            args.archive,
            contract["LIGHTTPD_SHA256"],
            patch,
            args.output,
            version=contract["LIGHTTPD_VERSION"],
        )
    except (ProjectionError, OSError, UnicodeError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    print(json.dumps(receipt, sort_keys=True, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
