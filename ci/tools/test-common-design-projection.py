#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Parent-only Common design projection regressions; RUNNER_TEMP is required."""

from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

TOOL_PATH = Path(__file__).with_name("submodule-document-projection.py")
SPEC = importlib.util.spec_from_file_location("parent_document_projection", TOOL_PATH)
assert SPEC is not None and SPEC.loader is not None
TOOL = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(TOOL)


def document(*, legacy: bool = True) -> bytes:
    routes = TOOL.NATIVE_ROUTES | (TOOL.RETIRED_ROUTES if legacy else {})
    tick = chr(96)
    return (
        "# Design\n\nPreserved prose.\n\n"
        + "".join(
            f"| {host} | {tick}{route}{tick} | preserved cell |\n"
            for host, route in routes.items()
        )
        + "\nPreserved footer.\n"
    ).encode()


class CommonDesignProjectionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory(
            prefix="parent-design-projection-", dir=os.environ["RUNNER_TEMP"]
        )
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name).resolve()
        self.git("init", "-q")
        for relative in TOOL.DESIGN_PATHS:
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(document())
        self.git("add", "--", *TOOL.DESIGN_PATHS)
        self.git(
            "-c",
            "user.name=Projection test",
            "-c",
            "user.email=projection@example.invalid",
            "commit",
            "-qm",
            "fixture",
        )
        self.sha = self.git("rev-parse", "HEAD").strip()

    def git(self, *arguments: str) -> str:
        return subprocess.check_output(
            ["git", "-C", str(self.root), *arguments],
            stderr=subprocess.DEVNULL,
            text=True,
        )

    def contents(self) -> dict[str, bytes]:
        return {name: (self.root / name).read_bytes() for name in TOOL.DESIGN_PATHS}

    def test_removes_only_retired_rows_and_preserves_every_other_byte(self) -> None:
        TOOL.project_common_routes(self.root, self.sha)
        self.assertEqual(
            self.contents(), {p: document(legacy=False) for p in TOOL.DESIGN_PATHS}
        )
        self.assertEqual(self.git("rev-parse", "HEAD").strip(), self.sha)
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "")
        self.assertEqual(
            set(self.git("diff", "--name-only").splitlines()), set(TOOL.DESIGN_PATHS)
        )

    def test_projection_is_idempotent(self) -> None:
        TOOL.project_common_routes(self.root, self.sha)
        before = self.contents()
        mtimes = {
            name: (self.root / name).stat().st_mtime_ns for name in TOOL.DESIGN_PATHS
        }
        TOOL.project_common_routes(self.root, self.sha)
        self.assertEqual(self.contents(), before)
        self.assertEqual(
            {name: (self.root / name).stat().st_mtime_ns for name in TOOL.DESIGN_PATHS},
            mtimes,
        )

    def test_native_baseline_is_accepted_without_content_change(self) -> None:
        for relative in TOOL.DESIGN_PATHS:
            (self.root / relative).write_bytes(document(legacy=False))
        self.git("add", "--", *TOOL.DESIGN_PATHS)
        self.git(
            "-c",
            "user.name=Projection test",
            "-c",
            "user.email=projection@example.invalid",
            "commit",
            "-qm",
            "native fixture",
        )
        sha = self.git("rev-parse", "HEAD").strip()
        before = self.contents()
        TOOL.project_common_routes(self.root, sha)
        self.assertEqual(self.contents(), before)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_unrelated_edit_is_rejected_before_either_document_changes(self) -> None:
        changed = self.root / TOOL.DESIGN_PATHS[1]
        changed.write_bytes(changed.read_bytes() + b"unreviewed prose\n")
        before = self.contents()
        with self.assertRaisesRegex(ValueError, "differs from"):
            TOOL.project_common_routes(self.root, self.sha)
        self.assertEqual(self.contents(), before)

    def test_unknown_duplicate_missing_and_wrong_routes_are_rejected(self) -> None:
        valid = document()
        tick = chr(96).encode()
        mutations = (
            valid + b"| Unknown | " + tick + b"unknown" + tick + b" | extra |\n",
            valid
            + b"| Apache | "
            + tick
            + b"native-httpd-module"
            + tick
            + b" | duplicate |\n",
            valid.replace(b"native-httpd-module", b"wrong-module"),
            b"".join(
                line
                for line in valid.splitlines(keepends=True)
                if not line.startswith(b"| Apache |")
            ),
        )
        for data in mutations:
            with self.subTest(data=data), self.assertRaises(ValueError):
                TOOL.project_route_rows(data)

    def test_leaf_symlink_is_rejected_without_changing_its_target(self) -> None:
        path = self.root / TOOL.DESIGN_PATHS[0]
        target = self.root / "outside.md"
        target.write_bytes(b"untouched target\n")
        path.unlink()
        path.symlink_to(target)
        before = (self.root / TOOL.DESIGN_PATHS[1]).read_bytes()
        with self.assertRaises(OSError):
            TOOL.project_common_routes(self.root, self.sha)
        self.assertEqual(target.read_bytes(), b"untouched target\n")
        self.assertEqual((self.root / TOOL.DESIGN_PATHS[1]).read_bytes(), before)

    def test_ancestor_symlink_is_rejected(self) -> None:
        original = self.root / "common"
        moved = self.root / "moved-common"
        original.rename(moved)
        original.symlink_to(moved, target_is_directory=True)
        with self.assertRaises(OSError):
            TOOL.project_common_routes(self.root, self.sha)
        self.assertEqual((moved / "docs/design.md").read_bytes(), document())

    def test_hardlink_and_executable_destinations_are_rejected(self) -> None:
        for kind in ("hardlink", "executable"):
            with self.subTest(kind=kind):
                path = self.root / TOOL.DESIGN_PATHS[0]
                if kind == "hardlink":
                    alias = self.root / "hardlink.md"
                    os.link(path, alias)
                else:
                    path.chmod(0o755)
                try:
                    with self.assertRaises(ValueError):
                        TOOL.project_common_routes(self.root, self.sha)
                    self.assertEqual(path.read_bytes(), document())
                finally:
                    if kind == "hardlink":
                        alias.unlink()
                    else:
                        path.chmod(0o644)

    def test_invalid_or_unknown_parent_revision_is_rejected(self) -> None:
        before = self.contents()
        for revision in ("HEAD", "0" * 40):
            with (
                self.subTest(revision=revision),
                self.assertRaises((ValueError, subprocess.SubprocessError)),
            ):
                TOOL.project_common_routes(self.root, revision)
        self.assertEqual(self.contents(), before)

    def test_nested_directory_cannot_inherit_an_ancestor_repository(self) -> None:
        child = self.root / "nested"
        for relative in TOOL.DESIGN_PATHS:
            path = child / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(document())
        with self.assertRaisesRegex(ValueError, "exact repository root"):
            TOOL.project_common_routes(child, self.sha)
        self.assertEqual(
            {name: (child / name).read_bytes() for name in TOOL.DESIGN_PATHS},
            {name: document() for name in TOOL.DESIGN_PATHS},
        )

    def test_repository_path_with_spaces_is_working_directory_data(self) -> None:
        child = self.root / "clone - literal options"
        subprocess.run(
            ["git", "clone", "--quiet", "--no-hardlinks", "--", str(self.root), str(child)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        TOOL.project_common_routes(child, self.sha)
        self.assertEqual(
            {name: (child / name).read_bytes() for name in TOOL.DESIGN_PATHS},
            {name: document(legacy=False) for name in TOOL.DESIGN_PATHS},
        )
        self.assertEqual(self.contents(), {p: document() for p in TOOL.DESIGN_PATHS})

    def test_size_bound_is_enforced(self) -> None:
        with self.assertRaises(ValueError):
            TOOL.project_route_rows(b"x" * (TOOL.DESIGN_LIMIT + 1))

    def test_candidate_artifacts_cannot_supply_common_design_documents(self) -> None:
        source = self.root / "projection"
        source.mkdir()
        for name in TOOL.PATHS:
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(
                b'{"schema_version":1,"options":[]}\n'
                if name.endswith(".json")
                else b"# configuration\n"
            )
        for name in TOOL.DESIGN_PATHS:
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(document(legacy=False))
        artifact = self.root / "artifact"
        with self.assertRaisesRegex(ValueError, "unexpected projection path"):
            TOOL.seal(source, artifact, self.sha, "1" * 40, "123-1")
        self.assertFalse(artifact.exists())
        self.assertEqual(self.contents(), {p: document() for p in TOOL.DESIGN_PATHS})


if __name__ == "__main__":
    unittest.main()
