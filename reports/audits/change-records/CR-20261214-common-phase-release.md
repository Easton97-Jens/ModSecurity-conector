# Change Record: CR-20261214-common-phase-release

**Language:** English | [Deutsch](CR-20261214-common-phase-release.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-common-phase-release |
| Date (UTC) | 2026-12-14 |
| Base revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation and problem statement

Connectors need the same verdict boundary without sharing a host transport or buffering implementation.

## Acceptance criteria

P1 and P2 approval are required before upstream release; P3 is also required before downstream release. P4 is not a prerequisite. Stop on denied, invalid or interrupted admission.

## Implementation decision and rationale

Provide an opt-in per-transaction gate. Callers record the final phase decisions in order; a host must not treat a partial inspection as authorization. The host still owns buffering, limits and late actions.

## Changed files

The Common release-gate header, its focused C unit test, Common’s test runner registration and this EN/DE Change Record.

## Commands executed

The focused test passed with GCC in C17 and C2X, C++17, and ASan/UBSan with leak detection disabled in the sandbox. The Common runner script passed shell syntax validation.

## Security impact

No existing connector, release default, privilege boundary or security check is changed. Invalid ordering and a stopped gate do not allow release.

## Runtime evidence

No connector host execution was performed for this helper. The unit results do not prove transport ordering.

## Known limitations

No adapter is wired to this optional API in this pull request.

## Remaining risks

Adapters must enforce the result at their actual I/O boundaries and attest complete P2 inspection before recording allow.

## Checks not run and rationale

Linked Common suite, host matrix and SonarCloud were not run locally; the standalone policy test does not require the pinned engine build.

## Final diff and review status

Draft for review. The follow-up fixes the Change Record format flagged by the bilingual CI gate; it does not change policy code or suppress checks.
