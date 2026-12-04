#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Keep the readiness evidence stamp bound to the checked-out product sources.

Each current readiness report carries one machine-readable stamp:

    <!-- readiness-evidence revision=<sha> common-tree=<sha> connectors-tree=<sha> status=<current|stale> -->
    <!-- readiness-evidence status=none -->

`status=current` is accepted only while the recorded `common/` and
`connectors/` tree IDs equal the tree IDs of the checked-out `HEAD`. Any product
change therefore forces the stamp to `status=stale` or to a new evidence run.
Tree IDs of `HEAD` are available in shallow CI checkouts, so no history is read.

`status=none` records that no selected-core run is on record. The core
completion reports must then be absent and no readiness table cell may read
`PASS`. A stamp with a revision requires both core completion reports.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
READINESS_REPORTS = (
    "reports/current/readiness.md",
    "reports/current/readiness.de.md",
)
CORE_REPORTS = (
    "reports/current/core-completion.md",
    "reports/current/core-completion.de.md",
)
STAMP = re.compile(
    r"<!-- readiness-evidence (?:revision=(?P<revision>[0-9a-f]{40})"
    r" common-tree=(?P<common>[0-9a-f]{40})"
    r" connectors-tree=(?P<connectors>[0-9a-f]{40})"
    r" status=(?P<status>current|stale)|status=(?P<none>none)) -->"
)
PASS_CELL = re.compile(r"\|\s*PASS\s*\|")
GERMAN_SUFFIX = ".de.md"
STALE_WORD_GERMAN = "**veraltet**"
STALE_WORD_ENGLISH = "**stale**"


def head_tree(root: Path, directory: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--verify", f"HEAD:{directory}"],
        check=True, capture_output=True, text=True,
    )
    value = result.stdout.strip()
    if not re.fullmatch(r"[0-9a-f]{40}", value):
        raise ValueError(f"unexpected tree ID for {directory}: {value!r}")
    return value


def stamps(root: Path) -> dict[str, re.Match[str]]:
    found: dict[str, re.Match[str]] = {}
    present_core = [relative for relative in CORE_REPORTS if (root / relative).exists()]
    for relative in READINESS_REPORTS + tuple(present_core):
        try:
            text = (root / relative).read_text(encoding="utf-8")
        except UnicodeDecodeError as error:
            raise ValueError(f"{relative}: not valid UTF-8 ({error.reason})") from error
        matches = list(STAMP.finditer(text))
        if len(matches) != 1:
            raise ValueError(f"{relative}: expected exactly one readiness-evidence stamp, found {len(matches)}")
        match = matches[0]
        if match["status"] == "stale":
            word = STALE_WORD_GERMAN if relative.endswith(GERMAN_SUFFIX) else STALE_WORD_ENGLISH
            if word not in text:
                raise ValueError(f"{relative}: stale stamp without the visible {word} status")
        found[relative] = match
    return found


def check(root: Path) -> list[str]:
    found = stamps(root)
    values = {match.group(0) for match in found.values()}
    if len(values) != 1:
        return ["readiness reports carry different readiness-evidence stamps"]
    stamp = next(iter(found.values()))
    present_core = [relative for relative in CORE_REPORTS if relative in found]
    if stamp["none"]:
        errors = [f"{relative}: status=none forbids a core completion report" for relative in present_core]
        for relative in READINESS_REPORTS:
            if PASS_CELL.search((root / relative).read_text(encoding="utf-8")):
                errors.append(f"{relative}: status=none forbids a PASS table cell")
        return errors
    missing = [relative for relative in CORE_REPORTS if relative not in found]
    if missing:
        return [f"{relative}: a stamp with an evidence revision requires the core completion report"
                for relative in missing]
    if stamp["status"] == "stale":
        return []
    errors = []
    for directory, recorded in (("common", stamp["common"]), ("connectors", stamp["connectors"])):
        if head_tree(root, directory) != recorded:
            errors.append(
                f"status=current but {directory}/ changed after evidence revision {stamp['revision']}; "
                "rerun the selected core and record the new revision, or set status=stale"
            )
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--repo-root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    try:
        errors = check(args.repo_root.resolve())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"readiness evidence: FAIL: {error}", file=sys.stderr)
        return 2
    if errors:
        for error in errors:
            print(f"readiness evidence: FAIL: {error}", file=sys.stderr)
        return 1
    print("readiness evidence: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
