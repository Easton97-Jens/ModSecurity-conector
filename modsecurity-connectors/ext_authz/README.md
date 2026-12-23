# Standalone Envoy ext_authz

**Language:** English | [Deutsch](README.de.md)

`envoy-ext-authz` is a thin entry into the same native application as
`engvoyext_proc`. It selects the canonical `envoy-ext-authz` profile and serves
gRPC Authorization.Check by default and the mandatory response-only ext_proc observer.
P1/P2 and P3/P4 keep the original Core transaction through CompanionRegistry.
All SDK calls use the native-engine bridge and modsecurity-rs; the separate
prototype engine is removed.

## Configuration and compatibility

The executable name and port 50051 are preserved. Its default listener is
`127.0.0.1:50051`; the former prototype wildcard default is replaced by the
canonical composite's loopback requirement. An explicit non-loopback listener
or `ENGVOYEXT_PROC_COMPOSITE=0` is rejected before readiness.

Both binaries use the existing `ENGVOYEXT_PROC_*` operator environment.
Select exactly one nonempty `ENGVOYEXT_PROC_RUNTIME_CONFIG` or
`ENGVOYEXT_PROC_RULES_FILE`. Only the standalone entry uses its existing
`rules/poc.conf` when both inputs are completely absent. Explicit empty or
ambiguous inputs are errors and never select that demonstration fallback.

Build with the selected SDK include/library roots. For operator deployment:

```sh
rtk bypass env ENGVOYEXT_PROC_RUNTIME_CONFIG="$RUNTIME_CONFIG" \
  ENGVOYEXT_PROC_LISTEN=127.0.0.1:50051 \
  cargo run --locked --package modsecurity-connector-envoy-ext-authz \
  --bin envoy-ext-authz
```

`RUNTIME_CONFIG` is an absolute operator-owned shared Runtime configuration.
The direct `engvoyext_proc` entry keeps its existing 127.0.0.1:9903 default,
explicit composite selection and required operator rule/configuration input.
See the [shared Envoy guide](../engvoyext_proc/README.md) and
[composite template](../../connectors/envoy/config/envoy-ext-authz-composite.yaml.in).

For private HTTP authorization, explicitly select
`ENGVOYEXT_PROC_AUTHZ_TRANSPORT=http` and an unused absolute
`ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET`. The
[HTTP template](../../connectors/envoy/config/envoy-http-ext-authz-composite.yaml.in)
keeps the gRPC response observer. Its HTTP link requires Linux, an owned 0700
canonical parent, a 0600 socket and the same real kernel UID/GID for Envoy and
service; there is no TCP fallback. HTTP mode does not serve gRPC
Authorization.Check. The shared guide documents framing, fixed host context,
guarded handoff, denial status restoration and remaining RPC trust boundaries.

## Ownership and limits

The application shares native startup, one owner, registry admission/expiry,
original transaction handoff, typed errors and graceful SIGTERM/SIGINT shutdown.
The existing defaults remain: 4 MiB gRPC message limit, 64 active streams
(maximum 128), 30-second receive idle bound and 300-second stream lifetime.
Operator overrides follow the same parser and bounds as the shared entry.

The application forwards the resolved native SDK runtime-path metadata to the
thin executable, which emits its own final ELF rpath. No extra direct SDK
dependency or alternate inspection path is added.

Startup/CLI tests and real-host validation are separate evidence layers.
The selected SDK is 3.0.19; the existing minimum SDK contract remains unchanged.
Full HTTP ext_authz acceptance, experimental dynamic modules, full protocol/version/
configuration/fault/fuzz/mutation/load/worker/multicore/hard-hang acceptance
and the complete migration remain required.
