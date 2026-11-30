# Change Record: CR-20261130-retire-obsolete-report-artifacts

**Language:** English | [Deutsch](CR-20261130-retire-obsolete-report-artifacts.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261130-retire-obsolete-report-artifacts |
| Date (UTC) | 2026-11-30 |
| Base revision | `0c8252d118b40afe680eab7f5cc88913568b8ba7` |

## Motivation and problem statement

The repository advances faster than the committed report snapshots. The previous generated tree contained 111 June or July 2026 files and three November capability files tied to earlier source revisions.

## Acceptance criteria

Retain seven UTC days of dated audit records in the checkout, move earlier records to historical navigation, and remove the stored generated directory. Preserve original blob identities and required Framework inputs. Ordinary checkout governance must accept the archive while source validation and strict verification of new runtime reports remain active.

## Implementation decision and rationale

Use published Parent revision `0c8252d118b40afe680eab7f5cc88913568b8ba7` as the historical archive. The seven-day window is 2026-11-24 through 2026-11-30 inclusive. Required audit fixtures retain their paths and are identified as historical inputs.

The follow-up integrates Parent `master` at `009e06809f0893249f87e8ce818b18d3abd19542`, including Framework `9211c55c1f139e679537ba0dd92aafc1866f900d` from Framework PR #213. The merge preserves the newer documentation removals, historical-document moves and recent Change Records. Archived October records remain available at the immutable archive revision; links inside newly moved historical documents point there too.

Current-head CI then identified one remaining orchestration defect: the quick-check action generated a partial matrix report tree before lint, which disabled archive recognition and required the missing capability catalog. Framework [PR #216](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/216) fixes this by running both existing matrix targets in a temporary exact-revision Connector clone, preserving the original checkout for quick checks. This Parent follow-up selects its remotely published commit `e967a2f7723c7fb99d0d35c59f49d23e868dcc7c` without merging either repository's default branch. That revision also consolidates one repeated Git argument to address the Framework's single SonarQube Cloud finding without changing command behavior.

## Changed files

The checkout retires 448 files, including 310 older Change Record files, all 114 generated outputs and the two old generated indexes. The paired weekly index now includes all 15 Change Record pairs in the seven-day window, including both records added by the current `master`. The testing archive guides readers to the original revisions. Automatic report-governance triggers match `master` again.

The final CI correction updates the Framework gitlink and 61 current revision references across the central lock and 22 workflow files through the repository synchronizer. Historical broker/provenance references, third-party Action pins, component versions, Python/Go versions and the MRTS gitlink are preserved.

## Commands executed

The earlier run with Framework `b8c1f7d68818d6ec539de239950f332688deb9ca` failed with 105 missing registered outputs. With the integrated Framework, the following focused checks passed:

- `make check-active-inventory`: 100 active cases; test-archive consistency passed.
- `make report-governance`: all four runtime-path-policy cases passed; archived generated outputs were skipped.
- `make check-no-crs-doc-consistency`: archived catalog skipped; remaining document checks passed.
- `connector_capabilities.py check`: six connector manifests and 60 capabilities passed independently of generated output.
- `make check-bilingual-docs check-doc-links check-variable-documentation` and `ci/tools/new-change-record.py check`: passed.
- `check-generated-report-layout.py` without `--governance-only`: expected exit 1 with `registry output missing`, confirming that strict output validation remains active.
- `sync-framework-component-versions.py --validate`, `--sync`, `--check` and `--verify-primary`: the exact published candidate and fixed Parent projections passed; all text changes outside the Change Record are exact Framework-SHA replacements.
- `verify-framework-candidate-contract.py` before and after synchronization: passed with the retained MRTS and NGINX contracts.
- Framework isolated matrix verification against Parent `7027395f18c5367b4f30cd37d8525506db9be2c2`: both unchanged Make targets passed, all ten expected outputs were byte-stable under one private run ID, and both original checkouts were unchanged. Eleven focused Framework tests and two existing archive integrity controls passed.
- SonarQube Cloud on Parent `fedb0c63c62cca49e332d4044010d76085f62142`: all three C++17/20/23 project analyses passed their gates with zero new issues, accepted issues and security hotspots. The updated Framework selection requires fresh current-head verification again.

These local checks used the available Python 3.12.14 via explicit `PYTHON`, `PYTHON_ENV_AUTO=0` and `SECURITY_TOOLS_AUTO=0`, with external `RUNNER_TEMP` and `TMPDIR`. The PR workflows retain the pinned Python 3.15.2 contract. The central revision lock changes only its Framework SHA; package/toolchain versions and test selection remain unchanged.

## Security impact

The published archive keeps the recorded outcomes and provenance. The dedicated `verified-report-governance` workflow again runs on pull requests, pushes to `master`, and manual dispatch. Lint retains independent capability-manifest validation before the archive-aware documentation check and continues to call report governance. Strict runtime evidence validation is unchanged.

## Runtime evidence

The archived reports document their historical revisions. No new local connector or historical matrix run produced measurements.

## Known limitations

Local focused checks do not replace the complete PR CI run with the pinned toolchain. Current-head CI results belong to PR #462. The latest user request requires SonarQube Cloud to pass its Quality Gate with zero new issues, accepted issues and security hotspots for the current PR revision. The separate Native target Sonar security workflow remains outside the completion condition. All Sonar workflows remain configured.

## Remaining risks

New runtime evidence still requires materialized reports and receipts. The No-CRS documentation checker does not replace the independent capability-manifest validator; Parent lint continues to run both. Historical reports do not establish current runtime support.

## Checks not run and rationale

No full local runtime-evidence validation or historical runtime matrix campaign was performed for this archive and orchestration correction. Matrix report generation ran only in the temporary verification checkout. Current-head SonarQube Cloud readback is required; only the separate native Sonar workflow remains optional. The strict missing-output negative check above validates rejection, not a completed runtime run.

## Final diff and review status

The follow-up resolves the conflicts between PR head `4bfe6df3ad8fa8140a1712a978baea53a8fd479f` and Parent `master` `009e06809f0893249f87e8ce818b18d3abd19542`. The resulting diff retains the November 24–30 records and the required historical fixtures. GitHub verification is tracked on Parent PR #462; no merge into `master` is part of this change.
