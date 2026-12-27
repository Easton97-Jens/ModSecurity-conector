#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Focused offline regression for the reviewed NGINX handoff."""
from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[2]
TRANSITION = runpy.run_path(str(ROOT / "ci/lib/reviewed_nginx_transition.py"))
SYNC = runpy.run_path(str(ROOT / "ci/tools/sync-framework-component-versions.py"))
OLD = TRANSITION["OLD_FRAMEWORK_SHA"]
NEW = TRANSITION["NEW_FRAMEWORK_SHA"]
PATH = TRANSITION["FULL_SMOKE_PATH"]
PROJECT = TRANSITION["project_full_smoke"]
OLD_NGINX = TRANSITION["OLD_NGINX"]
NEW_NGINX = TRANSITION["NEW_NGINX"]
FIELDS = TRANSITION["_FIELDS"]
SPEC = next(spec for spec in SYNC["FRAMEWORK_SHA_PROJECTION_TARGETS"] if spec.relative_path == PATH)


def caller(sha, values):
    return (
        "jobs:\n  smoke:\n    env:\n"
        + "".join(f"      {name}: {values[key]}\n" for name, key in FIELDS.items())
        + '      NGINX_REQUIRE_PINNED_PROVENANCE: "1"\n'
        + "    steps:\n"
        + "".join(
            f"      - uses: Easton97-Jens/ModSecurity-test-Framework/.github/actions/{name}@{sha}\n"
            f"        with:\n          framework-revision: {sha}\n"
            for name in ("test-full-smoke-sequential/cleanup-artifacts",
                         "test-full-smoke-sequential/manual-heavy-runtime-validation")
        )
    )


class ReviewedNGINXTransitionTests(unittest.TestCase):
    def test_exact_transition_renders_all_and_only_approved_fields(self):
        original = caller(OLD, OLD_NGINX)
        rendered = SYNC["_render_framework_workflow"](SPEC, original, OLD, NEW)
        self.assertEqual(rendered, caller(NEW, NEW_NGINX))
        self.assertEqual(SYNC["_render_framework_workflow"](SPEC, rendered, NEW, NEW), rendered)

    def test_no_other_revision_or_workflow_transitions_nginx(self):
        original = caller(OLD, OLD_NGINX)
        for before, after in ((OLD, OLD), (OLD, "a" * 40), ("b" * 40, NEW)):
            with self.subTest(before=before, after=after):
                self.assertEqual(PROJECT(PATH, original, before, after), original)
        self.assertEqual(PROJECT(".github/workflows/nginx-root-broker.yml", original, OLD, NEW), original)

    def test_drift_or_ambiguity_fails_closed(self):
        original = caller(OLD, OLD_NGINX)
        for name, key in FIELDS.items():
            field = f"      {name}: {OLD_NGINX[key]}\n"
            cases = (
                original.replace(field, ""),
                original.replace(field, field + field),
                original.replace(field, f"      {name}: invalid\n"),
            )
            for changed in cases:
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, "exact old full-smoke field"):
                    PROJECT(PATH, changed, OLD, NEW)
        with self.assertRaisesRegex(ValueError, "NGINX_REQUIRE_PINNED_PROVENANCE"):
            PROJECT(PATH, original.replace('PROVENANCE: "1"', 'PROVENANCE: "0"'), OLD, NEW)


if __name__ == "__main__":
    unittest.main()
