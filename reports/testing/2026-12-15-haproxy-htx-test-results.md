# HAProxy HTX: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-haproxy-htx-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-htx-filter`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build, including the HTX overlay, passed. The native host run succeeded; the complete catalog selected as `full_catalog` was not fully executed.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | Failed before core completion | First-byte window began before daemon startup |
| Synchronized upstream security and timing boundary | 11/11 behavior tests PASS | Framework repair in PR #305 |
| Native candidate host run | 12/12 source cases PASS, host script exit 0 | Parent `506f8e06`, Framework `24b1af6e` |
| Normalized complete catalog | 34 PASS rows, 132 cases without execution, 4 not applicable | The 34 rows contain aliases/derivations, not 34 unique host requests |
| Separate CRS CI cell, SPOE compatibility route | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; this is not HTX acceptance |

The retained evidence contains eight selected core cases with PASS, bound rule and transaction events, alternative status 429, Phase-4 Safe/EOS observations, and a real first-byte observation. Three transactions were started, finished, and destroyed; unexpected engine errors were zero. This is a manual review of the artifacts, not a passing execution of the complete aggregate or core checker. The Phase-2 host probe uses a fixed-length body; its existing contract permits zero or one upstream request. A real chunked deny guaranteeing zero backend contact and inspection of decompressed responses remain open. The separate CRS CI cell passed one selected case on the SPOE compatibility route; it supplies no HTX runtime acceptance.

## Case coverage and retained evidence

The native subset belongs to `core-20261215T1225Z-506f8e06-f24b1` on Parent `506f8e06` and Framework `24b1af6e`; its local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/`. Twelve source cases passed on the host. Eight selected core cases were identified through rule and transaction receipts. The 34 normalized PASS rows include aliases and derived rows, so these 12, eight, and 34 counts overlap and do not describe 54 distinct requests. Four catalog rows were not applicable; 132 selected extended cases were not executed. The 11 synchronized-upstream behavior tests protect the first-byte observation window by waiting for daemon readiness.

**Remaining acceptance:** all applicable HTX catalog cases and finalized validation, a real chunked Phase-2 deny with zero backend contact, and a compressed-response inspection contract.
