# Patched lighttpd: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-lighttpd-patched-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `patched-native-lighttpd`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual build of the patched host and module and the targeted chunked/receipt test passed. The complete protected core runtime remained inaccessible on this host.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | 0 host cases, BLOCKED | Protected starter requires real non-root UID/GID |
| Separate non-root attempt | 0 host cases, BLOCKED | Host denies `/proc/self/uid_map` with `Operation not permitted` |
| Second candidate attempt | 0 host cases; no finalized result | `ALLOW_RUNTIME_DOWNLOADS=1` and `ALLOW_RUNTIME_BUILDS=1` were missing during provisioning |
| Real Phase-2 chunked/backend-receipt run | 6/6 cases PASS | Deny before/after EOS without backend delivery; Allow with exactly one delivery |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; separate from the protected No-CRS core |

The six targeted cases establish the requested chunked/receipt property for this route, but do not cover every lifecycle, protocol, or active inventory case. The next core run requires the authorized build/download variables and a host that permits the protected namespace preparation. Protection requirements remain intact. This assessment claims neither HTTP/2 evidence for lighttpd nor decompression of compressed responses.
