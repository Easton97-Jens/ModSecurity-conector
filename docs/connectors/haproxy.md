# HAProxy Connector

**Language:** English | [Deutsch](haproxy.de.md)

## Current status — 2026-12-15

🟡 **Yellow:** The pinned 2026-12-15 HTTP/1.1 basic host run passed 2/2
selected cases. This assessment makes no HTTP/2 runtime claim for the selected HTX route. The central
[readiness report](../../reports/current/readiness.md) remains open because
neither six-connector core run passed. The [detailed test report](../../reports/testing/2026-12-15-haproxy-htx-test-results.md)
lists executed counts and their limits. Complete chunked Phase-2 backend
receipts across all routes and compressed-response inspection remain open.

## Overview

HAProxy uses the selected <code>native-htx-filter</code> route with the
repository overlay. It is the selected HTTP/1.1 P1--P4 Safe reference. This
guide does not claim production readiness, CRS verification, complete protocol
coverage, a complete matrix, first-byte proof, no-full-buffer proof, or strict
late behavior for every case.

## Architecture and ownership

The native route owns HTX filter registration, HAProxy process/build glue, HTX
message translation, pre-commit reply mapping, and host lifecycle. Common
provides neutral config/default/merge/validation semantics, parser contracts,
mapping contracts, limits, metadata-only events, rule identifiers, and
redaction helpers. It does not own HAProxy frame handling or process state.

| Lifecycle area | Selected native HTX responsibility | Boundary |
| --- | --- | --- |
| P1 | Process request metadata before an eligible local reply | A reply is only evidence for its selected case |
| P2 | Process the selected request-body probe at request EOS | It does not prove general incremental request forwarding |
| P3 | Process response headers before forwarding the selected upstream header response | Preserve the actual host-visible response |
| P4 | Borrow bounded response chunks and finish at HTX EOS | Safe result is explicitly <code>log_only</code> |
| Events | Write payload-free metadata | Do not turn metadata into a transport claim |

### Request body before the Phase 2 verdict

The selected native HTX route is forward-first: each request-body slice is
released to the upstream at its received length while P2 completes at
message end, so a P2 block can only abort the exchange afterwards. The
[bounded request blocking](#bounded-request-blocking)
mode holds the request until P1/P2 complete; it requires the request to
fit the host buffer and is not a disk-spooling mode.

## Build

Use [the HAProxy compiler guide](../build/compilers/haproxy.md) for the
selected HTX overlay, source inputs, build roots, and configuration checks.
The [HAProxy source guide](../../connectors/haproxy/README.md) remains the
code-adjacent entry point. Compile/link checks are not runtime evidence.

## libModSecurity binding compatibility

The shared binding supports `libModSecurity >= 3.0.14`, with `3.0.14` as the
minimum public C API baseline. It compiles and links the required baseline API
against one explicitly selected matching header/library pair. A declaration or
library mismatch fails with a baseline-API diagnostic; the optional
`msc_get_rules_messages_rule_ids` API is never the reason a valid `3.0.14`
baseline is rejected.

The optional API is enabled only after its exact declaration compiles and its
symbol links against the same pair. The resulting compile-time capability is
used consistently by the independent SPOP and native HTX builds. Without it,
a bounded Rule ID may be recovered from an intervention log for diagnostics;
otherwise `rule_id=0` is an explicit unavailable-metadata value. Disruptive
state, status, redirect/deny action, cleanup, and all host enforcement continue
to derive from `msc_intervention`, never from Rule-ID metadata. The code-adjacent
[compatibility contract and commands](../../connectors/haproxy/README.md#libmodsecurity-compatibility-contract)
describe the exact probes, `paths.env` feature state, and separate validation
targets.

## Configuration

The complete native HTX syntax and separated SPOE/SPOP compatibility entries
are in the [HAProxy configuration reference](../../examples/haproxy/configuration-reference.md).
Host filter configuration, Common Runtime key/value settings, and ModSecurity
Engine rules remain separate layers.

## HTX payload-append failure policy

The HTX binding treats a native body-append result as successful only when its
adapter returns `0` (which requires the underlying C API to report exact
success). Any other result means that the current borrowed HTX slice is no
longer certified as inspected. The filter aborts only the affected transaction
and returns `-1` to HAProxy; it must not return the positive slice length and
thereby authorize an uninspected pass-through.

| Failure class | Fail mode and host action | Event evidence | Cleanup and subsequent request |
| --- | --- | --- | --- |
| Request body append failure (V10, pre-commit) | Fail closed. HAProxy receives `-1`; the retained HTTP/1.1 HAProxy `3.2.22` control observed `400` and zero backend dispatches. | No dedicated structured connector-error event is emitted for this native callback failure. The payload-free evidence is the client status, zero upstream count, and retained host receipt. | The transaction is aborted once. The same HAProxy process accepted a one-byte POST Allow control with `200`; both task-owned listeners were absent after cleanup. |
| Response body append failure (V11, response path) | Fail closed at the transport boundary. HAProxy receives `-1` and terminates only the affected response stream. Where response handling has begun, no synthetic replacement HTTP status is promised. The retained control observed no HTTP response (`000`) and `curl_exit=52`. | No dedicated structured connector-error event is emitted for this native callback failure. The payload-free evidence is the client transport result, one upstream fault request, and retained host receipt. | The transaction is aborted once. The same HAProxy process accepted a HEAD Allow control with `200`; both task-owned listeners were absent after cleanup. |

This is a documented HTX-specific safety decision: a `ProcessPartial`-derived
native append failure is terminal for the borrowed slice because this binding
cannot certify inspection of it. It does not silently select the different
semantics of another connector. The retained bounded run is
`haproxy-htx-append-failure-20260825T131500Z`, SHA-256
`12e4d30c68ff46f45f2f8481d810eb53099f6512f384520e3942fadb0434da9c`; it proves
these V10/V11 HTTP/1.1 cases only, not HTTP/2, HTTP/3, reload, a full FD audit,
or the complete failure matrix.

## P1--P4 lifecycle and Safe boundary

The selected native host smoke can observe P1, P2, P3, and P4 through the HTX
route. P1/P3 may issue an eligible pre-commit local reply. P2's selected
one-block probe records its own observed upstream count but does not establish
a general forwarding or buffering property. P4 Safe preserves the original
response and records <code>host_action=log_only</code>; P4 Strict remains
<code>host_action=not_attempted</code> unless a selected run supplies separate
host/client evidence.

| P4 question | Required observation |
| --- | --- |
| Rule observed | Native HTX P4 rule metadata and selected run/profile |
| Safe late result | Original visible response plus recorded <code>log_only</code> action |
| Strict late result | Explicit host action and client/transport evidence, not a legacy sample |
| Streaming/first-byte property | Dedicated source and transport artifacts for that property |

## Logical SPOE/SPOP response companion boundary

The separate SPOE/SPOP process can own the request-side P1/P2 transaction, but
its request protocol does not carry the HTX response-body stream or response
EOS. The repository therefore models response processing as one logical
transaction across two host components: SPOP creates a bounded opaque
`response_handle` after P2, and the native HTX filter uses the private response
companion to claim that handle, process P3, pass bounded P4 chunks, and close
P4 at HTX EOS. Missing, expired, malformed, or unclaimed correlation must
fail closed and clean up the transaction; it must not silently become a
request-only result.

The repository-native combined harness builds the current MRC1-v3 SPOP agent
and HTX overlay. Earlier local evidence for ordered P1/P2 acknowledgement, P3
claim, P4 DATA/EOS, cancellation, TTL, missing-correlation and cleanup remains
bound to its recorded source/protocol pair. It does not qualify the new v3
terminal paths or a broad deployment. Production activation remains explicit: the private companion
socket, matching uid/gid, and bounded response-body limit are mandatory. The
default `response-companion=none` compatibility path continues to reject
response-body activation because it cannot transport response EOS. The selected
native HTX route above remains independently available.

The native P2 snapshot records `status`, `eos_seen`, `body_bytes_seen`,
`body_bytes_inspected`, and `body_truncated` from the transaction owner.
`body_bytes_inspected` comes from the native request-body length measured after
successful P2. With `ProcessPartial`, the decision remains Allow; the shorter
inspected prefix and `body_truncated=true` preserve the partial inspection.
The SPOP agent writes these observations into its decision-log row before handing the
response handle to the companion. A healthy request therefore has explicit
native P2 evidence even when no rule intervenes. These counters describe
engine processing; they do not prove upstream forwarding order or host
buffering. A fresh source-bound host run and canonical admission are still
required to qualify the selected case.

The companion requires MRC1 v3 on both peers, with exact version matching and
no v2 fallback. The typed Reject marker is accepted only from a validated
native Phase-4 deny decision with status 403 and a `BODY_LIMIT` cause;
contradictory metadata remains fail-closed. Typed native response-body Reject
stops output even in Safe or Off. A healthy Strict rule intervention requests the native stream abort
without inventing a connector error. Both clean paths require successful
terminal RELEASE/close; release failure, timeout or disconnect remains a
technical failure. The action log records the requested native action, while
actual incomplete response framing, client termination and a healthy subsequent
request require a fresh source-bound host run. Earlier harness results do not
qualify the new v3 Strict/Reject paths.

### SPOP request-ID byte boundary

The SPOP `request_id` is a correlation key, not a display string. The runtime
validates its original length-delimited bytes before copying it into a C string.
Empty, embedded-NUL, control-byte, non-ASCII, and overlong values are rejected;
for example, `A\0X` can never collapse to `A` and address the same transaction
cache slot. A nonempty printable-ASCII ID, including the normal UUID form,
remains accepted. A malformed `request_id` fails the notification extraction
and does not create, replace, or claim a transaction.

## Historical SPOE/SPOP compatibility

The files under <code>examples/haproxy/compatibility-spoe/</code> are
historical request/header compatibility examples. They are not the logical
response-companion bridge described above and are not the selected native HTX
route. In particular, their `http-response send-spoe-group` examples do not
transport response-body chunks or response EOS. They must not be used to
claim native HTX behavior, P4 response-body handling, Safe/Strict late
behavior, first-byte behavior, or no-full-response-buffer behavior.

## Testing and evidence

Use <code>make check-config-haproxy</code> for the selected configuration and
the relevant full-lifecycle target for a real host run. Inspect run-scoped
result records, HTX/host observations, effective configuration, and
metadata-only events. The status vocabulary and promotion boundary are in
[Testing and evidence](../testing-and-evidence.md).

## Operations and troubleshooting

Use explicit externally writable build/runtime/evidence roots. For a native
configuration issue, verify the selected HTX overlay and host configuration
first. For an intervention question, distinguish requested WAF action from the
actual HAProxy host action and visible client outcome.

## Request scope, HTTP version, and queued Strict output

The standalone SPOP authorization route selects a finite P1/P2 transaction
before native allocation and finishes that scope explicitly. A response-enabled
route retains its full P1--P4 contract. Missing or incomplete samples remain
fail closed; request-only success supplies no response-phase evidence.

The internal request structure requires the actual `http_version` token
(`1.0`, `1.1`, or `2.0`). The SPOP decoder, mapper, native URI call, and HTX
snapshot preserve that value. Missing, unknown, or conflicting versions are
rejected before native transaction allocation. Rebuild all internal consumers
after this structure change. Version admission alone does not establish that
every HTTP/2 framing or sample mapping is supported.

For a post-commit Strict intervention, the HTX filter erases queued response
HTX/channel data, aborts the affected stream, and returns a negative filter
result so HAProxy cannot subsequently advance the rejected slice. Safe retains
its own behavior. Bytes already delivered cannot be withdrawn. Component tests
cover queued sizes and adjacent-stream isolation; actual mux output, client
bytes, and decision ordering require a fresh host run on the integrated build.
The change record records those evidence limits explicitly.

## Limitations and compatibility

Native HTX and historical SPOE/SPOP are distinct integrations. Do not combine
their directives, evidence, or limitations. No path here establishes broad
streaming, full response-body, strict abort, CRS, or production claims without
the matching selected host artifacts.

## Related references

- [Architecture](../architecture.md)
- [Configuration](../configuration.md)
- [Operations and security](../operations-and-security.md)
- [HAProxy configuration reference](../../examples/haproxy/configuration-reference.md)

### Bounded request blocking

For a direct native HTX filter, set `option http-buffer-request` in the
section configuring the filter and add `request-body-mode buffered` to
the `filter modsecurity-htx rules-file …` line. Per the
[request-body hold policy](request-body-hold-policy.md), the blocking
example bundles (`safe`, `strict`, `all`) select this mode by default; the
SPOP/response-companion route and the non-blocking `off`/DetectionOnly
deployments keep the streamed mode.

The mode evaluates P1 and P2 before releasing the request. HAProxy
may stop waiting when its HTX buffer fills; the filter therefore requires
an actual end-of-message and fails closed on incomplete input rather than
releasing it. Requests must fit the host buffer including HTX overhead.
This is not a disk-spooling mode for large uploads. P3 still evaluates
before response commit, and P4 still inspects the streamed response.

The gate rejects a native retained byte count shorter than the received body
(including `ProcessPartial`). Retention does not prove that the configured
rules actually inspect or enforce the body. Use only a verified blocking
ruleset with `SecRuleEngine On`, `SecRequestBodyAccess On`, and
`SecRequestBodyLimitAction Reject`; rules must not switch off inspection
or enforcement at runtime. Off and DetectionOnly are not blocking profiles.
