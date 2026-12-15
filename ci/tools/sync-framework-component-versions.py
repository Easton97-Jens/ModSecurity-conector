#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Synchronize fixed Parent component pins from approved Framework data.

``common.sh`` is never sourced or executed. The protected update workflow
proves the Framework Git object, extracts its ``ci/lib/common.sh`` as a data
file, and this tool accepts only a bounded registry-defined data grammar. It
can write only the explicit Parent product target registry. A separately validated
resolver SHA may additionally update the single ordinary project version
lock; it is never read from ``common.sh``.

The official ModSecurity v3 provenance tuple is a bounded source-data
exception: only its exact repository, stable v3 release tag, and lowercase
commit may project to the compiler-guide sources. NGINX remains outside this
generic synchronizer; its privileged release tuple stays owned by the dedicated
root-broker workflow and requires an independently reviewed NGINX change.
"""
from __future__ import annotations

import argparse
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass
import fcntl
from functools import partial
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
from types import SimpleNamespace
import stat
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit


SCRIPT_REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
if __package__:
    from ..lib.framework_revision_pins import (
        FrameworkRevisionPinsError, LOCK_RELATIVE_PATH, parse_framework_revision_pins,
        read_framework_mrts_gitlink,
    )
    from ..lib import maintenance_changes as product_changes
    from ..lib.reviewed_nginx_transition import project_full_smoke
else:
    # Standalone product CLI keeps fixed source ownership without placing the
    # entire subject checkout on Python's global import path.
    _pins = runpy.run_path(str(SCRIPT_REPOSITORY_ROOT / "ci/lib/framework_revision_pins.py"))
    FrameworkRevisionPinsError = _pins["FrameworkRevisionPinsError"]
    LOCK_RELATIVE_PATH = _pins["LOCK_RELATIVE_PATH"]
    parse_framework_revision_pins = _pins["parse_framework_revision_pins"]
    read_framework_mrts_gitlink = _pins["read_framework_mrts_gitlink"]
    product_changes = SimpleNamespace(**runpy.run_path(str(SCRIPT_REPOSITORY_ROOT / "ci/lib/maintenance_changes.py")))
    project_full_smoke = runpy.run_path(str(SCRIPT_REPOSITORY_ROOT / "ci/lib/reviewed_nginx_transition.py"))["project_full_smoke"]


MAX_COMMON_BYTES = 256 * 1024
MAX_RESOLUTION_DEPTH = 32
MAX_RESOLVED_VALUE_BYTES = 64 * 1024
MAX_RESOLVED_TOTAL_BYTES = 256 * 1024
HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")
HEX40 = re.compile(r"^[0-9a-fA-F]{40}$")
LOWER_HEX40 = re.compile(r"^[0-9a-f]{40}$", re.ASCII)
SAFE_PATCH = re.compile(r"^[A-Za-z0-9._-]+\.patch$")
SERIES = re.compile(r"^(?a:\d+)\.(?a:\d+)$")
OFFICIAL_LIGHTTPD_RELEASE_ROOT_URL = "https://download.lighttpd.net/lighttpd"
OFFICIAL_HAPROXY_RELEASE_ROOT_URL = "https://www.haproxy.org/download"
OFFICIAL_CRS_REPOSITORY = "https://github.com/coreruleset/coreruleset.git"
OFFICIAL_MODSECURITY_REPOSITORY = "https://github.com/owasp-modsecurity/ModSecurity.git"
ENVOY_PROJECTION = "Envoy projection"
LIGHTTPD_PROJECTION = "Lighttpd projection"
LIGHTTPD_RESOLUTION_DEPENDENCY = "Lighttpd resolution dependency"
HAPROXY_RUNTIME_TUPLE = "HAProxy runtime tuple"
HAPROXY_RESOLUTION_DEPENDENCY = "HAProxy resolution dependency"
HAPROXY_RUNTIME_PROJECTION = "HAProxy runtime projection"
HAPROXY_HTX_TUPLE = "HAProxy HTX tuple"
HAPROXY_HTX_PROJECTION = "HAProxy HTX projection"
HAPROXY_HTX_RESOLUTION_DEPENDENCY = "HAProxy HTX resolution dependency"
CRS_PROJECTION = "CRS Parent projections"
MODSECURITY_V3_PROJECTION = "ModSecurity v3 documentation projection"
INLINE_CALLER_SOURCE = ".github/workflows/connector-protected-nginx-root-broker-caller.yml"
INLINE_CALLER_SOURCE_SHA256 = "11ee98f070a5a4c088e0c10466c0e867869f1769e5832bacf6bf2c5986a2cb3c"
LEGACY_CALLER_FRAMEWORK_SHA = "bb6c7580208a05c17d6d6674571731b6a71028cb"
LEGACY_CALLER_SHA256 = "ef7cc66b33d1aaef2ba30610a68fe3c0c6359194c69878fea757d0cd07d98743"


class SyncError(ValueError):
    """The approved Framework data or a fixed Parent target is unsafe."""


def _ascii_digits(value: str) -> bool:
    return bool(value) and all("0" <= character <= "9" for character in value)


def _semantic_version(value: object) -> bool:
    if not isinstance(value, str):
        return False
    parts = value.split(".")
    return len(parts) == 3 and all(_ascii_digits(part) for part in parts)


def _series(value: object) -> bool:
    return isinstance(value, str) and bool(SERIES.fullmatch(value))


def _safe_ascii_value(value: str) -> bool:
    """Accept only printable, non-shell-significant resolved data."""

    if not value or not value.isascii():
        return False
    return all(
        "!" <= character <= "~"
        and character not in "$`;&|<>\\\"'#"
        for character in value
    )


def _fixed_value(expected: str) -> Callable[[str], bool]:
    return lambda value: value == expected


def _assignment_key(value: str) -> bool:
    if not value or not ("A" <= value[0] <= "Z"):
        return False
    return all(
        "A" <= character <= "Z" or "0" <= character <= "9" or character == "_"
        for character in value[1:]
    )


def _assignment(line: str) -> tuple[str, str] | None:
    """Parse one bounded shell-like assignment without ambiguous regex matching."""

    lhs, separator, rhs = line.partition("=")
    if not separator:
        return None
    key = lhs.strip(" \t")
    if not _assignment_key(key):
        return None
    return key, rhs.lstrip(" \t")


@dataclass(frozen=True)
class SourceField:
    """One fixed Framework datum that the Parent may consume or resolve."""

    name: str
    required: bool
    allowed_expression_types: tuple[str, ...]
    validator: Callable[[str], bool]
    parent_consumer: str


LITERAL = ("literal",)
REFERENCES = ("literal", "references")

# This is a source/data allowlist, deliberately separate from TARGET_REGISTRY.
# It records direct Parent consumers and the intermediate fields required to
# resolve their tuples. Framework-only pins are intentionally not listed and
# cannot influence Parent output.
SOURCE_REGISTRY = (
    SourceField("ENVOY_VERSION", True, LITERAL, _semantic_version, ENVOY_PROJECTION),
    SourceField("LIGHTTPD_SERIES", True, LITERAL, _series, "Lighttpd provenance"),
    SourceField(
        "LIGHTTPD_RELEASE_ROOT_URL",
        True,
        LITERAL,
        _safe_ascii_value,
        LIGHTTPD_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "LIGHTTPD_SERIES_BASE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        LIGHTTPD_RESOLUTION_DEPENDENCY,
    ),
    SourceField("LIGHTTPD_VERSION", True, LITERAL, _semantic_version, LIGHTTPD_PROJECTION),
    SourceField(
        "LIGHTTPD_SOURCE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        LIGHTTPD_PROJECTION,
    ),
    SourceField(
        "LIGHTTPD_ARCHIVE_NAME",
        True,
        REFERENCES,
        _safe_ascii_value,
        LIGHTTPD_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "LIGHTTPD_DOWNLOAD_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        LIGHTTPD_PROJECTION,
    ),
    SourceField(
        "LIGHTTPD_SHA256",
        True,
        LITERAL,
        lambda value: bool(HEX64.fullmatch(value)),
        LIGHTTPD_PROJECTION,
    ),
    SourceField("HAPROXY_SERIES", True, LITERAL, _series, HAPROXY_RUNTIME_TUPLE),
    SourceField(
        "HAPROXY_RELEASE_ROOT_URL",
        True,
        LITERAL,
        _safe_ascii_value,
        HAPROXY_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "HAPROXY_SERIES_BASE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_RESOLUTION_DEPENDENCY,
    ),
    SourceField("HAPROXY_VERSION", True, LITERAL, _semantic_version, HAPROXY_RUNTIME_PROJECTION),
    SourceField(
        "HAPROXY_ARCHIVE_NAME",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "HAPROXY_SOURCE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_RUNTIME_TUPLE,
    ),
    SourceField(
        "HAPROXY_SHA256",
        True,
        LITERAL,
        lambda value: bool(HEX64.fullmatch(value)),
        HAPROXY_RUNTIME_TUPLE,
    ),
    SourceField("HAPROXY_HTX_SERIES", True, LITERAL, _series, HAPROXY_HTX_TUPLE),
    SourceField(
        "HAPROXY_HTX_SERIES_BASE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_HTX_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "HAPROXY_HTX_VERSION",
        True,
        LITERAL,
        _semantic_version,
        HAPROXY_HTX_PROJECTION,
    ),
    SourceField(
        "HAPROXY_HTX_ARCHIVE_NAME",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_HTX_RESOLUTION_DEPENDENCY,
    ),
    SourceField(
        "HAPROXY_HTX_SOURCE_URL",
        True,
        REFERENCES,
        _safe_ascii_value,
        HAPROXY_HTX_PROJECTION,
    ),
    SourceField(
        "HAPROXY_HTX_SHA256",
        True,
        LITERAL,
        lambda value: bool(HEX64.fullmatch(value)),
        HAPROXY_HTX_PROJECTION,
    ),
    SourceField(
        "CRS_APPROVED_REPO_URL",
        True,
        LITERAL,
        _fixed_value(OFFICIAL_CRS_REPOSITORY),
        CRS_PROJECTION,
    ),
    SourceField(
        "CRS_APPROVED_COMMIT",
        True,
        LITERAL,
        lambda value: bool(HEX40.fullmatch(value)),
        CRS_PROJECTION,
    ),
    SourceField(
        "CRS_RELEASE_TAG",
        True,
        LITERAL,
        lambda value: bool(re.fullmatch(r"v(?a:\d+)\.(?a:\d+)\.(?a:\d+)", value)),
        CRS_PROJECTION,
    ),
    SourceField(
        "MODSECURITY_V3_APPROVED_REPO_URL",
        True,
        LITERAL,
        _fixed_value(OFFICIAL_MODSECURITY_REPOSITORY),
        MODSECURITY_V3_PROJECTION,
    ),
    SourceField(
        "MODSECURITY_V3_APPROVED_COMMIT",
        True,
        LITERAL,
        lambda value: bool(LOWER_HEX40.fullmatch(value)),
        MODSECURITY_V3_PROJECTION,
    ),
    SourceField(
        "MODSECURITY_V3_RELEASE_TAG",
        True,
        LITERAL,
        lambda value: bool(re.fullmatch(r"v3\.(?a:\d+)\.(?a:\d+)", value)),
        MODSECURITY_V3_PROJECTION,
    ),
)
SOURCE_FIELDS = {field.name: field for field in SOURCE_REGISTRY}
if len(SOURCE_FIELDS) != len(SOURCE_REGISTRY):
    raise RuntimeError("duplicate source field registry entry")


@dataclass(frozen=True)
class TargetSpec:
    relative_path: str
    fields: tuple[tuple[str, str], ...]
    syntax: str


@dataclass(frozen=True)
class FrameworkShaProjectionSpec:
    """One fixed Parent identity target owned by the resolver-SHA projector."""

    relative_path: str
    syntax: str
    reference_count: int = 0
    input_count: int = 0
    gate_count: int = 0


@dataclass(frozen=True)
class RenderedTarget:
    path: Path
    original: bytes
    replacement: bytes
    mode: int


# This is the primary Parent write allowlist. Discovery never broadens it: a
# new Framework value needs an explicit target and a dedicated target renderer.
# Test/provisioning/broker sources are Framework-owned and are never write targets.
TARGET_REGISTRY = (
    TargetSpec(
        "connectors/envoy/config/envoy-ext-proc-versions.env",
        (("ENVOY_RELEASE", "ENVOY_VERSION"), ("ENVOY_IMAGE", "ENVOY_IMAGE")),
        "shell",
    ),
    TargetSpec(
        "connectors/lighttpd/lighttpd-version.contract",
        (
            ("LIGHTTPD_SERIES", "LIGHTTPD_SERIES"),
            ("LIGHTTPD_VERSION", "LIGHTTPD_VERSION"),
            ("LIGHTTPD_SOURCE_URL", "LIGHTTPD_SOURCE_URL"),
            ("LIGHTTPD_DOWNLOAD_URL", "LIGHTTPD_DOWNLOAD_URL"),
            ("LIGHTTPD_SHA256", "LIGHTTPD_SHA256"),
        ),
        "lighttpd-contract",
    ),
    TargetSpec(
        "connectors/lighttpd/SOURCE_MAP.json",
        (
            ("repository", "LIGHTTPD_SOURCE_URL"),
            ("series", "LIGHTTPD_SERIES"),
            ("version", "LIGHTTPD_VERSION"),
            ("download_url", "LIGHTTPD_DOWNLOAD_URL"),
        ),
        "lighttpd-source-map",
    ),
    TargetSpec(
        "connectors/haproxy/htx-overlay/version-contract.json",
        (
            ("version", "HAPROXY_HTX_VERSION"),
            ("source_url", "HAPROXY_HTX_SOURCE_URL"),
            ("sha256", "HAPROXY_HTX_SHA256"),
        ),
        "haproxy-contract",
    ),
    TargetSpec(
        "scripts/generate_compiler_guides.py",
        (
            ("MODSECURITY_REF_COMMAND", "MODSECURITY_REF_COMMAND"),
            ("MODSECURITY_COMMIT_COMMAND", "MODSECURITY_COMMIT_COMMAND"),
        ),
        "python",
    ),
)

# This target class is deliberately separate from TARGET_REGISTRY. The value
# comes only from the workflow's already-validated official Framework commit,
# never from candidate common.sh data. Its closed scope prevents the generic
# synchronizer from gaining ownership of unrelated runtime or NGINX pins.
PRIVATE_SONAR_WORKFLOW = ".github/workflows/sonarqube.yml"
PRIVATE_SONAR_SUFFIX = "/.github/actions/sonar-private"


FRAMEWORK_SHA_PROJECTION_TARGETS = (
    FrameworkShaProjectionSpec(LOCK_RELATIVE_PATH, "project-versions-lock"),
    FrameworkShaProjectionSpec(".github/workflows/ci-findings-regressions.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/lint.yml", "framework-workflow", 1, 1, gate_count=1),
    FrameworkShaProjectionSpec(".github/workflows/nginx-root-broker.yml", "framework-workflow", 1, 0),
    FrameworkShaProjectionSpec(".github/workflows/open-connectors-smoke.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/protocol-contract.yml", "framework-workflow", 2, 2, gate_count=2),
    FrameworkShaProjectionSpec(".github/workflows/quick-framework-check.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/reusable-five-connectors-profile.yml", "framework-workflow", 3, 3),
    FrameworkShaProjectionSpec(".github/workflows/run-protected-nginx-exact-head.yml", "framework-workflow", 1, 0),
    FrameworkShaProjectionSpec(".github/workflows/run-protected-nginx-root-broker.yml", "framework-inline-caller"),
    FrameworkShaProjectionSpec(".github/workflows/run-trusted-lighttpd-namespace-dispatch.yml", "framework-workflow", 1, 0),
    FrameworkShaProjectionSpec(".github/workflows/sonar-native-security.yml", "framework-workflow", 2, 2, gate_count=2),
    FrameworkShaProjectionSpec(PRIVATE_SONAR_WORKFLOW, "framework-workflow", 1, 1, gate_count=1),
    FrameworkShaProjectionSpec(".github/workflows/test-apache.yml", "framework-workflow", 2, 2),
    FrameworkShaProjectionSpec(".github/workflows/test-common.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-connectors-with-crs-no-mrts.yml", "framework-workflow", 2, 2),
    FrameworkShaProjectionSpec(".github/workflows/test-envoy.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-full-smoke-sequential.yml", "framework-workflow", 2, 2),
    FrameworkShaProjectionSpec(".github/workflows/test-haproxy.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-lighttpd.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-nginx-exact-head.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-nginx.yml", "framework-workflow", 1, 1),
    FrameworkShaProjectionSpec(".github/workflows/test-traefik.yml", "framework-workflow", 1, 1),
)

# Security boundary: the general Framework updater must never regain ownership
# of NGINX. NGINX source data and Parent projections belong to its dedicated
# root-broker workflow and independently reviewed release process.
if any(field.name.startswith("NGINX_") for field in SOURCE_REGISTRY):
    raise RuntimeError("NGINX must not be registered as Framework source data")
if any(
    source_name.startswith("NGINX_")
    for spec in TARGET_REGISTRY
    for _target_name, source_name in spec.fields
):
    raise RuntimeError("NGINX must not be registered as a Framework Parent target")
if any("nginx" in spec.relative_path.lower() and spec.syntax not in {"framework-workflow", "framework-inline-caller"}
       for spec in FRAMEWORK_SHA_PROJECTION_TARGETS):
    raise RuntimeError("NGINX source pins must not be Framework SHA projection targets")


def _absolute(path: Path) -> Path:
    """Make a lexical absolute path without resolving caller-controlled links."""

    return Path(os.path.abspath(os.fspath(path)))


def _walk_no_symlinks(path: Path, label: str) -> os.stat_result:
    """Return metadata only when every existing component is non-symlink."""

    if not path.is_absolute():
        raise SyncError(f"{label} path must be absolute")
    current = Path(path.anchor)
    try:
        metadata = current.lstat()
    except OSError as exc:
        raise SyncError(f"cannot inspect {label}: {current}") from exc
    if not stat.S_ISDIR(metadata.st_mode):
        raise SyncError(f"{label} path has an invalid filesystem root")
    for part in path.parts[1:]:
        current /= part
        try:
            metadata = current.lstat()
        except OSError as exc:
            raise SyncError(f"cannot inspect {label}: {current}") from exc
        if stat.S_ISLNK(metadata.st_mode):
            raise SyncError(f"{label} must not contain symlinks: {current}")
        if current != path and not stat.S_ISDIR(metadata.st_mode):
            raise SyncError(f"{label} has a non-directory path component: {current}")
    return metadata


def _require_directory(path: Path, label: str) -> Path:
    absolute = _absolute(path)
    metadata = _walk_no_symlinks(absolute, label)
    if not stat.S_ISDIR(metadata.st_mode):
        raise SyncError(f"{label} must be a directory")
    return absolute


def _allowed_path(path: Path, allowed_root: Path, label: str) -> Path:
    """Return a path proven to stay below an explicit, non-symlink root."""

    absolute = _absolute(path)
    root = _require_directory(allowed_root, f"{label} allowed root")
    try:
        resolved = absolute.resolve(strict=True)
        resolved_root = root.resolve(strict=True)
    except OSError as exc:
        raise SyncError(f"cannot resolve {label}: {absolute}") from exc
    if resolved != absolute:
        raise SyncError(f"{label} must not contain symlinks: {absolute}")
    if not resolved.is_relative_to(resolved_root):
        raise SyncError(f"{label} is outside its allowed root: {absolute}")
    return resolved


def _framework_common_root() -> Path:
    """Select the runner-controlled temporary root for extracted Framework data."""

    configured = os.environ.get("RUNNER_TEMP")
    root = Path(configured) if configured else Path(tempfile.gettempdir())
    if not root.is_absolute():
        raise SyncError("Framework common temporary root must be absolute")
    return root


def _read_regular(
    path: Path,
    label: str,
    *,
    allowed_root: Path,
    maximum: int | None = None,
) -> tuple[bytes, int]:
    """Read a checked regular file without following its final path element."""

    absolute = _allowed_path(path, allowed_root, label)
    metadata = _walk_no_symlinks(absolute, label)
    if not stat.S_ISREG(metadata.st_mode):
        raise SyncError(f"{label} must be a regular file")
    flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0)
    try:
        descriptor = os.open(absolute, flags)
    except OSError as exc:
        raise SyncError(f"cannot open {label}: {absolute}") from exc
    try:
        opened_metadata = os.fstat(descriptor)
        if not stat.S_ISREG(opened_metadata.st_mode):
            raise SyncError(f"{label} must be a regular file")
        if maximum is not None and opened_metadata.st_size > maximum:
            raise SyncError(f"{label} exceeds the bounded input size")
        with os.fdopen(descriptor, "rb", closefd=True) as handle:
            descriptor = -1
            contents = handle.read((maximum + 1) if maximum is not None else -1)
        if maximum is not None and len(contents) > maximum:
            raise SyncError(f"{label} exceeds the bounded input size")
        return contents, stat.S_IMODE(opened_metadata.st_mode)
    finally:
        if descriptor >= 0:
            os.close(descriptor)


def _target_path(root: Path, relative_path: str) -> Path:
    relative = Path(relative_path)
    if relative.is_absolute() or any(part in ("", ".", "..") for part in relative.parts):
        raise SyncError(f"unsafe registered target path: {relative_path}")
    target = root.joinpath(*relative.parts)
    try:
        target.relative_to(root)
    except ValueError as exc:
        raise SyncError(f"registered target escapes the repository: {relative_path}") from exc
    _walk_no_symlinks(target, f"registered target {relative_path}")
    return target


def _unquote(rhs: str, key: str) -> str:
    # Preserve CR/LF so the source-expression gate can reject them explicitly.
    value = rhs.strip(" \t")
    if not value:
        raise SyncError(f"empty assignment in {key}")
    if value[0] in "\"'":
        if len(value) < 2 or value[-1] != value[0]:
            raise SyncError(f"unbalanced quotation in {key}")
        return value[1:-1]
    if value[-1] in "\"'":
        raise SyncError(f"unbalanced quotation in {key}")
    return value


def _literal(rhs: str, key: str) -> str:
    """Read a literal from a generated Parent contract, never Framework data."""

    value = _unquote(rhs, key)
    if not _safe_ascii_value(value):
        raise SyncError(f"unsafe shell syntax in {key}")
    return value


def _require_expression_type(field: SourceField, expression_type: str) -> None:
    if expression_type not in field.allowed_expression_types:
        raise SyncError(
            f"unsupported {expression_type} expression in {field.name}"
        )


def _braced_source_variable_part(value: str, index: int, field: SourceField) -> tuple[tuple[str, str, str], int]:
    closing = value.find("}", index + 2)
    if closing == -1:
        raise SyncError(f"unbalanced parameter expansion in {field.name}")
    body = value[index + 2 : closing]
    if _assignment_key(body):
        _require_expression_type(field, "references")
        if body not in SOURCE_FIELDS:
            raise SyncError(f"unknown source variable reference in {field.name}: {body}")
        return ("reference", body, ""), closing + 1
    raise SyncError(f"unsupported parameter expansion in {field.name}")


def _source_variable_part(value: str, index: int, field: SourceField) -> tuple[tuple[str, str, str], int]:
    if index + 1 >= len(value):
        raise SyncError(f"invalid variable reference in {field.name}")
    if value[index + 1] == "{":
        return _braced_source_variable_part(value, index, field)
    match = re.match(r"\$([A-Z][A-Z0-9_]*)", value[index:])
    if match is None:
        raise SyncError(f"invalid variable reference in {field.name}")
    reference = match.group(1)
    next_index = index + len(match.group(0))
    if next_index < len(value) and re.match(r"\w", value[next_index], re.ASCII):
        raise SyncError(f"ambiguous source variable reference in {field.name}")
    _require_expression_type(field, "references")
    if reference not in SOURCE_FIELDS:
        raise SyncError(f"unknown source variable reference in {field.name}: {reference}")
    return ("reference", reference, ""), next_index


def _source_expression_parts(rhs: str, field: SourceField) -> list[tuple[str, str, str]]:
    """Tokenize one allowlisted non-executing assignment expression."""

    stripped = rhs.strip(" \t")
    if stripped.startswith("'"):
        raise SyncError(f"single-quoted assignment is unsupported in {field.name}")
    value = _unquote(rhs, field.name)
    if any(character in value for character in ("`", ";", "|", "&", "<", ">", "\\", "\r", "\n", "\x00", "'", "\"", "(", ")")):
        raise SyncError(f"unsafe shell syntax in {field.name}")
    if re.search(r"(?:^|(?a:\W|_))eval(?:$|(?a:\W|_))", value):
        raise SyncError(f"unsafe shell syntax in {field.name}")

    parts: list[tuple[str, str, str]] = []
    literal: list[str] = []
    index = 0
    while index < len(value):
        character = value[index]
        if character == "$":
            if literal:
                parts.append(("literal", "".join(literal), ""))
                literal = []
            part, index = _source_variable_part(value, index, field)
            parts.append(part)
            continue
        if character in "{}":
            raise SyncError(f"unsupported shell syntax in {field.name}")
        literal.append(character)
        index += 1
    if literal:
        parts.append(("literal", "".join(literal), ""))
    if not parts:
        raise SyncError(f"empty assignment in {field.name}")
    if all(kind == "literal" for kind, _value, _detail in parts):
        _require_expression_type(field, "literal")
    return parts


def _resolve_source_fragments(
    name: str,
    raw: dict[str, str],
    states: dict[str, str],
    resolved: dict[str, str],
    depth: int,
    resolved_total_bytes: list[int],
) -> tuple[str, int]:
    fragments: list[str] = []
    resolved_size_bytes = 0
    for kind, value, detail in _source_expression_parts(raw[name], SOURCE_FIELDS[name]):
        if kind == "literal":
            fragment = value
        else:
            fragment = _resolve_source_name(
                value, raw, states, resolved, depth + 1, resolved_total_bytes
            )
            if kind == "prefix_remove":
                if not fragment.startswith(detail):
                    raise SyncError(f"{name} prefix removal does not match referenced value")
                fragment = fragment.removeprefix(detail)
        resolved_size_bytes += len(fragment.encode("utf-8"))
        if resolved_size_bytes > MAX_RESOLVED_VALUE_BYTES:
            raise SyncError(f"resolved assignment exceeds byte budget in {name}")
        fragments.append(fragment)
    resolved_value = "".join(fragments)
    if not resolved_value:
        raise SyncError(f"empty resolved assignment in {name}")
    return resolved_value, resolved_size_bytes


def _resolve_source_name(
    name: str,
    raw: dict[str, str],
    states: dict[str, str],
    resolved: dict[str, str],
    depth: int,
    resolved_total_bytes: list[int],
) -> str:
    if depth > MAX_RESOLUTION_DEPTH:
        raise SyncError(f"source assignment resolution exceeds depth limit at {name}")
    state = states.get(name)
    if state == "active":
        raise SyncError(f"cyclic source assignment reference at {name}")
    if state == "complete":
        return resolved[name]
    states[name] = "active"
    resolved_value, resolved_size_bytes = _resolve_source_fragments(
        name, raw, states, resolved, depth, resolved_total_bytes
    )
    if resolved_total_bytes[0] + resolved_size_bytes > MAX_RESOLVED_TOTAL_BYTES:
        raise SyncError("resolved source assignments exceed aggregate byte budget")
    if not SOURCE_FIELDS[name].validator(resolved_value):
        raise SyncError(f"resolved value is invalid for {name}")
    resolved[name] = resolved_value
    resolved_total_bytes[0] += resolved_size_bytes
    states[name] = "complete"
    return resolved_value


def _resolve_source_values(raw: dict[str, str]) -> dict[str, str]:
    """Resolve only fixed-registry references without a shell or environment."""

    states: dict[str, str] = {}
    resolved: dict[str, str] = {}
    resolved_total_bytes = [0]
    for field in SOURCE_REGISTRY:
        _resolve_source_name(
            field.name, raw, states, resolved, 0, resolved_total_bytes
        )
    return resolved


def parse_common(path: Path) -> dict[str, str]:
    contents, _mode = _read_regular(
        path,
        "Framework common.sh",
        allowed_root=_framework_common_root(),
        maximum=MAX_COMMON_BYTES,
    )
    try:
        text = contents.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise SyncError("Framework common.sh is not UTF-8 text") from exc
    raw: dict[str, str] = {}
    for line_number, line in enumerate(text.split("\n"), start=1):
        assignment = _assignment(line)
        if assignment is None:
            continue
        key, rhs = assignment
        if key not in SOURCE_FIELDS:
            continue
        if line.startswith((" ", "\t")):
            raise SyncError(f"known assignment must be top-level at line {line_number}: {key}")
        if key in raw:
            raise SyncError(f"duplicate required assignment: {key}")
        raw[key] = rhs
    missing = [field.name for field in SOURCE_REGISTRY if field.required and field.name not in raw]
    if missing:
        raise SyncError("missing required Framework assignments: " + ", ".join(missing))
    values = _resolve_source_values(raw)
    _validate(values)
    return values


def _major_minor(version: str) -> str:
    return ".".join(version.split(".")[:2])


def _validate_exact_https_url(value: str, expected: str, label: str) -> None:
    """Require one canonical HTTPS URL with no authority/path ambiguity."""

    try:
        parsed = urlsplit(value)
        expected_parsed = urlsplit(expected)
        port = parsed.port
    except ValueError as exc:
        raise SyncError(f"invalid {label} URL") from exc
    if (
        value != expected
        or parsed.scheme != "https"
        or parsed.netloc != expected_parsed.netloc
        or parsed.hostname != expected_parsed.hostname
        or parsed.username is not None
        or parsed.password is not None
        or port is not None
        or parsed.query
        or parsed.fragment
        or "//" in parsed.path
    ):
        raise SyncError(f"unsupported {label} URL")


def _validate(values: dict[str, str]) -> None:
    _validate_versions(values)
    _validate_lighttpd(values)
    _validate_haproxy(values)
    _validate_crs(values)


def _validate_versions(values: dict[str, str]) -> None:
    for key in (
        "ENVOY_VERSION",
        "LIGHTTPD_VERSION",
        "HAPROXY_VERSION",
        "HAPROXY_HTX_VERSION",
    ):
        if not _semantic_version(values[key]):
            raise SyncError(f"{key} is not a semantic version")


def _validate_lighttpd(values: dict[str, str]) -> None:
    series = values["LIGHTTPD_SERIES"]
    version = values["LIGHTTPD_VERSION"]
    root = values["LIGHTTPD_RELEASE_ROOT_URL"]
    if not _series(series) or _major_minor(version) != series:
        raise SyncError("LIGHTTPD_SERIES does not match LIGHTTPD_VERSION")
    _validate_exact_https_url(
        root,
        OFFICIAL_LIGHTTPD_RELEASE_ROOT_URL,
        "LIGHTTPD_RELEASE_ROOT_URL",
    )
    expected_base = f"{root}/releases-{series}.x"
    if values["LIGHTTPD_SERIES_BASE_URL"] != expected_base:
        raise SyncError("LIGHTTPD_SERIES_BASE_URL does not match its series")
    expected_source = f"{expected_base}/"
    _validate_exact_https_url(
        values["LIGHTTPD_SOURCE_URL"], expected_source, "LIGHTTPD_SOURCE_URL"
    )
    expected_archive = f"lighttpd-{version}.tar.xz"
    if values["LIGHTTPD_ARCHIVE_NAME"] != expected_archive:
        raise SyncError("LIGHTTPD_ARCHIVE_NAME does not match LIGHTTPD_VERSION")
    expected_download = f"{expected_source}{expected_archive}"
    _validate_exact_https_url(
        values["LIGHTTPD_DOWNLOAD_URL"],
        expected_download,
        "LIGHTTPD_DOWNLOAD_URL",
    )
    if not HEX64.fullmatch(values["LIGHTTPD_SHA256"]):
        raise SyncError("LIGHTTPD_SHA256 is not a SHA-256 digest")


def _validate_haproxy_tuple(values: dict[str, str], prefix: str) -> None:
    series = values[f"{prefix}_SERIES"]
    version = values[f"{prefix}_VERSION"]
    base = values[f"{prefix}_SERIES_BASE_URL"]
    archive = values[f"{prefix}_ARCHIVE_NAME"]
    source = values[f"{prefix}_SOURCE_URL"]
    digest = values[f"{prefix}_SHA256"]
    if not _series(series) or _major_minor(version) != series:
        raise SyncError(f"{prefix}_SERIES does not match {prefix}_VERSION")
    expected_base = f"{OFFICIAL_HAPROXY_RELEASE_ROOT_URL}/{series}/src"
    if base != expected_base:
        raise SyncError(f"{prefix}_SERIES_BASE_URL does not match its series")
    expected_archive = f"haproxy-{version}.tar.gz"
    if archive != expected_archive:
        raise SyncError(f"{prefix}_ARCHIVE_NAME does not match {prefix}_VERSION")
    expected_source = f"{expected_base}/{expected_archive}"
    _validate_exact_https_url(source, expected_source, f"{prefix}_SOURCE_URL")
    if not HEX64.fullmatch(digest):
        raise SyncError(f"{prefix}_SHA256 is not a SHA-256 digest")


def _validate_haproxy(values: dict[str, str]) -> None:
    _validate_exact_https_url(
        values["HAPROXY_RELEASE_ROOT_URL"],
        OFFICIAL_HAPROXY_RELEASE_ROOT_URL,
        "HAPROXY_RELEASE_ROOT_URL",
    )
    _validate_haproxy_tuple(values, "HAPROXY")
    _validate_haproxy_tuple(values, "HAPROXY_HTX")


def _validate_crs(values: dict[str, str]) -> None:
    if values["CRS_APPROVED_REPO_URL"] != OFFICIAL_CRS_REPOSITORY:
        raise SyncError("unsupported CRS repository")
    if not HEX40.fullmatch(values["CRS_APPROVED_COMMIT"]):
        raise SyncError("CRS_APPROVED_COMMIT is not a full commit SHA")
    if not re.fullmatch(r"v(?a:\d+)\.(?a:\d+)\.(?a:\d+)", values["CRS_RELEASE_TAG"]):
        raise SyncError("CRS_RELEASE_TAG must be a release tag")


def _require_one(matches: list[re.Match[str]], name: str, path: Path) -> re.Match[str]:
    if len(matches) != 1:
        raise SyncError(f"registered target {path} must contain exactly one {name} assignment")
    return matches[0]


def _python_assignment(text: str, name: str, value: str, path: Path) -> str:
    pattern = re.compile(
        rf"(?ms)^(?P<prefix>\s*{re.escape(name)}\s*=\s*)(?P<value>\(\s*\"(?:[^\"\\]|\\.)*\"\s*\)|\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|[A-Za-z_][A-Za-z0-9_]*)\s*(?:#.*)?$"
    )
    match = _require_one(list(pattern.finditer(text)), name, path)
    return text[: match.start()] + f'{match.group("prefix")}{json.dumps(value)}' + text[match.end() :]


def _shell_assignment(text: str, name: str, value: str, path: Path) -> str:
    pattern = re.compile(rf"(?m)^(?P<prefix>\s*{re.escape(name)}\s*=).*$")
    match = _require_one(list(pattern.finditer(text)), name, path)
    return text[: match.start()] + f'{match.group("prefix")}{value}' + text[match.end() :]


def _yaml_assignment(text: str, name: str, value: str, path: Path) -> str:
    pattern = re.compile(
        rf"(?m)^(?P<prefix>[ \t]*{re.escape(name)}\s*:\s*)(?P<current>[^\r\n#]*)(?P<suffix>\s*(?:#.*)?)$"
    )
    match = _require_one(list(pattern.finditer(text)), name, path)
    if not match.group("current").strip():
        raise SyncError(f"registered target {path} has an empty YAML value for {name}")
    return text[: match.start()] + f'{match.group("prefix")}{value}{match.group("suffix")}' + text[match.end() :]


def _lighttpd_contract(text: str, fields: tuple[tuple[str, str], ...], values: dict[str, str], path: Path) -> str:
    expected_keys = {
        "LIGHTTPD_SERIES",
        "LIGHTTPD_VERSION",
        "LIGHTTPD_SOURCE_URL",
        "LIGHTTPD_DOWNLOAD_URL",
        "LIGHTTPD_SHA256",
        "LIGHTTPD_PATCH_FILENAME",
    }
    seen: dict[str, str] = {}
    for line in text.splitlines():
        assignment = _assignment(line)
        if assignment is None:
            continue
        key, rhs = assignment
        if key not in expected_keys:
            continue
        if key in seen:
            raise SyncError(f"duplicate Lighttpd contract assignment: {key}")
        seen[key] = _literal(rhs, key)
    series = seen.get("LIGHTTPD_SERIES", "")
    version = seen.get("LIGHTTPD_VERSION", "")
    expected_source = f"{OFFICIAL_LIGHTTPD_RELEASE_ROOT_URL}/releases-{series}.x/"
    if (
        set(seen) != expected_keys
        or not _series(series)
        or not _semantic_version(version)
        or _major_minor(version) != series
        or seen["LIGHTTPD_SOURCE_URL"] != expected_source
        or seen["LIGHTTPD_DOWNLOAD_URL"] != f"{expected_source}lighttpd-{version}.tar.xz"
        or not HEX64.fullmatch(seen["LIGHTTPD_SHA256"])
        or not SAFE_PATCH.fullmatch(seen["LIGHTTPD_PATCH_FILENAME"])
    ):
        raise SyncError(f"invalid Lighttpd contract: {path}")
    rendered = text
    for target_name, source_name in fields:
        rendered = _shell_assignment(rendered, target_name, values[source_name], path)
    return rendered


def _haproxy_contract(text: str, fields: tuple[tuple[str, str], ...], values: dict[str, str], path: Path) -> str:
    try:
        payload = json.loads(text)
    except json.JSONDecodeError as exc:
        raise SyncError(f"invalid HAProxy contract JSON: {path}") from exc
    if not isinstance(payload, dict):
        raise SyncError(f"invalid HAProxy contract JSON object: {path}")
    if (
        payload.get("schema_version") != 1
        or payload.get("component") != "haproxy-htx-overlay"
        or payload.get("source_version_file") != "VERSION"
        or not isinstance(payload.get("version"), str)
        or not _semantic_version(payload["version"])
        or not isinstance(payload.get("source_url"), str)
        or not isinstance(payload.get("sha256"), str)
        or not isinstance(payload.get("makefile_patch"), str)
        or not SAFE_PATCH.fullmatch(payload["makefile_patch"])
    ):
        raise SyncError(f"invalid HAProxy contract fields: {path}")
    series = ".".join(payload["version"].split(".")[:2])
    if payload["source_url"] != f"https://www.haproxy.org/download/{series}/src/haproxy-{payload['version']}.tar.gz":
        raise SyncError(f"invalid HAProxy contract source URL: {path}")
    if not HEX64.fullmatch(payload["sha256"]):
        raise SyncError(f"invalid HAProxy contract SHA-256: {path}")
    for target_name, source_name in fields:
        payload[target_name] = values[source_name]
    return json.dumps(payload, indent=2) + "\n"


def _lighttpd_source_map(text: str, fields: tuple[tuple[str, str], ...], values: dict[str, str], path: Path) -> str:
    try:
        payload = json.loads(text)
    except json.JSONDecodeError as exc:
        raise SyncError(f"invalid Lighttpd source map JSON: {path}") from exc
    if not isinstance(payload, dict) or payload.get("connector") != "lighttpd":
        raise SyncError(f"invalid Lighttpd source map: {path}")
    upstream = payload.get("upstream")
    if not isinstance(upstream, dict) or upstream.get("selected") is not True:
        raise SyncError(f"invalid Lighttpd source map upstream data: {path}")
    required = ("repository", "series", "version", "download_url")
    if any(not isinstance(upstream.get(key), str) for key in required):
        raise SyncError(f"invalid Lighttpd source map upstream fields: {path}")
    series = upstream["series"]
    version = upstream["version"]
    expected_source = f"{OFFICIAL_LIGHTTPD_RELEASE_ROOT_URL}/releases-{series}.x/"
    if (
        not _series(series)
        or not _semantic_version(version)
        or _major_minor(version) != series
        or upstream["repository"] != expected_source
        or upstream["download_url"] != f"{expected_source}lighttpd-{version}.tar.xz"
    ):
        raise SyncError(f"invalid Lighttpd source map upstream tuple: {path}")
    for target_name, source_name in fields:
        upstream[target_name] = values[source_name]
    return json.dumps(payload, indent=2) + "\n"


def _decode_framework_workflow(data: bytes) -> str:
    """Translate malformed workflow source bytes into the existing sync error."""
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise SyncError("Framework workflow identity must be UTF-8") from exc


def _validate_mrts_handoff_input(framework_sha: str | None, mrts_sha: str | None) -> None:
    if mrts_sha is None:
        return
    if framework_sha is None:
        raise SyncError("explicit MRTS handoff requires --framework-sha")
    if not isinstance(mrts_sha, str) or LOWER_HEX40.fullmatch(mrts_sha) is None:
        raise SyncError("MRTS SHA must be exactly 40 lowercase hexadecimal characters")


def _approved_mrts_sha(root: Path, payload: dict, framework_sha: str,
                       mrts_sha: str, object_root: Path | None) -> str:
    """Bind an explicit nested-pin approval to both immutable Framework objects."""
    framework = _require_directory(object_root or root / "modules/ModSecurity-test-Framework",
                                   "Framework object repository")
    try:
        old = read_framework_mrts_gitlink(framework, str(payload["framework_sha"]))
        candidate = read_framework_mrts_gitlink(framework, framework_sha)
    except FrameworkRevisionPinsError as exc:
        raise SyncError("cannot verify explicit MRTS handoff Git provenance") from exc
    if old != payload["mrts_sha"]:
        raise SyncError("locked MRTS SHA differs from the locked Framework gitlink")
    if candidate != mrts_sha:
        raise SyncError("candidate Framework MRTS gitlink differs from explicit approval")
    return candidate


def _render_framework_revision_lock(
    root: Path, framework_sha: str, originals: dict[str, bytes] | None = None,
    framework_object_root: Path | None = None,
    mrts_sha: str | None = None,
) -> tuple[RenderedTarget, str]:
    """Project ordinary revision identities through the closed five-key lock."""
    path = _target_path(root, LOCK_RELATIVE_PATH)
    original, mode = (_read_regular(path, "Framework revision lock", allowed_root=root)
                      if originals is None else (originals[LOCK_RELATIVE_PATH], 0o644))
    try:
        payload = parse_framework_revision_pins(original)
    except FrameworkRevisionPinsError as exc:
        raise SyncError(f"invalid Framework revision lock: {exc}") from exc
    old_sha = payload["framework_sha"]
    selected_mrts = (payload["mrts_sha"] if mrts_sha is None else
                     _approved_mrts_sha(root, payload, framework_sha, mrts_sha, framework_object_root))
    if old_sha == framework_sha and payload["mrts_sha"] == selected_mrts:
        replacement = original
    else:
        payload["framework_sha"] = framework_sha
        payload["mrts_sha"] = selected_mrts
        replacement = (json.dumps(payload, indent=2) + "\n").encode("utf-8")
    return RenderedTarget(path, original, replacement, mode), str(old_sha)


def _render_framework_sha_projection_targets(
    root: Path, framework_sha: str, originals: dict[str, bytes] | None = None,
    framework_object_root: Path | None = None, mrts_sha: str | None = None,
) -> list[RenderedTarget]:
    """Keep ordinary workflow projections separate from nested-pin approval."""
    lock, old_sha = _render_framework_revision_lock(root, framework_sha, originals, framework_object_root, mrts_sha)
    rendered = [lock]
    for spec in FRAMEWORK_SHA_PROJECTION_TARGETS:
        if spec.syntax == "project-versions-lock":
            continue
        if spec.syntax not in {"framework-workflow", "framework-inline-caller"}:
            raise SyncError("unsupported Framework identity projection syntax")
        target = _target_path(root, spec.relative_path)
        data, target_mode = (_read_regular(target, "Framework workflow identity", allowed_root=root)
                             if originals is None else (originals[spec.relative_path], 0o644))
        text = _decode_framework_workflow(data)
        if spec.syntax == "framework-inline-caller":
            source = _inline_caller_source(root, framework_sha, framework_object_root)
            replacement_text = _render_inline_caller(spec, text, old_sha, framework_sha, source)
        else:
            replacement_text = _render_framework_workflow(
                spec, text, old_sha, framework_sha, trusted_base=originals is not None)
        rendered.append(RenderedTarget(target, data, replacement_text.encode("utf-8"), target_mode))
    return rendered


def _inline_caller_source(root: Path, revision: str, object_root: Path | None = None) -> bytes:
    """Read only fixed reviewed source data; never import candidate code."""
    if LOWER_HEX40.fullmatch(revision) is None:
        raise SyncError("inline caller source requires an exact Framework SHA")
    framework = _require_directory(object_root or root / "modules/ModSecurity-test-Framework", "Framework object repository")
    def git(*arguments: str) -> bytes:
        try:
            return subprocess.run(
                ["git", "--no-replace-objects", "-C", str(framework), *arguments],
                check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30,
            ).stdout
        except (OSError, subprocess.SubprocessError) as error:
            raise SyncError("cannot read fixed Framework caller source") from error
    entry = git("ls-tree", revision, "--", INLINE_CALLER_SOURCE)
    match = re.fullmatch(rb"100644 blob ([a-f0-9]{40})\t" + re.escape(INLINE_CALLER_SOURCE.encode()) + rb"\n", entry)
    if match is None:
        raise SyncError("Framework inline caller source must be a regular Git blob")
    oid = match[1].decode("ascii")
    size = git("cat-file", "-s", oid).strip()
    if not size.isdigit() or int(size) > MAX_COMMON_BYTES:
        raise SyncError("Framework inline caller source exceeds size limit")
    source = git("cat-file", "blob", oid)
    if len(source) != int(size) or hashlib.sha256(source).hexdigest() != INLINE_CALLER_SOURCE_SHA256:
        raise SyncError("Framework caller source changed; a protected contract review is required")
    return source


def _render_inline_caller(spec: FrameworkShaProjectionSpec, text: str,
                          old_sha: str, new_sha: str, source: bytes) -> str:
    """Materialize the reviewed fixed source and bind its generating revision."""
    if hashlib.sha256(source).hexdigest() != INLINE_CALLER_SOURCE_SHA256:
        raise SyncError("Framework caller source differs from its reviewed contract")
    def projected(revision: str) -> str:
        trigger = b"\non:\n  workflow_call:\n"
        if source.count(trigger) != 1:
            raise SyncError("Framework inline caller has an unexpected trigger")
        header = (
            "# Generated from Framework; edit the canonical source and regenerate.\n"
            f"# framework-caller-source: {INLINE_CALLER_SOURCE}\n"
            f"# framework-caller-revision: {revision}\n"
            f"# framework-caller-source-sha256: {INLINE_CALLER_SOURCE_SHA256}\n"
        )
        return header + source.replace(trigger, b"\non:\n  workflow_dispatch:\n", 1).decode("utf-8")
    legacy = (old_sha == LEGACY_CALLER_FRAMEWORK_SHA
              and hashlib.sha256(text.encode()).hexdigest() == LEGACY_CALLER_SHA256)
    if text != projected(old_sha) and not legacy:
        raise SyncError("generated Framework caller differs from its fixed trusted projection: " + spec.relative_path)
    return projected(new_sha)


PRIVATE_SONAR_REFERENCE = (
    "Easton97-Jens/ModSecurity-test-Framework/.github/actions/sonar-private@"
    "4967d2afb771c2d61b1f505a6ae153b169cbcf23"
)


PREVIOUS_PRIVATE_SONAR_REFERENCE = (
    "Easton97-Jens/ModSecurity-test-Framework/.github/actions/sonar-private@"
    "ed2de63098effb27933506a043cc7c55b7620568"
)


PRIVATE_SONAR_UPSTREAM = "SonarSource/sonarqube-scan-action@e805d875275f728fac1885b413934be6d7c63f65 # v8.4.1"
PREVIOUS_PRIVATE_SONAR_UPSTREAM = "SonarSource/sonarqube-scan-action@4d1dc0c91ee400dcf8a6dddf2f705ac36542e304 # v8.4.0"


def _upgrade_previous_private_sonar_step(text: str, block: str, pattern: re.Pattern,
                                        trusted_base: bool) -> str:
    """Normalize only the complete known prior step in immutable base data."""
    previous_role = block.replace(PRIVATE_SONAR_REFERENCE, PREVIOUS_PRIVATE_SONAR_REFERENCE)
    previous_blocks = (
        previous_role,
        previous_role.replace(PRIVATE_SONAR_UPSTREAM, PREVIOUS_PRIVATE_SONAR_UPSTREAM),
    )
    matches = list(pattern.finditer(text))
    if trusted_base and len(matches) == 1 and matches[0].group() in previous_blocks:
        return text.replace(matches[0].group(), block, 1)
    return text


def _private_sonar_projection_source(relative_path: str, text: str, *,
                                     trusted_base: bool = False) -> tuple[str, str]:
    """Validate one exact data block without importing Framework executables.

    This source remains in the protected five-source Parent closure. The frozen
    diagnostic role is distinct from the Framework integration revision.
    """
    if (PRIVATE_SONAR_SUFFIX not in text
            and not (relative_path == PRIVATE_SONAR_WORKFLOW
                     and "      - name: Analyze exact revision and await Quality Gate\n" in text)):
        return text, ""
    if relative_path != PRIVATE_SONAR_WORKFLOW:
        raise SyncError("private Sonar role must be unique in the fixed Parent workflow")
    block = """      - name: Analyze exact revision and await Quality Gate
        id: scan
        uses: """ + PRIVATE_SONAR_REFERENCE + """
        env:
          SONAR_TOKEN: ${{ secrets.SONAR_TOKEN }}
        with:
          scannerVersion: 8.2.0.6438
          owner-mode: parent-cpp${{ matrix.cpp }}
          upstream-action: """ + PRIVATE_SONAR_UPSTREAM + """
          args: >-
            -Dsonar.projectKey=${{ matrix.project }}
            -Dsonar.cfamily.reportingCppStandardOverride=c++${{ matrix.cpp }}
            -Dsonar.scm.revision=${{ github.event.pull_request.head.sha || github.sha }}
            -Dsonar.working.directory=${{ runner.temp }}/sonar-work
            -Dsonar.cfamily.customCIncludes=${{ steps.native-context.outputs.includes }},/usr/include,/usr/include/apache2,/usr/include/apr-1.0
            -Dsonar.cfamily.customCppIncludes=${{ steps.native-context.outputs.includes }},/usr/include,/usr/include/apache2,/usr/include/apr-1.0
            -Dsonar.qualitygate.wait=true
            -Dsonar.qualitygate.timeout=600
"""
    pattern = re.compile(r"(?m)^ {6}- name: Analyze exact revision and await Quality Gate\n(?:(?! {6}- ).*\n)*")
    text = _upgrade_previous_private_sonar_step(text, block, pattern, trusted_base)
    matches = list(pattern.finditer(text))
    legacy_block = block.replace(
        "        uses: " + PRIVATE_SONAR_REFERENCE + "\n",
        "        uses: " + PRIVATE_SONAR_UPSTREAM + "\n",
    ).replace(
        "          owner-mode: parent-cpp${{ matrix.cpp }}\n"
        "          upstream-action: " + PRIVATE_SONAR_UPSTREAM + "\n",
        "",
    )
    legacy_report = r"""            if test -f "$RUNNER_TEMP/sonar-work/report-task.txt"; then
              sed -n '/^\(ceTaskId\|dashboardUrl\|projectKey\)=/p' "$RUNNER_TEMP/sonar-work/report-task.txt"
            else
              echo 'No server report published / Kein Serverreport veröffentlicht'
            fi
"""
    summary_prefix = """      - name: Report the actual analysis outcome
        if: always()
        env:
          CPP_STANDARD: ${{ matrix.cpp }}
          SONAR_PROJECT: ${{ matrix.project }}
          ADVISORY: ${{ matrix.advisory }}
          SCAN_OUTCOME: ${{ steps.scan.outcome }}
          ANALYZED_SHA: ${{ github.event.pull_request.head.sha || github.sha }}
        shell: bash
        run: |
          {
            echo "### Full Parent Sonar scan / Vollständiger Parent-Sonar-Scan: C++$CPP_STANDARD"
            echo "Project / Projekt: $SONAR_PROJECT"
            echo "Revision: $ANALYZED_SHA"
            echo "Advisory / Unverbindlich: $ADVISORY"
            echo "Scanner and gate / Scanner und Gate: $SCAN_OUTCOME"
"""
    summary_suffix = '          } >> "$GITHUB_STEP_SUMMARY"\n'
    legacy_summary = summary_prefix + legacy_report + summary_suffix
    # Only this immutable legacy data contract may cross into the private role.
    # Keep the public summary and every surrounding trusted-base byte intact.
    if len(matches) == 1 and matches[0].group() == legacy_block:
        if (text.count(legacy_block + legacy_summary) != 1
                or text.count(legacy_report) != 1 or text.count("report-task.txt") != 2
                or PRIVATE_SONAR_SUFFIX in text):
            raise SyncError("legacy Sonar report differs from its complete reviewed data contract")
        text = text.replace(legacy_block, block, 1).replace(legacy_report, "", 1)
        matches = list(pattern.finditer(text))
    if len(matches) != 1 or matches[0].group() != block:
        raise SyncError("private Sonar call differs from its complete reviewed data contract")
    if (text.count(PRIVATE_SONAR_REFERENCE) != 1
            or text.count(PRIVATE_SONAR_SUFFIX) != 1):
        raise SyncError("extra private Sonar role is forbidden")
    if "report-task.txt" in text:
        raise SyncError("private Sonar workflow must not read the legacy report-task file")
    marker = "__fixed_private_sonar_step__\n"
    if marker in text:
        raise SyncError("private Sonar projection marker collision")
    return text.replace(block, marker, 1), block


def _render_framework_workflow(spec: FrameworkShaProjectionSpec, text: str,
                               old_sha: str, new_sha: str, *,
                               trusted_base: bool = False) -> str:
    """Project exact remote references, context inputs and registered early gates.

    Fixed file/count registries prevent discovery from expanding publication
    authority. Every reference must agree with the trusted lock, including on
    a no-op, so a stale, symbolic or independently changed pin fails closed.
    Historical proof identities and upstream NGINX/tool pins are not matched
    by the generic renderer. Only the separately reviewed exact NGINX
    handoff may change the manual full-smoke caller's literal tuple.
    """
    text, frozen_sonar_block = _private_sonar_projection_source(
        spec.relative_path, text, trusted_base=trusted_base)
    uses = re.compile(
        r"(?m)^(?P<prefix>[ \t]*(?:-[ \t]+)?uses:[ \t]+"
        r"Easton97-Jens/ModSecurity-test-Framework/\.github/"
        r"(?:actions/[A-Za-z0-9_./-]+|workflows/[A-Za-z0-9_.-]+\.yml)@)"
        r"(?P<sha>[^\s#]+)(?P<suffix>[ \t]*(?:#[^\n]*)?)$"
    )
    inputs = re.compile(
        r"(?m)^(?P<prefix>[ \t]*framework-revision:[ \t]+)"
        r"(?P<sha>[^\s#]+)(?P<suffix>[ \t]*(?:#[^\n]*)?)$"
    )
    gates = re.compile(
        r"(?m)^(?P<prefix>[ \t]*expected_framework=)"
        r"(?P<sha>[^\s#]+)(?P<suffix>[ \t]*(?:#[^\n]*)?)$"
    )
    for pattern, expected in (
        (uses, spec.reference_count),
        (inputs, spec.input_count),
        (gates, spec.gate_count),
    ):
        matches = list(pattern.finditer(text))
        if len(matches) != expected or any(match["sha"] != old_sha for match in matches):
            raise SyncError("Framework workflow pin differs from fixed trusted identity: " + spec.relative_path)
        text = pattern.sub(lambda match: match["prefix"] + new_sha + match["suffix"], text)
    if frozen_sonar_block:
        text = text.replace("__fixed_private_sonar_step__\n", frozen_sonar_block, 1)
    # The reviewed one-time handoff also participates in trusted-base byte
    # reconstruction; it never learns an NGINX release from candidate data.
    return project_full_smoke(spec.relative_path, text, old_sha, new_sha)


def _render_targets(
    root: Path, values: dict[str, str], framework_sha: str | None,
    originals: dict[str, bytes] | None = None,
    framework_object_root: Path | None = None,
    mrts_sha: str | None = None,
) -> list[RenderedTarget]:
    derived = {
        "ENVOY_IMAGE": f"envoyproxy/envoy:v{values['ENVOY_VERSION']}",
        "MODSECURITY_REF_COMMAND": (
            f'MODSECURITY_REF="{values["MODSECURITY_V3_RELEASE_TAG"]}"'
        ),
        "MODSECURITY_COMMIT_COMMAND": (
            f'MODSECURITY_COMMIT="{values["MODSECURITY_V3_APPROVED_COMMIT"]}"'
        ),
    }
    rendered: list[RenderedTarget] = []

    def source_value(name: str) -> str:
        if name in derived:
            return derived[name]
        return values[name]

    for spec in TARGET_REGISTRY:
        path = _target_path(root, spec.relative_path)
        original, mode = (_read_regular(
            path,
            f"registered target {spec.relative_path}",
            allowed_root=root,
        ) if originals is None else (originals[spec.relative_path], 0o644))
        try:
            text = original.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise SyncError(f"registered target is not UTF-8 text: {path}") from exc
        replacement = _render_target(spec, text, values, path, source_value)
        rendered.append(RenderedTarget(path, original, replacement.encode("utf-8"), mode))
    if framework_sha is not None:
        rendered.extend(_render_framework_sha_projection_targets(root, framework_sha, originals, framework_object_root, mrts_sha))
    return rendered


def _primary_paths(framework_sha: str | None) -> frozenset[str]:
    paths = frozenset(spec.relative_path for spec in TARGET_REGISTRY)
    return (paths | frozenset(spec.relative_path for spec in FRAMEWORK_SHA_PROJECTION_TARGETS)
            if framework_sha is not None else paths)



def _publication_bytes(root: Path, name: str, approved: frozenset[str], staged: bool) -> bytes:
    if name not in approved:
        raise SyncError("Framework publication path escapes its fixed registry")
    if not staged:
        data, mode = _read_regular(_target_path(root, name), "publication target", allowed_root=root,
                                   maximum=product_changes.MAX_BYTES)
        if mode != 0o644:
            raise SyncError("Framework publication target must have mode 100644")
        return data
    command = ["git", "--no-replace-objects", "-C", str(root)]
    rows = subprocess.check_output(command + ["ls-files", "--stage", "-z", "--", name], timeout=30).split(b"\0")
    if (len(rows) != 2 or not rows[0].startswith(b"100644 ")
            or b" 0\t" not in rows[0] or rows[0].split(b"\t", 1)[-1].decode() != name):
        raise SyncError("Framework publication index requires one regular stage-zero blob")
    data = subprocess.check_output(command + ["show", "--no-textconv", ":" + name], timeout=30)
    if len(data) > product_changes.MAX_BYTES:
        raise SyncError("Framework publication index blob exceeds its bounded size")
    return data


def verify_primary_changes(
    root: Path, framework_common: Path, framework_sha: str, base: str, *, staged: bool = False,
    framework_object_root: Path | None = None,
    mrts_sha: str | None = None,
) -> None:
    """Rebuild exact product projection bytes from immutable trusted Git data."""
    repository_root = _require_directory(root, "repository root")
    if not LOWER_HEX40.fullmatch(base) or not LOWER_HEX40.fullmatch(framework_sha):
        raise SyncError("Framework publication requires exact lowercase SHA-40 identities")
    _validate_mrts_handoff_input(framework_sha, mrts_sha)
    values = parse_common(framework_common)
    with _project_version_transaction(repository_root, False):
        approved = _primary_paths(framework_sha)
        before = {name: product_changes.trusted_blob(repository_root, base, name) for name in approved}
        rendered = _render_targets(repository_root, values, framework_sha, before, framework_object_root, mrts_sha)
        expected = {str(item.path.relative_to(repository_root)): item.replacement for item in rendered}
        for name in approved:
            if _publication_bytes(repository_root, name, approved, staged) != expected[name]:
                raise SyncError("Framework publication primary differs from trusted-base reconstruction: " + name)


def _render_target(
    spec: TargetSpec,
    text: str,
    values: dict[str, str],
    path: Path,
    source_value: Callable[[str], str],
) -> str:
    if spec.syntax in {"shell", "yaml", "python"}:
        return _render_assignments(spec, text, path, source_value)
    renderers = {
        "lighttpd-contract": _lighttpd_contract,
        "lighttpd-source-map": _lighttpd_source_map,
        "haproxy-contract": _haproxy_contract,
    }
    renderer = renderers.get(spec.syntax)
    if renderer is None:
        raise SyncError(f"unsupported registered target syntax: {spec.syntax}")
    return renderer(text, spec.fields, values, path)


def _render_assignments(spec: TargetSpec, text: str, path: Path, source_value: Callable[[str], str]) -> str:
    replacement = text
    assignment_renderers = {
        "shell": _shell_assignment,
        "yaml": _yaml_assignment,
        "python": _python_assignment,
    }
    renderer = assignment_renderers[spec.syntax]
    for target_name, source_name in spec.fields:
        replacement = renderer(replacement, target_name, source_value(source_name), path)
    return replacement


def _fsync_directory(path: Path) -> None:
    flags = os.O_RDONLY | getattr(os, "O_DIRECTORY", 0) | getattr(os, "O_NOFOLLOW", 0)
    descriptor = os.open(path, flags)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def _replace_file(
    path: Path, contents: bytes, mode: int,
    on_replaced: Callable[[], None] | None = None,
) -> None:
    descriptor, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb", closefd=True) as handle:
            descriptor = -1
            os.fchmod(handle.fileno(), mode)
            handle.write(contents)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary, path)
        if on_replaced is not None:
            on_replaced()
        _fsync_directory(path.parent)
    finally:
        if descriptor >= 0:
            os.close(descriptor)
        if os.path.exists(temporary):
            os.unlink(temporary)


@contextmanager
def _project_version_transaction(root: Path, sync: bool) -> Iterator[None]:
    """Use the same directory lock as all project-version publishers."""
    directory = _require_directory(root / Path(LOCK_RELATIVE_PATH).parent, "project version directory")
    descriptor = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(descriptor, fcntl.LOCK_EX if sync else fcntl.LOCK_SH)
        yield
    finally:
        os.close(descriptor)


def synchronize(
    root: Path,
    framework_common: Path,
    sync: bool,
    framework_sha: str | None = None,
    framework_object_root: Path | None = None,
    *, mrts_sha: str | None = None,
) -> list[str]:
    repository_root = _require_directory(root, "repository root")
    if framework_sha is not None and not LOWER_HEX40.fullmatch(framework_sha):
        raise SyncError("Framework SHA must be exactly 40 lowercase hexadecimal characters")
    _validate_mrts_handoff_input(framework_sha, mrts_sha)
    values = parse_common(framework_common)
    try:
        with _project_version_transaction(repository_root, sync):
            rendered = _render_targets(repository_root, values, framework_sha,
                                       framework_object_root=framework_object_root, mrts_sha=mrts_sha)
            changed = [str(item.path.relative_to(repository_root)) for item in rendered if item.replacement != item.original]
            if sync and changed:
                _commit_rendered(rendered)
    except ValueError as exc:
        if isinstance(exc, SyncError):
            raise
        raise SyncError(str(exc)) from exc

    return changed


def _require_target_unchanged(
    item: RenderedTarget, expected: bytes, expected_metadata: os.stat_result | None = None,
) -> None:
    current, mode = _read_regular(
        item.path, "synchronization target", allowed_root=item.path.parent,
    )
    if current != expected or mode != item.mode:
        raise SyncError(f"synchronization target changed concurrently: {item.path}")
    if expected_metadata is not None:
        observed = item.path.lstat()
        for field in ("st_dev", "st_ino", "st_mode", "st_size", "st_mtime_ns", "st_ctime_ns"):
            if getattr(observed, field) != getattr(expected_metadata, field):
                raise SyncError(f"synchronization target metadata changed concurrently: {item.path}")


def _commit_rendered(rendered: list[RenderedTarget], verify: Callable[[], object] | None = None) -> None:
    committed: list[RenderedTarget] = []
    written_metadata: dict[Path, os.stat_result] = {}

    def record_replacement(item: RenderedTarget) -> None:
        committed.append(item)
        written_metadata[item.path] = item.path.lstat()

    try:
        # Check the complete prepared transaction before its first mutation.
        for item in rendered:
            _require_target_unchanged(item, item.original)
        for item in rendered:
            if item.replacement == item.original:
                continue
            _require_target_unchanged(item, item.original)
            # Track the replace itself, before directory fsync can fail.
            _replace_file(item.path, item.replacement, item.mode, partial(record_replacement, item))
        if verify is not None:
            verify()
    except (OSError, ValueError) as exc:
        rollback_errors = _rollback_rendered(committed, written_metadata)
        if rollback_errors:
            outcome = "rollback incomplete: " + "; ".join(rollback_errors)
        else:
            outcome = "completed changes were rolled back"
        raise SyncError(f"synchronization failed; {outcome}: {exc}") from exc


def _rollback_rendered(
    committed: list[RenderedTarget], written_metadata: dict[Path, os.stat_result],
) -> list[str]:
    rollback_errors: list[str] = []
    for item in reversed(committed):
        try:
            # Never overwrite an unrelated edit made after our replacement,
            # including an in-place edit which retains the same inode.
            if item.path not in written_metadata:
                raise SyncError(f"cannot verify replacement metadata for rollback: {item.path}")
            _require_target_unchanged(item, item.replacement, written_metadata[item.path])
            _replace_file(item.path, item.original, item.mode)
        except (OSError, SyncError) as rollback_exc:
            rollback_errors.append(str(rollback_exc))
    return rollback_errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(allow_abbrev=False)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--validate", action="store_true", help="parse inputs and targets without requiring an already-synced tree")
    mode.add_argument("--check", action="store_true", help="fail when a fixed target would change")
    mode.add_argument("--sync", action="store_true", help="write the fixed target registry atomically")
    mode.add_argument("--verify-primary", action="store_true", help="reconstruct fixed product publication bytes from the trusted base")
    parser.add_argument("--base", help="exact trusted Parent base SHA for publication verification")
    parser.add_argument("--staged", action="store_true", help="verify stage-zero index blobs instead of working-tree files")
    parser.add_argument("--repo-root", type=Path, default=SCRIPT_REPOSITORY_ROOT)
    parser.add_argument("--framework-common", type=Path, required=True)
    parser.add_argument("--framework-object-root", type=Path,
                        help="existing read-only Framework object repository; default: fixed Parent submodule path")
    parser.add_argument(
        "--framework-sha",
        help="validated official Framework SHA for the fixed revision lock and integration references",
    )
    parser.add_argument("--mrts-sha", help="explicit reviewed MRTS handoff; requires --framework-sha and matching old/candidate Gitlinks")
    args = parser.parse_args(argv)
    try:
        if _absolute(args.repo_root) != SCRIPT_REPOSITORY_ROOT:
            raise SyncError("CLI repository root must be the repository containing this script")
        if args.verify_primary:
            if not args.base or not args.framework_sha:
                raise SyncError("product-primary verification requires both --base and --framework-sha")
            verify_primary_changes(SCRIPT_REPOSITORY_ROOT, _absolute(args.framework_common),
                                        args.framework_sha, args.base, staged=args.staged,
                                        framework_object_root=args.framework_object_root, mrts_sha=args.mrts_sha)
            print("FRAMEWORK_PRIMARY_VERIFIED")
            return 0
        if args.base or args.staged:
            raise SyncError("--base and --staged require --verify-primary")
        changed = synchronize(
            SCRIPT_REPOSITORY_ROOT,
            _absolute(args.framework_common),
            args.sync,
            args.framework_sha,
            args.framework_object_root,
            mrts_sha=args.mrts_sha,
        )
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        print(f"sync-framework-component-versions: error: {exc}")
        return 2
    if args.sync:
        selected_mode = "sync"
    elif args.check:
        selected_mode = "check"
    else:
        selected_mode = "validate"
    print(json.dumps({"changed": changed, "mode": selected_mode}, sort_keys=True))
    return 1 if args.check and changed else 0


if __name__ == "__main__":
    raise SystemExit(main())
