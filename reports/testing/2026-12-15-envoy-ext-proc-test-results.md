# Envoy ext_proc: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-envoy-ext-proc-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `ext_proc`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build, native baseline probes, and direct H1/H2 protocol rerun passed. The original candidate report and Parent PR #564 CRS CI cell remain failed. The isolated product fix in [PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573) passed its selected real CRS host case on the exact fix commit.

| Check executed | Result | Scope |
| --- | --- | --- |
| First canonical attempt | 66 catalog rows PASS, 1 FAIL | BUFFERED validator required multiple body callbacks despite a correct complete callback |
| Repaired mode-specific lifecycle check | 12/12 tests PASS | Framework candidate `24b1af6e` |
| Native host portion of second candidate attempt | 16/16 source cases PASS | Additional protocol cases initially failed before host startup because of the local test context |
| Direct protocol reruns | First 11 PASS/18 FAIL; then 29/29 result rows PASS | Corrected storage root and exact revision variables; several rows derive from shared scenarios |
| Corrected pinned-Framework H1 basic host rerun | 2/2 actual host cases PASS; finalizer PASS, exit 0 | Parent `506f8e06`, pinned Framework `0bf377f8`; run `envoy-basic-short-20261215T1700Z` |
| Historical HTTP/2 Safe host run | 7/7 cases PASS | Manifest records Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, pinned Framework `0bf377f8`, and a dirty Parent source worktree; actual H2 negotiation and selected phase probes |
| Clean-source HTTP/2 Safe host rerun | **7/7 cases PASS**, cleanup PASS, exit 0 | Run `h2envoy506`; exact Parent `506f8e06`, pinned Framework `0bf377f8`, both source worktrees clean; native access records confirm HTTP/2 |
| Separate Parent CRS CI cell | Selected case failed before a functional PASS | Envoy runtime orchestration exited 2; Parent PR #564 retains product revision `506f8e06` |
| Isolated product fix, real CRS/no-MRTS host run | **1 selected case PASS**, runtime PASS, exit 0 | `envoy-crs-buffered-88fa917-r5`; exact product `88fa917a24c4a27bdb930a91575586174e68a4f3`, pinned Framework `0bf377f8`; HTTP 403, rule 942270; validator `CONTRACT_VALIDATED`, 0 failures/mismatches |

The 29 successful rerun rows do not retroactively finalize the earlier failed core report. The Envoy cell of the Parent CRS workflow also failed with exit 2. A direct pinned reproduction established that the native bridge rejected the configured `BUFFERED` request mode before host requests. The isolated product fix admits `STREAMING` or `BUFFERED` requests while continuing to require `STREAMING` responses. Its exact-commit real CRS rerun passed, but Parent PR #564 does not contain this fix and its recorded CI failure remains failed. Phase 2 used two wire parts with `Content-Length`, rather than evidenced `Transfer-Encoding: chunked` with sealed proof of zero backend receipt in Hold mode. Decompression of compressed responses is unproven.

## Case coverage and retained evidence

The clean-source native HTTP/2 Safe rerun passed these seven case IDs: `envoy_h2_allow`, `envoy_h2_phase1`, `envoy_h2_phase2`, `envoy_h2_phase3`, `envoy_h2_phase4_safe`, `envoy_h2_client_cancel`, and `envoy_h2_upstream_reset`. Its report records native HTTP/2 and HTTP 200/403 responses, Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`, Framework `0bf377f873acc405d290f980dbb99421777a33d5`, and clean worktrees for both. Cleanup passed: Envoy and service exited 0, all four recorded ports were released, no upstream handlers remained active, and private TLS material was removed. Evidence is retained in `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/clean506/envoy-safe/report.json`; the execution log is `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/logs/h2-envoy-clean506-r1.log`. The report hashes the host and service binaries but does not bind the service build to a compile-source hash; the clean-source record alone does not establish that build provenance. The earlier dirty-source H2 run remains historical evidence. This repeat does not add seven distinct scenario IDs.

The seven native HTTP/2 Safe probes are `wire-allow`, `phase1`, `phase2`, `phase3`, `phase4_safe`, `client_cancel`, and `upstream_reset`; local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/envoy-safe/`. They cover actual H2 negotiation, selected phases, cancellation, and reset. The second core attempt supplied 16/16 native source cases on Parent `506f8e06` and Framework `24b1af6e`; the corrected direct protocol repeat supplied 29/29 passing result rows. The earlier direct repeat's 11 PASS and 18 FAIL rows remain retained. Twelve BUFFERED lifecycle tests verify that a complete request body may arrive in one callback. The first core's 66 PASS rows, 16 source cases, 29 protocol rows, and seven H2 probes have different and potentially overlapping denominators.

The corrected active selection initially failed before host startup because the private Unix socket path exceeded the operating-system limit; neither of its two basic cases executed. The separate rerun `envoy-basic-short-20261215T1700Z` used a short owner-private socket parent and retained the safety checks. It finalized `allow_without_marker` and `deny_header_marker_403` as 2/2 PASS, with zero failed, blocked, or unexecuted cases, `source_statuses=["PASS"]`, and exit 0. Its result is `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/evidence/no-crs-evidence/envoy/envoy-basic-short-20261215T1700Z/result.json`. These two pinned-Framework H1 basic cases have their own scope and may overlap the candidate native and protocol rows; the result retains `full_matrix_ready=false`. It neither finalizes the six-route core nor resolves the separate Envoy CRS CI failure.

The separate exact-product-commit run `envoy-crs-buffered-88fa917-r5` used CRS v4.30.0/no-MRTS and selected `crs_sqli_anomaly_block`. It returned HTTP 403 for rule 942270; runtime normalization reported PASS, the compatibility validator reported `CONTRACT_VALIDATED` with zero failures and mismatches, and cleanup/no-MRTS checks passed. The manifest binds product `88fa917a24c4a27bdb930a91575586174e68a4f3` and Framework `0bf377f873acc405d290f980dbb99421777a33d5`. This is one selected fixed-length-body case on [product PR #573](https://github.com/Easton97-Jens/ModSecurity-conector/pull/573), with runtime artifacts under `/var/tmp/codex/ModSecurity-conector/r/crs/evidence/runtime/envoy/envoy-crs-buffered-88fa917-r5/`. It does not prove chunked-wire zero-backend Hold or compression inspection, and it does not change results on the earlier product revision.

**Remaining acceptance:** a fresh finalized core, integration of the isolated fix and a passing Parent CRS Envoy CI cell, a real chunked Hold test with sealed zero-backend receipt, and compressed-response inspection evidence.
