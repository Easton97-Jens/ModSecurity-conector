# Traefik Connector

**Language:** English | [Deutsch](traefik.de.md)

## Start here

Traefik exposes two logical profiles. `traefik-native-uds` is the direct
native middleware route with a local private engine service.
`traefik-forwardauth` uses forwardAuth for request phases and requires its
private response observer for P3/P4.

Start with the [Traefik examples](../../examples/traefik/README.md), normally
the `safe` native-UDS bundle. Keep UDS directories and service endpoints
private, and do not treat forwardAuth alone as a full response-capable route.

## Overview

Traefik uses the selected <code>native-traefik-middleware</code> route: a local
plugin/middleware path with a private UDS Common/libmodsecurity engine service.
The retained forwardAuth service is a separate compatibility path. This guide
describes the selected HTTP/1.1 P1--P4-safe boundary and does not claim
production readiness, CRS completeness, complete protocol coverage, strict
late abort, first-byte behavior, no-full-response-buffering, or a complete
matrix.

## Architecture and ownership

The native middleware owns Traefik-shaped request/response handling,
ResponseWriter behavior, plugin lifecycle, and UDS client interaction. The
local engine service owns bounded per-transaction protocol framing and explicit
finish/destroy handling. Common owns neutral runtime configuration, engine
calls, limits, decisions, and payload-safe events; it does not own Traefik
objects or commit semantics.

| Lifecycle area | Selected native responsibility | Boundary |
| --- | --- | --- |
| P1/P2 | Map the selected request path to a private engine session | Body mode and host behavior remain profile-specific |
| P3 | Process response headers before/at the host writer boundary | Actual writer commitment controls intervention options |
| P4 | Process bounded response ranges with a conservative post-commit outcome | Selected safe outcome is <code>log_only</code> |
| Service cleanup | Finish/destroy exactly one transaction per selected request | Focused source tests are not a host traffic claim |

### Request body before the Phase 2 verdict

Per the [request-body hold policy](request-body-hold-policy.md), the
blocking bundles select the experimental
[pre-upstream Phase 2 hold](../../connectors/traefik/native_middleware/README.md)
by default: the middleware spools inspected bytes
(<code>requestHoldDirectory</code>) and replays them only after a P2
allow, so a P2 deny leaves the upstream with zero body bytes. It does
not support protocol upgrades or CONNECT. Without the hold setting —
the <code>off</code> and DetectionOnly deployments — every inspected
chunk is forwarded to the reverse proxy before the P2 verdict, which
falls when the request reaches EOF; with chunked bodies, or an EOF
separated from the last chunk, the upstream can therefore receive the
complete body first.

Nonterminal informational responses (100--199 except 101) are forwarded without
consuming request EOS/P2, final P3, or the final headers-sent/commit state.
The final response's actual status and headers are evaluated once by P3 before
commitment, including headers added only after an informational response.
Header limits still apply to informational responses. A final P3 denial or
redirect suppresses the upstream body; the middleware may send its own rejection
body. This requires no full-response buffering. 101 Switching Protocols retains
the existing final-header/upgrade behavior; a successful Hijack transfers
connection ownership and does not synthesize HTTP response EOS.

## Build

Use [the Traefik compiler guide](../build/compilers/traefik.md) for selected
build/service/runtime component procedures. The code-adjacent
[Traefik source guide](../../connectors/traefik/README.md) and
<code>connectors/traefik/native_middleware/</code> document the local source
layout. Unit/build/self-test stages remain separate from a real host run.

## Configuration

The complete static/dynamic/native-plugin/Common Runtime configuration surface,
defaults, placeholders, and forwardAuth compatibility fields are in the
[Traefik configuration reference](../../examples/traefik/configuration-reference.md).
The selected native UDS route and forwardAuth have different response
visibility; do not promote a forwardAuth request result as native P3/P4 proof.

### Request headers with forwardAuth

**ModSecurity checks only the headers that Traefik forwards to this service.**
The shipped forwardAuth examples do not set `authRequestHeaders`, so Traefik
forwards all of them. If you set this list, rules for headers that it does not
name, for example `User-Agent` or `Cookie`, never match, and no error appears. This
also affects many CRS rules. Forwarded cookies and credentials reach the
authorization service, so keep it on loopback. The native UDS route sees all
request headers.

`forwardAuth` is a restricted variant. It does not support Strict, it checks
request bodies only up to `maxBodySize`, and it needs the observer plugin for
phases 3 and 4. The plugin checks the identity of the companion process on Linux
and therefore needs `useUnsafe: true` in the static configuration. Use the native
UDS route when Traefik must behave like the other connectors.

## forwardAuth logical response companion

The <code>forwardAuth</code> request protocol cannot itself carry P3/P4. Its
authorization service transfers the same live Common/native transaction after
completed P1/P2 into a bounded, TTL-limited response companion (64 pending
handoffs, 128 entries and 30 s by default; see the
<code>response_companion_*</code> keys in the
[Common connector configuration](../../examples/common/common-connector-configuration.md)). It emits
one server-generated 256-bit opaque response handle, never a transaction ID,
connector ID, or host ID. The private MRC1 listener accepts that handle exactly
once, so all retained native state stays inside Common Runtime.

The supplied response-observer plugin and the
<code>traefik-response-observer-{static,dynamic}.yaml</code> artifacts make
forwardAuth plus its response observer one logical connector. The dynamic
chain is <code>forwardAuth -&gt; response observer -&gt; upstream</code> and permits
only <code>X-Msconnector-Response-Handle</code> from the authorization response.
The observer claims and strips that header before the upstream handler. It
sends P3 before the writer commits, P4 chunks/EOS after commitment, records
the actual host outcome, and releases or cancels deterministically. It uses
only a private UDS; the default companion path is below
<code>/run/modsecurity</code>, whose canonical owner-only <code>0700</code>
parent must be provisioned by the operator. There is no TCP fallback.

Missing, malformed, expired, duplicate, replayed, or unavailable handles are
fail-closed before upstream response commitment. A malformed MRC1 result,
deadline, or cleanup failure follows the same error/cancel path; TTL expiry
records timeout and destroys retained state. Post-commit disruptive engine
results are recorded as log-only because Traefik cannot retroactively rewrite
the response. The local plugin exposes neither <code>Unwrap</code> nor
<code>Hijacker</code>, avoiding a bypass around that boundary.

These files and their component tests are source-level evidence. A deployed
Traefik instance still requires plugin-load, configuration, and traffic
evidence before it is described as host-runtime evidence.

See the [shared transaction and phase contract](../../common/docs/transaction-phase-contract.md)
for the state machine and uniform decision policy.

## P1--P4 lifecycle and local engine service

The selected native host check stages the middleware in an isolated local-plugin
workspace, starts the private engine service, and records selected P1/P2/P3
and Safe P4 metadata. The service protocol is bounded and per transaction; it
does not establish global host behavior merely because its local self-test
passes.

| Question | Required evidence |
| --- | --- |
| Native host path | Plugin-load confirmation, selected traffic, and matching integration metadata |
| P3 | Response-header timing/commit metadata and actual visible result |
| Safe P4 | Original visible response, <code>log_only</code>, and post-commit metadata |
| Strict P4 | A separately proven host/client abort; not a configured service mode |

## Testing and evidence

Run only the target layer needed for the question: configuration, request-free
start, local service protocol, native middleware source tests, or selected host
traffic. Missing optional Traefik binaries remain blocked prerequisites. A
real host claim requires the selected run's result/event/effective-configuration
artifacts as described in [Testing and evidence](../testing-and-evidence.md).

## Operations and troubleshooting

Keep the service socket, runtime roots, component cache, and evidence roots
outside the checkout and private to the intended local run. Diagnose plugin
load, UDS service startup, request mapping, and writer commitment separately.
Do not expose engine-service control endpoints or secret-bearing configuration
in checked-in examples or logs.

## Limitations and compatibility

ForwardAuth is compatibility-only and has its own request-oriented boundary.
The selected native middleware remains evidence-scoped for P4 Safe; strict
abort/cancellation, first byte before EOS, full response-buffer properties,
HTTP/2/HTTP/3, and CRS claims require dedicated selected artifacts.

## Related references

- [Architecture](../architecture.md)
- [Configuration](../configuration.md)
- [Operations and security](../operations-and-security.md)
- [Traefik configuration reference](../../examples/traefik/configuration-reference.md)
