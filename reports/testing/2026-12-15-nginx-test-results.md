# NGINX: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-nginx-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-nginx-http-module`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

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
