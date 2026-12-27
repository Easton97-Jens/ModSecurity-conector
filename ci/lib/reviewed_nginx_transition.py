# SPDX-License-Identifier: Apache-2.0
"""One separately reviewed NGINX handoff for updater run 49427043548.

The transition is tied to both immutable Framework commits and literal release
identities. It cannot consume release pins from candidate shell data and does
not authorize any change to the protected NGINX broker.
"""
from __future__ import annotations

import re

OLD_FRAMEWORK_SHA = "747f3856a10047e7c4e3997fbc2997ab93940b07"
NEW_FRAMEWORK_SHA = "f6db24d6ff9a0dfcc0206f6f6682a733b0fb48d6"
FULL_SMOKE_PATH = ".github/workflows/test-full-smoke-sequential.yml"


def _identity(version: str, archive_sha256: str) -> dict[str, str]:
    return {
        "source_mode": "github-release",
        "source_repository": "https://github.com/nginx/nginx",
        "release_tag": f"release-{version}",
        "source_ref": f"release-{version}",
        "release_asset_name": f"nginx-{version}.tar.gz",
        "archive_sha256": archive_sha256,
        "version_readback": f"nginx/{version}",
    }


OLD_NGINX = _identity("1.31.8", "0652b760b3b772d2ec17b47c2fc15d9a95e6fe35cd5b877eadc1a62d9bc75af1")
NEW_NGINX = _identity("1.31.11", "70a9423c0adb82c6092ce2aed7b724c0fb5a50ca15749b1be36f5d76eb19915e")

_FIELDS = {
    "NGINX_SOURCE_MODE": "source_mode",
    "NGINX_SOURCE_REPO_URL": "source_repository",
    "NGINX_RELEASE_TAG": "release_tag",
    "NGINX_SOURCE_GIT_REF": "source_ref",
    "NGINX_RELEASE_ASSET_NAME": "release_asset_name",
    "NGINX_SHA256": "archive_sha256",
}


def is_reviewed_transition(old_sha: str, new_sha: str) -> bool:
    return (old_sha, new_sha) == (OLD_FRAMEWORK_SHA, NEW_FRAMEWORK_SHA)


def project_full_smoke(relative: str, text: str, old_sha: str, new_sha: str) -> str:
    """Render only the approved literal tuple in the one Parent-owned caller.

    This is not a generic NGINX synchronizer. Unrelated paths and commit pairs
    are unchanged. Require all old values and the unchanged provenance flag
    exactly once before returning any changed text.
    """
    if relative != FULL_SMOKE_PATH or not is_reviewed_transition(old_sha, new_sha):
        return text
    expected = {key: OLD_NGINX[value] for key, value in _FIELDS.items()}
    expected["NGINX_REQUIRE_PINNED_PROVENANCE"] = '"1"'
    replacements = {key: NEW_NGINX[value] for key, value in _FIELDS.items()}
    replacements["NGINX_REQUIRE_PINNED_PROVENANCE"] = '"1"'
    for name, old_value in expected.items():
        pattern = re.compile(
            rf"(?m)^(?P<prefix>[ \t]+{re.escape(name)}:[ \t]*)(?P<value>[^\r\n#]+?)(?P<suffix>[ \t]*(?:#[^\r\n]*)?)$"
        )
        matches = list(pattern.finditer(text))
        if len(matches) != 1 or matches[0]["value"] != old_value:
            raise ValueError(f"reviewed NGINX transition requires the exact old full-smoke field: {name}")
        text = pattern.sub(lambda match: match["prefix"] + replacements[name] + match["suffix"], text)
    return text
