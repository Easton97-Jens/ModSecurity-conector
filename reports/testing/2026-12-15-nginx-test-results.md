# NGINX: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-nginx-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-nginx-http-module`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build and an additional NGINX 1.31.11 build with `http2_enabled=true` passed. The merged CI lane uses `h1-h2`; native core acceptance remains open.

| Check executed | Result | Scope |
| --- | --- | --- |
| Pinned generic H1 basic host run `nginx-basic-fresh-r11` | **2/2 cases PASS**, 0 failed/blocked/unexecuted, exit 0 | Parent `506f8e06`, Framework `0bf377f8`; `allow_without_marker` (200), `deny_header_marker_403` (403); finalizer PASS, `full_matrix_ready=false` |
| Historical native HTTP/2 host run | 7/7 cases PASS | Receipts record Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, Framework `0bf377f8`; H2 negotiation, no HTTP/1 fallback, Phase 1–3 deny 403, Phase 4 Safe 200 |
| Clean P506-bound native HTTP/2 host repeat | **7/7 cases PASS**, all cleanup verified, exit 0 | Build ID `939d9ed4` binds NGINX 1.31.11 binary/module to Parent `506f8e06`, pinned Framework `0bf377f8`, and `h1-h2`; all seven receipts match its binary/module SHA-256 hashes |
| Header iterator behavior | 6/6 methods with GCC and the same 6/6 with Clang PASS | Compiled production helper; six unique scenarios, two compilers |
| First and second core attempts | 0 native host cases; both BLOCKED before host startup | First `NGINX_PREFIX` was missing, then five fault libraries |
| Additional pinned active-selector retry `n10r1` | 2 cases selected, 0 host requests; identity preflight BLOCKED, source finalizer FAIL (exit 1) | Parent `506f8e06`, Framework `0bf377f8`; the execution namespace lacks the requested non-root worker mapping and transition/chown capabilities. The wrapper then could not read `request-window.json`, since no case started. No product assertion was reached. |
| Focused run on the exact Parent Framework pin | 3/3 native first-byte cases PASS; no finalized core result | Full profile and private docroot projection were supplied; main stage blocked on `connector_manifest_missing_for_external_artifacts` |
| Managed pinned `full_catalog` host run | 44 native operation receipts; 43 without driver error, 1 failed | `phase2_over_limit` rejected 17 bytes at limit 16 with HTTP 403, 16 retained engine bytes, no target backend delivery; pinned Framework expected zero, so final collection failed |
| Isolated candidate Phase-2 host rerun | 1/1 real host case and retained-source validation PASS | Candidate Framework driver and validator corrected the bounded-prefix expectation; control alone reached backend, cleanup verified |

The five fault fixtures for Input, Begin, Finish, Write, and Engine Budget were built with C17 and `-Wall -Wextra -Werror`. This build does not establish a passing fault test. The pinned run supplied the profile and projection, and its synchronized first-byte proof passed; that earlier focused main stage needed a complete component manifest for the externally built binary. The later managed pinned full-catalog run reached 44 native operations, but its final collection failed on the Phase-2 retained-prefix expectation; the isolated candidate correction passed on the real host. Phase-2 deny still lacks a combined proof of real chunked framing and backend non-delivery. For encoded responses, NGINX skips the body before the engine; decompression followed by inspection is not claimed.

## Case coverage and retained evidence

The fresh clean-source NGINX HTTP/2 repeat passed the seven case IDs listed below: actual curl HTTP version 2 in every case, expected HTTP 200/403 statuses, and independently verified host cleanup in every output. The component report records `status=complete`, `provenance_validation=passed`, `runtime_contract_valid=true`, Parent Common commit `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, `http2_enabled=true`, profile `h1-h2`, binary SHA-256 `c3567b0a85bc3fc1e0e91612479d3c948a5c26ed890c855a4cc494f41b7be493`, and module SHA-256 `62f93ddfebf607da58cd092235ca087695b6991af34376a49ad7b8946602de0c`. Each case receipt matches those two hashes and the exact Parent, Framework, and MRTS pins. The report is `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/clean506/nginx-provision/build/runtime-component-reports/reports/testing/generated/cache/runtime-component-cache.generated.json`; host receipts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/clean506/nginx-host/<case>/`. This repeat adds seven executions, not seven distinct case IDs. The older `d3297c2e` run remains historical evidence.

The seven H2 cases are `protocol_h2_negotiated`, `transport_http2_if_supported`, `protocol_h2_no_http1_fallback`, `h2_phase1_deny`, `h2_phase2_deny`, `h2_phase3_deny`, and `h2_phase4_safe`; local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/nginx/<case>-host/`. The productive header helper passed six distinct scenarios with GCC and the same six with Clang: six unique scenarios and twelve compiler executions. The pinned managed run `nginx-managed-20261215T1445Z` produced 44 operation receipts, of which 43 had no driver error. The clean focused candidate run `nginx-p2-overlimit-clean-cfccc7` on Framework `cfccc7f5db3ec6fd9646e27f147b07146f7594fb` passed the real case and independent source validator; its retained artifacts are under the local `runs/nginx/` tree. It does not replace full-catalog finalization. Seven H2 cases, six header scenarios, three first-byte cases, 44 operation receipts, and one focused repeat must be read as separate, potentially overlapping sets.

The pinned generic H1 basic rerun `nginx-basic-fresh-r11` finalized both selected cases as PASS after the caller configured the private NGINX docroot projection and the existing `NGINX_PHASE4_LOG_SCOPE=location_if_missing` harness mode. That mode supplies the event sink when the generic fixture lacks one. Its normalized result is `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/nginx/nginx-basic-fresh-r11/result.json`, bound to the assessment Parent and Framework pins. The two basic cases may overlap earlier selections; they do not add HTTP/2, compression, or complete-catalog coverage.

The additional active-selector retry used `runtime.no-crs.nginx` on the same pins after fixing its invocation roots. Its own preflight reported `worker_identity_unmapped`, `worker_transition_capabilities_missing`, and `chown_capability_missing`; the normalized result has zero executed requests and zero passed cases. Evidence is under `/var/tmp/codex/ModSecurity-conector/a8r2/evidence/no-crs-evidence/nginx/n10r1/`. This environment block does not invalidate the separate 2/2 H1 or 7/7 H2 host results.

**Remaining acceptance:** a complete finalized native catalog, real chunked Phase-2 deny with zero backend receipt, executed fault cases, and a defined decompression/inspection contract.
