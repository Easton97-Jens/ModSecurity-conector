# Native Traefik streaming middleware source

**Language:** English | [Deutsch](README.de.md)

This is a repository-owned Go package shaped for Traefik's Go middleware
entry points: `CreateConfig`, `New`, and `ServeHTTP`. `New` has the required
`(http.Handler, error)` signature, and `.traefik.yml` records plugin metadata
and test data. It uses only the Go standard library; Traefik supplies the next
`http.Handler` when it loads a plugin. The full-lifecycle runner stages this
package below a pinned Traefik local-plugin workspace; it does not replace the
existing C `forwardAuth` compatibility service or alter its capability
declaration.

## What the source does

- wraps the request body so reads are capped to `maxRequestChunkBytes` and sent
  synchronously to a per-request `Transaction` seam; before response-header
  evaluation it drains any unread body through that same path to request EOS;
- enforces `requestBodyIdleTimeoutMillis` independently of the engine timeout; an idle or cancelled body fails closed before
  response headers are committed and its owned source is closed;
- forwards all bounded request chunks to the engine without an aggregate size
  policy. A supplied legacy `maxRequestBodyBytes` value is rejected explicitly;
- wraps the response writer, evaluates response headers before commitment, and
  slices every `Write` into `maxResponseChunkBytes` callbacks before forwarding
  each slice;
- implements `http.Flusher`, `http.Hijacker`, `http.Pusher`, `io.ReaderFrom`,
  and `Unwrap`; `ReadFrom` keeps the wrapped writer's fast path after one
  bounded first chunk;
- keeps only metadata and byte/chunk counters in `Summary`, never a complete
  request or response body;
- in the default Safe mode, treats a disruptive result after response commitment as `log_only`; it does
  not synthesize a changed status, reset, or client-abort claim.

The engine shape is fail-closed by default: an omitted `engineMode` selects
`uds`, and `New` requires a valid private Unix-domain-socket path before it can
reach the persistent Common/libmodsecurity engine service. The selected host
runner supplies a private socket and run-local event path. The checked-in
dynamic example names an expected private runtime path but does not materialize
or reuse a socket object. The production plugin constructor accepts only
`engineMode: uds`; it rejects an always-allow passthrough selection before a
handler is created. The injected engine seam is package-private test code, not
an operator-facing configuration path. The package proves targeted P1--P4 host
behavior without promoting a capability, CRS completeness, Safe/Strict, or
production readiness.

The Go client validates the socket path lexically and bounds every frame, but
does not claim portable peer-credential authentication. On platforms where
the host requires a distinct service identity, the runtime must enforce that
identity through the private socket parent and deployment permissions; adding
an OS-specific `SO_PEERCRED` check requires an explicit supported-platform
contract and is not implied by this package.

The UDS protocol rejects unknown engine actions instead of relabelling them as
an HTTP denial. It reports a disruptive outcome only after the actual
`ResponseWriter` write succeeds. After response commitment a genuine rule
intervention following healthy Phase-4 completion in Safe mode is `log_only`; it does not
synthesize a changed status, reset or client-abort claim. Native Reject and
technical/API/audit errors are excluded. Failure confined to optional late
Safe event logging does not abort the response or replace native audit/cleanup;
see the [shared transaction contract](../../../common/docs/transaction-phase-contract.md#optional-late-safe-rule-events).

## UDS cancellation, timeout, and cleanup boundary

Each `ServeHTTP` transaction owns one private UDS connection; it is never
reused by a following request. Every exchange applies the smaller of the
configured engine timeout and the request-context deadline. A context
cancellation shortens the connection deadline immediately, unblocks a pending
read or write, and joins its watcher before the call returns. A timeout,
cancellation, peer reset, invalid result, or incomplete result discards the
connection, closes its FD, and marks only that transaction terminal so no
partial frame can be reused. `Close` is idempotent even when an earlier
exchange already discarded the connection.

Before a response is committed, the middleware turns an engine-exchange error
into its closed HTTP 500 path. A canceled host request may already have lost
its response channel, so the connector does not invent a client-visible
status or an upstream-reset event. After commitment, engine-exchange errors abort the incomplete host stream;
a disruptive decision follows the selected Safe or Strict policy below.
A fresh request opens a new UDS session and keeps normal allow/block semantics.

## Local source checks

```sh
make -C connectors/traefik test-native-middleware
make -C connectors/traefik build-native-middleware
```

The build script runs `go test ./...`, `go vet ./...`, and (for `build`) `go
build ./...`. It writes only a compile report outside the checkout, defaulting
to `$BUILD_ROOT/traefik-native-middleware/build.txt`. It does not install a
Traefik plugin, start the persistent engine, call Common/libmodsecurity, or
write runtime evidence.

## Bounded UDS parser fuzzing

`FuzzUDSFrameAndResult` exercises the custom UDS frame reader and result parser
with truncated, malformed, allow, deny, and redirect seeds plus arbitrary
bounded frames. It uses an in-memory reader only: it does not open a socket,
start the engine, or invoke CGo/Common. A malformed frame must return an error
without a panic; each successfully parsed frame must round-trip to its consumed
bytes unchanged (additional stream frames may follow), and a successfully parsed
result must have a recognized action.

Run the same bounded control from this module directory:

```sh
GOTOOLCHAIN=local go test -mod=readonly -run='^$' -fuzz='^FuzzUDSFrameAndResult$' -fuzztime=15s -parallel=1 .
```

The `traefik-go` CodeQL job runs this control with the same 15-second,
single-worker bound. It is source-level parser evidence, not Traefik host-
runtime or capability-promotion evidence.

## Configuration boundary

`../config/traefik-native-middleware-static.yaml` and
`../config/traefik-native-middleware-dynamic.yaml` are matching local-plugin
and File Provider shapes for an operator-created registration named
`modsecurityNative`. They are deliberately separate from the selected
`../config/traefik-forwardauth-dynamic.yaml`. The
`full-lifecycle-traefik-native` host target independently stages an equivalent
disposable workspace, builds and starts the local engine service, and asserts
plugin loading in the pinned host. It does not reuse these checked-in reference
files or a shared engine socket. An operator deployment must still stage the
module under the local-plugin workspace used by its installed Traefik release.
The probe is not deployment or capability-promotion evidence.

## Opt-in Strict late response policy

`phase4Mode` accepts `off` (the default), `safe`, or `strict`; unknown values fail
configuration. Off keeps native Phase-4 inspection and the existing precommit
intervention and committed-response `log_only` paths. Safe retains the
committed-response `log_only` acknowledgement for a healthy rule intervention.
Strict marks the response incomplete, closes the transaction
UDS connection and escapes through `http.ErrAbortHandler` when a disruptive
Phase 4 decision arrives after commitment. The native `net/http` host owns the
resulting transport abort. The middleware records `strict_abort_requested` in
its close summary; it does not acknowledge a fabricated completed abort to
Common. A host qualification must independently observe the protocol reset,
rule/transaction mapping, native cleanup and concurrent stream isolation.
The explicit Framework native H2 acceptance runner exercises the real Yaegi
plugin over verified TLS with a held peer and same-connection follow-up.
The current Traefik ReverseProxy commits response headers after P3 and before
P4 body inspection. Its libmodsecurity P4 rule is evaluated at response EOS;
therefore the tested streaming proxy route has no real P4 body deny before
commit. A synthetic writer test covers that branch only. A P4 precommit host
claim requires a separate delayed-commit route and host/Wire evidence.

## Pre-upstream Phase 2 hold (experimental)

Per the
[request-body hold policy](../../../docs/connectors/request-body-hold-policy.md),
the blocking example bundles select the hold by setting `requestHoldDirectory`
to an absolute, private (0700), dedicated and quota-managed directory
accessible to Traefik. With this unset, request streaming is unchanged and
the deployment must be non-blocking (off or DetectionOnly). With it set, the
native middleware inspects the body
to completion before calling the application handler and replays the accepted
bytes from a temporary file. Up to eight body-bearing requests may hold a
slot per middleware instance; exhaustion and storage or inspection errors
stop the request instead of falling back to streaming. Use a disposable
test environment. Keep real request data out of diagnostic logs and use a
quota and crash-cleanup policy for the dedicated volume.

Use a blocking engine with `SecRuleEngine On`, `SecRequestBodyAccess On`
and `SecRequestBodyLimitAction Reject`; do not use partial inspection,
DetectionOnly, or rules that override these constraints. The UDS protocol
does not attest effective runtime rules or distinguish an allow after partial
inspection. This option gates on the received verdict, not on independent
proof of what the engine inspected.

P3 still precedes final application response commitment. P4 keeps the
existing incremental path; a late decision cannot retract sent bytes.
Host-level validation of this experimental mode remains outstanding.

Protocol upgrades and CONNECT are not supported with request holding.
