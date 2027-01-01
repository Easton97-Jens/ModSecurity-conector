#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Import an explicitly selected Rust-host review; never compile or run a host."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def load_runtime():
    """Load only the selected Parent's Framework and its existing identity gates."""
    parent = Path(__file__).resolve(strict=True).parents[3]
    framework = parent / "modules/ModSecurity-test-Framework"
    require(framework.resolve(strict=True) == framework, "physical Framework required")
    sys.path = [str(framework), str(framework / "connector_suite"), *sys.path]
    from connector_native_tests import lighttpd_rust_host_review as reader
    from connector_native_tests.native_common import _binding
    from modsecurity_test_framework.connector_context import (
        ConnectorContext,
        validate_framework_checkout,
    )

    context = ConnectorContext.from_environment()
    require(
        context.connector == parent
        and context.tests == framework
        and context.profile == "lighttpd-rust-patched-native",
        "explicit current Parent/Framework and existing internal profile required",
    )

    def binding():
        require(
            ConnectorContext.from_environment() == context,
            "selected import context changed",
        )
        validate_framework_checkout()
        return _binding(context)

    return SimpleNamespace(context=context, reader=reader, binding=binding)


def bound_document(runtime, reference, maximum):
    """Read private external selection metadata without interpreting build stages."""
    data = runtime.reader.bound_artifact(
        reference,
        {},
        (runtime.context.connector, runtime.context.tests),
        maximum=maximum,
        private=True,
        external=True,
    )
    return data, runtime.reader.decode(data)


def output_directory(runtime, requested, review):
    allowed = runtime.reader.physical(os.environ.get("BUILD_ROOT", ""), True)
    output = Path(requested)
    require(
        output.is_absolute()
        and ".." not in output.parts
        and output != allowed
        and output.is_relative_to(allowed)
        and not output.exists()
        and not output.is_symlink(),
        "fresh absolute directory strictly below BUILD_ROOT required",
    )
    parent = runtime.reader.physical(output.parent, True)
    for path in (allowed, parent):
        observed = path.stat()
        require(
            observed.st_uid == os.geteuid() and not observed.st_mode & 0o022,
            "task-owned protected build directory required",
        )
    protected = (
        runtime.context.connector,
        runtime.context.tests,
        Path(review["sdk_source"]),
        Path(review["sdk_configuration"]["path"]).parent,
        Path(review["native_sdk"]["path"]).parent,
    )
    require(
        not any(output == root or output.is_relative_to(root) for root in protected),
        "import output must be outside source and SDK inputs",
    )
    return output


def import_review(args):
    """Validate and copy an existing review; retain every historical stage byte."""
    runtime = load_runtime()
    binding = runtime.binding()
    manifest_ref = {
        "path": str(args.import_manifest),
        "sha256": args.import_manifest_sha256,
    }
    manifest_bytes, manifest = bound_document(runtime, manifest_ref, 64 * 1024)
    require(
        set(manifest) == {"schema", "review"}
        and manifest["schema"] == "lighttpd-rust-host-import/v1",
        "explicit closed Rust-host import manifest required",
    )
    review_ref = manifest["review"]
    review_bytes, review = bound_document(runtime, review_ref, 256 * 1024)
    builder = runtime.reader.physical(Path(__file__))
    require(
        builder.is_file() and builder.stat().st_size <= 1024 * 1024,
        "bounded current builder required",
    )
    expected_builder = {
        "path": str(builder),
        "sha256": hashlib.sha256(builder.read_bytes()).hexdigest(),
    }
    require(
        review.get("build_inputs", {}).get("builder") == expected_builder,
        "review must select this exact current import adapter",
    )
    runtime.reader.select_artifacts(
        Path(review_ref["path"]), review_ref["sha256"], runtime.context, binding
    )
    output = output_directory(runtime, args.build_root, review)
    require(
        runtime.binding() == binding, "current source binding changed during import"
    )
    require(
        bound_document(runtime, manifest_ref, 64 * 1024)[0] == manifest_bytes
        and bound_document(runtime, review_ref, 256 * 1024)[0] == review_bytes,
        "selected import bytes changed",
    )
    output.mkdir(mode=0o700)
    pending = output / ".build-review.pending"
    descriptor = os.open(
        pending, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600
    )
    with os.fdopen(descriptor, "wb") as stream:
        stream.write(review_bytes)
        stream.flush()
        os.fsync(stream.fileno())
    # Reuse the Framework's entire interpretation after writing the exact copy.
    runtime.reader.select_artifacts(
        pending, review_ref["sha256"], runtime.context, binding
    )
    require(
        runtime.binding() == binding,
        "current source binding changed before publication",
    )
    require(
        bound_document(runtime, manifest_ref, 64 * 1024)[0] == manifest_bytes
        and bound_document(runtime, review_ref, 256 * 1024)[0] == review_bytes,
        "selected import bytes changed before publication",
    )
    destination = output / "build-review.json"
    result = {
        "build_review": str(destination),
        "sha256": review_ref["sha256"],
        "imported": True,
        "fresh_build_performed": False,
        "http_executed": False,
    }
    # Publish the complete file atomically, retaining any competing destination.
    os.link(pending, destination, follow_symlinks=False)
    pending.unlink()
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--import-manifest", type=Path, required=True)
    parser.add_argument("--import-manifest-sha256", required=True)
    parser.add_argument("--build-root", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        print(json.dumps(import_review(args)))
    except (
        ImportError,
        ValueError,
        OSError,
        KeyError,
        TypeError,
        subprocess.SubprocessError,
    ) as error:
        parser.exit(1, f"Rust-host review import failed: {error}\n")


if __name__ == "__main__":
    main()
