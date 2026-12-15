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

All six connector TODOs (EN/DE) carry dated 2026-12-14 notes that state the hold-policy effect on that connector: the flipped blocking-bundle defaults for Envoy, HAProxy HTX, and Traefik native, the already-holding state and backend-receipt gate for NGINX and lighttpd, and the design-only Apache gate as the remaining connector gap. No checkbox state changes; no evidence is claimed.

## Implementation decision and rationale

Dated annotations instead of checkbox changes: none of the annotated gates is discharged yet because no new host run exists, so marking items done would fabricate evidence. The annotations name the merged sources (#549/#551/#554/#559, Framework #289/#295) so the next evidence run knows which mechanism to exercise.

## Changed files

- `connectors/{apache,envoy,haproxy,lighttpd,nginx,traefik}/TODO.md` and their `.de.md` mirrors
- this EN/DE Change Record pair

## Commands executed

- `check-bilingual-docs` (parent CI copy): `bilingual docs ok`.
- `check-repository-path-references.py`: `PASS`.
- `check-doc-links.py`: `doc links ok`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: clean.

## Security impact

None. Documentation-only change; no code, configuration, check, or evidence file is changed.

## Runtime evidence

None. The annotations describe merged source state and required future evidence; no host run belongs to this change.

## Known limitations

The TODO header status lines (`supported_not_verified` / `NOT EXECUTED`) remain unchanged because no canonical run exists; the open Volllauf decision governs them.

Follow-up commit: the Traefik Phase-1 documentation items (upstream Traefik source, license for an upstream integration) are checked off with their justification — no upstream Traefik source is imported and the repo-owned sources carry the repository Apache-2.0 license, per `ORIGIN.md`.

Follow-up commit 2026-12-15: the TODO annotations now reflect the merged CRS work (Framework #297 buffered Envoy cell, #298 Traefik hold cell) and the h1-h2 lane review; the AI-HANDOFF build table and the generated libmodsecurity compiler guide carry the renewed pins, and the guide generator's ModSecurity constants moved to v3.0.18 / 98f35453.

## Remaining risks

The annotations must be revisited when the Apache gate lands or the buffered host evidence is recorded; at that point the referenced TODO items can be discharged with real evidence.

## Checks not run and rationale

No runtime, framework matrix, or local Sonar run belongs to this documentation change; SonarCloud runs on the pull request.

## Final diff and review status

Draft for review. Documentation only; no Framework, MRTS, gitlink, workflow, or source change.
