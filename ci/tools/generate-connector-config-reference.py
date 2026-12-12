#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Generate source-backed connector configuration references and inventory."""

from __future__ import annotations

import argparse
import json
import os
import stat
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]


CONNECTORS = ("apache", "nginx", "haproxy", "envoy", "traefik", "lighttpd")
INVENTORY_PATH = "reports/connector-configuration-inventory.json"
GENERATED_PATHS = frozenset({
    *(f"examples/{connector}/configuration-reference{language}.md"
      for connector in CONNECTORS for language in ("", ".de")),
    *(f"examples/common/{name}{language}.md"
      for name in ("README", "common-connector-configuration", "modsecurity-directives", "rule-examples")
      for language in ("", ".de")),
    INVENTORY_PATH,
})
PROJECTION_PATHS = frozenset({
    "examples/apache/configuration-reference.md",
    "examples/apache/configuration-reference.de.md",
    INVENTORY_PATH,
})
MAX_OUTPUT_BYTES = 4 * 1024 * 1024
PROJECTION_ROOT = Path("/external/submodule-docs")


def projection_context_allowed(root: Path, projection_root: Path, check: bool) -> bool:
    """Recognize the tokenless validator jail without relaxing explicit admission."""
    return (
        check and os.geteuid() != 0
        and root == Path("/source") and Path.cwd() == root
        and projection_root == PROJECTION_ROOT
        and os.environ.get("GITHUB_WORKSPACE") == "/source"
        and os.environ.get("VALIDATOR_EXTERNAL_ROOT") == "/external"
    )


def require_projection_context(root: Path, projection_root: Path, check: bool) -> None:
    """Admit the special output contract only in the tokenless validator jail."""
    if not projection_context_allowed(root, projection_root, check):
        raise ValueError("document projection requires the official non-root validator namespace and --check")


def _json_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate inventory JSON key")
        result[key] = value
    return result


def _reject_json_constant(value: str) -> object:
    raise ValueError(f"non-finite inventory JSON value: {value}")


def _renderer_relative_path(root: Path, path: Path) -> str:
    """Require a canonical registered output within the Parent source."""
    if not isinstance(path, Path) or not path.is_absolute():
        raise ValueError("renderer output path is not a canonical absolute path")
    try:
        relative = path.relative_to(root).as_posix()
    except ValueError as error:
        raise ValueError("renderer output escapes the Parent source") from error
    if relative not in GENERATED_PATHS or path != root / relative or ".." in path.parts:
        raise ValueError("unregistered renderer output path")
    return relative


def validated_outputs(root: Path, outputs: dict[Path, str]) -> dict[str, bytes]:
    """Validate candidate renderer output independently of its path registry."""
    if not isinstance(outputs, dict):
        raise ValueError("renderer output must be a mapping")
    result: dict[str, bytes] = {}
    for path, content in outputs.items():
        relative = _renderer_relative_path(root, path)
        if relative in result or not isinstance(content, str):
            raise ValueError("duplicate renderer output or non-text content")
        encoded = content.encode("utf-8")
        if len(encoded) > MAX_OUTPUT_BYTES:
            raise ValueError("renderer output exceeds its size limit")
        result[relative] = encoded
    if result.keys() != GENERATED_PATHS:
        raise ValueError("renderer output set is incomplete")
    inventory = json.loads(result[INVENTORY_PATH], object_pairs_hook=_json_object, parse_constant=_reject_json_constant)
    if (not isinstance(inventory, dict) or type(inventory.get("schema_version")) is not int
            or inventory["schema_version"] != 1 or not isinstance(inventory.get("options"), list)):
        raise ValueError("renderer inventory JSON schema is invalid")
    return result


def _directory_descriptor(path: Path) -> int:
    """Open every directory component without following symlinks."""
    if not path.is_absolute() or ".." in path.parts:
        raise ValueError("output directory must be canonical and absolute")
    descriptor = os.open(path.anchor, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        for part in path.parts[1:]:
            child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=descriptor)
            os.close(descriptor)
            descriptor = child
        return descriptor
    except BaseException:
        os.close(descriptor)
        raise


def _read_regular(parent: int, name: str) -> bytes:
    descriptor = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=parent)
    with os.fdopen(descriptor, "rb") as stream:
        metadata = os.fstat(stream.fileno())
        if (not stat.S_ISREG(metadata.st_mode) or metadata.st_nlink != 1
                or metadata.st_mode & 0o111 or metadata.st_size > MAX_OUTPUT_BYTES):
            raise ValueError("unsafe generated document")
        data = stream.read(MAX_OUTPUT_BYTES + 1)
    if len(data) > MAX_OUTPUT_BYTES:
        raise ValueError("generated document exceeds its size limit")
    return data


def project_outputs(root: Path, projection_root: Path, outputs: dict[Path, str]) -> int:
    """Check retained source outputs and create three fresh external data files."""
    source = root.resolve(strict=True)
    if source != root or projection_root == source or source in projection_root.parents:
        raise ValueError("projection must be outside the canonical source root")
    if projection_root in source.parents or ".." in projection_root.parts:
        raise ValueError("unsafe projection root")
    data = validated_outputs(root, outputs)
    for relative in sorted(GENERATED_PATHS - PROJECTION_PATHS):
        path = root / relative
        parent = _directory_descriptor(path.parent)
        try:
            if _read_regular(parent, path.name) != data[relative]:
                raise ValueError(f"retained generated output is stale: {relative}")
        finally:
            os.close(parent)
    parent = _directory_descriptor(projection_root.parent)
    try:
        os.mkdir(projection_root.name, mode=0o700, dir_fd=parent)
        destination = os.open(projection_root.name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=parent)
    finally:
        os.close(parent)
    try:
        for directory in ("examples", "examples/apache", "reports"):
            os.mkdir(directory, mode=0o700, dir_fd=destination)
        for relative in sorted(PROJECTION_PATHS):
            path = Path(relative)
            folder = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=destination)
            try:
                descriptor = os.open(path.name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=folder)
                with os.fdopen(descriptor, "wb") as stream:
                    stream.write(data[relative])
                if _read_regular(folder, path.name) != data[relative]:
                    raise ValueError("projected bytes changed after generation")
            finally:
                os.close(folder)
    finally:
        os.close(destination)
    return len(PROJECTION_PATHS)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail when generated outputs are stale")
    parser.add_argument("--repo-root", type=Path, default=ROOT)
    parser.add_argument("--projection-root", type=Path, help="registered data output in the isolated submodule validator")
    args = parser.parse_args(argv)
    root = args.repo_root.resolve()
    try:
        projection_root = args.projection_root
        if (projection_root is None and args.repo_root == root
                and projection_context_allowed(root, PROJECTION_ROOT, args.check)):
            projection_root = PROJECTION_ROOT
        if projection_root is not None:
            if args.repo_root != root:
                raise ValueError("projection source root must be canonical")
            require_projection_context(root, projection_root, args.check)
        from modsecurity_test_framework.connector_context import load_tool
        renderer = load_tool("ci/checks/documentation/connector_config_reference.py")
        outputs = renderer.rendered_files(root)
        if projection_root is not None:
            count = project_outputs(root, projection_root, outputs)
            print(f"connector configuration generation: PASS ({count} registered outputs projected; retained source outputs current)")
            return 0
    except (OSError, ValueError) as error:
        print(f"connector configuration generation: FAIL: {error}", file=sys.stderr)
        return 2
    if args.check:
        stale = [path.relative_to(root).as_posix() for path, content in outputs.items() if not path.is_file() or path.read_text(encoding="utf-8") != content]
        if stale:
            print("connector configuration generation: FAIL (stale generated files)", file=sys.stderr)
            print("\n".join(sorted(stale)), file=sys.stderr)
            return 1
        print(f"connector configuration generation: PASS ({len(renderer.generated_file_paths(root))} generated files current)")
        return 0
    changed = renderer.write_rendered_files(root)
    for path in changed:
        print(path.relative_to(root).as_posix())
    print(f"connector configuration generation: wrote {len(changed)} changed files")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
