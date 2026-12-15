# Six connectors: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-six-connector-test-results.de.md)

## Test inventory and individual results, 2026-12-15

Reference state: Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, unchanged Framework pin `0bf377f873acc405d290f980dbb99421777a33d5`, MRTS pin `488e75388d917615feecab91650c3278b9c78b1e`. Separate Framework repairs are in [Framework PR #305](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/305). Selectors, expanded cases, archived definitions, and executed test methods are different units; reruns do not increase the unique-test count.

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
| NGINX | BLOCKED before host start: prepared prefix was not passed to aggregate | H2 host run 7/7 PASS; focused pinned first-byte run 3/3 PASS; later managed pinned full-catalog run retained 44 native operation receipts, with one Phase-2 expectation failure; isolated candidate repair passed on the real host |
| HAProxy HTX | FAIL before host core completed: first-byte window started before daemon | Native candidate host run 12/12 PASS; `full_catalog` has 132 cases without execution, so no complete PASS |
| Envoy | FAIL with 66 PASS and 1 FAIL in raw catalog: BUFFERED validator required multiple callbacks | Native candidate host portion 16/16 PASS, additional protocol portion FAIL from local setup; separate direct rerun 29/29 PASS; H2 Safe 7/7 PASS |
| Traefik | BLOCKED before host requests: catalog directory mode was 0755, not 0700 | Candidate again BLOCKED without a private socket parent; focused pinned H1 producer later passed 7/7 host probes, but final source validation failed; H2 Safe host run 8/8 PASS |
| Patched lighttpd | BLOCKED before host requests: protected starter requires real non-root UID/GID, host denies `/proc/self/uid_map` | Candidate failed before host startup without permitted build variables; focused chunked/receipt run 6/6 PASS |

First core run ID `core-20261215T1053Z-506f8e06`: exit 2, so no readiness PASS. Second run ID `core-20261215T1225Z-506f8e06-f24b1`: exit 2 again. Apache 21/21 PASS; NGINX BLOCKED before host startup, HAProxy complete catalog unfinished, Envoy protocol portion FAIL, Traefik BLOCKED before host startup, and lighttpd failed before host startup. The second run uses Parent product revision `506f8e06` with Framework candidate `24b1af6e`, not the Parent pin. H2 probes are real host-wire evidence but do not replace the canonical core.

Phase-2 deny with real HTTP chunked wire and zero backend receipt is proven only for lighttpd with six targeted cases. Apache has a mock-socket chunk barrier; NGINX lacks an attested chunked/receipt pair; HAProxy HTX uses fixed-length host probes and its existing contract permits zero or one upstream request; Envoy sends two wire parts with `Content-Length`; Traefik has fixed-length receipts and may deliver one backend byte in its streaming case. The "for every route" item remains open. Compressed responses are not proven to be decompressed and inspected on the selected native routes; HTTP/2 does not establish that property. Apache H2 Phase 2 with source-built libcurl is also open.

This section makes the material parts of the local, unversioned assessment and `.claude` checklist available to PR readers. Proven completed checklist items are the merged NGINX `h1-h2` CI lane, refreshed connector TODOs, and six EN/DE traffic-light status pages. The successful six-route core, full active/offline execution, chunked receipts across all routes, complete H2/compression coverage, and replacement of all source-mutation tests remain open. A deep security scan was stopped at the user's request; bounded Secrets, CI-contract, and behavior checks confirmed no new exploit finding.

CI readback for Parent PR head `ec7d5722` on 2026-12-15: 20 workflows succeeded and "Connector runtime with CRS and no MRTS" failed. Within that matrix, Apache, HAProxy, Traefik, and lighttpd each passed the one selected `crs_sqli_anomaly_block` case; the Envoy cell exited 2 in pinned runtime orchestration, causing the five-cell aggregate to fail. Its uploaded failure receipt says only "runtime did not complete successfully", so the concrete cause is not yet established. The native Sonar workflow was still running, with its `lighttpd-stock-sidecar` job already failed. Neither failure is counted as a pass.

## Detailed reports for each connector, 2026-12-15

The counts below refer to the named run. Repeated cases are not added into a fabricated total of unique tests. A product build is not a runtime test; catalog rows containing aliases or derived results are not additional network executions. All candidates use Parent product revision `506f8e06`; the Parent still pins Framework `0bf377f8`.

### Apache

**Traffic light: YELLOW.** The individual product build and the component build required for HTTP/2 passed. The selected HTTP/1 core is evidenced on the repaired Framework candidate; this does not approve the current Parent pin or the six-route aggregate.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt `core-20261215T1053Z-506f8e06` | 3 catalog cases PASS, then host startup failed | Supervisor PID was unavailable within the fixed 1 s window |
| Supervisor startup repair | 2/2 behavior tests PASS | Framework PR #305, bounded monotonic deadline |
| Second selected core `core-20261215T1225Z-506f8e06-f24b1` | 21/21 selected cases PASS, 0 FAIL, 0 BLOCKED | Parent `506f8e06`, Framework `24b1af6e`; aggregate itself exited 2 |
| Separate native HTTP/2 host run | 9/9 TLS wire cases PASS, `tls_alpn=h2` | Framework snapshot `0c863037`; phase, stream, reset, and limit probes |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; separate from the No-CRS core |

The 21 selected core checks and nine H2 wire cases belong to separate runs; adding them would not produce a count of unique tests. The H2 Phase-2 case requiring source-built libcurl was not completed. For Phase-2 deny with real HTTP/1.1 chunked transfer and zero backend receipt, only a mock-socket append barrier exists so far; the pre-forward gate has been designed but has no real-host evidence. Decompression followed by inspection of compressed response bodies is also unproven. The bounded security review produced no new confirmed exploit finding.

### NGINX

**Traffic light: YELLOW.** The individual product build and an additional NGINX 1.31.11 build with `http2_enabled=true` passed. The merged CI lane uses `h1-h2`; native core acceptance remains open.

| Check executed | Result | Scope |
| --- | --- | --- |
| Separate native HTTP/2 host run | 7/7 cases PASS | H2 negotiation, no HTTP/1 fallback, Phase 1–3 deny 403, Phase 4 Safe 200 |
| Header iterator behavior | 6/6 methods with GCC and the same 6/6 with Clang PASS | Compiled production helper; six unique scenarios, two compilers |
| First and second core attempts | 0 native host cases; both BLOCKED before host startup | First `NGINX_PREFIX` was missing, then five fault libraries |
| Focused run on the exact Parent Framework pin | 3/3 native first-byte cases PASS; no finalized core result | Full profile and private docroot projection were supplied; main stage blocked on `connector_manifest_missing_for_external_artifacts` |
| Managed pinned `full_catalog` host run | 44 native operation receipts; 43 without driver error, 1 failed | `phase2_over_limit` rejected 17 bytes at limit 16 with HTTP 403, 16 retained engine bytes, no target backend delivery; pinned Framework expected zero, so final collection failed |
| Isolated candidate Phase-2 host rerun | 1/1 real host case and retained-source validation PASS | Candidate Framework driver and validator corrected the bounded-prefix expectation; control alone reached backend, cleanup verified |

The five fault fixtures for Input, Begin, Finish, Write, and Engine Budget were built with C17 and `-Wall -Wextra -Werror`. This build does not establish a passing fault test. The pinned run supplied the profile and projection, and its synchronized first-byte proof passed; that earlier focused main stage needed a complete component manifest for the externally built binary. The later managed pinned full-catalog run reached 44 native operations, but its final collection failed on the Phase-2 retained-prefix expectation; the isolated candidate correction passed on the real host. Phase-2 deny still lacks a combined proof of real chunked framing and backend non-delivery. For encoded responses, NGINX skips the body before the engine; decompression followed by inspection is not claimed.

### HAProxy HTX

**Traffic light: YELLOW.** The individual product build, including the HTX overlay, passed. The native host run succeeded; the complete catalog selected as `full_catalog` was not fully executed.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | Failed before core completion | First-byte window began before daemon startup |
| Synchronized upstream security and timing boundary | 11/11 behavior tests PASS | Framework repair in PR #305 |
| Native candidate host run | 12/12 source cases PASS, host script exit 0 | Parent `506f8e06`, Framework `24b1af6e` |
| Normalized complete catalog | 34 PASS rows, 132 cases without execution, 4 not applicable | The 34 rows contain aliases/derivations, not 34 unique host requests |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; separate from the No-CRS core |

The retained evidence contains eight selected core cases with PASS, bound rule and transaction events, alternative status 429, Phase-4 Safe/EOS observations, and a real first-byte observation. Three transactions were started, finished, and destroyed; unexpected engine errors were zero. This is a manual review of the artifacts, not a passing execution of the complete aggregate or core checker. The Phase-2 host probe uses a fixed-length body; its existing contract permits zero or one upstream request. A real chunked deny guaranteeing zero backend contact and inspection of decompressed responses remain open. The separate CRS CI cell passed its one selected case on PR head `ec7d5722`.

### Envoy ext_proc

**Traffic light: YELLOW.** The individual product build, native baseline probes, and direct H1/H2 protocol rerun passed. The original candidate report and separate CRS CI cell remain failed.

| Check executed | Result | Scope |
| --- | --- | --- |
| First canonical attempt | 66 catalog rows PASS, 1 FAIL | BUFFERED validator required multiple body callbacks despite a correct complete callback |
| Repaired mode-specific lifecycle check | 12/12 tests PASS | Framework candidate `24b1af6e` |
| Native host portion of second candidate attempt | 16/16 source cases PASS | Additional protocol cases initially failed before host startup because of the local test context |
| Direct protocol reruns | First 11 PASS/18 FAIL; then 29/29 result rows PASS | Corrected storage root and exact revision variables; several rows derive from shared scenarios |
| Separate HTTP/2 Safe host run | 7/7 cases PASS | Actual H2 negotiation and selected phase probes |
| Separate CRS CI cell | Selected case failed before a functional PASS | Envoy runtime orchestration exited 2 on Parent PR head `ec7d5722` |

The 29 successful rerun rows do not retroactively finalize the earlier failed core report. The Envoy cell of the CRS workflow also failed with exit 2 on Parent PR head `ec7d5722`; its failure receipt provides no concrete cause. The successful No-CRS rerun does not resolve that CRS failure. Phase 2 used two wire parts with `Content-Length`, rather than evidenced `Transfer-Encoding: chunked` with sealed proof of zero backend receipt in Hold mode. Decompression of compressed responses is unproven.

### Traefik native

**Traffic light: YELLOW.** The individual product build and staging of the Traefik 3.7.22 runtime binary passed. Neither six-route core attempt reached a Traefik host request. A later focused H1 producer ran real host probes but did not pass final validation.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | 0 host cases, BLOCKED | Run directory mode was 0755 instead of 0700 |
| Second candidate attempt | 0 host cases, BLOCKED with exit 77 | Explicit private `TRAEFIK_ENGINE_SOCKET_PARENT` was missing |
| Focused H1 run on exact Parent Framework pin | 7/7 host probe rows PASS; canonical finalizer FAIL | Private socket parent supplied; upstream receipt schema included streaming-rejection fields/events that the pinned validator rejected |
| Separate HTTP/2 Safe host run | 8/8 cases PASS | Real HTTP/2 native route in the selected Safe mode |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; different evidence layer |

The focused H1 run supplied the required owner-controlled mode-0700 socket parent and obtained real host results. Its finalizer rejected the streaming-rejection receipt shape; that validator contract needs a narrowly checked repair before a canonical claim. Existing backend-receipt probes use fixed-length bodies, and one byte may reach the backend in the streaming case. A separate Hold test with real chunked wire and guaranteed zero backend receipt is missing. HTTP/2 success does not prove decompression and inspection of encoded responses.

### Patched lighttpd

**Traffic light: YELLOW.** The individual build of the patched host and module and the targeted chunked/receipt test passed. The complete protected core runtime remained inaccessible on this host.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | 0 host cases, BLOCKED | Protected starter requires real non-root UID/GID |
| Separate non-root attempt | 0 host cases, BLOCKED | Host denies `/proc/self/uid_map` with `Operation not permitted` |
| Second candidate attempt | 0 host cases; no finalized result | `ALLOW_RUNTIME_DOWNLOADS=1` and `ALLOW_RUNTIME_BUILDS=1` were missing during provisioning |
| Real Phase-2 chunked/backend-receipt run | 6/6 cases PASS | Deny before/after EOS without backend delivery; Allow with exactly one delivery |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; separate from the protected No-CRS core |

The six targeted cases establish the requested chunked/receipt property for this route, but do not cover every lifecycle, protocol, or active inventory case. The next core run requires the authorized build/download variables and a host that permits the protected namespace preparation. Protection requirements remain intact. This assessment claims neither HTTP/2 evidence for lighttpd nor decompression of compressed responses.
