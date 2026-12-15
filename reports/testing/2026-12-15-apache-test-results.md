# Apache: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-apache-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-httpd-module`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build and the component build required for HTTP/2 passed. The selected HTTP/1 core is evidenced on the repaired Framework candidate; this does not approve the current Parent pin or the six-route aggregate.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt `core-20261215T1053Z-506f8e06` | 3 catalog cases PASS, then host startup failed | Supervisor PID was unavailable within the fixed 1 s window |
| Supervisor startup repair | 2/2 behavior tests PASS | Framework PR #305, bounded monotonic deadline |
| Second selected core `core-20261215T1225Z-506f8e06-f24b1` | 21/21 selected cases PASS, 0 FAIL, 0 BLOCKED | Parent `506f8e06`, Framework `24b1af6e`; aggregate itself exited 2 |
| Corrected active basic selection `2026-12-15T15-59-56Z-506f8e06` | 2/2 real host cases PASS; final evidence validation PASS | Parent `506f8e06`, pinned Framework `0bf377f8`; basic selection, no full-core acceptance |
| Separate native HTTP/2 host run | 9/9 TLS wire cases PASS, `tls_alpn=h2` | Framework snapshot `0c863037`; phase, stream, reset, and limit probes |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `25f1d992`; separate from the No-CRS core |

The 21 selected core checks and nine H2 wire cases belong to separate runs; adding them would not produce a count of unique tests. The H2 Phase-2 case requiring source-built libcurl was not completed. For Phase-2 deny with real HTTP/1.1 chunked transfer and zero backend receipt, only a mock-socket append barrier exists so far; the pre-forward gate has been designed but has no real-host evidence. Decompression followed by inspection of compressed response bodies is also unproven. The bounded security review produced no new confirmed exploit finding.

## Case coverage and retained evidence

The nine HTTP/2 cases are `phase1`, `phase4_off`, `phase4_safe`, `phase4_strict`, `upstream_reset`, `limit_reject`, `limit_partial`, `limit_at`, and `limit_under`. Their local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/apache-candidate/`. All nine used real TLS negotiation with `tls_alpn=h2` on Framework snapshot `0c863037`. The selected 21/21 core cases belong to `core-20261215T1225Z-506f8e06-f24b1`; the first three passing cases may overlap those 21. Build success, two supervisor tests, 21 core cases, nine H2 cases, and one CRS case are separate counts.

The 21 selected candidate core cases (all PASS) are: `apache_phase4_off_sentinel`, `apache_phase4_off_deny`, `allow_without_marker`, `deny_header_marker_403`, `deny_with_alternative_status`, `transaction_id_present`, `transaction_id_generated_or_fallback`, `deny_request_body_marker_403`, `deny_response_header_marker_403`, `multiple_headers`, `duplicate_header_names`, `empty_header_value`, `case_insensitive_header_name`, `log_only`, `redirect_if_supported`, `phase3_deny_before_commit`, `phase3_redirect_before_commit`, `phase4_deny_after_commit_log_only_safe`, `phase4_deny_after_commit_abort_strict`, `phase4_no_full_response_buffering`, `phase4_first_byte_before_response_end`.

The later active basic selection finalized on the pinned Framework executed `allow_without_marker` and `deny_header_marker_403` (2/2 PASS). Its result is under `evidence/no-crs-evidence/apache/2026-12-15T15-59-56Z-506f8e06/result.json` in the same external task root. Both cases already occur in the 21 candidate cases; the two runs do not yield 23 unique cases.

**Remaining acceptance:** a finalized six-route core on the intended Framework revision, a real chunked Phase-2 deny with zero backend delivery, the missing H2 Phase-2 dependency/probe, and inspection of compressed responses.
