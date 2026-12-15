#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Focused regression for the Parent's frozen Sonar update boundary."""

from copy import deepcopy
import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "workflow_tool_updater", ROOT / "ci/tools/update-workflow-tools.py"
)
UPDATER = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = UPDATER
SPEC.loader.exec_module(UPDATER)


class FrozenSonarResolverTest(unittest.TestCase):
    def setUp(self):
        _, self.lock, self.digest = UPDATER.load_lock(ROOT)
        self.name = UPDATER.PRIVATE_SONAR_UPSTREAM_NAME

    def test_frozen_action_is_not_resolved_as_latest(self):
        with patch.object(UPDATER, "selected_action_release") as release:
            self.assertIsNone(UPDATER.action_candidate(self.name, self.lock["actions"][self.name]))
            release.assert_not_called()

    def test_changed_frozen_baseline_is_rejected(self):
        record = deepcopy(self.lock["actions"][self.name])
        record["immutable_commit"] = "a" * 40
        with self.assertRaisesRegex(UPDATER.UpdateError, "separate reviewed contract change"):
            UPDATER.action_candidate(self.name, record)

    def test_explicit_mixed_candidate_is_rejected_before_publication(self):
        record = self.lock["actions"][self.name]
        sonar_identity = UPDATER.release_identity(record, self.name)
        checkout_name = "actions/checkout"
        checkout_identity = UPDATER.release_identity(self.lock["actions"][checkout_name], checkout_name)
        checkout = UPDATER.immutable_release_candidate(checkout_identity, "v99.0.0", "b" * 40)
        candidate = UPDATER.candidate_payload(
            self.digest,
            actions={
                self.name: UPDATER.immutable_release_candidate(sonar_identity, "v99.0.0", "c" * 40),
                checkout_name: checkout,
            },
            tools={},
        )
        with self.assertRaisesRegex(UPDATER.UpdateError, "separate reviewed contract change"):
            UPDATER.validate_candidate_shape(candidate, self.lock, self.digest)
        del candidate["actions"][self.name]
        self.assertIn(checkout_name, UPDATER.validate_candidate_shape(
            candidate, self.lock, self.digest
        )["actions"])

    def test_ordinary_action_still_resolves(self):
        name = "actions/checkout"
        with (
            patch.object(UPDATER, "selected_action_release", return_value={
                "tag_name": "v99.0.0", "draft": False, "prerelease": False,
            }),
            patch.object(UPDATER, "release_tag_commit", return_value="b" * 40),
        ):
            candidate = UPDATER.action_candidate(name, self.lock["actions"][name])
        self.assertEqual(candidate["version"], "v99.0.0")


if __name__ == "__main__":
    unittest.main()
