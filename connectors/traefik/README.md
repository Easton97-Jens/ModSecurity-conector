# Traefik Connector

**Language:** English | [Deutsch](README.de.md)

Automatic tests select only
[config/testing/active-cases.json](../../modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json), with
at most 100 expanded behavioral cases project-wide.
<code>make -C connectors/traefik test-engine-service</code> selects the admitted
<code>traefik-python</code> group;
<code>make -C connectors/traefik test-native-middleware</code> selects
<code>traefik</code>. These aliases are not the complete old suites or profile
qualification. Retained broader smoke, self-test and native host campaigns
below require explicit <code>ON_DEMAND_TESTS=1</code>, a current additional
request and real toolchain/SDK/host prerequisites. The flag belongs in no
automatic default and does not reopen closed I12 campaigns. Native UDS and
forwardAuth/observer evidence remain separate.

Status: forwardAuth compatibility smoke plus a non-promoted native local-plugin host probe
Runtime status: targeted local Traefik/Common-runtime allow 200/block 403
Verification status: not_verified / connector-gap

The selected connector architecture is an external HTTP `forwardAuth` service.
`src/traefik_forwardauth_service_main.c` registers a Traefik host profile with
the connector-neutral Common runtime, while `traefik_modsecurity_mapper.c`
provides real thin mapper functions. It remains the selected path and does not
establish production readiness.

The repository build surfaces compile only repository-owned C code and shared
Common helpers:

- `connectors/traefik/metadata.c`
- `connectors/traefik/metadata.h`
- `connectors/traefik/src/traefik_build_starter.c`
- `connectors/traefik/src/traefik_decision_service.*`
- `connectors/traefik/src/traefik_modsecurity_mapper.*`
- `connectors/traefik/src/traefik_forwardauth_service_main.c`
- `connectors/traefik/response_observer/` (mandatory `forwardAuth` P3/P4
  local-plugin companion)
- `connectors/traefik/native_middleware/` (native local-plugin host source)
- shared helpers from `common/src/` and `common/include/msconnector/`
- shared runtime implementation from `common/runtime/`

The direct `forwardAuth` protocol remains the request-only compatibility path;
by itself it cannot map P3/P4. The named `traefik-forwardauth` logical
connector instead requires the repository-owned private-UDS response observer:
it retains the same live Common/native transaction from P2, claims a
server-generated opaque handle exactly once, and supplies P3/P4 through MRC1.
Omitting the observer is a configuration error, and observer or correlation
failure is fail-closed. This source/component wiring is
`implemented_not_asserted`, not a live-host claim.
The classic MRC1 route rejects `phase4_mode=strict` during configuration
checking and before starting its listeners: its observer cannot abort a
committed response. The separate MSC2 composite has its own host action and
must be qualified separately.

The forwardAuth templates set `preserveRequestMethod: true` and
`trustForwardHeader: false`. Traefik sends the original method and regenerates
forwarding metadata from the incoming request; client-supplied forwarding
headers do not become authoritative. This option is exercised with Traefik
3.7.13; older host versions require a separate compatibility check.

The authorization request line names only the forwardAuth endpoint. The
service therefore inspects the URI from the first present field of its fixed
list, `X-Forwarded-Uri` and then `X-Original-Uri`, and answers `400` when that
field is present but invalid. With `trustForwardHeader: false` the field is the
Traefik-generated value described above. Setting `trustForwardHeader: true`
without a trusted front proxy that always overwrites `X-Forwarded-Uri` lets a
client choose the URI that ModSecurity inspects while Traefik routes a
different one. `X-Original-Uri` is only a fallback for callers that do not send
`X-Forwarded-Uri`. The examples forward every request header, so a client can send
it, but the field that Traefik generates always comes first.

The checked-in forwardAuth configuration explicitly enables request-side P2
with `forwardBody: true` and `maxBodySize: 4096`. The C service streams the authorization body to native P2; the
start-smoke harness rejects a template that omits either setting or changes
the service mode. This is bounded buffered host semantics, not incremental
request-body streaming, and remains `configured_not_exercised` until fresh
real-host P2 evidence is retained.

The repository-owned Go middleware under `native_middleware/` is selected by
`full-lifecycle-traefik-native` through Traefik's local-plugin workspace. Its
isolated host probe chooses `engineMode: uds`, so one persistent local
Common/libmodsecurity service is reused across one UDS session per host
request. It has targeted real-host P1--P4 evidence but does not change the
checked-in capability declaration, CRS state, Safe/Strict status, or production
readiness. Upstream response headers and bodies remain unsupported in the
separate direct `forwardAuth` protocol, not in the complete logical connector
that includes its mandatory response observer.

## Bounded forwardAuth response composite (experimental)

The opt-in composite is separate from the compatibility path. Its outer
`composite_middleware/` local plugin strips client-supplied composite headers
and trailers, sends a versioned and bounded P1 header snapshot only over its
owner-only private UDS connection, and receives an opaque server-generated
lease. The immediate inner ForwardAuth call receives only that lease and the
Traefik-generated forwarded metadata; it never receives raw P1 headers or a
request-context capsule over HTTP. The lease is removed again before the real
upstream request and before the client response.

The same retained UDS state then carries the response companion's P3/P4
observation. The coordinator has bounded capacity and TTL cleanup; missing
metadata, expiry, or a pre-commit companion failure fail closed rather than
forwarding the request. The response path is configured by
[`config/traefik-forwardauth-composite-static.yaml`](config/traefik-forwardauth-composite-static.yaml)
and
[`config/traefik-forwardauth-composite-dynamic.yaml`](config/traefik-forwardauth-composite-dynamic.yaml),
with the local runner at
[`harness/run_traefik_composite_matrix.sh`](../../modules/ModSecurity-test-Framework/connector_suite/adapters/traefik/harness/run_traefik_composite_matrix.sh).

Native transaction cleanup is detached from the request and bounded (default
5 seconds). A client that disconnects during ForwardAuth therefore fails only
its own request (503); it no longer reaches cleanup with a canceled context.
If cleanup cannot acquire the serial Common runtime gate in time, the service
records a cleanup failure without freeing native memory and the coordinator
enters a fail-closed fault state that requires a controlled restart. Every
MSC2 frame bounds its engine work, including a claim that waits while
ForwardAuth's P1/P2 call still holds the entry, by the same deadline as its
read and write; such a claim fails closed. The session cleanup gives its abort
a fresh budget of the same length. If the P1/P2 call still holds the entry when
that budget ends, the abort is recorded for that call: when it returns, the
request fails with 503 and the reservation can never become claimable, and the
UDS handler and its admission slot are released without waiting for it. These
are per-step bounds, not a hard total time limit for a handler; a native call
that never returns keeps its own entry and still requires a controlled
restart. A ForwardAuth redirect is
sent only with a non-empty Location value of at most 2048 bytes without ASCII
controls, DEL or surrounding whitespace; any other redirect target is
enforced as a 403 deny, as on the composite Envoy and ext_proc paths.

P4 Safe is log-only and preserves the original response. The opt-in
Traefik MSC2 TLS-H2 host run observed a Strict target-stream reset with a
healthy parallel stream and follow-up on the same connection. It is scoped
runtime evidence, not a complete canonical qualification. Technical MSC2
errors after commitment, including a lost or rejected Finish acknowledgement,
abort the incomplete HTTP entity; real net/http/private-UDS regressions cover
that failure path. The normal sanitized HTTP response path deliberately does
not support downstream `Hijack` or
`Unwrap`: those escape hatches are outside the composite contract and cannot
be used as evidence for no-egress or P3/P4 guarantees. This experimental
evidence does not promote production readiness or the existing capability
declarations.

## Persistent native UDS engine service

`src/traefik_engine_service.c` and
`src/traefik_engine_protocol.h` add a persistent local Unix-domain-socket
Common/libmodsecurity service for the Yaegi-compatible Go bridge. It has
bounded metadata/chunk frames and explicit transaction EOS, finish, and destroy
operations. The native host probe supplies its private socket and run-local
event path; it records a host outcome only after the actual ResponseWriter
action succeeds. After response commitment, a P4 disruptive decision is
accepted only as `LOG_ONLY` with the actual visible status.

The service admits at most 128 active detached workers by default. When that bound is
full, it closes a newly accepted socket instead of allocating another worker or
queueing it. Omitting `--max-connections` keeps the service persistent: its
worker count does not grow without bound, and the listen backlog is 1024.
`--max-connections N` is a positive, explicit one-shot boundary for controlled
tests; after N successfully started worker connections it performs its normal
listener/worker cleanup and exits.

Each native UDS worker owns one transaction. Workers may evaluate distinct
transactions concurrently; only shared integrity-chained event output remains
serialized inside Common Runtime. The worker bound controls admission, not a
guaranteed throughput or latency target. The forwardAuth service likewise
evaluates independent requests concurrently and retains a short callback gate
for trusted binding and response-companion setup.

```sh
TRAEFIK_ENGINE_SOCKET_TEST_PARENT=/absolute/private/short-socket-parent \
MODSECURITY_INCLUDE_DIR=/local/include \
MODSECURITY_LIB_DIR=/local/lib \
ON_DEMAND_TESTS=1 make -C connectors/traefik test-engine-service
```

The focused test starts only the local engine service and is not a Traefik
host-runtime test. See the [canonical Traefik guide](../../docs/connectors/traefik.md)
for lifecycle, configuration, canonical-rule selection, and outcome boundaries.
The service uses one monotonic deadline for each complete UDS frame and closes
an expired client. Concurrent workers are bounded to 128 by default and 1024 at
most. Set this with the service CLI option `--max-workers N`; it is not a
Traefik YAML field. During shutdown, active sockets are signalled and internal
finalization is deferred until workers exit safely.

A request keeps its worker until the response is complete, so slow uploads and
slow readers occupy workers for as long as Traefik keeps their connections.
When all workers are busy, further requests fail closed with `500`; with
`requestHoldDirectory`, at most `maxHeldRequests` request bodies are held at the
same time (128 by default, 4096 at most) and further ones receive `503`. Limit this in Traefik itself: place the
`inFlightReq` middleware with `sourceCriterion.ipStrategy` before this plugin,
and set `respondingTimeouts` of the entry point. In Traefik 3.7.17
`readTimeout` defaults to 60 seconds, but `writeTimeout` has no limit by
default; a limit there also ends long downloads.

For a sandboxed local test only, `TRAEFIK_ENGINE_SOCKET_TEST_PARENT` is
required and must name an existing canonical, symlink-free,
current-user-owned `0700` parent whose complete ancestor chain cannot be
replaced by another UID. A group- or other-writable ancestor is accepted only
when it is sticky and the next child entry belongs to the effective UID. It
does not change the host-probe configuration and has no public-writable
fallback.

## Native Go streaming host probe (non-promoted)

`native_middleware/` implements Traefik-shaped `CreateConfig`, `New`, and
`ServeHTTP` entry points using the Go `net/http` interfaces. Its response
writer preserves `Flush`, `Hijack`, `Push`, `ReadFrom`, and `Unwrap`; it sends
bounded request and response body slices to an explicit engine seam and never
collects a whole response. The only accepted production engine mode is UDS;
configuration fails without a valid private engine socket path, and rejects
`passthrough` rather than selecting an allow-all path. The isolated host probe
selects the separately built persistent UDS Common/libmodsecurity engine.

The standard test alias runs only admitted regressions, not the complete old
Go package suite. The latter remains available for a separate additional
request with <code>ON_DEMAND_TESTS=1</code>.

Run only the local source checks with:

```sh
make -C connectors/traefik test-native-middleware
make -C connectors/traefik build-native-middleware
```

These commands compile and unit-test repository source. The separate host
probe stages that source below a disposable `plugins-local` workspace, starts
the pinned Traefik binary, requires the plugin load confirmation, and sends a
body-bearing request through a router selecting the middleware:

```sh
TRAEFIK_BIN=/absolute/local/traefik \
TRAEFIK_NATIVE_RUNTIME_ROOT=/absolute/runtime-root \
TRAEFIK_ENGINE_SOCKET_PARENT=/absolute/private/short-socket-parent \
MODSECURITY_INCLUDE_DIR=/absolute/include \
MODSECURITY_LIB_DIR=/absolute/lib \
MSCONNECTOR_RULES_FILE=/absolute/no-crs-baseline.conf \
ON_DEMAND_TESTS=1 make -C connectors/traefik runtime-smoke-traefik-native
```

`TRAEFIK_ENGINE_SOCKET_PARENT` is the private parent for the native probe's
short-lived engine UDS child. The runner requires this explicit value and fails
before creating host state when it is absent or invalid. The selected parent
must be an existing absolute, current-user-owned,
exact-`0700` directory outside the checkout with no symlink component and a
complete ancestor chain that prevents cross-UID replacement. A group- or
other-writable ancestor is safe only when it is sticky and its next child entry
belongs to the effective UID; broad roots such as `/`, `/tmp`, `/var`, and
`/var/tmp` fail that contract. Control characters are rejected before path
handling, and the generated YAML serializes the socket path as a quoted scalar.
The central remaining-connector dispatcher carries only the caller's exact
value as process-environment data, and the native Make target preserves it with
raw GNU Make value transport and export rather than a recipe shell assignment.
Quotes, semicolons, and Make expressions are therefore not evaluated before
Python validates the value. No parent is derived from a runtime or temporary
root. A CI or direct caller must therefore create and provide a sufficiently
short protected parent before invoking the native target; an absent value is a
fail-closed BLOCKED prerequisite, not a fallback.
The runner creates one unique private child below the selected parent, enforces
the 100-byte socket-path limit before and after allocation, and removes that
child after its host processes stop only if it is unchanged and empty. The C
engine independently validates the same private-parent and ancestor-chain
contract; it relies on that directory boundary rather than a process-global
`umask` or path-based socket permission change. Before reporting readiness on
Linux, the engine makes a
local self-probe through the configured pathname and requires the accepted
peer's `SO_PEERCRED` PID and UID to identify the engine process. A replacement
after `bind` during that bounded pre-readiness capture sequence therefore fails
startup instead of being captured as service-owned. This capture does not bind
later middleware dials to the captured listener: a hostile process sharing the
UID can still replace the live pathname after readiness, so this path is not a
same-UID endpoint-integrity boundary. The engine checks the captured socket
identity at cleanup and reports an observed replacement as incomplete cleanup
instead of removing it. A private `0700` directory is a cross-UID boundary, not
isolation from a hostile process with the same UID: POSIX has no atomic
unlink-if-this-inode operation, and the runner's directory identity/emptiness
checks before `rmdir()` are likewise non-atomic. The native pathname listener
fails closed on a platform without the required Linux peer-credential
primitive. The runner never removes a caller-selected parent or accepts a
caller-selected socket pathname; it removes generated allocation directories
only after the documented checks, not under a same-UID race-proof guarantee.

The host probe records metadata only, never bodies. With the canonical rules
file it requires P1 allow `200`, P1 deny `403` (rule `1100001`), P2 deny `403`
(`1100101`), P3 pre-commit deny `403` (`1100201`), and P4 safe/log-only with
visible `200` (`1100301`). P4 strict is `NOT EXECUTED`. The host-confirmed
JSONL records use integration mode `native-traefik-middleware` and canonical
`transport_result` values `http_status` or `log_only`. This evidence does not
promote P1–P4, Safe/Strict, first-byte, no-full-buffer, CRS, or production
capabilities. The C `forwardAuth` commands remain the selected compatibility
path. The exact native transport/API boundary, including the non-promoting
keep-alive observation and Strict `NOT EXECUTED` rationale, is in the
[canonical Traefik guide](../../docs/connectors/traefik.md).

## Connector Service Build

The real service build is compile/link-only and requires explicit local
libmodsecurity paths:

```sh
MODSECURITY_INCLUDE_DIR=/local/include \
MODSECURITY_LIB_DIR=/local/lib \
make -C connectors/traefik build-connector
```

Build, configuration validation, and process startup are separate operations:

```sh
make -C connectors/traefik check-config
make -C connectors/traefik start-smoke
make -C connectors/traefik runtime-smoke
```

`check-config` invokes `--check-config`; `start-smoke` invokes `--serve`, starts
a real local Traefik process with a temporary forwardAuth File Provider config,
proves that both processes remain alive, and stops them without sending a
request. Neither target silently rebuilds the service.

`runtime-smoke` is the separate traffic proof. It starts the built service, a
minimal upstream, and a local Traefik binary with a temporary File Provider
configuration. It requires an allowed request to return 200 and
`X-Modsec-Smoke: block` to return 403 through the Common runtime. Missing local
binaries return Exit 77; config, startup, mapping, or status errors return FAIL.

For a direct `runtime-smoke` invocation, `BUILD_ROOT` and
`CONNECTOR_COMPONENT_CACHE` are mandatory selected runtime roots. Each must be
an existing absolute directory outside the checkout, owned by the invoking
user, non-symlinked, and not group- or world-writable; the selected connector
and Traefik binaries must be regular executable files contained below their
respective roots, with no group- or world-writable ancestor that could replace
them. The canonical lifecycle runner supplies these values. The helper
intentionally has no shared `/tmp` or `/var/tmp` fallback, and an unsafe or
missing value returns `BLOCKED` / Exit 77 before any binary starts.

## Global Contract

See the canonical [connector contract](../../docs/connectors/README.md) and
[testing/evidence guide](../../docs/testing-and-evidence.md).

## Traefik-specific State

- Origin/license: documented for repo-owned starter; upstream Traefik source not selected
- Metadata: repo-owned compile-time metadata present
- Build: C17 Common-runtime service plus legacy starter commands present
- Self-test: local decision-service starter self-test present
- Harness: conditional local Traefik forwardAuth smoke plus an isolated native
  UDS host probe when local Traefik and libmodsecurity inputs are available
- Targeted native No-CRS runtime: real local P1--P4-safe evidence; full matrix
  and capability promotion not run
- With-CRS runtime: not run
- Direct `forwardAuth` protocol: RESPONSE_BODY is
  `unsupported_by_host_model`; the complete logical `traefik-forwardauth`
  profile instead requires its private-UDS response observer for P3/P4 and is
  `implemented_not_asserted` pending live-host evidence

## Build and Self-Test

Run the metadata build starter with:

```sh
connectors/traefik/build/build-starter.sh
```

Run the local decision-service starter self-test with:

```sh
ON_DEMAND_TESTS=1 make -C connectors/traefik self-test-decision-service
```

A successful self-test proves only local allow/block decision logic for in-memory
request structs. It is not a Traefik runtime, `forwardAuth`, CRS, or
libmodsecurity validation.

## Tests

No local `connectors/traefik/tests` folder is used. The Framework owns reusable
catalog definitions; Parent owns Go/native/integration tests and their active
selection. Standard <code>make test-no-crs</code> and <code>make test-with-crs</code>
aliases select admitted runtime subsets, not complete Framework catalogs or
profiles. Evidence keeps its actual source/run/profile bindings; a successful
component test does not qualify a host route.

Retained Framework paths and explicitly requested broader commands:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`
- `ON_DEMAND_TESTS=1 make test-no-crs`
- `ON_DEMAND_TESTS=1 make test-with-crs`
- `ON_DEMAND_TESTS=1 make smoke-common`

The starter itself claims no No-CRS, With-CRS, RESPONSE_BODY, negative/
pass-through, audit/log, or Traefik runtime result. The separate native UDS
host probe records only its targeted metadata-only evidence.

## Parallel Runtime-Smoke Phase

Phase 1 compatibility targets Traefik `forwardAuth`. The native Go middleware
has a separate pinned-host UDS probe with Common/libmodsecurity rule execution;
that targeted result has no runtime promotion.

The Traefik connector-specific surface is limited to:

- forwardAuth compatibility integration and configuration;
- native local-plugin UDS engine service and host harness;
- Traefik smoke harness entrypoints and local decision-service starter code.

Shared request, response, intervention, status, logging, capabilities, origin,
and transaction concepts come from `common/include/msconnector/`. Runtime smoke
evidence is written through `common/scripts/write_smoke_result.py`, so Traefik
does not maintain its own JSON result writer.

`ON_DEMAND_TESTS=1 make smoke-traefik` sources the framework common smoke wrapper, which sources
`modules/ModSecurity-test-Framework/ci/lib/common.sh`. Runtime dependencies are not
installed globally and the harness does not assume `traefik` exists in the
global `PATH`.

Traefik binary lookup uses:

1. `TRAEFIK_BIN`;
2. local common.sh-managed paths such as `$CONNECTOR_COMPONENT_CACHE`,
   `$VERIFIED_COMPONENT_CACHE`, `$VERIFIED_BUILD_ROOT`, `$BUILD_ROOT`,
   `$VERIFIED_RUN_ROOT`, and `$SOURCE_ROOT`;
3. Exit 77 with BLOCKED evidence if no local binary is found.

Example:

```sh
TRAEFIK_BIN=/lokaler/pfad/traefik ON_DEMAND_TESTS=1 make smoke-traefik
```

Local staging helper:

```sh
make prepare-traefik-runtime
```

The helper prepares `$CONNECTOR_COMPONENT_CACHE/traefik/bin` and reports
`$CONNECTOR_COMPONENT_CACHE/traefik/bin/traefik` when present. If the binary is
missing and `ALLOW_RUNTIME_DOWNLOADS=1` is not set, it exits 77 without
installing or downloading Traefik. With explicit opt-in, it downloads the
pinned Linux amd64 tarball, verifies `TRAEFIK_SHA256`, extracts only the
`traefik` binary, and stages it locally:

```sh
ALLOW_RUNTIME_DOWNLOADS=1 make prepare-traefik-runtime
ON_DEMAND_TESTS=1 make smoke-traefik
```

The default smoke proves the local Traefik runtime, generated forwardAuth
config, upstream, and simple decision-service 200/403 behavior. It is not a
libmodsecurity compatibility claim.

For the optional targeted libmodsecurity-backed smoke, keep the same local
Traefik binary and select the libmodsecurity decision backend:

```sh
DECISION_BACKEND=libmodsecurity ON_DEMAND_TESTS=1 make smoke-traefik
ON_DEMAND_TESTS=1 make smoke-traefik-modsecurity
```

This mode resolves local libmodsecurity headers/libraries from common.sh-managed
component caches or explicit local `MODSECURITY_INCLUDE_DIR` /
`MODSECURITY_LIB_DIR` overrides, loads
`common/rules/modsecurity_targeted_smoke.conf`, and blocks
`X-Modsec-Smoke: block` with rule `1000001`. Missing local libmodsecurity
dependencies produce Exit 77/BLOCKED evidence with
`decision_backend=libmodsecurity` and `modsecurity_backend_verified=false`.

The minimal CRS smoke uses the same local Traefik runtime and libmodsecurity
backend, but switches the ruleset to CRS:

```sh
DECISION_BACKEND=libmodsecurity MODSECURITY_RULESET=crs ON_DEMAND_TESTS=1 make smoke-traefik
ON_DEMAND_TESTS=1 make smoke-traefik-crs
ON_DEMAND_TESTS=1 make smoke-traefik-crs-secondary
```

The CRS source-of-truth remains `common.sh` (`CRS_REPO_URL`, `CRS_GIT_REF`,
`CRS_SOURCE_DIR`, and `CRS_RUNTIME_DIR`). The smoke writes a connector-local
CRS config under `$TRAEFIK_RESULT_ROOT/crs-smoke`, sends a normal allowed
request and the existing minimal SQLi CRS probe
`/?id=1%20UNION%20SELECT%20password%20FROM%20users`, and requires CRS-backed
HTTP 403 evidence. Successful CRS evidence may set only
`crs_minimal_smoke_verified=true`; it still keeps `crs_complete=false`,
`production_ready=false`, `full_matrix_ready=false`, and
`response_body_verified=false`. CRS evidence is also copied to
`$TRAEFIK_RESULT_ROOT/crs-result.json` with logs in
`$TRAEFIK_LOG_ROOT/crs-decision.log`.

The secondary CRS smoke reuses that same CRS resolver and runtime path with
`CRS_SMOKE_CASE=secondary`. It sends
`/?q=%3Cscript%3Ealert(1)%3C%2Fscript%3E`, writes
`$TRAEFIK_RESULT_ROOT/crs-secondary-result.json`, and records
`$TRAEFIK_LOG_ROOT/crs-secondary-decision.log` plus
`$TRAEFIK_LOG_ROOT/crs-secondary-audit.log`. A PASS may set only
`crs_secondary_smoke_verified=true` after extracting the actual CRS rule
ID/message from evidence. If CRS, libmodsecurity, and Traefik are present but
the secondary probe is not blocked, the result is FAIL, not PASS or BLOCKED.

All open connector CRS smokes can be run with:

```sh
ON_DEMAND_TESTS=1 make smoke-open-connectors-crs
ON_DEMAND_TESTS=1 make smoke-open-connectors-crs-secondary
```

Traefik source metadata is centralized in `common.sh`: `TRAEFIK_VERSION=3.7.17`,
the official GitHub release URL, the install docs URL, the Linux amd64
download URL, `TRAEFIK_SHA256_URL`, and the pinned SHA256. The
machine-readable mirror is
`modules/ModSecurity-test-Framework/ci/provisioning/runtime-components.manifest.json`.
Downloads are not executed by default and, when opted in, stage only under
`$CONNECTOR_COMPONENT_CACHE/traefik`.

Current missing-binary evidence uses
`skipped_reason="traefik runtime dependency not available in local common.sh-managed paths"`
and `missing_dependencies=["traefik"]`. Evidence is written to
`$VERIFIED_RUN_ROOT/traefik-smoke/`; if `VERIFIED_RUN_ROOT` is not set, the
fallback is `$BUILD_ROOT/results/traefik-smoke/`.

If a local binary is resolved, `ON_DEMAND_TESTS=1 make smoke-traefik` can return PASS only after a
real HTTP smoke observes an allowed request status of 200 and a blocked request
status of 403 through Traefik. That PASS still does not claim production
readiness, full matrix readiness, CRS completeness, or response-body
verification. `modsecurity_backend_verified=true` is claimed only by the
targeted libmodsecurity smoke when the decision log shows libmodsecurity loaded
the targeted rule and returned the 403 intervention.

## Common SDK adoption status

This connector is prepared for the Common SDK but remains `not_verified` / `connector-gap`.

- Common configuration is initialized through `traefik_modsecurity_config_init()` and maps to `msconnector_config`.
- Request and response mapper contracts use thin C17 functions in `connectors/traefik/src/traefik_modsecurity_mapper.*`; dead macro aliases are not used.
- The service host profile selects `integration_mode=forwardAuth`, prefers `X-Forwarded-Uri` then `X-Original-Uri`, and passes the mapper callbacks to the neutral HTTP authorization service.
- Runtime decisions use Common decision/intervention models; the targeted smoke verifies a Common blocked-event JSONL record without body payload fields.
- The selected native host probe sets Common integration mode to
  `native-traefik-middleware`, sends host outcomes only after ResponseWriter
  confirmation, and retains separate raw decision and host-outcome events.
- Connector-specific code remains responsible for the host profile, build glue, example configuration, and process entry point.
- The complete logical `traefik-forwardauth` connector requires the private
  response observer. It claims and strips the opaque handle, maps P3 before
  writer commitment, maps bounded P4 chunks plus one EOS through MRC1, and
  releases or cancels deterministically; the direct `forwardAuth` protocol
  alone remains response-blind.
- No production, CRS-complete, full-matrix, broad runtime, or RESPONSE_BODY verification is claimed.

## Direct `forwardAuth` boundary and logical Phase-4 contract

The direct Traefik `forwardAuth` protocol executes before upstream handling and
cannot inspect the later upstream response body. Consequently, in its legacy
direct capability table, `response_body_buffered`, `phase4`,
`phase4_rule_evaluation`, `phase4_pre_commit_deny`, `late_intervention`,
`late_intervention_log_only`, `late_intervention_abort`, and
`late_intervention_status_metadata` are `unsupported_by_host_model`, not merely
absent from a local run.

That boundary does not make P3/P4 not-applicable for the complete
`traefik-forwardauth` logical connector. Its required chain is
`forwardAuth -> private response observer -> upstream`: after P2, the
authorization service transfers the same live Common/native transaction by a
server-generated opaque handle. The observer claims and strips that handle
before upstream handling, sends P3 before writer commitment, sends bounded P4
chunks plus exactly one EOS, and then releases or cancels deterministically.
Missing, malformed, expired, replayed, or unavailable correlation is a
configuration or protocol failure and fails closed before response commitment.

The separate selected native UDS probe also observes the upstream response. It
has targeted evidence for a P3 pre-commit denial and a P4 post-commit
`log_only` outcome with original and visible status metadata. It cannot prove
a late abort; strict P4 is `NOT EXECUTED`. Neither path changes a capability
state without the separate canonical evidence/promotion process.

Accordingly, a shared P4 case is `UNSUPPORTED` only for unpaired direct
`forwardAuth`. The logical connector must use its required observer or fail as
misconfigured; it must never silently relabel P3/P4 as unsupported. No
response-body payload belongs in an event or report.

## Phase-4 mode and response-body limit ownership

The default mode is `off`; supported values are `off`, `safe`, and `strict`.
No valid Phase-4 mode adds a connector-owned cumulative response-inspection
budget. libModSecurity owns WAF inspection selection and limits through
`SecResponseBodyAccess`, `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit`, and
`SecResponseBodyLimitAction`.

This rule applies to native integrations and Common Runtime-backed response
paths. A request-only route still requires its supported response
observer/companion to inspect Phase 4; selecting a mode does not create a
missing response path.

Connector/runtime cumulative response-size settings have been removed;
unknown legacy keys are rejected during configuration loading. Independent allocation,
buffered-storage, chunk/message/frame, timeout, overflow and transport limits
remain active in every mode. A buffered sidecar may therefore still reject a
response that cannot fit its bounded host storage; that is host capacity, not
WAF inspection policy.

See [the cross-connector response-limit ownership contract](../../docs/phase4-mode-budget.md)
for the exact scope, compatibility boundary and validation limitations.

## Native body policy and remaining host limits

Request limit/action belong exclusively to `SecRequestBodyLimit` and
`SecRequestBodyLimitAction`; response limit/action belong exclusively to
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. The connector adds no
body-size option, default or cumulative enforcement. Bounded IO blocks and
checked counters do not select an engine limit or action.

The forwardAuth host still buffers the authorization body: smoke
`maxBodySize=4096`, composite `maxBodySize=33`; composite `maxResponseBodySize=32768`
also bounds the authorization response. These limitations remain; native UDS
middleware is a separate streaming profile.
