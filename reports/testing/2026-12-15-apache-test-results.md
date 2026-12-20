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
| Separate HTTP/2 POST host runs with source-built libcurl | The same 2/2 cases PASS on each of two clean Framework revisions: Phase-2 deny 403/rule `1199202`; allow 200 with one complete 16-byte backend POST | Parent `506f8e06`; Framework snapshot `0c863037` and PR #305 commit `4177c1db`; run IDs `apache-p2-{deny,allow}-{0c863,4177}`; three native transaction cleanups per run |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `25f1d992`; separate from the No-CRS core |

The 21 selected core checks and 11 distinct H2 case IDs belong to separate runs; adding them would not produce a count of unique product behaviors. The libcurl POST deny produced HTTP 403, a native Phase-2 intervention, and no target backend arrival; the allow produced HTTP 200 and exactly one complete backend POST with matching body digest. Both runs passed the harness's common-connection and cleanup validation. For Phase-2 deny with real HTTP/1.1 chunked transfer and zero backend receipt, only a mock-socket append barrier exists so far; the pre-forward gate has been designed but has no real-host evidence. Decompression followed by inspection of compressed response bodies is also unproven. The bounded security review produced no new confirmed exploit finding.

## Case coverage and retained evidence

The nine HTTP/2 wire cases are `phase1`, `phase4_off`, `phase4_safe`, `phase4_strict`, `upstream_reset`, `limit_reject`, `limit_partial`, `limit_at`, and `limit_under`. Their local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/apache-candidate/`. All nine used real TLS negotiation with `tls_alpn=h2` on Framework snapshot `0c863037`. The two additional, nonoverlapping H2 IDs are `apache_h2_phase2` and `apache_h2_phase2_allow`. Their first receipts, client events, backend observations, and cleanup proofs are under `h2/apache-p2-snapshot/{deny,allow}/`; their repeat on the exact Framework PR #305 source commit is under `h2/apache-p2-4177/{deny,allow}/` in the same external task root. All four receipts record clean Parent `506f8e06` and the respective Framework checkout (`0c863037` or `4177c1db`) with `client_probe=libcurl`. The 2/2 repeat adds two executions, not new case IDs. The selected 21/21 core cases belong to `core-20261215T1225Z-506f8e06-f24b1`; the first three passing cases may overlap those 21. Build success, two supervisor tests, 21 core cases, 11 distinct H2 IDs, and one CRS case are separate counts.

The 21 selected candidate core cases (all PASS) are: `apache_phase4_off_sentinel`, `apache_phase4_off_deny`, `allow_without_marker`, `deny_header_marker_403`, `deny_with_alternative_status`, `transaction_id_present`, `transaction_id_generated_or_fallback`, `deny_request_body_marker_403`, `deny_response_header_marker_403`, `multiple_headers`, `duplicate_header_names`, `empty_header_value`, `case_insensitive_header_name`, `log_only`, `redirect_if_supported`, `phase3_deny_before_commit`, `phase3_redirect_before_commit`, `phase4_deny_after_commit_log_only_safe`, `phase4_deny_after_commit_abort_strict`, `phase4_no_full_response_buffering`, `phase4_first_byte_before_response_end`.

The later active basic selection finalized on the pinned Framework executed `allow_without_marker` and `deny_header_marker_403` (2/2 PASS). Its result is under `evidence/no-crs-evidence/apache/2026-12-15T15-59-56Z-506f8e06/result.json` in the same external task root. Both cases already occur in the 21 candidate cases; the two runs do not yield 23 unique cases.

**Remaining acceptance:** a finalized six-route core on the intended Framework revision, a real HTTP/1.1 chunked Phase-2 deny with zero backend delivery, and inspection of compressed responses. The two libcurl H2 POST proofs passed again on clean Framework PR #305 commit `4177c1db`; neither proof uses the Parent's pinned `0bf377f8` revision.
