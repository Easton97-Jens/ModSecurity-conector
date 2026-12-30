# Envoy Connector

**Language:** English | [Deutsch](README.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

The migrating Rust applications, their native P1–P4 ownership and the explicit
private HTTP/gRPC authorization selection are documented in the
[Rust Envoy guide](../../modsecurity-connectors/engvoyext_proc/README.md) and
[standalone entry guide](../../modsecurity-connectors/ext_authz/README.md).
The reference integration documented below retains its own Common/MRC1
transport contract until matching full-profile acceptance permits retirement.

The Linux response-observer listener requires a canonical service-UID-owned
`0700` socket directory, procfs descriptor paths and `Renameat2(RENAME_NOREPLACE)`.
It binds a private temporary name and publishes the configured socket atomically;
it never removes an existing destination during startup. Socket and parent
directory descriptors retain identity through once-only cleanup, including
directory replacement. Peer-credential checks remain mandatory. Processes of
the same service UID are trusted directory writers: Linux has no conditional
inode unlink, so they must not replace the entry adversarially during cleanup.
Missing procfs or atomic-publication support fails closed. Configured addresses
and supported socket-path lengths are preserved.

Status: `minimal_runtime_smoke` / `connector-gap`

The implemented host model is an external HTTP authorization service for
Envoy's `ext_authz` filter. The connector owns the Envoy profile and thin Common
SDK mapper callbacks; the connector-neutral engine and HTTP service lifecycle
remain in `common/runtime/`.

The direct `ext_authz` protocol is a request-phase integration. It can receive
bounded request headers and a buffered request body and translate a Common
decision into an authorization response. On its own, `ext_authz` does not
expose upstream response headers or response bodies, so the direct protocol is
not a P3/P4-capable host adapter.

The named `envoy-ext-authz` logical connector therefore requires the private
MRC1 response companion described in the canonical Envoy guide.
It retains the same live Common/native transaction from completed P2 to P3/P4
rather than reconstructing a request snapshot. The response observer is
mandatory: omitting it is a configuration error, and observer or correlation
failure is fail-closed. This is source/component wiring with state
`implemented_not_asserted`; it is not a claim that an arbitrary Envoy
deployment has loaded the required templates.

## Separate, non-promoted `ext_proc` full-lifecycle host path

`ext_proc/` adds a separate Go service selected by the full-lifecycle profile,
based on Envoy's official generated Go protobuf/gRPC API. Its checked-in Envoy
template uses `STREAMED` request and
response body modes, with bounded per-stream counters and incremental callback
delivery; it never selects `BUFFERED` processing. The pinned module and Envoy
release record are in `ext_proc/go.mod`, `ext_proc/go.sum`, and
`config/envoy-ext-proc-versions.env`.

The normal `ext_proc` build is a CGo executable that links a connector-local
ABI to Common Runtime and libmodsecurity. Each real Envoy `Process` stream
opens one Common transaction from Envoy's request headers, forwards bounded
incremental request and response data, and closes it at EOS, cancellation, or
processor failure. Common's run-local raw decision JSONL is the canonical
event source; the payload-free stream-completion JSONL is supplementary only.

`runtime-smoke-envoy-ext-proc` validates the materialized YAML, starts Envoy,
the CGo/Common gRPC service, and an upstream, then exercises P1, P2, P3 deny,
P3 redirect, and P4 safe post-commit log-only behavior. It validates the raw
Common events and the host-confirmed actions after successful gRPC sends. This
is real local host evidence, but it remains non-promoted and does not change
the canonical `ext_authz` capabilities or runtime status. A late P4 decision
in `safe` is recorded as host-confirmed `log_only`; `off` preserves native
intervention handling without applying the additional late policy. The service
supports `late_action_policy: strict` with matching `phase4_mode=strict`.
After response commitment, Strict sends a late `ImmediateResponse`. The
pinned Envoy filter-manager path resets the affected downstream stream after
headers have been encoded. The service records the successful gRPC send as
`strict_immediate_response_sent`; only independent client frame observations
establish the downstream reset. It does not replace an already visible status.
The runtime config materializer accepts `ENVOY_EXT_PROC_PHASE4_MODE` as
`off`, `safe` (default), or `strict`; match it to the service late policy.

The exact ext_proc API boundary, opt-in client-cancel observation, and
non-promotion conditions are documented in the
canonical Envoy guide.

## Downstream H1/H2 profiles

`prepare_envoy_ext_proc_config.sh` accepts only `http1` (the default) and `h2`
through `EXT_PROC_DOWNSTREAM_PROTOCOL`. The `http1` materialization contains
only ALPN `http/1.1` and the HTTP/1 HCM codec. The `h2` materialization contains
only ALPN `h2`, the HTTP/2 HCM codec, and `http2_protocol_options`; an unknown
profile fails instead of falling back to H1.

For a provisioned private loopback certificate/key pair, materialize the
H2 profile outside the checkout with:

```sh
make -C connectors/envoy prepare-envoy-ext-proc-config \
  EXT_PROC_DOWNSTREAM_PROTOCOL=h2 \
  EXT_PROC_TLS_CERTIFICATE=/absolute/path/loopback.crt \
  EXT_PROC_TLS_PRIVATE_KEY=/absolute/path/loopback.key
```

This configuration does not relabel the existing Python helper, start Envoy,
or establish H2 runtime evidence. A real H2 claim still requires an H2-capable
client, an Envoy config-load/host run, negotiated-ALPN observation, and
matching canonical lifecycle evidence. H3 is not a selectable profile here.

The separate Framework adapter
`connector_suite/adapters/envoy/harness/envoy_h2_acceptance.py` supplies
eight opt-in real-host H2 cases. It checks TLS 1.3/ALPN h2, P1–P4 decisions,
target reset/cancellation, a simultaneously active peer and a follow-up on
the same connection, native rule/transaction correlation, and cleanup before
the peer is released. Select `--late-action-policy strict --case phase4_strict`
for Strict; the default Safe selection runs the other seven cases. These
profile-specific observations do not promote ext_authz or arbitrary deployments.

## Source layout

- `src/envoy_ext_authz_service_main.c` defines the Envoy host profile, original
  URI header preferences, and the service entry point.
- `src/envoy_modsecurity_mapper.c` contains thin C17 calls to the Common generic
  request and response mappers.
- `config/envoy-ext-authz.conf` is the checked-in configuration template.
- `config/prepare_envoy_config.sh` creates a concrete runtime copy outside the
  checkout and substitutes rule/event paths.
- `build/build_connector.sh` performs a compile/link-only C17 build.
- `harness/start_envoy_connector.sh` validates Envoy config, starts and observes
  both Envoy and the service, and stops both without sending a request.
- `ext_proc/` contains the separately buildable CGo/Common ext_proc stream
  service and its focused unit/CGo lifecycle tests;
  `config/envoy-ext-proc-streaming.yaml.in` is its non-promoted streamed-mode
  template.

The ext_proc bridge serializes phases of one transaction while independent
streams can evaluate concurrently. Its engine mutex protects only short
registration and lifetime checks. The ext_authz service also permits parallel
request evaluation; a short callback gate protects lazy response-companion
setup and trusted handoff. Common Runtime serializes its shared event chain.
These source-level properties do not establish host throughput or timeout
behavior without a matching Envoy runtime run.

The older `envoy_bridge` CLI remains a local decision self-test. It is not used
by the `ext_authz` service and is not runtime evidence.

## Request-body hold for ext_proc

Per the
[request-body hold policy](../../docs/connectors/request-body-hold-policy.md),
blocking profiles hold the complete request body until the Phase 2 verdict:
the built-in template defaults to `EXT_PROC_REQUEST_BODY_MODE=BUFFERED` and
writes a separate `envoy-ext-proc.request-buffered.yaml` unless
`OUTPUT_CONFIG` is set. Set `EXT_PROC_REQUEST_BODY_MODE=STREAMED` for the
non-blocking streamed run. The buffered mode selects Envoy's complete
request-body buffering, not partial buffering. Header and trailer callbacks remain
enabled, the router stays after ext_proc, and processor failures are not
allowed through. Response headers still wait for P3; response body mode
remains `STREAMED` and does not wait for P4 at end of stream.

For a full-inspection blocking profile, configure `SecRuleEngine On`,
`SecRequestBodyAccess On`, and `SecRequestBodyLimitAction Reject`. Do not allow
per-transaction overrides that disable inspection or switch to partial
processing. The renderer does not inspect or enforce ruleset policy:
`ProcessPartial`, disabled body inspection, or detection-only operation do
not provide this guarantee merely because Envoy held the request.
Size the Envoy buffer, processor gRPC/body message capacity, and engine
limits together. Envoy may reject an oversized buffered
request before it reaches the engine. This mode does not change the ext_authz
route or assert production readiness. Verify the exact rendered config and
record both backend receipt and downstream first-byte timing in a host test.

## Build, config, and start separation

Provide local libmodsecurity paths directly or through the Framework-managed
environment:

```sh
make -C connectors/envoy build-envoy-connector \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
```

The build target only compiles and links. It does not run the service or a
self-test.

Validate a concrete configuration, optionally overriding the rule file from the
command line:

```sh
make -C connectors/envoy check-envoy-config \
  RULES_FILE=/absolute/path/to/rules.conf
```

Run the request-free Envoy-plus-service start smoke:

```sh
make -C connectors/envoy start-smoke-envoy \
  ENVOY_BIN=/absolute/path/to/envoy \
  RULES_FILE=/absolute/path/to/rules.conf
```

Run the real Envoy host-path smoke with a prepared Envoy binary:

```sh
make -C connectors/envoy runtime-smoke-envoy \
  ENVOY_BIN=/absolute/path/to/envoy \
  RULES_FILE=/absolute/path/to/rules.conf
```

This target validates a generated temporary Envoy config, starts the upstream,
connector service, and Envoy, then requires an allowed HTTPS 200 and a
rule-backed `X-Modsec-Smoke: block` HTTPS 403 through an ephemeral private
loopback TLS listener. The local `ext_authz` sidecar remains an internal
loopback HTTP service. Missing binaries are BLOCKED; config, process, mapping,
and status errors fail the smoke. All processes are stopped on success or
failure.

For an operator-controlled foreground service:

```sh
make -C connectors/envoy serve-envoy-connector \
  RULES_FILE=/absolute/path/to/rules.conf \
  LISTEN_ADDRESS=127.0.0.1 LISTEN_PORT=18082
```

The template config enables request processing, uses `x-request-id` as the host
transaction ID header, disables response-body
processing, uses 403/500 block/error defaults, applies explicit header/event
limits, and writes metadata-only JSONL outside the checkout.

The independent ext_proc full-lifecycle service has its own commands. Its
normal executable requires explicit libmodsecurity headers and library paths:

```sh
make -C connectors/envoy build-envoy-ext-proc \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
make -C connectors/envoy test-envoy-ext-proc \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
make -C connectors/envoy check-envoy-ext-proc-config
make -C connectors/envoy prepare-envoy-ext-proc-config
make -C connectors/envoy prepare-envoy-ext-proc-runtime-config
make -C connectors/envoy runtime-smoke-envoy-ext-proc \
  ENVOY_BIN=/absolute/path/to/envoy \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
```

The source-only Go tests remain useful for protobuf and transport behavior; when
the explicit paths are supplied, the build/test target additionally compiles the
Common archive, links libmodsecurity, and runs the tagged CGo lifecycle tests.
The runtime target writes its effective Common config and raw Common events
under a run-local root. It provides connector-local rule/action evidence but
does not promote a capability or substitute for canonical collection.

## Current evidence boundary

- The service is C17 compile/link verified and the targeted real Envoy request
  path has `minimal_runtime_smoke` evidence. Verification remains
  `connector-gap` outside that narrow scope.
- A service build or request-free start does not prove an Envoy runtime request.
  `runtime-smoke-envoy` exercises the selected `ext_authz` host path, while
  `runtime-smoke-envoy-ext-proc` separately exercises the non-promoted
  Common/libmodsecurity `ext_proc` host path.
- The Framework's older Python `ext_authz` decision service is separate from
  this connector binary and must not be used as evidence for this implementation.
- No production, security, CRS-complete, full-matrix, response-header, or
  response-body verification claim is made.
- The ext_proc service has isolated real-Envoy Common/libmodsecurity host
  evidence for its bounded HTTP/1.1 P1/P2/P3/P4 probes, including raw Common
  rule decisions and host-confirmed deny/redirect/log-only actions. It has no
  timeout, reset, first-byte, HTTP/2, client-byte observation, canonical
  collector, or capability-promotion evidence.

## Direct `ext_authz` boundary and logical Phase-4 contract

The direct Envoy HTTP `ext_authz` protocol asks the authorization service
before upstream handling and never exposes the later upstream response to that
service. In the legacy direct capability table,
`response_body_buffered`, `phase4`, `phase4_rule_evaluation`,
`phase4_pre_commit_deny`, `late_intervention`, `late_intervention_log_only`,
`late_intervention_abort`, and `late_intervention_status_metadata` are
therefore `unsupported_by_host_model`, not merely unverified. A request-phase
allow or deny, including a real request-side 200 or 403, is not response-phase
evidence for that direct protocol.

That boundary does not make P3/P4 not-applicable for the complete
`envoy-ext-authz` logical connector. Its required chain hands the live Common
transaction from `ext_authz` after P2 to the private-UDS `ext_proc` response
observer through a server-generated opaque handle. The observer claims the
handle exactly once, strips it before the upstream request, sends P3 before
response commitment, sends bounded P4 chunks plus exactly one EOS, and then
releases or cancels deterministically. Missing, malformed, expired, replayed,
or unavailable correlation is a configuration or protocol failure and fails
closed before response commitment.

Accordingly, a shared P4 case is `UNSUPPORTED` only for an unpaired direct
`ext_authz` protocol. The logical connector must use its required observer for
P3/P4 or fail as misconfigured; it must never silently relabel those phases as
unsupported. No response-body payload is written to events or reports.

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

See the cross-connector response-limit ownership contract
for the exact scope, compatibility boundary and validation limitations.

## Native body policy and remaining host limits

Request limit/action belong exclusively to `SecRequestBodyLimit` and
`SecRequestBodyLimitAction`; response limit/action belong exclusively to
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. The connector adds no
body-size option, default or cumulative enforcement. Bounded IO blocks and
checked counters do not select an engine limit or action.

The ext_authz host still buffers one authorization request: smoke config
`max_request_bytes=4096`, composite config `max_request_bytes=33`. These are
remaining total-request host restrictions; native ext_proc is a separate profile.
Both templates require complete samples with `allow_partial_message: false`.
The adapter rejects an explicit partial or ambiguous
`x-envoy-auth-partial-body` marker before opening a Common transaction. It does
not turn a captured prefix into native EOS or choose ProcessPartial. A complete
sample accepted by the transport has no additional connector size threshold.

The composite response companion preserves Envoy's pre-authorization buffer
rejection with status 413 only when internal host attributes attest
`response.code=413` and `response.code_details=request_payload_too_large`, with
no ext_authz metadata and an unambiguous response status. This path opens no
Common transaction and records no native P2/P4 decision. Client/upstream headers
cannot select it; other lease-less responses retain the existing failure path.

An observed composite lease timeout records Common's existing typed timeout;
a controlled coordinator restart records its typed connector error before
checked finish/destruction. Neither fabricates response phases or EOS.
Ordinary incomplete stream closure, timeout-event output failures and retained
adapter errors remain cleanup failures.


## Bounded Envoy composite gRPC/H1 host evidence (2026-12-29)

The actual runtime source pair is Parent `028f61494071637d7862c1df55f1aebba7a83b51`
and Framework `dceec0249dc9c973864efd9d230f79a6c1435eea`, with SDK 3.0.19,
Envoy 1.40.2, physical Rust 1.100.1 and 1.90.0. Each compiler ran the two
existing public CLIs with explicit `engvoyext_proc` / `ext_authz` / gRPC /
`--engine-workers 2`, downstream and upstream HTTP/1.1 TLS.

| Per compiler selection | HTTP | Pools | Native TX | Common events | P5 cleanup |
| --- | ---: | ---: | ---: | ---: | --- |
| Native controlled scenarios | 17 | 6 | 16 | 69 | 15 normal + 1 expected `transaction_error` / `error` |
| Ten unchanged original YAMLs | 10 | 10 | 10 | 32 | 10 normal |

Across both compilers: 54 HTTP checks, 52 Native TX, 202 Common events,
50 normal P5 cleanups and two expected Native-limit error cleanups. The
host-body admission cohort has two HTTP observations but only one Native TX.
EOS flags retain their actual per-transaction values.

Per compiler, 32 concrete children were observed/configured and 20 executed
transactions in original journals. Both children actually executed in the
four normal multi-request cohorts: `streaming-off` (8 HTTP),
`streaming-safe` (2), `streaming-strict` (2) and `buffered-off` (2).
Each original YAML starts a new pool; its single transaction does not prove
that both children executed. Original journals remain separate, with each TX
owned by exactly one child and its original FNV chain. Sources and the bound
32-artifact manifests stayed unchanged; shutdown was unforced and left no
owned process or port.

Both compiler producers and both public CLI selections passed. The independent
Stable and MSRV reviews of their 273 raw files each passed with zero findings.
Native17 retains actual original validator/client observations, without saved
raw HTTP body bytes. The ten catalogue bodies and audits were replayed from
their original files. Owned-process/port checks are bounded to the recorded
identities; they are not a full OS census.

The separate source/SDK evidence remains 39 cases per compiler plus both
Clippy checks; the caller at Framework `dceec024` has 23 unit methods.
Apache's component checkpoint `3342d1bb8293c433705aaa6ebb01c840e0cebf7b`
contains 49 source-unit definitions: V1 ran the complete 48-method selection,
then V2 ran 27 Apache methods while the unchanged Shared22 were not rerun.
That checkpoint's genuine Rust product admission, 17 infrastructure methods
and Canonical passed. Its earlier pre-checkpoint Exit2 remains historical.
The original Apache P3 host case remains `NOT_RUN` / `NO_GO`; its required
origin request and separate readiness have not been newly executed.

This qualifies only the recorded explicit two-child gRPC/H1 selections.
The earlier source-only `NOT_RUN` and pending-checkpoint paragraphs retain
their historical cutoffs. The integrated Main sources/readers are not a new
Main host run. Auto greater than one, HTTP pools, H2/H3, reload and load
acceptance remain open; Main/full-profile acceptance stays 0/10.
