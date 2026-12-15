# Traefik native: executed tests and results, 2026-12-15

**Language:** English | [Deutsch](2026-12-15-traefik-native-test-results.de.md)

**Assessment base:** Parent `506f8e06bd5cf3ac401d14ae4617a8fa68d168a3`; pinned Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Candidate runs name their different Framework revision explicitly. The active inventory has 77 selectors and 100 cases; the offline inventory has 1,156 selectors and 2,644 expanded cases. These are repository-wide selections, not per-connector executed counts.

**Selected route:** `native-traefik-middleware`.

**Core run IDs:** `core-20261215T1053Z-506f8e06` (pinned Framework) and `core-20261215T1225Z-506f8e06-f24b1` (candidate Framework). Both aggregates exited 2; positive individual results retain their separate scope.

## Executed checks and result boundaries

**Traffic light: YELLOW.** The individual product build and staging of the Traefik 3.7.22 runtime binary passed. Neither six-route core attempt reached a Traefik host request. A later focused H1 run on the committed Framework candidate finalized successfully; the Parent still pins the older Framework and the six-route core remains open.

| Check executed | Result | Scope |
| --- | --- | --- |
| First core attempt | 0 host cases, BLOCKED | Run directory mode was 0755 instead of 0700 |
| Second candidate attempt | 0 host cases, BLOCKED with exit 77 | Explicit private `TRAEFIK_ENGINE_SOCKET_PARENT` was missing |
| Focused H1 run on exact Parent Framework pin | 7/7 host probe rows PASS; canonical finalizer FAIL | Private socket parent supplied; upstream receipt schema included streaming-rejection fields/events that the pinned validator rejected |
| Clean candidate H1 repeat `traefik-native-h1-20261215T1547Z-cfccc7` | Host producer and source-result checks PASS; cleanup finalizer FAIL | Framework `cfccc7f5`: the owner-only socket mode `0700` was rejected by an exact-`0600` validator |
| Committed-candidate H1 repeat `traefik-native-h1-20261215T1618Z-ca8026` | **11/11 finalized result rows PASS**, 0 failed, 0 blocked, exit 0 | Parent `506f8e06`, Framework `ca8026c6`; real source, cleanup and final evidence validation passed; `full_matrix_ready=false` |
| Separate H1 specialist run on pinned Framework `traefik-specialist-20261215T1725Z` | 4/4 observed transactions with expected status; PASS, exit 0 | Parent `506f8e06`, Framework `0bf377f8`; process stop, socket and workspace cleanup verified; `capability_promotion=not_permitted` |
| H1 basic host run on pinned Framework `traefik-basic-short-r2` | **2/2 cases PASS**, 0 failed/blocked/unexecuted, exit 0 | `allow_without_marker` (200) and `deny_header_marker_403` (403); real host and finalizer PASS; `full_matrix_ready=false` |
| Separate HTTP/2 Safe host run | 8/8 cases PASS | Acceptance source records Parent `d3297c2ebd282de189b5aba68e8c2627f3089b95`, pinned Framework `0bf377f8`, and a dirty Parent source worktree; real HTTP/2 native route in Safe mode |
| Separate CRS CI cell | 1/1 selected `crs_sqli_anomaly_block` case PASS | Parent PR head `25f1d992`; different evidence layer |

The focused H1 run supplied the required owner-controlled mode-0700 socket parent and obtained real host results. Framework `cfccc7f5` repaired the streaming-rejection receipt schema; its clean host rerun passed that stage but exposed the later cleanup socket-mode mismatch. Framework `ca8026c6` accepts only private socket modes `0600` or `0700`: two real-socket test variants and a negative other-access variant passed, the complete closure module passed 82/82, and direct replay of the retained real cleanup source passed. The clean real-host rerun on that commit then finalized 11/11 selected result rows with status PASS and exit 0. This qualifies the focused Traefik H1 candidate route, while `full_matrix_ready`, `production_ready`, and the six-route Parent acceptance remain false. Existing backend-receipt probes use fixed-length bodies, and one byte may reach the backend in the streaming case. A separate Hold test with real chunked wire and guaranteed zero backend receipt is missing. HTTP/2 success does not prove decompression and inspection of encoded responses.

## Case coverage and retained evidence

The eight HTTP/2 Safe probes are `wire-allow`, `p1`, `p2`, `p3`, `p4_allow`, `p4_safe`, `client_cancel`, and `upstream_reset`; local artifacts are under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/h2/traefik-safe-retry3/`. The pinned H1 producer run `traefik-native-h1-20261215T1410Z` has seven passing host probes, while its finalizer failed. The clean candidate's real cleanup source is retained under the local `runs/traefik/traefik-native-h1-20261215T1547Z-cfccc7/traefik-source/` tree. The accepted focused candidate result is under `evidence/no-crs-evidence/traefik/traefik-native-h1-20261215T1618Z-ca8026/result.json` in the same external task root. Seven pinned producer probes, eleven finalized candidate result rows, eight H2 cases, and one CRS case are separate, potentially overlapping counts.

The eleven finalized H1 candidate result rows (all PASS) are: `allow_without_marker`, `deny_header_marker_403`, `deny_with_alternative_status`, `deny_request_body_marker_403`, `deny_response_header_marker_403`, `phase4_deny_after_commit_log_only_safe`, `traefik_phase4_allow_sentinel`, `phase4_rule_observed`, `phase4_end_of_stream_evaluation`, `phase4_first_byte_before_response_end`, `phase4_no_full_response_buffering`.

The separate informational H1 specialist run `traefik-specialist-20261215T1725Z` on the pinned Framework observed `sec-traefik-native-001-103-deny` (403), `sec-traefik-native-001-control-deny` (403), `sec-traefik-native-001-103-allow` (201), and `sec-traefik-native-001-legitimate-followup` (201); all four matched their expected status. The result reports PASS and exit 0, with process stop, socket cleanup and workspace cleanup verified. The earlier execution of this selector in the offline selection blocked before host startup because `TRAEFIK_NATIVE_RUNTIME_ROOT` was omitted. The corrected direct run supplied an external private runtime root and the canonical `NO_CRS_RUN_ID`; no validation gate was weakened. Its evidence is under `/var/tmp/codex/ModSecurity-conector/runs/six-core-20261215/runs/traefik-specialist-20261215T1725Z/result.json`. These four specialist cases may overlap other observations and do not provide full-core acceptance; `capability_promotion=not_permitted`.

The additional pinned H1 basic run `traefik-basic-short-r2` needed a short private Unix socket path and completed after host permissions were corrected. Its normalized evidence at `evidence/no-crs-evidence/traefik/traefik-basic-short-r2/result.json` under the same external task root confirms 2/2 PASS, `source_statuses=["PASS"]`, and exit 0. Both cases overlap the candidate H1 run; the pinned basic run does not establish six-route core acceptance or a Hold zero-backend receipt.

**Remaining acceptance:** integration of the Framework repair into the Parent and a passing six-route core, a real chunked Hold test with zero backend delivery, and compressed-response inspection evidence.
