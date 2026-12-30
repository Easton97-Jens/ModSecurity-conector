#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Fail closed when a Framework candidate disagrees with Parent contracts.

This tool reads an extracted Framework ``common.sh`` strictly as data.  It is
intentionally separate from the generic component synchronizer: it never
updates a Parent file and NGINX remains outside that synchronizer's registry.
The protected NGINX root-broker chain is an immutable, separately reviewed
provenance boundary and is deliberately not inspected here.
"""

from __future__ import annotations

import argparse
import builtins
from dataclasses import dataclass
from functools import lru_cache
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tomllib
import runpy
from types import ModuleType

if __package__:
    from ..lib.framework_revision_pins import (
        FRAMEWORK_PATH, FrameworkRevisionPinsError, load_framework_revision_pins, read_framework_mrts_gitlink,
    )
    from ..lib.reviewed_nginx_transition import OLD_NGINX, NEW_NGINX, is_reviewed_transition
else:
    _pins = runpy.run_path(str(Path(__file__).resolve().parents[2] / "ci/lib/framework_revision_pins.py"))
    FrameworkRevisionPinsError = _pins["FrameworkRevisionPinsError"]
    FRAMEWORK_PATH = _pins["FRAMEWORK_PATH"]
    load_framework_revision_pins = _pins["load_framework_revision_pins"]
    read_framework_mrts_gitlink = _pins["read_framework_mrts_gitlink"]
    _transition = runpy.run_path(str(Path(__file__).resolve().parents[2] / "ci/lib/reviewed_nginx_transition.py"))
    OLD_NGINX = _transition["OLD_NGINX"]
    NEW_NGINX = _transition["NEW_NGINX"]
    is_reviewed_transition = _transition["is_reviewed_transition"]


MAX_INPUT_BYTES = 512 * 1024
# Legacy reviewed baseline for the one-time handoff repair helper. The
# manually dispatched updater does not compare future candidates to this hash;
# candidate source-data syntax and independent Parent handoffs remain checked.
APPROVED_FRAMEWORK_COMMON_STRUCTURE_SHA256 = "2006a9d11977cb29da3725dd9c475133c97e433ead5bd1ae5bbbfa928563bb45"
# Keep this closed list identical to sync-framework-component-versions.py's
# SOURCE_REGISTRY. It is deliberately separate from NGINX, whose handoff stays
# independently validated against the existing Parent NGINX projection.
MUTABLE_SOURCE_FIELDS = (
    "ENVOY_VERSION",
    "LIGHTTPD_SERIES",
    "LIGHTTPD_RELEASE_ROOT_URL",
    "LIGHTTPD_SERIES_BASE_URL",
    "LIGHTTPD_VERSION",
    "LIGHTTPD_SOURCE_URL",
    "LIGHTTPD_ARCHIVE_NAME",
    "LIGHTTPD_DOWNLOAD_URL",
    "LIGHTTPD_SHA256",
    "HAPROXY_SERIES",
    "HAPROXY_RELEASE_ROOT_URL",
    "HAPROXY_SERIES_BASE_URL",
    "HAPROXY_VERSION",
    "HAPROXY_ARCHIVE_NAME",
    "HAPROXY_SOURCE_URL",
    "HAPROXY_SHA256",
    "HAPROXY_HTX_SERIES",
    "HAPROXY_HTX_SERIES_BASE_URL",
    "HAPROXY_HTX_VERSION",
    "HAPROXY_HTX_ARCHIVE_NAME",
    "HAPROXY_HTX_SOURCE_URL",
    "HAPROXY_HTX_SHA256",
    "CRS_APPROVED_REPO_URL",
    "CRS_APPROVED_COMMIT",
    "CRS_RELEASE_TAG",
    "MODSECURITY_V3_APPROVED_REPO_URL",
    "MODSECURITY_V3_APPROVED_COMMIT",
    "MODSECURITY_V3_RELEASE_TAG",
)
MUTABLE_SOURCE_FIELD_SET = frozenset(MUTABLE_SOURCE_FIELDS)
HEX40 = re.compile(r"^[0-9a-f]{40}$", re.ASCII)
HEX64 = re.compile(r"^[0-9a-f]{64}$", re.ASCII)
NGINX_TAG = re.compile(
    r"^release-(?P<version>[1-9]\d*\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$",
    re.ASCII,
)


class ContractError(ValueError):
    """Raised when candidate data or a fixed Parent projection is unsafe."""


@dataclass(frozen=True)
class ParentProjection:
    """One fixed unprotected NGINX field from its explicit source owner."""

    relative_path: str
    syntax: str
    name: str
    value_name: str


@dataclass(frozen=True)
class ParentPolicyProjection:
    """One fixed Parent policy value that a candidate must not override."""

    relative_path: str
    syntax: str
    name: str
    expected_value: str


NGINX_FIELDS = (
    "NGINX_SOURCE_MODE",
    "NGINX_SOURCE_REPO_URL",
    "NGINX_RELEASE_TAG",
    "NGINX_SOURCE_GIT_REF",
    "NGINX_RELEASE_ASSET_NAME",
    "NGINX_SHA256",
)

PARENT_OWNED_NGINX_FIELDS = ("NGINX_REQUIRE_PINNED_PROVENANCE",)

NGINX_EXACT_HEAD_WORKFLOW_PATH = ".github/workflows/test-nginx-exact-head.yml"
NGINX_FULL_SMOKE_WORKFLOW_PATH = ".github/workflows/test-full-smoke-sequential.yml"
RUNTIME_COMPONENTS_PATH = "ci/provisioning/components/prepare-runtime-components.py"
RUNTIME_PRODUCER_READINESS_PATH = "ci/checks/evidence/check-runtime-producer-readiness.py"
DYNAMIC_SHELL_EVALUATION = re.compile(r"\beval\b", re.ASCII)
INDIRECT_SHELL_WRITE = re.compile(
    r"\b(?:printf[ \t]+-v|declare[ \t]+-n|export[ \t]+-n)\b",
    re.ASCII,
)
INDIRECT_SHELL_UNSET = re.compile(r"""\bunset[ \t]+["']?\$""", re.ASCII)

PARENT_NGINX_PROJECTIONS = (
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_MODE",
        "source_mode",
    ),
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_REPO_URL",
        "source_repository",
    ),
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_RELEASE_TAG",
        "release_tag",
    ),
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_GIT_REF",
        "source_ref",
    ),
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_RELEASE_ASSET_NAME",
        "release_asset_name",
    ),
    ParentProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_SHA256",
        "archive_sha256",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_MODE",
        "source_mode",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_REPO_URL",
        "source_repository",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_RELEASE_TAG",
        "release_tag",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_SOURCE_GIT_REF",
        "source_ref",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_RELEASE_ASSET_NAME",
        "release_asset_name",
    ),
    ParentProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_SHA256",
        "archive_sha256",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_SOURCE_MODE",
        "source_mode",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_SOURCE_REPOSITORY",
        "source_repository",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_RELEASE_TAG",
        "release_tag",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_SOURCE_REF",
        "source_ref",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_RELEASE_ASSET_NAME",
        "release_asset_name",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_RELEASE_ASSET_SHA256",
        "archive_sha256",
    ),
    ParentProjection(
        RUNTIME_COMPONENTS_PATH,
        "python",
        "NGINX_PINNED_VERSION_READBACK",
        "version_readback",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_SOURCE_MODE",
        "source_mode",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_SOURCE_REPOSITORY",
        "source_repository",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_RELEASE_TAG",
        "release_tag",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_SOURCE_REF",
        "source_ref",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_RELEASE_ASSET_NAME",
        "release_asset_name",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_ARCHIVE_SHA256",
        "archive_sha256",
    ),
    ParentProjection(
        RUNTIME_PRODUCER_READINESS_PATH,
        "python",
        "CANONICAL_NGINX_VERSION_READBACK",
        "version_readback",
    ),
)

PARENT_NGINX_POLICY_PROJECTIONS = (
    ParentPolicyProjection(
        NGINX_EXACT_HEAD_WORKFLOW_PATH,
        "yaml",
        "NGINX_REQUIRE_PINNED_PROVENANCE",
        "1",
    ),
    ParentPolicyProjection(
        NGINX_FULL_SMOKE_WORKFLOW_PATH,
        "yaml",
        "NGINX_REQUIRE_PINNED_PROVENANCE",
        "1",
    ),
)


def _absolute(path: Path) -> Path:
    return path if path.is_absolute() else Path.cwd() / path


def _require_directory(path: Path, label: str) -> Path:
    absolute = _absolute(path)
    try:
        metadata = os.lstat(absolute)
        resolved = absolute.resolve(strict=True)
    except OSError as error:
        raise ContractError(f"{label} cannot be inspected safely") from error
    if resolved != absolute or stat.S_ISLNK(metadata.st_mode) or not stat.S_ISDIR(metadata.st_mode):
        raise ContractError(f"{label} must be a real directory")
    return absolute


def _root_relative_path(root: Path, relative: str) -> Path:
    parts = Path(relative).parts
    if not parts or Path(relative).is_absolute() or any(part in ("", ".", "..") for part in parts):
        raise ContractError(f"unsafe registered Parent path: {relative}")
    current = root
    for part in parts[:-1]:
        current = current / part
        try:
            metadata = os.lstat(current)
        except OSError as error:
            raise ContractError(f"registered Parent directory is unavailable: {relative}") from error
        if stat.S_ISLNK(metadata.st_mode) or not stat.S_ISDIR(metadata.st_mode):
            raise ContractError(f"registered Parent directory is unsafe: {relative}")
    return current / parts[-1]


def _read_regular(path: Path, label: str) -> bytes:
    absolute = _absolute(path)
    try:
        metadata = os.lstat(absolute)
        resolved = absolute.resolve(strict=True)
    except OSError as error:
        raise ContractError(f"{label} cannot be inspected safely") from error
    if resolved != absolute or stat.S_ISLNK(metadata.st_mode) or not stat.S_ISREG(metadata.st_mode):
        raise ContractError(f"{label} must be a regular non-symlink file")
    nofollow = getattr(os, "O_NOFOLLOW", None)
    if nofollow is None:
        raise ContractError(f"platform cannot safely open {label} without following symlinks")
    descriptor: int | None = None
    try:
        descriptor = os.open(absolute, os.O_RDONLY | nofollow)
        opened = os.fstat(descriptor)
        if not stat.S_ISREG(opened.st_mode) or not os.path.samestat(metadata, opened):
            raise ContractError(f"{label} changed while being opened")
        if opened.st_size < 0 or opened.st_size > MAX_INPUT_BYTES:
            raise ContractError(f"{label} exceeds the bounded input size")
        chunks: list[bytes] = []
        remaining = MAX_INPUT_BYTES + 1
        while remaining:
            chunk = os.read(descriptor, min(65536, remaining))
            if not chunk:
                break
            chunks.append(chunk)
            remaining -= len(chunk)
        payload = b"".join(chunks)
        if len(payload) > MAX_INPUT_BYTES:
            raise ContractError(f"{label} exceeds the bounded input size")
        return payload
    except ContractError:
        raise
    except OSError as error:
        raise ContractError(f"{label} cannot be read safely") from error
    finally:
        if descriptor is not None:
            os.close(descriptor)


def _read_text(path: Path, label: str) -> str:
    try:
        return _read_regular(path, label).decode("utf-8")
    except UnicodeDecodeError as error:
        raise ContractError(f"{label} is not UTF-8 text") from error


def _mutable_source_rhs_value(name: str, rhs: str) -> str:
    if rhs != rhs.strip(" \t") or len(rhs) < 2 or rhs[0] != '"' or rhs[-1] != '"':
        raise ContractError(f"Framework common.sh has unsafe source-data syntax in {name}")
    value = rhs[1:-1]
    if not value:
        raise ContractError(f"Framework common.sh has empty source-data value in {name}")
    return value


def _mutable_source_reference(value: str, index: int, name: str) -> tuple[str, int]:
    if value.startswith("${", index):
        closing = value.find("}", index + 2)
        if closing == -1:
            raise ContractError(
                f"Framework common.sh has invalid source-data reference in {name}"
            )
        return value[index + 2 : closing], closing + 1
    match = re.match(r"\$([A-Z][A-Z0-9_]*)", value[index:])
    if match is None:
        raise ContractError(f"Framework common.sh has invalid source-data reference in {name}")
    next_index = index + len(match.group(0))
    if next_index < len(value) and re.match(r"\w", value[next_index], re.ASCII):
        raise ContractError(
            f"Framework common.sh has ambiguous source-data reference in {name}"
        )
    return match.group(1), next_index


def _validate_mutable_source_character(name: str, character: str) -> None:
    if not ("!" <= character <= "~") or character in "`;&|<>\\\"'#(){}":
        raise ContractError(f"Framework common.sh has unsafe source-data syntax in {name}")


def _validate_mutable_source_rhs(name: str, rhs: str) -> None:
    """Accept only a passive, double-quoted generic source-data expression."""

    value = _mutable_source_rhs_value(name, rhs)
    index = 0
    while index < len(value):
        if value[index] == "$":
            reference, index = _mutable_source_reference(value, index, name)
            if reference not in MUTABLE_SOURCE_FIELD_SET:
                raise ContractError(
                    f"Framework common.sh has unknown source-data reference in {name}"
                )
            continue
        _validate_mutable_source_character(name, value[index])
        index += 1


def _normalized_framework_common_structure(text: str) -> bytes:
    """Return the reviewed shell structure with generic data RHSs redacted."""

    seen: set[str] = set()
    normalized: list[str] = []
    for line in text.splitlines(keepends=True):
        content = line.rstrip("\r\n")
        line_ending = line[len(content) :]
        for name in MUTABLE_SOURCE_FIELDS:
            prefix = f"{name}="
            if not content.startswith(prefix):
                continue
            if name in seen:
                raise ContractError(f"Framework common.sh duplicates source-data field {name}")
            _validate_mutable_source_rhs(name, content[len(prefix) :])
            seen.add(name)
            normalized.append(f"{prefix}<PARENT_REVIEWED_SOURCE_DATA>{line_ending}")
            break
        else:
            normalized.append(line)
    missing = [name for name in MUTABLE_SOURCE_FIELDS if name not in seen]
    if missing:
        raise ContractError(
            "Framework common.sh misses source-data fields: " + ", ".join(missing)
        )
    return "".join(normalized).encode("utf-8")


def _framework_common_structure_sha256(payload: bytes) -> str:
    """Hash a UTF-8 candidate's reviewed executable/data structure."""

    try:
        text = payload.decode("utf-8")
    except UnicodeDecodeError as error:
        raise ContractError("Framework common.sh is not UTF-8 text") from error
    return hashlib.sha256(_normalized_framework_common_structure(text)).hexdigest()


def _read_framework_common(path: Path) -> str:
    """Read candidate common.sh as bounded UTF-8 data without a fixed hash gate."""

    payload = _read_regular(path, "Framework common.sh")
    try:
        text = payload.decode("utf-8")
    except UnicodeDecodeError as error:
        raise ContractError("Framework common.sh is not UTF-8 text") from error
    _normalized_framework_common_structure(text)
    return text

def _unique_match(pattern: re.Pattern[str], text: str, label: str) -> str:
    matches = list(pattern.finditer(text))
    if len(matches) != 1:
        raise ContractError(f"{label} must contain exactly one supported assignment")
    return matches[0].group("value")


def _safe_plain_value(value: str, label: str) -> str:
    value = value.strip()
    if not value or not value.isascii() or any(character in value for character in "\r\n\x00'\"`$;&|<>\\"):
        raise ContractError(f"{label} has an unsafe value")
    return value


def _safe_yaml_value(value: str, label: str) -> str:
    value = value.strip()
    if len(value) >= 2 and value[0] in "\"'" and value[-1] == value[0]:
        value = value[1:-1]
    return _safe_plain_value(value, label)


def _parent_assignment(
    root: Path, projection: ParentProjection | ParentPolicyProjection,
    *, projection_revision: str | None = None,
) -> str:
    text = _projection_text(root, projection.relative_path, projection_revision=projection_revision)
    if projection.syntax == "yaml":
        pattern = re.compile(
            rf"(?m)^[ \t]*{re.escape(projection.name)}[ \t]*:[ \t]*(?P<value>[^\r\n#]+?)[ \t]*(?:#.*)?$"
        )
        return _safe_yaml_value(
            _unique_match(pattern, text, f"{projection.relative_path}:{projection.name}"),
            f"{projection.relative_path}:{projection.name}",
        )
    if projection.syntax == "python":
        pattern = re.compile(
            rf"(?m)^{re.escape(projection.name)}[ \t]*=[ \t]*\"(?P<value>[^\"\\\r\n]*)\"[ \t]*(?:#.*)?$"
        )
        return _safe_plain_value(
            _unique_match(pattern, text, f"{projection.relative_path}:{projection.name}"),
            f"{projection.relative_path}:{projection.name}",
        )
    raise ContractError(f"unsupported registered Parent syntax: {projection.syntax}")


def _git_output(root: Path, *arguments: str) -> bytes:
    try:
        return subprocess.run(
            ["git", "--no-replace-objects", "-c", "core.hooksPath=/dev/null",
             "-C", str(root), *arguments],
            check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30,
        ).stdout
    except (OSError, subprocess.SubprocessError) as error:
        raise ContractError("cannot read pinned Framework Git source") from error


@lru_cache(maxsize=128)
def _framework_blob(framework: Path, revision: str, relative: str) -> str:
    """Read bounded regular UTF-8 blobs, independent of the active checkout."""
    if (not HEX40.fullmatch(revision) or not relative or "\\" in relative or "\0" in relative
            or Path(relative).is_absolute()
            or any(part in ("", ".", "..") for part in relative.split("/"))):
        raise ContractError("unsafe pinned Framework source")
    entry = _git_output(framework, "ls-tree", revision, "--", relative)
    match = re.fullmatch(
        rb"100(?:644|755) blob ([a-f0-9]{40})\t" + re.escape(relative.encode()) + rb"\n",
        entry,
    )
    if match is None:
        raise ContractError(f"pinned Framework source must be a regular blob: {relative}")
    oid = match[1].decode("ascii")
    size = _git_output(framework, "cat-file", "-s", oid).strip()
    if not size.isdigit() or int(size) > MAX_INPUT_BYTES:
        raise ContractError(f"pinned Framework source exceeds size limit: {relative}")
    data = _git_output(framework, "cat-file", "blob", oid)
    if len(data) != int(size):
        raise ContractError(f"pinned Framework source changed while reading: {relative}")
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise ContractError(f"pinned Framework source is not UTF-8: {relative}") from error


def _validate_trusted_diagnostics_exports(module: ModuleType) -> None:
    if (not isinstance(getattr(module, "ACTION_PATH", None), str)
            or not isinstance(getattr(module, "REFERENCE", None), str)
            or not callable(getattr(module, "scanner_step", None))):
        raise ContractError("invalid trusted Framework diagnostics exports")


def _trusted_workflow_parser(framework: Path, revision: str) -> dict:
    """Load the committed parser and only its demanded same-commit companion."""
    import __future__ as host_future
    import pathlib as host_pathlib

    import yaml as host_yaml
    from yaml import nodes as host_yaml_nodes, tokens as host_yaml_tokens

    host_modules = {
        "__future__": host_future, "hashlib": hashlib, "json": json, "os": os,
        "pathlib": host_pathlib, "re": re, "stat": stat, "yaml": host_yaml,
        "yaml.nodes": host_yaml_nodes, "yaml.tokens": host_yaml_tokens,
    }
    diagnostics_module = "sonar_diagnostics_contract"
    paths = {
        "workflow_sources": "modsecurity_test_framework/workflow_sources.py",
        diagnostics_module: "modsecurity_test_framework/sonar_diagnostics_contract.py",
    }
    diagnostic_exports = frozenset({"ACTION_PATH", "REFERENCE", "scanner_step"})
    modules: dict[str, ModuleType] = {}

    def trusted_import(name, _globals=None, _locals=None, fromlist=(), level=0):
        if level:
            if (level != 1 or name != diagnostics_module or not fromlist
                    or not set(fromlist) <= diagnostic_exports):
                raise ContractError("unsupported trusted Framework import")
            module = load_module(diagnostics_module)
            _validate_trusted_diagnostics_exports(module)
            return module
        if name not in host_modules:
            raise ContractError("unsupported trusted Framework import")
        return host_modules[name] if fromlist else host_modules[name.split(".")[0]]

    def load_module(name: str) -> ModuleType:
        if name in modules:
            return modules[name]
        source = _framework_blob(framework, revision, paths[name])
        module = ModuleType("_parent_trusted_framework." + name)
        module.__dict__.update({
            "__package__": "_parent_trusted_framework",
            "__builtins__": dict(vars(builtins), __import__=trusted_import),
        })
        modules[name] = module
        try:
            exec(compile(source, "git:" + paths[name], "exec"), module.__dict__)
        except (ImportError, SyntaxError) as error:
            raise ContractError("cannot load trusted Framework parser closure") from error
        return module

    # Genuine pre-companion parsers never acquire the optional companion.
    return load_module("workflow_sources").__dict__


def _workflow_projection(root: Path, text: str, name: str, revision: str) -> str:
    framework = _require_directory(root / FRAMEWORK_PATH, "Framework object repository")
    # Parser code comes only from the committed Parent gitlink. The lock may
    # already have been synchronized to the candidate; it selects DATA only.
    entry = _git_output(root, "ls-tree", "HEAD", "--", FRAMEWORK_PATH)
    match = re.fullmatch(rb"160000 commit ([a-f0-9]{40})\t" + re.escape(FRAMEWORK_PATH.encode()) + rb"\n", entry)
    if match is None:
        raise ContractError("committed Parent Framework gitlink is missing")
    namespace = _trusted_workflow_parser(framework, match[1].decode("ascii"))
    # Reuse the trusted closed-schema expander with immutable source acquisition.
    # No candidate Python or ambient connector context is imported or executed.
    namespace["_read"] = lambda _root, relative: _framework_blob(framework, revision, relative)
    try:
        return namespace["expand_workflow_source"](
            text, framework_root=framework, framework_revision=revision, workflow_name=name,
        )
    except namespace["WorkflowSourceError"] as error:
        raise ContractError(f"cannot verify pinned workflow handoff: {error}") from error


def _reviewed_workflow_projection(text: str, relative: str, old: str, candidate: str) -> str:
    """Use the same trusted Parent renderer as publication, without writes."""
    if not is_reviewed_transition(old, candidate):
        raise ContractError("NGINX prospective projection is not a separately reviewed transition")
    sync = runpy.run_path(str(Path(__file__).resolve().with_name("sync-framework-component-versions.py")))
    specs = [spec for spec in sync["FRAMEWORK_SHA_PROJECTION_TARGETS"] if spec.relative_path == relative]
    if len(specs) != 1 or specs[0].syntax != "framework-workflow":
        raise ContractError("NGINX transition requires a fixed workflow projection")
    try:
        return sync["_render_framework_workflow"](specs[0], text, old, candidate)
    except ValueError as error:
        raise ContractError(f"cannot render reviewed NGINX transition: {error}") from error


def _projection_text(root: Path, relative: str, *, projection_revision: str | None = None) -> str:
    """Read locked data, or the exact separately reviewed prospective projection."""
    if (Path(relative).is_absolute() or not relative
            or any(part in ("", ".", "..") for part in relative.split("/"))):
        raise ContractError(f"unsafe registered handoff path: {relative}")
    path = root / relative
    migrated = relative in (RUNTIME_COMPONENTS_PATH, RUNTIME_PRODUCER_READINESS_PATH)
    # Standalone captured fixtures have no Parent Git repository. In a real
    # checkout, migrated source ownership takes precedence over stale local files.
    captured_fixture = not (root / ".git").exists()
    revision = None
    if projection_revision is not None:
        if captured_fixture:
            raise ContractError("reviewed NGINX prospective projection requires a Git checkout")
        revision = str(load_framework_revision_pins(root)["framework_sha"])
        if not is_reviewed_transition(revision, projection_revision):
            raise ContractError("NGINX prospective projection is not a separately reviewed transition")
    if not migrated or captured_fixture:
        text = _read_text(path, f"registered handoff projection {relative}")
        if (relative in (NGINX_EXACT_HEAD_WORKFLOW_PATH, NGINX_FULL_SMOKE_WORKFLOW_PATH)
                and "Easton97-Jens/ModSecurity-test-Framework/" in text):
            revision = str(load_framework_revision_pins(root)["framework_sha"])
            if projection_revision is not None:
                text = _reviewed_workflow_projection(text, relative, revision, projection_revision)
                revision = projection_revision
            return _workflow_projection(root, text, path.name, revision)
        if projection_revision is not None:
            raise ContractError("reviewed NGINX transition requires a pinned Framework workflow caller")
        return text
    # These source IDs moved to Framework. Preserve its source-map authority,
    # but read that map and the mapped files from the selected immutable pin.
    framework = _require_directory(root / FRAMEWORK_PATH, "Framework object repository")
    revision = projection_revision or str(load_framework_revision_pins(root)["framework_sha"])
    try:
        mapping = json.loads(_framework_blob(framework, revision, "connector_suite/source-map.json"))
        mapped = mapping["paths"][relative]
        if not isinstance(mapped, str) or not mapped.startswith("connector_suite/"):
            raise ValueError("unexpected mapped source owner")
    except (KeyError, TypeError, ValueError) as error:
        raise ContractError(f"missing pinned Framework source mapping: {relative}") from error
    return _framework_blob(framework, revision, mapped)


def _candidate_field_writes(text: str, name: str) -> list[re.Match[str]]:
    """Find shell forms that can mutate one named candidate field.

    The verifier is deliberately data-only.  It accepts one plain assignment
    below and treats every other write spelling as unsupported rather than
    trying to emulate a sourced shell program.
    """

    pattern = re.compile(
        rf"(?<![A-Za-z0-9_]){re.escape(name)}(?:\[[^\]\r\n]*\])?[ \t]*(?:\+?=|\+\+|--)",
        re.ASCII,
    )
    return list(pattern.finditer(text))


def _reject_unsupported_candidate_field_mutation(text: str, name: str) -> None:
    parameter_assignment = re.compile(rf"\$\{{{re.escape(name)}:?=", re.ASCII)
    mutating_builtin = re.compile(
        rf"(?m)^[ \t]*(?:declare|getopts|local|mapfile|printf|read|readonly|typeset|unset)\b"
        rf"[^\r\n]*\b{re.escape(name)}\b",
        re.ASCII,
    )
    loop_assignment = re.compile(
        rf"(?m)^[ \t]*(?:for|select)[ \t]+{re.escape(name)}\b", re.ASCII
    )
    if (
        parameter_assignment.search(text)
        or mutating_builtin.search(text)
        or loop_assignment.search(text)
    ):
        raise ContractError(f"Framework common.sh:{name} uses unsupported shell mutation syntax")


def _candidate_rhs(text: str, name: str) -> str:
    _reject_unsupported_candidate_field_mutation(text, name)
    plain_assignment = re.compile(
        rf"(?m)^{re.escape(name)}=(?P<value>[^\r\n]*)$", re.ASCII
    )
    plain_matches = list(plain_assignment.finditer(text))
    writes = _candidate_field_writes(text, name)
    if (
        len(plain_matches) != 1
        or len(writes) != 1
        or writes[0].start() != plain_matches[0].start()
    ):
        raise ContractError(
            f"Framework common.sh:{name} must contain exactly one plain top-level assignment"
        )
    return plain_matches[0].group("value")


def _reject_parent_owned_candidate_assignments(text: str) -> None:
    for name in PARENT_OWNED_NGINX_FIELDS:
        _reject_unsupported_candidate_field_mutation(text, name)
        if _candidate_field_writes(text, name):
            raise ContractError(f"Framework common.sh must not assign Parent-owned {name}")


def _reject_dynamic_candidate_evaluation(text: str) -> None:
    """Reject evaluation that can conceal an effective target-field write."""

    if DYNAMIC_SHELL_EVALUATION.search(text):
        raise ContractError("Framework common.sh uses unsupported dynamic shell evaluation")
    if INDIRECT_SHELL_WRITE.search(text) or INDIRECT_SHELL_UNSET.search(text):
        raise ContractError("Framework common.sh uses unsupported indirect shell assignment")


def _quoted_rhs(rhs: str, label: str) -> str:
    value = rhs.strip(" \t")
    if len(value) < 2 or value[0] not in "\"'" or value[-1] != value[0]:
        raise ContractError(f"{label} must be one balanced quoted value")
    content = value[1:-1]
    if not content or not content.isascii() or any(character in content for character in "\r\n\x00'\"`;&|<>\\"):
        raise ContractError(f"{label} has unsafe shell syntax")
    return content


def _parse_nginx_handoff_text(text: str) -> dict[str, str]:
    """Parse bounded, passive common.sh data from a candidate or committed blob."""
    _normalized_framework_common_structure(text)
    _reject_dynamic_candidate_evaluation(text)
    _reject_parent_owned_candidate_assignments(text)
    raw = {name: _quoted_rhs(_candidate_rhs(text, name), name) for name in NGINX_FIELDS}
    tag = raw["NGINX_RELEASE_TAG"]
    match = NGINX_TAG.fullmatch(tag)
    if match is None:
        raise ContractError("NGINX_RELEASE_TAG is not a stable release tag")
    version = match.group("version")
    source_ref = raw["NGINX_SOURCE_GIT_REF"]
    if source_ref == "$NGINX_RELEASE_TAG":
        source_ref = tag
    asset_name = raw["NGINX_RELEASE_ASSET_NAME"]
    if asset_name == "nginx-${NGINX_RELEASE_TAG#release-}.tar.gz":
        asset_name = f"nginx-{version}.tar.gz"
    actual = {
        "source_mode": raw["NGINX_SOURCE_MODE"],
        "source_repository": raw["NGINX_SOURCE_REPO_URL"],
        "release_tag": tag,
        "source_ref": source_ref,
        "release_asset_name": asset_name,
        "archive_sha256": raw["NGINX_SHA256"],
        "version_readback": f"nginx/{version}",
    }
    if HEX64.fullmatch(actual["archive_sha256"]) is None:
        raise ContractError("candidate NGINX handoff is not one canonical release tuple")
    expected = {
        "source_mode": "github-release",
        "source_repository": "https://github.com/nginx/nginx",
        "release_tag": tag,
        "source_ref": tag,
        "release_asset_name": f"nginx-{version}.tar.gz",
        "version_readback": f"nginx/{version}",
    }
    if any(actual[name] != expected_value for name, expected_value in expected.items()):
        raise ContractError("candidate NGINX handoff is not one canonical release tuple")
    return actual



def parse_candidate_nginx_handoff(common_path: Path) -> dict[str, str]:
    """Read the candidate NGINX tuple without sourcing its shell file."""
    return _parse_nginx_handoff_text(_read_framework_common(common_path))

def _verify_candidate_mrts_selection(framework: Path, pins: dict, candidate_sha: str,
                                    approved_mrts_sha: str | None) -> None:
    try:
        candidate_mrts_sha = read_framework_mrts_gitlink(framework, candidate_sha)
    except FrameworkRevisionPinsError as exc:
        raise ContractError(f"cannot verify candidate Framework MRTS gitlink: {exc}") from exc
    if approved_mrts_sha is not None:
        try:
            locked_mrts = read_framework_mrts_gitlink(framework, str(pins["framework_sha"]))
        except FrameworkRevisionPinsError as exc:
            raise ContractError("cannot verify locked Framework MRTS gitlink") from exc
        if locked_mrts != pins["mrts_sha"]:
            raise ContractError("locked MRTS SHA does not match locked Framework gitlink")
    expected_mrts = pins["mrts_sha"] if approved_mrts_sha is None else approved_mrts_sha
    if candidate_mrts_sha != expected_mrts:
        label = "locked MRTS SHA" if approved_mrts_sha is None else "explicit MRTS approval"
        raise ContractError("candidate Framework MRTS gitlink does not match " + label)


def _verify_framework_sha_contract(
    root: Path, expected_parent_framework_sha: str,
    candidate_sha: str, candidate_framework_root: Path | None = None,
    expected_candidate_mrts_sha: str | None = None,
) -> None:
    try:
        pins = load_framework_revision_pins(root)
    except (FrameworkRevisionPinsError, OSError) as exc:
        raise ContractError(f"invalid Framework revision lock: {exc}") from exc
    if pins["framework_sha"] != expected_parent_framework_sha:
        raise ContractError("revision lock Framework SHA does not match expected Parent Framework SHA")
    if candidate_framework_root is not None:
        framework = _require_directory(candidate_framework_root, "candidate Framework root")
        _verify_candidate_mrts_selection(framework, pins, candidate_sha, expected_candidate_mrts_sha)



def _verify_unprotected_nginx_handoff(root: Path, values: dict[str, str],
                                       *, projection_revision: str | None = None) -> None:
    for projection in PARENT_NGINX_PROJECTIONS:
        observed = _parent_assignment(root, projection, projection_revision=projection_revision)
        expected = values[projection.value_name]
        if observed != expected:
            raise ContractError(
                f"unprotected NGINX handoff mismatch at "
                f"{projection.relative_path}:{projection.name}"
            )
    exact_head = _projection_text(root, NGINX_EXACT_HEAD_WORKFLOW_PATH, projection_revision=projection_revision)
    # The hosted inventory runner consumes the provisioned runtime rather than
    # a separate --nginx-archive argument. Keep the complete reviewed tuple and
    # Parent provenance policy across its explicit env -i boundary.
    for name in (*NGINX_FIELDS, *PARENT_OWNED_NGINX_FIELDS):
        forwarding = re.compile(
            rf'(?m)^[ \t]*(?:[A-Z][A-Z0-9_]*="[^"\r\n]*"[ \t]+)*'
            rf'{re.escape(name)}="\${re.escape(name)}"(?=[ \t\\]|$)',
            re.ASCII,
        )
        if (
            len(_candidate_field_writes(exact_head, name)) != 1
            or len(list(forwarding.finditer(exact_head))) != 1
        ):
            raise ContractError(
                f"NGINX exact-head runtime handoff mismatch at "
                f"{NGINX_EXACT_HEAD_WORKFLOW_PATH}:{name}; must forward exactly once"
            )


def _verify_parent_nginx_policy(root: Path, *, projection_revision: str | None = None) -> None:
    for projection in PARENT_NGINX_POLICY_PROJECTIONS:
        observed = _parent_assignment(root, projection, projection_revision=projection_revision)
        if observed != projection.expected_value:
            raise ContractError(
                f"Parent NGINX policy mismatch at {projection.relative_path}:{projection.name}"
            )


def _rust_toml(root: Path, relative: str) -> dict:
    text = _read_text(_root_relative_path(root, relative), f"Rust product contract {relative}")
    try:
        return tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise ContractError(f"invalid Rust product contract TOML: {relative}") from error


def _locked_rust_package(packages: list[dict], name: str) -> dict:
    matches = [package for package in packages if package.get("name") == name]
    if len(matches) != 1:
        raise ContractError(f"Rust product contract requires exactly one locked {name} package")
    return matches[0]


def _verify_rust_nginx_source_contract(root: Path) -> None:
    cargo = _rust_toml(root, "Cargo.toml")
    manifest = _rust_toml(root, "modsecurity-connectors/nginx/Cargo.toml")
    lock = _rust_toml(root, "Cargo.lock")
    workspace = cargo.get("workspace")
    members = workspace.get("members") if isinstance(workspace, dict) else None
    member = "modsecurity-connectors/nginx"
    if (not isinstance(members, list) or not all(isinstance(value, str) for value in members)
            or members.count(member) != 1):
        raise ContractError("Rust product contract requires the NGINX workspace member")
    package, library = manifest.get("package"), manifest.get("lib")
    crate_types = library.get("crate-type") if isinstance(library, dict) else None
    if (not isinstance(package, dict) or package.get("name") != "modsecurity-connector-nginx"
            or not isinstance(crate_types, list)
            or not all(isinstance(value, str) for value in crate_types)
            or crate_types.count("cdylib") != 1):
        raise ContractError("Rust product contract requires the NGINX cdylib package")
    dependencies = manifest.get("dependencies")
    ngx = dependencies.get("ngx") if isinstance(dependencies, dict) else None
    features = ngx.get("features") if isinstance(ngx, dict) else None
    if (not isinstance(ngx, dict) or not isinstance(ngx.get("version"), str)
            or not ngx["version"] or not isinstance(features, list)
            or not all(isinstance(value, str) for value in features)
            or features.count("vendored") != 1 or ngx.get("optional", False) is not False):
        raise ContractError("Rust product contract requires the direct ngx vendored dependency")
    patches = cargo.get("patch")
    crates_io = patches.get("crates-io") if isinstance(patches, dict) else None
    patch = crates_io.get("nginx-sys") if isinstance(crates_io, dict) else None
    if (not isinstance(patch, dict) or set(patch) != {"git", "rev"}
            or patch["git"] != "https://github.com/nginx/ngx-rust"
            or not isinstance(patch["rev"], str) or not HEX40.fullmatch(patch["rev"])):
        raise ContractError("Rust product contract requires the official full-revision nginx-sys patch")
    packages = lock.get("package")
    if not isinstance(packages, list) or not all(isinstance(value, dict) for value in packages):
        raise ContractError("Rust product contract has malformed locked packages")
    locked_ngx = _locked_rust_package(packages, "ngx")
    locked_sys = _locked_rust_package(packages, "nginx-sys")
    locked_source = _locked_rust_package(packages, "nginx-src")
    for package in (locked_ngx, locked_sys, locked_source):
        version = package.get("version")
        if (not isinstance(version, str)
                or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]+)*", version)):
            raise ContractError("Rust product contract has a malformed locked NGINX package version")
    if (locked_ngx.get("version") != ngx["version"]
            or locked_ngx.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
            or not isinstance(locked_ngx.get("checksum"), str)
            or not HEX64.fullmatch(locked_ngx["checksum"])
            or not isinstance(locked_ngx.get("dependencies"), list)
            or not all(isinstance(value, str) for value in locked_ngx["dependencies"])
            or locked_ngx["dependencies"].count("nginx-sys") != 1
            or not isinstance(locked_sys.get("dependencies"), list)
            or not all(isinstance(value, str) for value in locked_sys["dependencies"])
            or locked_sys["dependencies"].count("nginx-src") != 1):
        raise ContractError("Rust product contract has inconsistent ngx dependency bindings")
    revision = patch["rev"]
    source = f"git+https://github.com/nginx/ngx-rust?rev={revision}#{revision}"
    if locked_sys.get("source") != source or locked_source.get("source") != source:
        raise ContractError("Rust product contract lock differs from the official nginx-sys revision")


def _verify_rust_nginx_handoff(root: Path, values: dict[str, str],
                               framework_root: Path | None) -> None:
    _verify_rust_nginx_source_contract(root)
    entry = _git_output(root, "ls-tree", "HEAD", "--", FRAMEWORK_PATH)
    match = re.fullmatch(
        rb"160000 commit ([a-f0-9]{40})\t" + re.escape(FRAMEWORK_PATH.encode("utf-8")) + rb"\n",
        entry,
    )
    if match is None:
        raise ContractError("Rust product contract requires the committed Parent Framework gitlink")
    framework = _require_directory(
        root / FRAMEWORK_PATH if framework_root is None else framework_root,
        "Framework object repository",
    )
    baseline = _parse_nginx_handoff_text(
        _framework_blob(framework, match[1].decode("ascii"), "ci/lib/common.sh")
    )
    if values != baseline:
        raise ContractError("candidate NGINX tuple differs from the committed Parent Framework baseline")


def verify_contract(
    root: Path,
    candidate_sha: str,
    framework_common: Path,
    expected_parent_framework_sha: str | None = None,
    candidate_framework_root: Path | None = None,
    *, expected_candidate_mrts_sha: str | None = None,
    product_contract: str = "legacy-c",
) -> dict[str, str]:
    repository_root = _require_directory(root, "repository root")
    if not HEX40.fullmatch(candidate_sha):
        raise ContractError("candidate SHA must be exactly 40 lowercase hexadecimal characters")
    expected_parent_sha = (
        candidate_sha
        if expected_parent_framework_sha is None
        else expected_parent_framework_sha
    )
    if not HEX40.fullmatch(expected_parent_sha):
        raise ContractError(
            "expected Parent Framework SHA must be exactly 40 lowercase hexadecimal characters"
        )
    if expected_candidate_mrts_sha is not None:
        if not isinstance(expected_candidate_mrts_sha, str) or HEX40.fullmatch(expected_candidate_mrts_sha) is None:
            raise ContractError("expected candidate MRTS SHA must be exactly 40 lowercase hexadecimal characters")
        if candidate_framework_root is None:
            raise ContractError("explicit candidate MRTS handoff requires --candidate-framework-root")
    _verify_framework_sha_contract(repository_root, expected_parent_sha, candidate_sha, candidate_framework_root,
                                   expected_candidate_mrts_sha)
    if product_contract not in ("legacy-c", "rust-product-v1"):
        raise ContractError("unsupported product contract")
    nginx = parse_candidate_nginx_handoff(framework_common)
    if product_contract == "rust-product-v1":
        _verify_rust_nginx_handoff(repository_root, nginx, candidate_framework_root)
        return nginx
    _verify_parent_nginx_policy(repository_root)
    if is_reviewed_transition(expected_parent_sha, candidate_sha):
        if candidate_framework_root is None or expected_candidate_mrts_sha is None:
            raise ContractError("reviewed NGINX transition requires exact Framework and MRTS Git evidence")
        if nginx != NEW_NGINX:
            raise ContractError("candidate NGINX tuple differs from the separately reviewed transition")
        # The retained Parent still runs the old Framework. First prove that
        # old handoff, then validate the exact prospective workflow and mapped
        # data bytes that the publisher will select. No candidate code runs.
        _verify_unprotected_nginx_handoff(repository_root, OLD_NGINX)
        _verify_parent_nginx_policy(repository_root, projection_revision=candidate_sha)
        _verify_unprotected_nginx_handoff(repository_root, nginx, projection_revision=candidate_sha)
    else:
        _verify_unprotected_nginx_handoff(repository_root, nginx)
    return nginx


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo-root", type=Path, default=Path(__file__).parents[2])
    parser.add_argument("--candidate-sha", required=True)
    parser.add_argument("--framework-common", type=Path, required=True)
    parser.add_argument("--expected-parent-framework-sha")
    parser.add_argument("--product-contract", choices=("legacy-c", "rust-product-v1"), default="legacy-c")
    parser.add_argument("--candidate-framework-root", type=Path)
    parser.add_argument("--expected-candidate-mrts-sha", help="explicit reviewed candidate MRTS selection; default retains the locked MRTS SHA")
    args = parser.parse_args(argv)
    try:
        nginx = verify_contract(
            args.repo_root,
            args.candidate_sha,
            args.framework_common,
            args.expected_parent_framework_sha,
            args.candidate_framework_root,
            expected_candidate_mrts_sha=args.expected_candidate_mrts_sha,
            product_contract=args.product_contract,
        )
    except (ContractError, OSError) as error:
        print(f"verify-framework-candidate-contract: error: {error}")
        return 2
    print(
        json.dumps(
            {
                "candidate_sha": args.candidate_sha,
                "expected_parent_framework_sha": (
                    args.candidate_sha
                    if args.expected_parent_framework_sha is None
                    else args.expected_parent_framework_sha
                ),
                "nginx_release_tag": nginx["release_tag"],
                "status": "verified",
            },
            sort_keys=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
