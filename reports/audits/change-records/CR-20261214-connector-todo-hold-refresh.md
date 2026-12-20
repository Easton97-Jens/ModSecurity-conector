# Change Record: CR-20261214-connector-todo-hold-refresh

**Language:** English | [Deutsch](CR-20261214-connector-todo-hold-refresh.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261214-connector-todo-hold-refresh |
| Date (UTC) | 2026-12-14 |
| Base revision | `5de01ac9` (master nach #559/#562) |

## Motivation and problem statement

The connector TODO lists still describe the pre-#559 state: the Envoy template is described as non-`BUFFERED` `STREAMED`, the hold modes are described as opt-in, and the request-body hold policy is not referenced. The lists should point the next runner at the correct open gates.

## Acceptance criteria

All six connector TODOs (EN/DE) carry dated notes about the hold-policy effect on each connector: blocking-bundle defaults for Envoy, HAProxy HTX, and Traefik native; the holding state and backend-receipt gate for NGINX and lighttpd; and the design-only Apache gate as the remaining connector gap. Checkboxes change only for evidenced items; focused runtime probes are not presented as a complete six-route core.

## Implementation decision and rationale

Dated annotations keep the remaining hold gates visible. The original 2026-12-14 version had no new host run. The separate 2026-12-15 assessment has focused evidence but no successful six-route core. The annotations name the merged sources (#549/#551/#554/#559, Framework #289/#295) so the next evidence run knows which mechanism to exercise.

## Changed files

- `connectors/{apache,envoy,haproxy,lighttpd,nginx,traefik}/TODO.md` and their `.de.md` mirrors
- the six `docs/connectors/` guide pairs and paired reader documentation for testing, builds, migration, security, and reference contracts
- this EN/DE Change Record pair, the EN/DE test index, and six separate EN/DE connector reports under `reports/testing/`

## Commands executed

- `check-bilingual-docs` (parent CI copy): `bilingual docs ok`.
- `check-repository-path-references.py`: `PASS`.
- `check-doc-links.py`: `doc links ok`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: clean.

## Security impact

None. Documentation-only change; no code, configuration, check, or evidence file is changed.

## Runtime evidence

The initial annotations had no host evidence. The separate 2026-12-15 assessment is in the linked test report under `reports/testing/`. Central readiness still needs accepted evidence across all six routes.

## Test inventory and individual results, 2026-12-15

The counted inventory and run results are in the [test index](../../testing/2026-12-15-six-connector-test-results.md), which links the six detailed connector reports and their evidence boundaries. Central readiness still needs accepted evidence across all six routes.

## Known limitations

The central readiness still has no accepted canonical six-route core. Dated TODO notes identify the current assessment without promoting focused host probes into a full-route PASS.

Follow-up commit: the Traefik Phase-1 documentation items (upstream Traefik source, license for an upstream integration) are checked off with their justification — no upstream Traefik source is imported and the repo-owned sources carry the repository Apache-2.0 license, per `ORIGIN.md`.

Follow-up commit 2026-12-15: the TODO annotations now reflect the merged CRS work (Framework #297 buffered Envoy cell, #298 Traefik hold cell) and the merged h1-h2 lane (#299). The AI-HANDOFF build table, generated libmodsecurity compiler guide, and guide-generator constants remain a separate Parent follow-up; this PR does not claim their renewal.

Current assessment update 2026-12-15: the six guide pairs now include short dated traffic-light blocks. Reader-facing documentation uses plain descriptions in place of internal finding/campaign IDs. The testing guide distinguishes 77 admitted executions / 100 expanded active cases from 1,156 offline exception selectors / 2,644 expanded offline cases. These are inventory counts, not a claim that all cases passed.

## Remaining risks

The annotations must be revisited when the Apache gate lands or the buffered host evidence is recorded; at that point the referenced TODO items can be discharged with real evidence.

## Checks not run and rationale

A successful canonical six-route core and the complete active/offline/runtime matrix are not yet available. Completed individual checks are in the linked test report. The local Sonar Free Secrets scan passed for files read or edited; no deep code analysis is claimed.

## Final diff and review status

Draft for review. This Parent diff changes documentation only; Framework behavior-test repairs are held in a separate Framework branch. No MRTS, gitlink, workflow, or Parent product source change.
