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

Retain seven UTC days of dated audit records in the checkout, move earlier records to historical navigation, and remove the stored generated directory. Preserve original blob identities and required Framework inputs.

## Implementation decision and rationale

Use published Parent revision `0c8252d118b40afe680eab7f5cc88913568b8ba7` as the historical archive. The seven-day window is 2026-11-24 through 2026-11-30 inclusive. Required audit fixtures retain their paths and are identified as historical inputs.

## Changed files

The checkout retires 448 files, including 310 older Change Record files, all 114 generated outputs and the two old generated indexes. The paired weekly Change Record index and testing archive guide readers to the original revisions.

## Commands executed

The GitHub tree and local `git ls-tree -rl` agree on archived blob IDs and sizes. `make check-active-inventory` passed in check mode with 100 active cases. `check-generated-report-layout.py --governance-only` exited 1 with 105 required registry outputs absent, including the refresh manifest paths.

## Security impact

The published archive keeps the recorded outcomes and provenance. The dedicated `verified-report-governance` workflow runs on manual dispatch. Lint still calls the existing report-governance checks.

## Runtime evidence

The archived reports document their historical revisions. No connector or historical matrix run produced new measurements.

## Known limitations

The expanded removal is proposed in Draft PR #462. Current Framework `b8c1f7d68818d6ec539de239950f332688deb9ca` requires the registered paths and manifest even for static governance.

## Remaining risks

Publishing the expanded cleanup requires a compatible report lifecycle contract that preserves strict verification for new runtime evidence.

## Checks not run and rationale

The user postponed the new runtime run and suspended local Sonar. Full runtime evidence validation and report regeneration were deferred.

## Final diff and review status

GitHub updated Parent PR #462 onto master `0c8252d1`. The expanded cleanup follows the updated PR head `c9a99ea90b74e19293cbf236fdd2ed85f1971e54` and retains the November 24 record pair in the seven-day window.
