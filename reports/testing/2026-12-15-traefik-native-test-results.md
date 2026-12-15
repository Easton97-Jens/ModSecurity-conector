# Traefik native: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-traefik-native-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-traefik-middleware`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build and staging of the Traefik 3.7.22 runtime binary passed. Neither six-route core attempt reached a Traefik host request. A later focused H1 producer ran real host probes but did not pass final validation.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | 0 host cases, BLOCKED | Run directory mode was 0755 instead of 0700 |
| Second candidate attempt | 0 host cases, BLOCKED with exit 77 | Explicit private `TRAEFIK_ENGINE_SOCKET_PARENT` was missing |
| Focused H1 run on exact Parent Framework pin | 7/7 host probe rows PASS; canonical finalizer FAIL | Private socket parent supplied; upstream receipt schema included streaming-rejection fields/events that the pinned validator rejected |
| Separate HTTP/2 Safe host run | 8/8 cases PASS | Real HTTP/2 native route in the selected Safe mode |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `ec7d5722`; different evidence layer |

The focused H1 run supplied the required owner-controlled mode-0700 socket parent and obtained real host results. Its finalizer rejected the streaming-rejection receipt shape; that validator contract needs a narrowly checked repair before a canonical claim. Existing backend-receipt probes use fixed-length bodies, and one byte may reach the backend in the streaming case. A separate Hold test with real chunked wire and guaranteed zero backend receipt is missing. HTTP/2 success does not prove decompression and inspection of encoded responses.
