# Six connectors: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-six-connector-test-results.de.md)

## Test inventory and individual results, 2026-12-15

Reference state: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unchanged Framework pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS pin `488e75388d917615feecab91650c3278b9c78b1e`. Separate Framework repairs are in [Framework PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selectors, expanded cases, archived definitions, and executed test methods are different units; reruns do not increase the unique-test count.

| Inventory in Framework task branch | Selectors | Cases/definitions | Meaning |
| --- | ---: | ---: | --- |
| Active connector selection | 77 | 100 cases | 39 Python, 29 native, 9 Go selectors; corrected full attempt: 66 passed, 7 failed, 4 blocked; passing selectors cover 75 selected cases |
| Offline inventory | 1,156 | 2,644 cases | 1,149 Python and 7 Go selectors; earlier full attempt canceled |
| Corrected explicit offline selection | 1,159 | 2,650 cases | All 2,644 offline cases plus 6 active cases; running, no final aggregate result |
| Archived on-demand definitions | — | 9,785 definitions | 9,323 Python and 462 Go; available, not executed; Framework repair branch after the generated archive check |
| Selected archive references | — | 48 | 39 Python and 9 Go |

All six individual connector product builds passed. The aggregate `build-all-connectors` attempt was canceled and is not a passing aggregate build. Parent lint, bilingual documentation and link checks, No-CRS documentation consistency, and the Change Record check passed on the documented task state. Common unit tests passed 5/5 normally and 5/5 under ASan/UBSan; the four-thread TSan check, 4/4 active protocol cases, seven native C specialist targets, and eleven Go packages across four modules also passed. Of 46 on-demand protocol methods, three had declared skips because source-built libcurl was unavailable.

The broad pinned-Framework attempt covered 477 Python modules and 6,398 result records: 306 modules and 5,947 records passed; 171 modules had missing prerequisites, stale fixtures, or other failures. Import/setup errors are result records, not executed test methods. The corrected active run `active-tests-nkqly39s` recorded all 77 selected executions: 66 passed, 7 failed, and 4 blocked. Its passing executions cover 75 of the 100 selected cases; 25 cases belong to nonpassing executions and are not counted as passed. The offline selection still runs. The complete candidate CI security contract recorded 354 tests: 332 passed, 5 declared skips, and 17 workflow-load errors because the Parent still has the old immutable Framework action pin.

| Connector | First canonical attempt on Parent pin `0bf377f8` | Separate host proof / candidate |
| --- | --- | --- |
| Apache | FAIL after 3 passing catalog cases; supervisor PID did not appear within the fixed 1 s window | Repaired Framework candidate `24b1af6e`: core 21/21 PASS; H2 wire 9/9 PASS with `tls_alpn=h2` on snapshot `0c863037` |
| NGINX | BLOCKED before host start: prepared prefix was not passed to aggregate | Pinned generic H1 basic real-host run 2/2 PASS; H2 host run 7/7 PASS; focused pinned first-byte run 3/3 PASS; later managed pinned full-catalog run retained 44 native operation receipts, with one Phase-2 expectation failure; isolated candidate repair passed on the real host |
| HAProxy HTX | FAIL before host core completed: first-byte window started before daemon | Native candidate host run 12/12 PASS; `full_catalog` has 132 cases without execution, so no complete PASS |
| Envoy | FAIL with 66 PASS and 1 FAIL in raw catalog: BUFFERED validator required multiple callbacks | Native candidate host portion 16/16 PASS, additional protocol portion FAIL from local setup; separate direct rerun 29/29 PASS; H2 Safe 7/7 PASS. A separate product fix in [PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573) passed one selected real CRS/no-MRTS case on commit `88fa917a`; that fix is absent from this PR head. |
| Traefik | BLOCKED before host requests: catalog directory mode was 0755, not 0700 | Second aggregate again BLOCKED without a private socket parent; pinned generic H1 basic host run 2/2 PASS and separate specialist run 4/4 PASS; a different pinned H1 producer passed 7/7 probes but its finalizer failed. Clean Framework candidate `ca8026c6` later finalized 11/11 H1 result rows PASS, exit 0; H2 Safe host run 8/8 PASS. Case sets overlap; the Parent pin remains older. |
| Patched lighttpd | BLOCKED before host requests: protected starter requires real non-root UID/GID, host denies `/proc/self/uid_map` | Candidate failed before host startup without permitted build variables; focused chunked/receipt harness passed 6/6 checks: two expected 403 denies, one 200 allow, and three expected 501 unsupported-mode rejections. Separate stock-sidecar contract repeat: 39/40 methods PASS, one method failed in four service-UID path subtests. |

First core run ID `core-20261215T1053Z-506f8e06`: exit 2, so no readiness PASS. Second run ID `core-20261215T1225Z-506f8e06-f24b1`: exit 2 again. Apache 21/21 PASS; NGINX BLOCKED before host startup, HAProxy complete catalog unfinished, Envoy protocol portion FAIL, Traefik BLOCKED before host startup, and lighttpd failed before host startup. The second run uses Parent product revision `506f8e06` with Framework candidate `24b1af6e`, not the Parent pin. H2 probes are real host-wire evidence but do not replace the canonical core.

Phase-2 deny with real HTTP chunked wire and zero backend receipt is proven only for lighttpd. Its 6/6 targeted harness checks comprise two expected 403 denies without backend delivery, one 200 allow with exactly one delivery, and three expected 501 rejections of unsupported modes. The 501 checks do not prove support for those modes. Apache has a mock-socket chunk barrier; NGINX lacks an attested chunked/receipt pair; HAProxy HTX uses fixed-length host probes and its existing contract permits zero or one upstream request; Envoy sends two wire parts with `Content-Length`; Traefik has fixed-length receipts and may deliver one backend byte in its streaming case. The "for every route" item remains open. Compressed responses are not proven to be decompressed and inspected on the selected native routes; HTTP/2 does not establish that property. Apache H2 Phase 2 with source-built libcurl is also open.

This section makes the material parts of the local, unversioned assessment and `.claude` checklist available to PR readers. Proven completed checklist items are the merged NGINX `h1-h2` CI lane, refreshed connector TODOs, and six EN/DE traffic-light status pages. The successful six-route core, full active/offline execution, chunked receipts across all routes, complete H2/compression coverage, and replacement of all source-mutation tests remain open. A deep security scan was stopped at the user's request; bounded Secrets, CI-contract, and behavior checks confirmed no new exploit finding.

CI readback for Parent PR head `25f1d992` on 2026-12-15: **20/22 workflows succeeded, 2 failed**. Within the CRS/no-MRTS workflow, Apache, HAProxy, Traefik, and lighttpd each passed the selected `crs_sqli_anomaly_block` case; the Envoy cell stopped before a host request because the product bridge rejected `request_body_mode=buffered`. The separate fix in [PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573) passed one real CRS host case on exact commit `88fa917a` with HTTP 403/rule 942270 and `CONTRACT_VALIDATED` without mismatches; that fix is not in PR #564. In the other failed workflow, "Native target Sonar security", the `lighttpd-stock-sidecar` job on the old Framework pin reported a changed split-adapter producer. Binary parity passed on the separate Framework repair state in #305, which is not yet integrated into #564. Neither CI failure is counted as a pass.

A later clean Traefik H1 run `traefik-native-h1-20261215T1618Z-ca8026` on Parent `506f8e06` and Framework `ca8026c6` produced 11/11 finalized PASS rows and exit 0 after real source, process, filesystem-cleanup, and final evidence validation. Its result has `full_matrix_ready=false` and does not change the failed six-route aggregates or the Parent's pinned Framework.

Later basic H1 real-host runs on Parent `506f8e06` and pinned Framework `0bf377f8` finalized **2/2 PASS with exit 0 for each of all six connectors**: Apache (`2026-12-15T15-59-56Z-506f8e06`), NGINX (`nginx-basic-fresh-r11`), HAProxy HTX (`2026-12-15T16-32-51Z-506f8e06`), Envoy (`envoy-basic-short-20261215T1700Z`), Traefik (`traefik-basic-short-r2`), and lighttpd (`2026-12-15T17-04-01Z-506f8e06`). Each selected `allow_without_marker` and `deny_header_marker_403`; these IDs overlap other case sets and establish neither complete catalogs nor protected-core acceptance. NGINX needed the existing `location_if_missing` Phase-4 sink mode and a fresh docroot projection; Traefik needed a short private Unix socket path. The separate pinned-Framework Traefik informational H1 specialist `traefik-specialist-20261215T1725Z` passed four observed real-host transactions, with process, socket, and workspace cleanup verified. Its 4/4 observations overlap other Traefik case sets and permit no capability promotion. A direct retry of the active Traefik foreign-UID/GID method passed 1/1 without a skip under a searchable external test root. The offline selection remains in progress; its size is not an executed PASS total.

## Individual connector test reports, 2026-12-15

The six reports below list actual executions, counts, failures, and coverage limits. Repeated cases and derived catalog rows are not added into a fictitious unique-test total.

| Connector | Report |
| --- | --- |
| Apache | [Apache](2026-12-15-apache-test-results.md) |
| NGINX | [NGINX](2026-12-15-nginx-test-results.md) |
| HAProxy HTX | [HAProxy HTX](2026-12-15-haproxy-htx-test-results.md) |
| Envoy ext_proc | [Envoy ext_proc](2026-12-15-envoy-ext-proc-test-results.md) |
| Traefik native | [Traefik native](2026-12-15-traefik-native-test-results.md) |
| Patched lighttpd | [Patched lighttpd](2026-12-15-lighttpd-patched-test-results.md) |
