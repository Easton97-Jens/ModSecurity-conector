# Change Record: CR-20261202-b3-spdx-headers

**Language:** English | [Deutsch](CR-20261202-b3-spdx-headers.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-b3-spdx-headers |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

Review item B3: #467 added the root Apache-2.0 `LICENSE`, but no source file
named its license, and upstream-derived connector files carried no notice
that they were modified. Apache-2.0 section 4(b) asks for prominent notices in
modified files. Per the user's decision, the scope is SPDX identifiers plus an
upstream notice, without a copyright holder line.

## Acceptance criteria

- All 313 tracked C, C++, Go, Python and shell sources outside `.codex/`, `modules/`,
  `reports/`, `examples/`, `docs/` and `licenses/` start with
  `SPDX-License-Identifier: Apache-2.0`, placed after the shebang if there is
  one. Go files add a blank line, so the header stays before any
  `//go:build` line and does not become a package comment.
- The 15 sources that the Apache and NGINX source maps record as derived
  from upstream also say "Derived from … and modified for
  ModSecurity-conector" and point to `licenses/<connector>/ORIGIN.md` and the
  source map. Derived means a `base_path` outside `connectors/` and a reason
  that does not start with "Repo-owned" or "Parent-owned". Existing upstream
  copyright notices stay unchanged below the header.
- `ci/tools/spdx-headers.py --check` runs in `lint.yml` and fails when a
  source lacks its header. `--apply` inserts headers without touching any
  other line.

## Implementation decision and rationale

- No copyright holder is named; the root `LICENSE` and the upstream notices
  remain the authority.
- The check uses only `git ls-files`, so untracked build output is never
  scanned.
- Framework #219 lets `check-common-sdk-contract.py` ignore whole-line SPDX
  identifiers. Without it, "Apache-2.0" in Common files is read as an Apache
  integration reference. This change needs that Framework revision pinned.

## Changed files

- `ci/tools/spdx-headers.py` (new)
- `.github/workflows/lint.yml`
- 313 source files under `ci/`, `common/`, `connectors/` and `scripts/`
  (header lines only: 444 insertions, 0 deletions)
- `reports/audits/change-records/CR-20261202-b3-spdx-headers.md`
- `reports/audits/change-records/CR-20261202-b3-spdx-headers.de.md`

## Commands executed

Run ID `b3-spdx-20261202`; Framework candidate #219 (`b2d5e54a`).

| Command | Result |
| --- | --- |
| `python3 -I ci/tools/spdx-headers.py --check` before and after `--apply` | 317 missing headers (313 after excluding the `.codex/` control plane), then `ok` |
| `git diff --numstat` | only added lines |
| Python AST parse of all `.py`; `sh -n` or `bash -n` of all `.sh` | 0 failures |
| `go vet ./...` and `gofmt -l` in the four Go modules | exit 0, no formatting changes |
| gcc `-std=c17 -Wall -Wextra -Werror -fsyntax-only` for `common/runtime/*.c` and `common/src/*.c` | passed |
| `rtk make check-remaining-connectors-c-standards`, `check-common-security-contract`, `check-repository-architecture`, `check-ci-security-contract`, `check-bilingual-docs`, `check-doc-links` | passed |
| `rtk make check-common-sdk-contract` with the pinned Framework | failed: `'apache' lacks non-integration context` (fixed by Framework #219) |
| Same check with Framework #219 | passed; two mutations with real server references still fail |
| `make quick-check` with Framework #219 (`TEST_ROOT`/`FRAMEWORK_ROOT` set to it) | passed (exit 0); a first run failed only because `lint.yml` changed during the run (inventory digest recheck) |

## Security impact

None on product behavior. Header comments only.

## Runtime evidence

None needed; no executable line changed.

## Known limitations

- Build files without a code extension (`Makefile*`, `configure.ac`, `*.m4`,
  `config`) carry no SPDX line.
- Open pull requests that add new sources need the header to pass the new
  lint step. The task-owned PRs #478 and #482 already add it.

## Remaining risks

Merge conflicts with other open branches that edit the first lines of the
same files.

## Checks not run and rationale

- Host builds of Apache, NGINX and HAProxy: their C checks are blocked
  locally without host sources. CI runs them.

## Final diff and review status

The scoped Parent diff was reviewed before the commit (header-only additions
plus the tool, the lint step and this record). Pull request CI, review and the
SonarQube Cloud Quality Gate are read back on the pull request.
