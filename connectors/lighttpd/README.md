# lighttpd Connector

**Language:** English | [Deutsch](README.de.md)

Status: canonical Stock sidecar component plus separate native/patched host paths

## Canonical Stock solution

The canonical `lighttpd-stock` solution is the traffic-owning
`stock-lighttpd-sidecar` in `stock_sidecar/`. It binds only to an explicitly
configured literal `127.0.0.1` address, speaks bounded HTTP/1.1, owns the
complete client-to-private-Stock-backend exchange, and executes P1, P2, P3,
and P4 through the Common Runtime contract. One bounded worker owns the
transaction and deterministic cleanup, so this topology needs no cross-process
correlation handle or TTL registry. Event JSONL contains bounded metadata and
counters only; request and response body payloads are never emitted.

For P4, the sidecar reads one bounded response chunk at a time and appends it
once to Common/libModSecurity. In `safe` and `strict` it keeps up to 64 KiB of a
response back until Phase 4 has decided, see the
[response hold](../../docs/phase4-mode-budget.md#response-hold). A longer response is forwarded chunk by chunk, and
only response EOS invokes the final P4 decision. Safe then records `log_only`
and continues. Strict keeps the last data back until the decision and closes the
client connection on a match, so a response with `Content-Length` or chunk
framing arrives incomplete. A response that ends with the connection gives the
client no way to recognize that abort.
Stock host qualification additionally requires a real backend run in the
intended service context.

The unmodified native Stock module route (`stock-lighttpd`) is retained only as
an explicit noncanonical P1/P3 compatibility translation. It has no safe body
or EOS callbacks, is never a silent capability fallback, and must not be
enabled as a second traffic owner beside the sidecar. The patched route is a
separate logical solution.

The primary integration is now a repository-owned native lighttpd module. It
loads the connector-neutral runtime from `common/runtime`, maps real lighttpd
request and response headers into Common SDK models, evaluates ModSecurity, and
maps a disruptive Phase-1 decision to lighttpd with `http_status_set_err()`.

Verified locally against the then-selected Framework lighttpd component and libmodsecurity:

- C17 compile and link of `mod_msconnector.so` with warnings as errors;
- real lighttpd module load and configuration check;
- real foreground start, PID check, and clean stop without sending a request;
- separate real-host runtime smoke: baseline `OPTIONS *` returns 200 and
  `X-Modsec-Smoke: block` is denied with 403 by rule `1000001`;
- JSONL decision metadata contains the connector and rule ID, not body payloads.

This is a narrow, partial runtime path. In the default stock build, request and
response bodies are not implemented and are never passed to the runtime. The
separate patched Framework-synchronized pair has a source/build contract for borrowed HTTP/1.1
request ranges and identity response-entity ranges, but that contract is not a
response-body runtime proof. CRS, production hardening, security verification,
and full-matrix verification are not claimed.

The full-lifecycle profile selects a separate Framework-synchronized lighttpd
patched-host target that copies, patches, configures, builds, installs, and
stages a matching core and module together.
`runtime-smoke-lighttpd-patched` performs an isolated patched-core/module load
and the same narrow Phase-1 200/403 smoke; it remains separate from the
generic stock No-CRS target and does not promote any capability. The patched
ABI invokes its response callback in `http_chunk.c`, on the current borrowed
HTTP/1.1 entity range before transfer framing and before any socket write. The
selected configuration scope is identity only: HTTP/2 and gzip/br are excluded,
and no file/zero-copy or content-encoding route is asserted as an inspected
response path.

## Implemented path

The native module is in `module/mod_msconnector.c`. It provides:

- lighttpd plugin initialization, cleanup, and configuration registration;
- `handle_uri_clean` request-header processing;
- `handle_response_start` response-header processing;
- in the patched ABI selected by the Framework contract, synchronous borrowed request and identity
  entity-response callbacks with monotonic offsets and one response EOS;
- one Common runtime transaction per lighttpd request;
- Phase-1 block/error status mapping;
- transaction finish and storage cleanup in `handle_request_reset`.

`src/lighttpd_modsecurity_mapper.c` owns all lighttpd-specific mapping. Host
types do not enter `common/`. Mapped header arrays remain alive until request
reset because the Common runtime borrows request and response data for the
transaction lifetime.

## Configuration

The lighttpd host configuration has these server-scoped directives:

```lighttpd
server.modules += ( "mod_msconnector" )
msconnector.enabled = "enable"
msconnector.config-file = "/absolute/path/msconnector-runtime.conf"
# Required only when request_body_mode=streaming in the patched profile:
# msconnector.request-body-gate = "pre-upstream"
```

The referenced Common runtime file uses `key=value` syntax. Supported values
include rule sources, transaction-ID settings, body policy and limits,
block/error statuses, event path, and header/resource limits. The stock
Phase-1 module requires both body modes to be `none`. The separately selected
patched build accepts `none` or `streaming` for a body direction only in its
documented selected scope. For `request_body_mode=streaming`, the selected
HTTP/1.1 `mod_proxy` profile is a pre-upstream Phase-2 gate, not upstream
request streaming: lighttpd buffers client bytes until terminal EOS and the
Phase-2 decision. An allowed chunked request may then be forwarded as
`Content-Length`. The module requires the explicit server directive
`msconnector.request-body-gate = "pre-upstream"` and never enables
`FDEVENT_STREAM_REQUEST` in this profile: request ranges are inspected
through the patched borrowed request hook and proxy/upstream dispatch remains
held until request-body EOS has produced the Common P2 decision. A disruptive,
body-limit, engine, mapping, or host error terminates the request before any
upstream byte is released. Every borrowed MEM/FILE range reaches the native
engine through bounded scratch buffers; the module owns no cumulative byte
limit and selects neither Reject nor ProcessPartial. The response contract
remains restricted to HTTP/1.1 identity entity bytes. This source/build
contract is still not a real-host promotion.
The checked-in patched smoke still uses both modes as `none`; setting its
preparer to response streaming is a configuration/source-contract check, not a
Phase-4 promotion. `LIGHTTPD_PATCHED_ENTITY_ENCODING=gzip` or `br` is blocked
until the filter order and decompression behavior have real host evidence.

`config/lighttpd-native.conf` is a documented example; its two absolute
placeholder paths must be replaced. The native harness generates a runnable
configuration with managed absolute paths.

## HTTP/1.1 pre-upstream Phase-2 gate

This profile requires `mod_proxy` before `mod_msconnector` in
`server.modules`, HTTP/1.1 and the patched host/module pair. The connector
suppresses host request streaming until native P2 completes at EOS. The host
queue may retain memory/file chunks for later upstream delivery; the connector
does not impose a total body size. `server.max-request-size` remains a separate
host setting whose effective value needs real-host evidence.

The repository-owned gate runner validates a delayed Phase-2 marker as `403`
with zero preterminal upstream connections, and a delayed benign chunked
32-byte request as `200` only after EOS; lighttpd forwarded that allowed
request as `Content-Length`. Preconfigured `server.stream-request-body`, an
`Incremental` request, and an explicitly enabled body-bearing `Upgrade` plus
`gw.upgrade-with-request-body` request are rejected with `501` before an
upstream connection. Native `SecRequestBodyLimitAction` controls the engine action. HTTP/2, HTTP/3, other stream handlers,
response-body P4, and unrestricted upstream request streaming remain outside
this profile.

## Build and validation

Build, bridge self-test, config check, start smoke, and runtime smoke are
separate operations:

```sh
make -C connectors/lighttpd build-lighttpd-bridge
make -C connectors/lighttpd self-test-lighttpd-bridge
make -C connectors/lighttpd build-lighttpd-connector
make -C connectors/lighttpd check-lighttpd-config
make -C connectors/lighttpd start-smoke-lighttpd
make -C connectors/lighttpd runtime-smoke-lighttpd

# Builds and runs the traffic-owning Stock sidecar component contract.
# BUILD_ROOT must be an absolute path outside the repository.
make -C connectors/lighttpd build-lighttpd-stock-sidecar
make -C connectors/lighttpd self-test-lighttpd-stock-sidecar

# Requires LIGHTTPD_SOURCE_DIR, MODSECURITY_INCLUDE_DIR and
# MODSECURITY_LIB_DIR.  This builds a copied Framework-synchronized core and its module
# together below BUILD_ROOT/lighttpd-core-patched.
make -C connectors/lighttpd build-lighttpd-patched-host
make -C connectors/lighttpd check-lighttpd-patched-host
make -C connectors/lighttpd runtime-smoke-lighttpd-patched
```

The native build requires absolute `LIGHTTPD_SOURCE_DIR`,
`MODSECURITY_INCLUDE_DIR`, and `MODSECURITY_LIB_DIR` paths plus the generated
lighttpd `config.h` through `LIGHTTPD_BUILD_ROOT`, `LIGHTTPD_BUILD_DIR`, or
`LIGHTTPD_CONFIG_DIR`. Validation also requires `LIGHTTPD_BIN`.

`start-smoke-lighttpd` sends no requests. Only
`runtime-smoke-lighttpd` sends the baseline and blocking requests, so build,
self-test, process-start, and runtime evidence cannot be confused.

The patched target writes core and host manifests with the patch SHA-256,
binary/module paths, and artifact hashes. It refuses a stock binary/module
mix. The older bridge starter and framework sidecar smoke remain separate
historical/alternative paths. Their self-tests are not native-host runtime
evidence.

## Claim boundaries

The current runtime evidence supports only `minimal_runtime_smoke` / a
`partial_runtime_path` for request and response headers and a Phase-1 deny.
It additionally supports the narrowly scoped HTTP/1.1 `mod_proxy` Phase-2
pre-upstream gate described above; it does not promote a general request
streaming, protocol, P4, CRS, or production-readiness claim.
The patched-core compile and module-object checks establish a release-pinned
source/build contract, not a real response-body host run. It does not establish:

- a client-observed Phase-4 rule result or response-body enforcement;
- response-body blocking, late-intervention behavior, first-byte timing, or
  no-full-buffer client evidence;
- CRS completeness or any CRS claim;
- production readiness, security verification, or full-matrix verification.

## Canonical Phase-4 boundary

The stock native path has only a response-start header hook. The release-pinned
patched path adds a distinct HTTP/1.1 identity entity-body callback before
HTTP/1 transfer framing: application/backend output → selected identity entity
range → msconnector callback → HTTP/1 chunk framing (if selected) → socket.
It passes a borrowed pointer and length synchronously, tracks a monotonic
entity offset, and emits EOS at most once. Socket short writes and `EAGAIN`
occur later, so their retries cannot re-submit the entity range. This is
incremental body ingestion with end-of-stream Phase-4 evaluation; it is not a
claim that rules run per chunk.

The selected patched scope covers HTTP/1.1 identity entity output. In Safe and
Strict the module keeps up to 64 KiB of a response in the host's write queue
until Phase 4 has decided, see the [response hold](../../docs/phase4-mode-budget.md#response-hold). Safe records later
rule interventions as `log_only`. Off preserves native handling.
A native response-body-limit Reject after commit uses the H1 abort helper in
both Safe and Strict; it is never downgraded to a late rule log-only event.
Technical/API/audit failures retain their failure paths. The
[shared transaction contract](../../common/docs/transaction-phase-contract.md#optional-late-safe-rule-events)
defines the optional Safe event logging exception.

The current source adds `http_chunk_msconnector_abort_response()` to the patched
host. After irreversible output it discards queued unsent bytes, preserves the
actual sent-byte counters, disables keep-alive and suppresses final chunk
framing through the native backend error path. The module records the executed
abort action and returns `PLUGIN_BODY_HOOK_ABORT`. Strict requires
`response_body_mode=streaming`. The helper is an additive export within the
existing ABI v2 layout. Current modules require that export at load time.
Rebuild the patched host and module together. Source and build checks establish
the mechanism. A bounded native H1 diagnostic with synchronized fixed
`Content-Length` output observed Safe `200` with 49/49 bytes and `log_only`,
Strict `200` with 21/49 bytes and `abort_connection`, and a healthy `200` follow-up.
P1–P3 and compact precommit P4 denials returned `403`.
Candidate4 also exercised an explicit native response-body-limit Reject:
both Safe and Strict ended after 65535/65537 declared bytes with a correlated
`body_limit` deny and host `abort_connection`; the follow-up returned `200`.
The client prefix preceded release of the upstream tail, and no reset
`phase_sequence` error appeared. This task-local synthetic
diagnostic does not qualify the canonical Framework lifecycle or the real Stock
host. Existing capability evidence retains its original revision binding. The capability
manifest labels the H1/P4 mechanisms `implemented_not_asserted` pending canonical
qualification; this is no supported or verified capability promotion.

Both routes select HTTP/1.1 for qualification. Stock HTTP/2 would require a separate
stream-capable traffic path with framing, flow control and cancellation handling.
Patched HTTP/2 requires an admitted TLS-H2 build and a native stream hook with
stream-specific intervention. Each route requires an explicit product decision
and its own P1–P4, progressive-delivery, concurrent-stream and recovery evidence.
The current H1 work makes no H2 support commitment. gzip/br and unexamined
file/zero-copy output require their own contracts and evidence.

The existing Phase-1 header deny is separate evidence.  Events and reports
remain metadata-only and never include a response-body payload.

## Phase-4 mode and response-body limit ownership

The default mode is `off`; the shared configuration recognizes `off`, `safe`,
and `strict`, subject to the profile admission described above.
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
unknown legacy keys are rejected during configuration loading. Independent chunk/message/frame, timeout, overflow and transport limits
remain active in every mode. The stock sidecar uses bounded streaming response
blocks; it does not retain a complete response body.

See [the cross-connector response-limit ownership contract](../../docs/phase4-mode-budget.md)
for the exact scope, compatibility boundary and validation limitations.

## Native body policy and remaining host limits

Request limit/action belong exclusively to `SecRequestBodyLimit` and
`SecRequestBodyLimitAction`; response limit/action belong exclusively to
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. The connector adds no
body-size option, default or cumulative enforcement. Bounded IO blocks and
checked counters do not select an engine limit or action.

The stock sidecar ingests request blocks into the native engine and a private,
immediately unlinked spool file. It replays the file only after native P2 allows
the request. Disk/filesystem failures fail closed; no full-body RAM allocation or
connector total-body cap remains. Patched-host request queue storage and its own
`server.max-request-size` need independent host evidence.

The optional technical CLI argument `--spool-directory /var/lib/msconnector/lighttpd-stock/safe`
selects request-spool storage. Without it, the sidecar uses the parent of
`--config`. The directory must already exist, be canonical, owned by the
effective service UID, writable and mode 0700. Startup checks the ancestor
chain, pins no-follow directory descriptors and verifies file creation. For
configuration under `/etc`, supply a separate private runtime directory. There
is no environment or public temporary-directory fallback. Request files are
0600, created exclusively beneath the pinned directory and immediately unlinked;
this storage option introduces no total-body limit.

The shipped argv records select separate disk-backed private directories under
`/var/lib/msconnector/lighttpd-stock/{all,off,safe,strict}`. Launch a profile as the
service UID using `python3 connectors/lighttpd/launch_stock_sidecar.py --profile safe`.
The launcher accepts only `all`, `off`, `safe` and `strict`, reads their fixed
repository argv records, and executes the installed native component at
`/usr/libexec/msconnector/lighttpd-stock-sidecar`. Arbitrary executable paths,
argv-file paths and extra options are unsupported. It validates ownership,
permissions and native artifact type, then executes through a pinned descriptor. The launcher provisions missing
spool directories and rejects unsafe existing paths without changing their
permissions. Configuration parents such as `/etc/lighttpd` may remain 0755;
spool directories must be effective-UID-owned 0700. `--install-root` relocates
the fixed component path and absolute config/spool paths for staged installations;
external builds must be staged at that fixed component path. Runtime config contents
still need installation-specific rules and event paths.

`--spool-capacity-bytes` defaults to 268435456 (256 MiB) aggregate outstanding
spool reservations per process, rounded to filesystem blocks.
`--spool-free-reserve-bytes` defaults to 67108864 (64 MiB) unprivileged available
free space. These are technical disk admission capacities, independent of native
WAF body policy. After P1 allows, admission checks the pinned filesystem,
preallocates the complete declared request with `posix_fallocate`, and rechecks
the free-space floor before any native body append. Failure returns 503 and a
connector resource error, never a WAF BODY_LIMIT event. There is no sparse-file
fallback. Reservations remain held until the descriptor closes on every exit,
including replay, cancellation and receipt failure. A directory lifetime lock
rejects a second sidecar process using the same directory. Deadline checks before
and after allocation do not make synchronous regular-file calls cancellable.

An administrator must provision root-owned non-writable ancestors before an
unprivileged service can use `/var/lib`: for example,
`install -d -o root -g root -m 0755 /var/lib/msconnector /var/lib/msconnector/lighttpd-stock`,
then `install -d -o SERVICE_UID -g SERVICE_GID -m 0700 /var/lib/msconnector/lighttpd-stock/safe`
(and the other selected profiles). These commands describe initial provisioning;
do not use them to repair existing unsafe paths implicitly. The launcher can
create missing children only where its effective UID has directory write
permission; it validates administrator-provisioned paths without elevation.
