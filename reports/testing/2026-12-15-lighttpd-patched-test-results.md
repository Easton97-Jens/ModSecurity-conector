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
| Stock sidecar build parity | Byte-identical 331,256-byte binaries from 67 source files | Build-layer check; separate from patched-host runtime |
| Stock sidecar loopback contract repeat | 40 methods: 39 PASS, 1 FAIL with four failed subtests | Strict sticky-directory ownership under `/var/tmp/codex` rejected the service UID |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; separate from the protected No-CRS core |

The six targeted cases establish the requested chunked/receipt property for this route, but do not cover every lifecycle, protocol, or active inventory case. The next core run requires the authorized build/download variables and a host that permits the protected namespace preparation. Protection requirements remain intact. This assessment claims neither HTTP/2 evidence for lighttpd nor decompression of compressed responses.

## Case coverage and retained evidence

The six matched patched-host cases show deny before and after EOS with zero backend delivery and allow with exactly one delivery. They are selected-route runtime evidence, separate from the stock-sidecar contract. The stock binary byte comparison followed a correction to the split builder's link order; it proves build parity only. The stock-sidecar repeat ran 40 methods: 39 passed and `test_supplied_argv_profiles_start_as_unprivileged_service_uid` failed in all four `all`/`off`/`safe`/`strict` subtests. The launcher correctly rejected a root-owned child of sticky `/var/tmp` for the unprivileged service UID. The retained log is `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/logs/lighttpd-stock-sidecar-prefix-rerun.log`. The four failed subtests belong to one failed method, so the count is 39/40 methods.

**Remaining acceptance:** a host supporting the protected namespace setup, service-owned safe external runtime paths, and a finalized selected-route core. Neither the binary comparison nor the stock-sidecar failure can substitute for that runtime evidence.
