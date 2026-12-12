# SPDX-License-Identifier: Apache-2.0
"""Focused build boundary regressions; no Git or host processes are launched."""
from __future__ import annotations

import copy
import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    "traefik_build_provenance", Path(__file__).parents[1] / "build/build-provenance.py")
assert SPEC is not None
assert SPEC.loader is not None
PROVENANCE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PROVENANCE)


class BuildProvenanceTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="build-provenance-", dir=os.environ["TMPDIR"])
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)
        self.root, self.output = self.base / "source", self.base / "output"
        self.root.mkdir(mode=0o700)
        self.output.mkdir(mode=0o700)
        driver = self.root / "connectors/traefik/build/build-engine-service.sh"
        driver.parent.mkdir(parents=True, mode=0o700)
        driver.write_bytes(b"bounded-build-driver")
        self.driver = driver
        self.helper = driver.parent / "build-provenance.py"
        self.helper.write_bytes(b"bounded-build-helper")
        self.source = self.root / "common/src/input.c"
        self.source.parent.mkdir(parents=True, mode=0o700)
        self.header = self.root / "common/include/input.h"
        self.header.parent.mkdir(parents=True, mode=0o700)
        for relative in ("common/runtime/runtime.c", "connectors/profile_registry.c",
                         "connectors/traefik/src/traefik_engine_service.c"):
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
            path.write_bytes(b"bounded-build-source")
        self.library = self.base / "libmodsecurity.so"
        self.tool = self.base / "compiler"
        for path in (self.source, self.header, self.library, self.tool):
            path.write_bytes(b"bounded-build-input")
        (self.output / "objects").mkdir(mode=0o700)
        self.object = self.output / "objects/common_src_input_c.o"
        self.binary = self.output / "engine"
        self.receipt = self.output / "engine.build-provenance.json"
        self.checkout = {"revision": "a" * 40, "worktree_dirty": False}
        self.source_root_mock = mock.patch.object(PROVENANCE, "source_checkout_root", return_value=self.root)
        self.source_root_mock.start()
        self.addCleanup(self.source_root_mock.stop)
        self.checkout_mock = mock.patch.object(PROVENANCE, "checkout", return_value=self.checkout)
        self.checkout_mock.start()
        self.addCleanup(self.checkout_mock.stop)
        self.environment = mock.patch.dict(os.environ, {
            "CC": str(self.tool), "CXX": str(self.tool),
            "MODSECURITY_INCLUDE_DIR": str(self.header.parent),
            "MODSECURITY_LIB_DIR": str(self.library.parent),
            "TRAEFIK_ENGINE_SERVICE_BUILD_DIR": str(self.output),
            "TRAEFIK_ENGINE_SERVICE_CFLAGS": "", "TRAEFIK_ENGINE_SERVICE_LDFLAGS": "",
            "NO_CRS_RUN_ID": "test-build-run"})
        self.environment.start()
        self.addCleanup(self.environment.stop)
        self.cwd_mock = mock.patch.object(PROVENANCE.Path, "cwd", return_value=self.root)
        self.cwd_mock.start()
        self.addCleanup(self.cwd_mock.stop)
        self.tool_mock = mock.patch.object(PROVENANCE.shutil, "which", return_value=str(self.tool))
        self.tool_mock.start()
        self.addCleanup(self.tool_mock.stop)
        self.dependencies_mock = mock.patch.object(PROVENANCE, "dependencies", side_effect=self.dependencies)
        self.dependencies_mock.start()
        self.addCleanup(self.dependencies_mock.stop)

    def dependencies(self, command, _parent, **_kwargs):
        source = Path(command[command.index("-c") + 1])
        return [PROVENANCE.binding(source), PROVENANCE.binding(self.header)]

    def verify(self, value):
        PROVENANCE.verify(value, self.root, self.binary, require_clean=True,
                          target="traefik-native-engine", run_id="test-build-run")

    def finish(self):
        PROVENANCE.finish(self.receipt, self.root, self.binary, "traefik-native-engine")

    def begin(self):
        PROVENANCE.begin(self.receipt, self.root, self.binary, self.library, "traefik-native-engine")

    def build(self):
        self.begin()
        def process(command, **_kwargs):
            Path(command[command.index("-o") + 1]).write_bytes(b"compiled-" + str(command).encode())
            return subprocess.CompletedProcess(command, 0)
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)
        with mock.patch.object(PROVENANCE.subprocess, "run", side_effect=process):
            for command in commands:
                self.assertEqual(PROVENANCE.execute(self.receipt, command["role"], command["argv"]), 0)
        self.finish()
        return PROVENANCE.read_json(self.receipt)

    def test_command_rejects_foreign_argv_before_any_compiler_invocation(self):
        self.begin()
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)
        for replacement in (str(self.header), "/bin/sh", "-wrapper"):
            with self.subTest(replacement=replacement):
                command = list(commands[0]["argv"])
                command[0] = replacement
                with (mock.patch.object(PROVENANCE.subprocess, "run") as process,
                      self.assertRaises(PROVENANCE.ProvenanceError)):
                    PROVENANCE.execute(self.receipt, "compile", command)
                process.assert_not_called()

    def test_pending_receipt_cannot_rebind_the_executing_producer_checkout(self):
        self.begin()
        state = PROVENANCE.read_json(PROVENANCE.pending(self.receipt))
        state["connector_root"] = str(self.base)
        PROVENANCE.write_json(PROVENANCE.pending(self.receipt), state)
        with (mock.patch.object(PROVENANCE.subprocess, "run") as process,
              self.assertRaises(PROVENANCE.ProvenanceError)):
            PROVENANCE.execute(self.receipt, "compile", ["cc", "-c", "foreign.c", "-o", "foreign.o"])
        process.assert_not_called()

    def test_receipt_parent_traversal_is_rejected_before_creation(self):
        path = self.output / ".." / "outside.json"
        with self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.write_json(path, {"foreign": True})
        self.assertFalse((self.base / "outside.json").exists())

    def test_successful_compiler_without_new_object_rejects_stale_output(self):
        self.begin()
        self.object.write_bytes(b"object-from-earlier-build")
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)
        with (mock.patch.object(PROVENANCE.subprocess, "run",
                                return_value=subprocess.CompletedProcess([], 0)),
              self.assertRaises(PROVENANCE.ProvenanceError)):
            PROVENANCE.execute(self.receipt, "compile", commands[0]["argv"])
        self.assertFalse(self.object.exists())
        state = PROVENANCE.read_json(PROVENANCE.pending(self.receipt))
        self.assertEqual(state["commands"], [])
        self.assertFalse(self.receipt.exists())

    def test_version_only_linker_cannot_reuse_binary_from_previous_build(self):
        self.build()
        self.assertTrue(self.binary.is_file())
        os.environ["TRAEFIK_ENGINE_SERVICE_LDFLAGS"] = "-Wl,--version"
        self.begin()
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)

        def compile_only(command, **_kwargs):
            if "-c" in command:
                Path(command[command.index("-o") + 1]).write_bytes(b"new-object")
            return subprocess.CompletedProcess(command, 0)

        with mock.patch.object(PROVENANCE.subprocess, "run", side_effect=compile_only):
            for command in commands[:-1]:
                self.assertEqual(PROVENANCE.execute(self.receipt, "compile", command["argv"]), 0)
            self.assertTrue(self.binary.is_file())
            with self.assertRaises(PROVENANCE.ProvenanceError):
                PROVENANCE.execute(self.receipt, "link", commands[-1]["argv"])
        self.assertFalse(self.binary.exists())
        self.assertFalse(self.receipt.exists())
        state = PROVENANCE.read_json(PROVENANCE.pending(self.receipt))
        self.assertEqual([row["role"] for row in state["commands"]], ["compile"] * 4)
        with self.assertRaises(FileNotFoundError):
            self.finish()
        self.assertFalse(self.receipt.exists())

    def test_foreign_output_links_are_rejected_before_compiler_starts(self):
        self.begin()
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)
        for kind in ("symlink", "hardlink"):
            with self.subTest(kind=kind):
                if kind == "symlink":
                    self.object.symlink_to(self.source)
                else:
                    os.link(self.source, self.object)
                with (mock.patch.object(PROVENANCE.subprocess, "run") as process,
                      self.assertRaises(PROVENANCE.ProvenanceError)):
                    PROVENANCE.execute(self.receipt, "compile", commands[0]["argv"])
                process.assert_not_called()
                self.assertEqual(self.source.read_bytes(), b"bounded-build-input")
                self.object.unlink()

    def test_receipt_component_validation_rejects_traversal_and_separators(self):
        for name in ("", ".", "..", "../outside", "parent/child", "bad\x00name", "x" * 256):
            with self.subTest(name=repr(name)), self.assertRaises(PROVENANCE.ProvenanceError):
                PROVENANCE.path_component(name)
        self.assertEqual(PROVENANCE.path_component("engine.build-provenance.json.pending"),
                         "engine.build-provenance.json.pending")

    def test_receipt_paths_reject_relative_and_double_root_anchors(self):
        for path in (Path("relative/receipt.json"), Path("//foreign/receipt.json"),
                     self.output / ".." / "outside.json"):
            with self.subTest(path=path), self.assertRaises(PROVENANCE.ProvenanceError):
                PROVENANCE.receipt_location(path)

    def test_symlink_ancestor_cannot_redirect_receipt_read_write_or_remove(self):
        value = self.build()
        alias = self.base / "output-alias"
        alias.symlink_to(self.output, target_is_directory=True)
        redirected = alias / self.receipt.name
        original = self.receipt.read_bytes()
        for operation in (lambda: PROVENANCE.read_json(redirected),
                          lambda: PROVENANCE.write_json(redirected, value),
                          lambda: PROVENANCE.remove_receipt(redirected)):
            with self.subTest(operation=operation), self.assertRaises(OSError):
                operation()
            self.assertEqual(self.receipt.read_bytes(), original)

    def test_component_open_failure_closes_original_directory_descriptors(self):
        original_open = os.open
        descriptors = []

        def fail_final(name, flags, *args, **kwargs):
            if name == "output":
                raise PermissionError("injected component open failure")
            descriptor = original_open(name, flags, *args, **kwargs)
            descriptors.append(descriptor)
            return descriptor

        with (mock.patch.object(PROVENANCE.os, "open", side_effect=fail_final),
              self.assertRaises(PermissionError)):
            PROVENANCE.private_directory(self.output)
        self.assertTrue(descriptors)
        for descriptor in descriptors:
            with self.assertRaises(OSError):
                os.fstat(descriptor)

    def test_private_directory_checks_opened_descriptor_owner_and_mode(self):
        details = self.output.stat()
        for uid, mode in ((os.geteuid() + 1, details.st_mode),
                          (os.geteuid(), 0o40755)):
            with self.subTest(uid=uid, mode=mode):
                replacement = mock.Mock(st_uid=uid, st_mode=mode)
                with (mock.patch.object(PROVENANCE.os, "fstat", return_value=replacement),
                      self.assertRaises(PROVENANCE.ProvenanceError)):
                    PROVENANCE.private_directory(self.output)

    def test_completed_commands_bind_source_tool_library_and_binary(self):
        value = self.build()
        self.verify(value)
        self.assertEqual([x["role"] for x in value["commands"]], ["compile"] * 4 + ["link"])
        self.assertFalse(value["runtime_loaded_attested"])
        self.assertFalse(value["implicit_linker_inputs_attested"])
        self.assertFalse(PROVENANCE.pending(self.receipt).exists())

    def test_actual_header_source_library_tool_or_binary_tampering_is_rejected(self):
        for name in ("source", "header", "library", "tool", "binary", "driver", "helper"):
            with self.subTest(input=name):
                value = self.build()
                path = getattr(self, name)
                original = path.read_bytes()
                path.write_bytes(original + b"changed")
                with self.assertRaises(PROVENANCE.ProvenanceError):
                    self.verify(value)
                path.write_bytes(original)

    def test_rehashed_empty_or_replaced_dependency_closure_is_rejected(self):
        original = self.build()
        mutations = ([], [PROVENANCE.binding(self.header)], [PROVENANCE.binding(self.library)])
        for inputs in mutations:
            with self.subTest(inputs=inputs):
                value = copy.deepcopy(original)
                value["commands"][0]["inputs"] = inputs
                PROVENANCE.write_json(self.receipt, value)
                retained = PROVENANCE.read_json(self.receipt)
                with self.assertRaises(PROVENANCE.ProvenanceError):
                    self.verify(retained)
        value = copy.deepcopy(original)
        value["commands"][-1]["inputs"] = [value["library"]]
        with self.assertRaises(PROVENANCE.ProvenanceError):
            self.verify(value)

    def test_rehashed_rebound_producer_driver_or_tool_is_rejected(self):
        original = self.build()
        for field in ("producer", "driver"):
            with self.subTest(field=field):
                value = copy.deepcopy(original)
                value[field] = PROVENANCE.binding(self.header)
                PROVENANCE.write_json(self.receipt, value)
                retained = PROVENANCE.read_json(self.receipt)
                with self.assertRaises(PROVENANCE.ProvenanceError):
                    self.verify(retained)
        value = copy.deepcopy(original)
        value["commands"][0]["tool"] = PROVENANCE.binding(self.header)
        with self.assertRaises(PROVENANCE.ProvenanceError):
            self.verify(value)

    def test_rehashed_argv_role_object_edges_and_order_are_rejected(self):
        original = self.build()
        changes = (
            lambda value: value["commands"][0]["argv"].__setitem__(0, str(self.header)),
            lambda value: value["commands"][0].__setitem__("role", "link"),
            lambda value: value["commands"][-1]["argv"].pop(1),
            lambda value: value["commands"][0]["argv"].__setitem__(-3, str(self.header)),
            lambda value: value["commands"].__setitem__(slice(0, 2), list(reversed(value["commands"][:2]))),
            lambda value: value["commands"][0].__setitem__("output", PROVENANCE.binding(self.binary)),
        )
        for index, change in enumerate(changes):
            with self.subTest(change=index):
                value = copy.deepcopy(original)
                change(value)
                PROVENANCE.write_json(self.receipt, value)
                retained = PROVENANCE.read_json(self.receipt)
                with self.assertRaises(PROVENANCE.ProvenanceError):
                    self.verify(retained)

    def test_external_run_target_and_false_attestation_flags_are_required(self):
        original = self.build()
        for field, replacement in (("target", "traefik-mrc1-forwardauth"),
                                   ("run_id", "foreign"), ("runtime_loaded_attested", True),
                                   ("implicit_linker_inputs_attested", True)):
            with self.subTest(field=field):
                value = copy.deepcopy(original)
                value[field] = replacement
                with self.assertRaises(PROVENANCE.ProvenanceError):
                    self.verify(value)

    def test_cli_preserves_actual_compiler_arguments(self):
        command = ["cc", "-std=c17", "-c", "input.c", "-o", "input.o"]
        with mock.patch("sys.argv", ["build-provenance.py", "command", "--receipt", str(self.receipt),
                                    "--role", "compile", "--", *command]), \
             mock.patch.object(PROVENANCE, "execute", return_value=0) as execute:
            self.assertEqual(PROVENANCE.main(), 0)
        execute.assert_called_once_with(self.receipt, "compile", command)

    def test_link_cannot_omit_recorded_objects_or_select_foreign_output(self):
        self.begin()
        self.object.write_bytes(b"object")
        state = PROVENANCE.read_json(PROVENANCE.pending(self.receipt))
        state["commands"] = [{"role": "compile", "output": PROVENANCE.binding(self.object)}]
        PROVENANCE.write_json(PROVENANCE.pending(self.receipt), state)
        for command in (["cc", "-o", str(self.binary)],
                        ["cc", str(self.object), "-o", str(self.output / "foreign")]):
            with (self.subTest(command=command),
                  mock.patch.object(PROVENANCE.shutil, "which", return_value=str(self.tool)),
                  self.assertRaises(PROVENANCE.ProvenanceError)):
                PROVENANCE.execute(self.receipt, "link", command)

    def test_failed_compiler_cannot_publish_successful_receipt(self):
        self.begin()
        with mock.patch.object(PROVENANCE.shutil, "which", return_value=str(self.tool)), \
             mock.patch.object(PROVENANCE, "dependencies", return_value=[PROVENANCE.binding(self.source)]), \
             mock.patch.object(PROVENANCE.subprocess, "run", return_value=subprocess.CompletedProcess([], 3)):
            commands, _library = PROVENANCE.expected_commands(
                self.root, self.binary, "traefik-native-engine", self.root)
            self.assertEqual(PROVENANCE.execute(self.receipt, "compile", commands[0]["argv"]), 3)
        with self.assertRaises((PROVENANCE.ProvenanceError, FileNotFoundError)):
            self.finish()
        self.assertFalse(self.receipt.exists())

    def test_checkout_change_or_dirty_build_cannot_verify_clean(self):
        value = self.build()
        for checkout in ({"revision": "b" * 40, "worktree_dirty": False},
                         {"revision": "a" * 40, "worktree_dirty": True}):
            with (self.subTest(checkout=checkout),
                  mock.patch.object(PROVENANCE, "checkout", return_value=checkout),
                  self.assertRaises(PROVENANCE.ProvenanceError)):
                self.verify(value)

    def test_missing_link_and_foreign_binary_are_rejected(self):
        value = self.build()
        with self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.verify(value, self.root, self.output / "foreign", require_clean=True,
                              target="traefik-native-engine", run_id="test-build-run")
        value["commands"] = value["commands"][:-1]
        with self.assertRaises(PROVENANCE.ProvenanceError):
            self.verify(value)

    def test_symlink_hardlink_and_public_receipt_destinations_are_rejected(self):
        value = self.build()
        self.receipt.unlink()
        self.receipt.symlink_to(self.source)
        with self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.write_json(self.receipt, value)
        self.receipt.unlink()
        os.link(self.source, self.receipt)
        with self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.read_json(self.receipt)
        self.receipt.unlink()
        self.output.chmod(0o755)
        with self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.write_json(self.receipt, value)
        self.output.chmod(0o700)

    def test_new_build_invalidates_previous_success_before_execution(self):
        self.build()
        self.begin()
        self.assertFalse(self.receipt.exists())
        self.assertTrue(PROVENANCE.pending(self.receipt).is_file())

    def test_mutation_during_actual_compiler_run_cannot_be_recorded(self):
        self.begin()
        def process(command, **_kwargs):
            self.header.write_bytes(b"changed-during-compile")
            self.object.write_bytes(b"object")
            return subprocess.CompletedProcess(command, 0)
        commands, _library = PROVENANCE.expected_commands(
            self.root, self.binary, "traefik-native-engine", self.root)
        with mock.patch.object(PROVENANCE.shutil, "which", return_value=str(self.tool)), \
             mock.patch.object(PROVENANCE, "dependencies", return_value=[PROVENANCE.binding(self.header)]), \
             mock.patch.object(PROVENANCE.subprocess, "run", side_effect=process), \
             self.assertRaises(PROVENANCE.ProvenanceError):
            PROVENANCE.execute(self.receipt, "compile", commands[0]["argv"])
        self.assertFalse(self.receipt.exists())


if __name__ == "__main__":
    unittest.main()
