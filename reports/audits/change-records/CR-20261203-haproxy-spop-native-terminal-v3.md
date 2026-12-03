# Change Record: CR-20261203-haproxy-spop-native-terminal-v3

**Language:** English | [Deutsch](CR-20261203-haproxy-spop-native-terminal-v3.de.md)

Local source/documentation checkpoint; runtime and delivery qualification remain outstanding.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-haproxy-spop-native-terminal-v3 |
| Date (UTC) | 2026-12-03 |
| Base revision | `f823be9541d053afcb82980caba2ecdd8ab89de7` |

## Motivation and problem statement

The HAProxy response companion classified healthy Strict terminal interventions as connector errors and did not preserve the native response-body-limit type in MRC1 results. This prevented a clean distinction between policy intervention and technical failure.

## Acceptance criteria

Preserve native response Reject through a closed typed result; require MRC1 v3 on all peers without fallback; stop HAProxy output for Reject in every mode; retain technical RELEASE/close failures; document independent host/wire evidence requirements and sibling limitations.

## Implementation decision and rationale

RESULT payload byte 3 bit 0 carries only a successful native response-body Reject on RESPONSE_EOS or OUTCOME, with DENY/403, no error, and empty rule/redirect fields. Unknown or contradictory fields fail closed. Exact v3 matching rejects older peers before an untyped decision can be misclassified. HAProxy clean Strict/Reject action logging follows successful terminal cleanup; technical failures remain errors. Envoy/Traefik Go peers use v3 and reject unsupported typed results as protocol errors.

## Changed files

Product sources: `common/runtime/response_companion_client.c`, `common/runtime/response_companion_client.h`, `common/runtime/response_companion_protocol.h`, `common/runtime/response_companion_transport.c`, `common/runtime/response_companion_transport.h`, `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`, `connectors/envoy/ext_proc/internal/responseobserver/protocol.go`, and `connectors/traefik/response_observer/observer.go`. Documentation pairs: `common/docs/transaction-phase-contract`, `connectors/haproxy/README`, `docs/connectors/haproxy`, `connectors/traefik/response_observer/README`, and `connectors/envoy/ext_proc/README`. Reusable C/Go regression fixtures are maintained separately in Framework; the Parent gitlink is not part of this source slice.

## Commands executed

The checked-in creation tool was executed through `rtk bypass` with the selected Framework-owned interpreter and explicit Parent/Framework import context: `ci/tools/new-change-record.py create --name haproxy-spop-native-terminal-v3 --base-revision f823be9541d053afcb82980caba2ecdd8ab89de7 --date 2026-12-03`, exit 0. Initial attempts lacking one or both Framework import paths failed before creation and were corrected. The current Framework bilingual checker's `ordinary_pair_errors()` was then applied only to these five edited documentation pairs and this Change Record pair: six pairs passed with exit 0 (structure only). Full-repository documentation/link checks are left to the main agent because this worker reads only the previously scanned assigned material.

## Security impact

Response size/content can trigger a native limit. The private MRC1 boundary preserves its type and rejects unknown flags, inconsistent status/operation/text and old protocol versions. A stream-abort request does not manufacture observed client transport state. Technical terminal cleanup failures remain visible. No enforcement bypass is claimed by this classification fix.

## Runtime evidence

This record claims source and focused component behavior only. Earlier harness evidence remains bound to its recorded source/protocol pair. Fresh native HAProxy Strict/Reject host, raw client, follow-up, cleanup and retained-original evidence for the final source pair is still required.

## Known limitations

MRC1 v3 requires coordinated observer/listener upgrades; v1/v2 peers fail closed. Envoy/Traefik Go response observers intentionally reject typed native response Reject and are not qualified for a clean Reject host outcome. Already forwarded bytes cannot be recalled.

## Remaining risks

The new terminal paths require independent source review, current-source native builds and host/wire execution. A successful component test does not prove downstream truncation or stream isolation. The starting base revision is recorded above; any master forward merge requires renewed validation.

## Checks not run and rationale

Fresh native HAProxy host acceptance, the full transport threaded runtime, final-source CI/SonarQubeCloud zero-new-issue checks and master integration are not claimed here; they belong to the subsequent source-bound delivery and runtime milestones.

## Final diff and review status

Changes are local and uncommitted at this documentation checkpoint. Independent review, current base integration, PR creation and delivery gates remain with the main agent. No commit SHA, PR number or merge result is invented.
