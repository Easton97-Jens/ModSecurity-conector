#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Check or apply SPDX license headers on Parent-owned source files.

Every tracked Rust, C, C++, Go, Python and shell source outside .codex/, modules/, reports/,
examples/, docs/ and licenses/ starts with an Apache-2.0 SPDX line (after a
shebang, if any). Files that the Apache and NGINX source maps record as derived
from an upstream connector also carry a modification notice that points to the
retained upstream license material. Existing upstream notices stay untouched.
Files whose exact bytes the Framework authenticates by SHA-256
(DIGEST_PINNED) stay unchanged.

--check (default) lists files whose header differs and exits 1; --apply
inserts missing headers. Neither mode rewrites any other line.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPDX = "SPDX-License-Identifier: Apache-2.0"
EXTENSIONS = {".c": "c", ".h": "c", ".cc": "c", ".cpp": "c", ".hpp": "c",
              ".go": "go", ".rs": "rust", ".py": "hash", ".sh": "hash"}
EXCLUDED_PREFIXES = (".codex/", "modules/", "reports/", "examples/", "docs/", "licenses/")
UPSTREAMS = {
    "apache": ("ModSecurity-apache", "https://github.com/owasp-modsecurity/ModSecurity-apache"),
    "nginx": ("ModSecurity-nginx", "https://github.com/owasp-modsecurity/ModSecurity-nginx"),
}
REPO_OWNED_REASONS = ("Repo-owned", "Parent-owned")
# The Framework authenticates the exact bytes of these files by SHA-256 before
# it runs them: the with-CRS runtime action checks the trusted bridge, and the
# Sonar native build (build-target.py) checks the lighttpd stock sidecar
# producer. A header would change the digest, so these files stay unchanged;
# the top-level LICENSE covers them.
DIGEST_PINNED = frozenset({
    "ci/run-trusted-framework.py",
    "connectors/lighttpd/build/build_stock_sidecar.sh",
})


def derived_files(root: Path) -> dict[str, str]:
    """Map repository paths to the connector whose upstream they derive from."""
    derived: dict[str, str] = {}
    for connector in UPSTREAMS:
        source_map = json.loads((root / f"connectors/{connector}/SOURCE_MAP.json").read_text(encoding="utf-8"))
        for relative, entry in source_map["files"].items():
            base_path = str(entry.get("base_path", ""))
            reason = str(entry.get("reason", ""))
            if base_path and not base_path.startswith("connectors/") and not reason.startswith(REPO_OWNED_REASONS):
                derived[f"connectors/{connector}/{relative}"] = connector
    return derived


def notice_lines(connector: str) -> list[str]:
    name, url = UPSTREAMS[connector]
    return [
        f"Derived from {name}",
        f"({url}) and modified for",
        "ModSecurity-conector. Upstream notices below are retained; see",
        f"licenses/{connector}/ORIGIN.md and connectors/{connector}/SOURCE_MAP.json.",
    ]


def expected_header(style: str, connector: str | None) -> str:
    if connector is None:
        if style == "c":
            return f"/* {SPDX} */\n"
        if style == "go":
            return f"// {SPDX}\n\n"
        if style == "rust":
            return f"// {SPDX}\n"
        return f"# {SPDX}\n"
    lines = [SPDX, ""] + notice_lines(connector)
    if style == "c":
        return "/*\n" + "".join(f" * {line}".rstrip() + "\n" for line in lines) + " */\n"
    prefix = "//" if style == "go" else "#"
    block = "".join(f"{prefix} {line}".rstrip() + "\n" for line in lines)
    return block + ("\n" if style == "go" else "")


def tracked_sources(root: Path) -> list[str]:
    output = subprocess.run(["git", "-C", str(root), "ls-files", "-z"],
                            check=True, capture_output=True).stdout.decode()
    return sorted(path for path in output.split("\0")
                  if path and Path(path).suffix in EXTENSIONS
                  and not path.startswith(EXCLUDED_PREFIXES)
                  and path not in DIGEST_PINNED)


def split_shebang(text: str) -> tuple[str, str]:
    if text.startswith("#!"):
        newline = text.find("\n")
        if newline >= 0:
            return text[:newline + 1], text[newline + 1:]
        return text + "\n", ""
    return "", text


def process(root: Path, apply: bool) -> list[str]:
    derived = derived_files(root)
    problems: list[str] = []
    for relative in tracked_sources(root):
        path = root / relative
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError as error:
            raise ValueError(f"{relative}: not valid UTF-8 ({error.reason})") from error
        shebang, body = split_shebang(text)
        header = expected_header(EXTENSIONS[path.suffix], derived.get(relative))
        if body.startswith(header):
            continue
        if SPDX in "\n".join(body.splitlines()[:12]):
            problems.append(f"{relative}: SPDX header present but not in the expected form")
            continue
        if apply:
            path.write_text(shebang + header + body, encoding="utf-8")
        else:
            problems.append(f"{relative}: missing SPDX header")
    return problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="report missing headers (default)")
    mode.add_argument("--apply", action="store_true", help="insert missing headers")
    parser.add_argument("--repo-root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    try:
        problems = process(args.repo_root.resolve(), args.apply)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"spdx headers: FAIL: {error}", file=sys.stderr)
        return 2
    for problem in problems:
        print(f"spdx headers: {problem}", file=sys.stderr)
    if problems:
        return 1
    print("spdx headers: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
