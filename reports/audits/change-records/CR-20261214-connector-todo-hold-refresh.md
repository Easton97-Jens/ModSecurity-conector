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

The initial annotations had no host evidence. The separate 2026-12-15 assessment is documented below with inventory, individual results, and scope boundaries. Central readiness still needs accepted evidence across all six routes.

## Test inventory and individual results, 2026-12-15

Reference state: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unchanged Framework pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS pin `488e75388d917615feecab91650c3278b9c78b1e`. Separate Framework repairs are in [Framework Draft PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selectors, expanded cases, archived definitions, and executed test methods are different units; reruns do not increase the unique-test count.

| Inventory in Framework task branch | Selectors | Cases/definitions | Meaning |
| --- | ---: | ---: | --- |
| Active connector selection | 77 | 100 cases | 39 Python, 29 native, 9 Go selectors; aggregate attempt canceled after a host race |
| Offline selection | 1,156 | 2,644 cases | 1,149 Python and 7 Go selectors; aggregate attempt canceled |
| Archived on-demand definitions | — | 9,780 definitions | 9,318 Python and 462 Go; availability, not execution |
| Selected archive references | — | 48 | 39 Python and 9 Go |

All six individual connector product builds passed. The aggregate `build-all-connectors` attempt was canceled and is not a passing aggregate build. Parent lint, bilingual documentation and link checks, No-CRS documentation consistency, and the Change Record check passed on the documented task state. Common unit tests passed 5/5 normally and 5/5 under ASan/UBSan; the four-thread TSan check, 4/4 active protocol cases, seven native C specialist targets, and eleven Go packages across four modules also passed. Of 46 on-demand protocol methods, three had declared skips because source-built libcurl was unavailable.

The broad pinned-Framework attempt covered 477 Python modules and 6,398 result records: 306 modules and 5,947 records passed; 171 modules had missing prerequisites, stale fixtures, or other failures. Import/setup errors are result records, not executed test methods. The full active and offline selections have therefore not passed. The complete candidate CI security contract recorded 354 tests: 332 passed, 5 declared skips, and 17 workflow-load errors because the Parent still has the old immutable Framework action pin.

| Connector | First canonical attempt on Parent pin `0bf377f8` | Separate host proof / candidate |
| --- | --- | --- |
| Apache | FAIL after 3 passing catalog cases; supervisor PID did not appear within the fixed 1 s window | Repaired Framework candidate `24b1af6e`: core 21/21 PASS; H2 wire 9/9 PASS with `tls_alpn=h2` on snapshot `0c863037` |
| NGINX | BLOCKED before host start: prepared prefix was not passed to aggregate | Separate HTTP/2 host run 7/7 PASS; candidate core initially blocked by five missing fault libraries, built afterward |
| HAProxy HTX | FAIL before host core completed: first-byte window started before daemon | Framework boundary tests 11/11 PASS; candidate core was still running at this report revision |
| Envoy | FAIL with 66 PASS and 1 FAIL in raw catalog: BUFFERED validator required multiple callbacks | Repaired lifecycle tests 12/12 PASS; separate HTTP/2 Safe host run 7/7 PASS |
| Traefik | BLOCKED before host requests: catalog directory mode was 0755, not 0700 | Separate HTTP/2 Safe host run 8/8 PASS; candidate core was still running |
| Patched lighttpd | BLOCKED before host requests: protected starter requires real non-root UID/GID, host denies `/proc/self/uid_map` | Focused real Phase-2 chunked/backend-receipt run 6/6 PASS; candidate core was still running |

First core run ID `core-20261215T1053Z-506f8e06`: exit 2, so no readiness PASS. Second run ID `core-20261215T1225Z-506f8e06-f24b1`: Apache 21/21 PASS; the other routes were not complete at the documented interim point. The second run uses Parent product revision `506f8e06` with Framework candidate `24b1af6e`, not the Parent pin. H2 probes are real host-wire evidence but do not replace the canonical core.

Phase-2 deny with real HTTP chunked wire and zero backend receipt is proven only for lighttpd with six targeted cases. Apache has a mock-socket chunk barrier; NGINX lacks an attested chunked/receipt pair; HAProxy HTX uses fixed-length host probes and its existing contract permits zero or one upstream request; Envoy sends two wire parts with `Content-Length`; Traefik has fixed-length receipts and may deliver one backend byte in its streaming case. The "for every route" item remains open. Compressed responses are not proven to be decompressed and inspected on the selected native routes; HTTP/2 does not establish that property. Apache H2 Phase 2 with source-built libcurl is also open.

This section makes the material parts of the local, unversioned assessment and `.claude` checklist available to PR readers. Proven completed checklist items are the merged NGINX `h1-h2` CI lane, refreshed connector TODOs, and six EN/DE traffic-light status pages. The successful six-route core, full active/offline execution, chunked receipts across all routes, complete H2/compression coverage, and replacement of all source-mutation tests remain open. A deep security scan was stopped at the user's request; bounded Secrets, CI-contract, and behavior checks confirmed no new exploit finding.

CI readback for Parent head `506f8e06` on 2026-12-15: 20 workflows succeeded, the native Sonar security job was still queued, and "Connector runtime with CRS and no MRTS" failed. Within that matrix, Apache, HAProxy, Traefik, and lighttpd succeeded; the Envoy cell exited 2 in the pinned runtime smoke, causing the five-cell aggregate to fail. Its uploaded failure receipt says only "runtime did not complete successfully", so the concrete cause is not yet established. This CI failure remains open and is not counted as a pass.

## Known limitations

The central readiness still has no accepted canonical six-route core. Dated TODO notes identify the current assessment without promoting focused host probes into a full-route PASS.

Follow-up commit: the Traefik Phase-1 documentation items (upstream Traefik source, license for an upstream integration) are checked off with their justification — no upstream Traefik source is imported and the repo-owned sources carry the repository Apache-2.0 license, per `ORIGIN.md`.

Follow-up commit 2026-12-15: the TODO annotations now reflect the merged CRS work (Framework #297 buffered Envoy cell, #298 Traefik hold cell) and the merged h1-h2 lane (#299). The AI-HANDOFF build table, generated libmodsecurity compiler guide, and guide-generator constants remain a separate Parent follow-up; this PR does not claim their renewal.

Current assessment update 2026-12-15: the six guide pairs now include short dated traffic-light blocks. Reader-facing documentation uses plain descriptions in place of internal finding/campaign IDs. The testing guide distinguishes 77 admitted executions / 100 expanded active cases from 1,156 offline exception selectors / 2,644 expanded offline cases. These are inventory counts, not a claim that all cases passed.

## Remaining risks

The annotations must be revisited when the Apache gate lands or the buffered host evidence is recorded; at that point the referenced TODO items can be discharged with real evidence.

## Checks not run and rationale

A successful canonical six-route core and the complete active/offline/runtime matrix are not yet available. Completed individual checks are listed above. The local Sonar Free Secrets scan passed for files read or edited; no deep code analysis is claimed.

## Final diff and review status

Draft for review. This Parent diff changes documentation only; Framework behavior-test repairs are held in a separate Framework branch. No MRTS, gitlink, workflow, or Parent product source change.
