#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Parent-only Common design projection regressions; RUNNER_TEMP is required."""

from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import subprocess
import runpy
import tempfile
import unittest

TOOL_PATH = Path(__file__).with_name("submodule-document-projection.py")
SPEC = importlib.util.spec_from_file_location("parent_document_projection", TOOL_PATH)
assert SPEC is not None and SPEC.loader is not None
TOOL = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(TOOL)
STATE = runpy.run_path(
    str(TOOL_PATH.with_name("validate-submodule-candidate-state.py"))
)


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


def common_document(relative: str, *, legacy: bool = True) -> bytes:
    if relative in TOOL.DESIGN_PATHS:
        return document(legacy=legacy)
    old, new, count = TOOL.COMMON_REPLACEMENTS[relative]
    phrase = old if legacy else new
    return (
        "# Common\n\nPreserved prose.\n\n"
        + (phrase + "\n") * count
        + "\nPreserved footer.\n"
    ).encode("utf-8")


class CommonDesignProjectionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory(
            prefix="parent-design-projection-", dir=os.environ["RUNNER_TEMP"]
        )
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name).resolve()
        self.git("init", "-q")
        for relative in TOOL.COMMON_PATHS:
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(common_document(relative))
        self.git("add", "--", *TOOL.COMMON_PATHS)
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
        return {name: (self.root / name).read_bytes() for name in TOOL.COMMON_PATHS}

    def test_removes_only_retired_rows_and_preserves_every_other_byte(self) -> None:
        TOOL.project_common_documents(self.root, self.sha)
        self.assertEqual(
            self.contents(),
            {p: common_document(p, legacy=False) for p in TOOL.COMMON_PATHS},
        )
        self.assertEqual(self.git("rev-parse", "HEAD").strip(), self.sha)
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "")
        self.assertEqual(
            set(self.git("diff", "--name-only").splitlines()), set(TOOL.COMMON_PATHS)
        )

    def test_projection_is_idempotent(self) -> None:
        TOOL.project_common_documents(self.root, self.sha)
        before = self.contents()
        mtimes = {
            name: (self.root / name).stat().st_mtime_ns for name in TOOL.COMMON_PATHS
        }
        TOOL.project_common_documents(self.root, self.sha)
        self.assertEqual(self.contents(), before)
        self.assertEqual(
            {name: (self.root / name).stat().st_mtime_ns for name in TOOL.COMMON_PATHS},
            mtimes,
        )

    def test_native_baseline_is_accepted_without_content_change(self) -> None:
        for relative in TOOL.COMMON_PATHS:
            (self.root / relative).write_bytes(common_document(relative, legacy=False))
        self.git("add", "--", *TOOL.COMMON_PATHS)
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
        TOOL.project_common_documents(self.root, sha)
        self.assertEqual(self.contents(), before)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_unrelated_edit_is_rejected_before_either_document_changes(self) -> None:
        changed = self.root / TOOL.COMMON_PATHS[1]
        changed.write_bytes(changed.read_bytes() + b"unreviewed prose\n")
        before = self.contents()
        with self.assertRaisesRegex(ValueError, "differs from"):
            TOOL.project_common_documents(self.root, self.sha)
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
        path = self.root / TOOL.COMMON_PATHS[0]
        target = self.root / "outside.md"
        target.write_bytes(b"untouched target\n")
        path.unlink()
        path.symlink_to(target)
        before = (self.root / TOOL.COMMON_PATHS[1]).read_bytes()
        with self.assertRaises(OSError):
            TOOL.project_common_documents(self.root, self.sha)
        self.assertEqual(target.read_bytes(), b"untouched target\n")
        self.assertEqual((self.root / TOOL.COMMON_PATHS[1]).read_bytes(), before)

    def test_ancestor_symlink_is_rejected(self) -> None:
        original = self.root / "common"
        moved = self.root / "moved-common"
        original.rename(moved)
        original.symlink_to(moved, target_is_directory=True)
        with self.assertRaises(OSError):
            TOOL.project_common_documents(self.root, self.sha)
        self.assertEqual((moved / "docs/design.md").read_bytes(), document())

    def test_hardlink_and_executable_destinations_are_rejected(self) -> None:
        for kind in ("hardlink", "executable"):
            with self.subTest(kind=kind):
                path = self.root / TOOL.COMMON_PATHS[0]
                if kind == "hardlink":
                    alias = self.root / "hardlink.md"
                    os.link(path, alias)
                else:
                    path.chmod(0o755)
                try:
                    with self.assertRaises(ValueError):
                        TOOL.project_common_documents(self.root, self.sha)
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
                TOOL.project_common_documents(self.root, revision)
        self.assertEqual(self.contents(), before)

    def test_nested_directory_cannot_inherit_an_ancestor_repository(self) -> None:
        child = self.root / "nested"
        for relative in TOOL.COMMON_PATHS:
            path = child / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(common_document(relative))
        with self.assertRaisesRegex(ValueError, "exact repository root"):
            TOOL.project_common_documents(child, self.sha)
        self.assertEqual(
            {name: (child / name).read_bytes() for name in TOOL.COMMON_PATHS},
            {name: common_document(name) for name in TOOL.COMMON_PATHS},
        )

    def test_repository_path_with_spaces_is_working_directory_data(self) -> None:
        child = self.root / "clone - literal options"
        subprocess.run(
            [
                "git",
                "clone",
                "--quiet",
                "--no-hardlinks",
                "--",
                str(self.root),
                str(child),
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        TOOL.project_common_documents(child, self.sha)
        self.assertEqual(
            {name: (child / name).read_bytes() for name in TOOL.COMMON_PATHS},
            {name: common_document(name, legacy=False) for name in TOOL.COMMON_PATHS},
        )
        self.assertEqual(
            self.contents(), {p: common_document(p) for p in TOOL.COMMON_PATHS}
        )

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
        for name in TOOL.COMMON_PATHS:
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(common_document(name, legacy=False))
        artifact = self.root / "artifact"
        with self.assertRaisesRegex(ValueError, "unexpected projection path"):
            TOOL.seal(source, artifact, self.sha, "1" * 40, "123-1")
        self.assertFalse(artifact.exists())
        self.assertEqual(
            self.contents(), {p: common_document(p) for p in TOOL.COMMON_PATHS}
        )

    def require_clean_parent(self) -> None:
        STATE["_require_clean"](
            self.root,
            "PARENT_OUTSIDE_SUBMODULE_DIRTY",
            (".", ":(exclude)modules/ModSecurity-test-Framework"),
            scope="parent-outside-submodule",
            index_scope="parent-index",
        )

    def test_round_trip_satisfies_the_unchanged_strict_parent_git_guard(self) -> None:
        before = self.contents()
        self.require_clean_parent()
        TOOL.project_common_documents(self.root, self.sha)
        with self.assertRaises(STATE["ValidationError"]):
            self.require_clean_parent()
        TOOL.project_common_documents(self.root, self.sha, restore=True)
        self.require_clean_parent()
        self.assertEqual(self.contents(), before)
        self.assertEqual(self.git("rev-parse", "HEAD").strip(), self.sha)
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "")

    def test_restore_rejects_unrelated_edit_before_changing_either_pair(self) -> None:
        TOOL.project_common_documents(self.root, self.sha)
        path = self.root / TOOL.COMMON_PATHS[-1]
        path.write_bytes(path.read_bytes() + b"unreviewed prose\n")
        before = self.contents()
        with self.assertRaisesRegex(ValueError, "differs from"):
            TOOL.project_common_documents(self.root, self.sha, restore=True)
        self.assertEqual(self.contents(), before)

    def test_native_round_trip_is_a_content_and_timestamp_noop(self) -> None:
        for relative in TOOL.COMMON_PATHS:
            (self.root / relative).write_bytes(common_document(relative, legacy=False))
        self.git("add", "--", *TOOL.COMMON_PATHS)
        self.git(
            "-c",
            "user.name=Projection test",
            "-c",
            "user.email=projection@example.invalid",
            "commit",
            "-qm",
            "native",
        )
        sha = self.git("rev-parse", "HEAD").strip()
        before = {
            name: (self.root / name).stat().st_mtime_ns for name in TOOL.COMMON_PATHS
        }
        TOOL.project_common_documents(self.root, sha)
        TOOL.project_common_documents(self.root, sha, restore=True)
        self.require_clean_parent()
        self.assertEqual(
            {name: (self.root / name).stat().st_mtime_ns for name in TOOL.COMMON_PATHS},
            before,
        )

    def test_generated_common_prose_rejects_partial_or_extra_replacements(self) -> None:
        for relative in TOOL.COMMON_REPLACEMENTS:
            valid = common_document(relative)
            old, new, _ = TOOL.COMMON_REPLACEMENTS[relative]
            mutations = (
                valid.replace(old.encode(), new.encode(), 1) + old.encode(),
                valid + old.encode(),
                b"unrecognized document",
            )
            for data in mutations:
                with (
                    self.subTest(path=relative, data=data),
                    self.assertRaises(ValueError),
                ):
                    TOOL.project_common_document(relative, data)

    def test_generated_common_prose_preserves_other_bytes_and_is_idempotent(
        self,
    ) -> None:
        for relative in TOOL.COMMON_REPLACEMENTS:
            original = common_document(relative)
            projected = TOOL.project_common_document(relative, original)
            self.assertEqual(projected, common_document(relative, legacy=False))
            self.assertEqual(
                TOOL.project_common_document(relative, projected), projected
            )

    def test_unknown_common_path_and_size_are_rejected(self) -> None:
        for relative, data in (
            ("ci/unregistered.py", b"pass"),
            (TOOL.COMMON_PATHS[-1], b"x" * (TOOL.DESIGN_LIMIT + 1)),
        ):
            with self.subTest(path=relative), self.assertRaises(ValueError):
                TOOL.project_common_document(relative, data)


class PublisherRawDiffTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        workflow = TOOL_PATH.parents[2] / ".github/workflows/update-submodules.yml"
        lines = workflow.read_text(encoding="utf-8").splitlines()
        starts = [
            i
            for i, line in enumerate(lines)
            if line.strip() == "require_expected_update_raw() {"
        ]
        if len(starts) != 1:
            raise AssertionError("expected exactly one actual publisher raw-diff guard")
        start = starts[0]
        indent = lines[start][: -len(lines[start].lstrip())]
        end = next(i for i in range(start + 1, len(lines)) if lines[i] == indent + "}")
        function = "\n".join(line[len(indent) :] for line in lines[start : end + 1])
        cls.directory = tempfile.TemporaryDirectory(
            prefix="publisher-raw-guard-", dir=os.environ["RUNNER_TEMP"]
        )
        cls.addClassCleanup(cls.directory.cleanup)
        cls.script = Path(cls.directory.name).resolve() / "guard.sh"
        cls.script.write_text(
            function + '\nrequire_expected_update_raw "$TEST_RAW"\n', encoding="utf-8"
        )

    @staticmethod
    def record(
        path: str,
        *,
        old_mode: str = "100644",
        new_mode: str = "100644",
        status: str = "M",
    ) -> str:
        return f":{old_mode} {new_mode} {'a' * 40} {'b' * 40} {status}\t{path}"

    def gitlink(self) -> str:
        return self.record(
            "modules/ModSecurity-test-Framework", old_mode="160000", new_mode="160000"
        )

    def run_guard(self, records: list[str]) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["bash", "-e", "-u", "-o", "pipefail", str(self.script)],
            env={
                **os.environ,
                "SUBMODULE_PATH": "modules/ModSecurity-test-Framework",
                "TEST_RAW": "\n".join(records),
                "BASH_ENV": "/dev/null",
            },
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )

    def test_complete_common_document_transition_is_admitted(self) -> None:
        paths = (
            *TOOL.COMMON_PATHS,
            *TOOL.PATHS,
            ".github/workflows/test-nginx.yml",
            "ci/tooling/project-versions.lock.json",
        )
        result = self.run_guard([self.gitlink(), *(self.record(p) for p in paths)])
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_each_registered_document_and_gitlink_only_transition_is_admitted(
        self,
    ) -> None:
        self.assertEqual(self.run_guard([self.gitlink()]).returncode, 0)
        for path in (*TOOL.COMMON_PATHS, *TOOL.PATHS):
            with self.subTest(path=path):
                result = self.run_guard([self.gitlink(), self.record(path)])
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_registered_documents_reject_executable_symlink_and_mode_changes(
        self,
    ) -> None:
        for path in (*TOOL.COMMON_PATHS, *TOOL.PATHS):
            for old, new in (
                ("100755", "100755"),
                ("120000", "120000"),
                ("100644", "100755"),
                ("100755", "100644"),
            ):
                with self.subTest(path=path, old=old, new=new):
                    result = self.run_guard(
                        [self.gitlink(), self.record(path, old_mode=old, new_mode=new)]
                    )
                    self.assertNotEqual(result.returncode, 0)

    def test_registered_documents_reject_add_delete_type_and_rename_status(
        self,
    ) -> None:
        for path in (*TOOL.COMMON_PATHS, *TOOL.PATHS):
            for status in ("A", "D", "T", "R100"):
                with self.subTest(path=path, status=status):
                    result = self.run_guard(
                        [self.gitlink(), self.record(path, status=status)]
                    )
                    self.assertNotEqual(result.returncode, 0)

    def test_unknown_paths_and_the_updater_itself_are_rejected(self) -> None:
        for path in (
            "common/docs/other.md",
            "examples/common/other.md",
            "common/docs/design.md.extra",
            "ci/tools/unregistered.py",
            ".github/workflows/update-submodules.yml",
        ):
            with self.subTest(path=path):
                result = self.run_guard([self.gitlink(), self.record(path)])
                self.assertNotEqual(result.returncode, 0)

    def test_missing_duplicate_and_foreign_gitlinks_are_rejected(self) -> None:
        document = self.record(TOOL.COMMON_PATHS[0])
        foreign = self.record(
            "modules/unregistered", old_mode="160000", new_mode="160000"
        )
        for records in (
            [document],
            [self.gitlink(), self.gitlink(), document],
            [self.gitlink(), foreign, document],
        ):
            with self.subTest(records=records):
                self.assertNotEqual(self.run_guard(records).returncode, 0)

    def test_actual_staged_and_committed_git_raw_records_are_admitted(self) -> None:
        with tempfile.TemporaryDirectory(
            prefix="publisher-raw-git-", dir=os.environ["RUNNER_TEMP"]
        ) as temporary:
            root = Path(temporary).resolve()

            def git(*args: str) -> str:
                return subprocess.check_output(
                    ["git", *args], cwd=root, stderr=subprocess.DEVNULL, text=True
                ).strip()

            def commit(message: str) -> str:
                git(
                    "-c",
                    "user.name=Publisher test",
                    "-c",
                    "user.email=publisher@example.invalid",
                    "commit",
                    "-qm",
                    message,
                )
                return git("rev-parse", "HEAD")

            paths = (
                *TOOL.COMMON_PATHS,
                *TOOL.PATHS,
                ".github/workflows/test-nginx.yml",
                "ci/tooling/project-versions.lock.json",
            )
            git("init", "-q")
            for relative in paths:
                path = root / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("before\n", encoding="utf-8")
            git("add", "--", *paths)
            git(
                "update-index",
                "--add",
                "--cacheinfo",
                "160000," + "a" * 40 + ",modules/ModSecurity-test-Framework",
            )
            base = commit("baseline")
            for relative in paths:
                (root / relative).write_text("after\n", encoding="utf-8")
            git("add", "--", *paths)
            git(
                "update-index",
                "--cacheinfo",
                "160000," + "b" * 40 + ",modules/ModSecurity-test-Framework",
            )
            staged = git(
                "diff", "--cached", "--raw", "--no-abbrev", "--no-renames", base
            )
            result = self.run_guard(staged.splitlines())
            self.assertEqual(result.returncode, 0, result.stderr)
            current = commit("verified transition")
            historical = git(
                "diff-tree",
                "--no-commit-id",
                "--raw",
                "--no-abbrev",
                "--no-renames",
                "-r",
                base,
                current,
            )
            result = self.run_guard(historical.splitlines())
            self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
