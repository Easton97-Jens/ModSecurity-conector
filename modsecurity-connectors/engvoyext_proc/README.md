# Envoy Rust gRPC service

**Language:** English | [Deutsch](README.de.md)

`engvoyext_proc` runs the actual libModSecurity backend through Core
`Runtime`/`RuntimeTransaction`. One dedicated native owner handles admitted
gRPC streams using bounded channels and local futures. Native handles stay on
that thread. This is I/O concurrency; CPU/process workers and hard native
interruption remain required migration work.

The operator selects exactly one nonempty input:

- `ENGVOYEXT_PROC_RUNTIME_CONFIG`: the shared Runtime configuration file;
- `ENGVOYEXT_PROC_RULES_FILE`: the retained rules-only entry, using streaming
  request/response bodies, `phase4_mode=off` and `x-request-id` selection.

With the explicit SDK selected, build `cargo build -p
modsecurity-connector-envoy-ext-proc --locked`. For example:

```sh
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
MSCONNECTOR_ENVOY_NATIVE_RUN_ID=operator-run \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

Unset the other input when changing selection. A configuration can contain:

```ini
enabled=on
rules_file=/private/envoy/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/envoy/events.jsonl
```

Use trusted operator files and the existing Core path/permission requirements.
The event destination needs an owned private parent. Request mode can be
`streaming` or `buffered`; response mode must be `streaming`. This preserves
the integration target's buffered-request support. Configure Envoy's processing
mode consistently; the service does not reconfigure the external host. The
[streaming template](../../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
also supplies the required request transport attributes.

`MSCONNECTOR_ENVOY_NATIVE_RUN_ID` is optional operator provenance with at most
80 ASCII alphanumeric/`._-` bytes; empty/unset means no run identity. The value
enters Core's trusted-run-ID API. Request headers and processing attributes
cannot select it. Event identity is connector `envoy`, integration `ext_proc`,
canonical profile `envoy-ext-proc`. Transaction IDs come from the actual
Runtime configuration and are returned through `msconnector/transaction.id`
dynamic metadata. Envoy must receive the `msconnector` untyped namespace.

The service remains plaintext and unauthenticated, defaulting to
`127.0.0.1:9903`. Protect a deployment's RPC trust boundary. Existing settings
remain available:

| Setting | Default / behavior |
| --- | --- |
| `ENGVOYEXT_PROC_LISTEN` | `127.0.0.1:9903`; composite mode requires loopback |
| `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` | 4194304; per decoded message, not a native total inspection limit |
| `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` | 64, capped at 128 |
| `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` | 30000 |
| `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` | 300000 from admission |
| `ENGVOYEXT_PROC_COMPOSITE` | `1` enables the existing gRPC authorization/response association; default `0` |

Core configuration additionally controls ordinary-header and event budgets.
Existing transport ceilings remain in force. Native inspection limits and
Reject/ProcessPartial policy belong to libModSecurity. Appending a chunk does
not invent body EOS; the native decision finishes at declared EOS or trailers.
P1/P2 and pre-commit P3 interventions produce the checked immediate response.

After the response-header protocol stage, body callbacks conservatively mark
the response committed, as the retained bridge does. A completed late rule in
Off/Safe mode permits RPC Continue; native P4/audit still runs. Strict returns
gRPC `ABORTED`. Native response-body Reject returns a terminal gRPC failure
even in Safe mode; it cannot become a rule-only Continue. These are RPC-layer
outcomes. The adapter does not invent an observed downstream HTTP status,
physical connection abort or host-action event.

Known read deadlines reach the original native transaction as engine timeout.
Invalid order/EOF records a protocol failure; otherwise dropping an unfinished
owner records local connector failure, retaining an already known cause.
P5 and native cleanup use Core ownership. SIGTERM/SIGINT stops admission and
drains streams before joining the owner. Native callbacks remain synchronous;
deadlines are checked around calls and cannot preempt one. The copied
transaction/run IDs use the already selected zeroize 1.9.2. Startup and inbound
error logs classify failures without dumping rule text, operator paths or peer
status messages.

The gRPC composite path still transfers the original session through its
existing one-use association. A real SDK test observes authorization followed
by response processing with one transaction ID and one cleanup. This does not
complete canonical ext_authz registry/lease ownership or the separate HTTP/MRC1
service; those remain migration work.

Thirteen actual executable/SDK tests cover existing P1-P4/audit behavior,
buffered P2, configured budgets and admission recovery, operator run identity,
normal/timeout cleanup, native Reject at EOS, Safe/Strict RPC outcomes,
observability, composite continuity, startup refusal and graceful shutdown.
JSON checks verify event identities, links and cleanup counts. Independent
hash recomputation and complete C/event differential are separate evidence.
The standard serde_json test reader adds only reviewed dev-graph packages;
existing locked package versions remain unchanged.

Full Envoy-host/physical late-action acceptance, remaining HTTP/ext_authz
adoption, comprehensive configuration/protocol/fault/fuzz/mutation/load parity
and multicore qualification remain open. Retained C/Go references remain
available until matching acceptance. Parent gitlink/pins and MRTS are unchanged.
