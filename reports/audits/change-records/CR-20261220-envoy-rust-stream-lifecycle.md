# Change Record: CR-20261220-envoy-rust-stream-lifecycle

**Language:** English | [Deutsch](CR-20261220-envoy-rust-stream-lifecycle.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261220-envoy-rust-stream-lifecycle |
| Date (UTC) | 2026-12-20 |
| Base revision | `f6804b6f6ac5c472fcde09735faa4cbafbc8a87d` |

## Motivation and problem statement

Port Envoy's gRPC stream admission, receive deadlines and observed request-header handling from the Go adapter into the Rust connector. The previous Rust stream handler accepted streams without a service-wide limit and skipped the header inspector for observed requests.

Continue the migration with host and wire adapters for eight of the ten profiles. Each replacement needs its own host acceptance before the legacy implementation can be removed.

## Acceptance criteria

The cap applies across connections and releases capacity on EOF and timeout. The earlier deadline reports `DEADLINE_EXCEEDED`. Observed headers reach the inspector once, and the stream omits the reply. Configuration rejects invalid integer values at startup.

Exercise the ported host mappers and codecs against their legacy semantics. All connector crates forbid `unsafe` code at compilation. Match valid SPOP and MSE1 encoder output against C.

## Implementation decision and rationale

The transport-neutral libModSecurity binding is now shared by the Envoy
ext_proc, stock lighttpd sidecar and HAProxy request-only SPOP binaries.
Each transport retains its own request mapping and decision delivery. The
Core and native FFI source were used through their existing public APIs.

An owned Tokio semaphore permit follows per-stream state. The earlier idle or lifetime deadline is checked while receiving messages. The legacy sample supplies defaults of 64 streams, `30000` ms idle and `300000` ms lifetime, with the legacy cap of 128. Request headers can be borrowed from the wire request during inspection. Other observed messages remain silent.

Apache, NGINX, HAProxy HTX and patched lighttpd reuse the shared mapper contracts. Stock lighttpd classifies upstream responses. SPOP and MSE1 framing stay with their respective connectors. The Traefik reader distinguishes EOF between frames from an incomplete frame. Envoy extracts authority, method and original target from its request headers.

## Changed files

- `modsecurity-connectors/engvoyext_proc/build.rs`, `src/native/` and `tests/native_grpc.rs` connect the binary to the existing Core phase callbacks and the safe engine wrapper.
- `modsecurity-connectors/native-engine/`, `lighttpd/src/bin/lighttpd_stock_sidecar.rs` and `haproxy/src/{bin/haproxy_spop_request.rs,spop/diagnostic.rs}` share the binding and add two host transports.

- `modsecurity-connectors/engvoyext_proc/Cargo.toml`, `src/main.rs`, `src/lib.rs`, `src/server.rs`
- `modsecurity-connectors/engvoyext_proc/tests/grpc.rs`, `tests/service.rs`
- `Cargo.lock`, `modsecurity-connectors/engvoyext_proc/src/request_head.rs`
- Crate sources and manifests under `modsecurity-connectors/apache`, `modsecurity-connectors/nginx`, `modsecurity-connectors/haproxy`, `modsecurity-connectors/lighttpd` and `modsecurity-connectors/traefik`
- `modsecurity-connectors/README.md`, `modsecurity-connectors/README.de.md`, `docs/AI-HANDOFF.md`, `docs/AI-HANDOFF.de.md`
- Local migration plan and progress log, plus this Change Record pair

## Commands executed

- `cargo build --offline --locked --workspace --all-targets` passed against libModSecurity 3.0.18.
- `cargo build --offline --locked --workspace --release` passed with the three host binaries.
- `cargo test --offline --locked --workspace --exclude modsecurity-core` passed 34 connector and 20 FFI tests. The two native gRPC cases started the binary with valid and invalid rules. The separate Core run passed 453 of 455 tests. Two tests failed at `chown` with `EINVAL` in the mapped-user sandbox.
- `cargo test --offline --locked --package modsecurity-connector-envoy-ext-proc` passed 19 tests. The observed-header regression failed before the handler change.
- The later `cargo test --offline --locked --no-fail-fast` across all six connector crates passed 32 tests. The initial Apache fixture failed with `missing client endpoint`. The fixtures were corrected against the existing contract.
- `cargo fmt --package modsecurity-connector-envoy-ext-proc -- --check` and scoped `git diff --check` passed.
- `RUSTDOCFLAGS=-Dwarnings cargo doc --offline --locked --no-deps --package modsecurity-connector-envoy-ext-proc` passed.
- Rustfmt and `RUSTDOCFLAGS=-Dwarnings cargo doc --offline --locked --no-deps` passed for all six connector crates.
- `cmp -s c.out rust.out` passed for 4,096 SPOP and eight MSE1 frames, totaling 266,555 bytes per implementation. The harness used the extracted C frame-building functions and the Rust codecs.
- The binary rejected all nine checks covering `0`, `-1` and `text` for the three new settings. A local check matched technical literals and relative links in both documentation pairs.
- `make check-bilingual-docs check-doc-links` was blocked by the Python 3.15.2 pin. Diagnostic runs under Python 3.15.3 reached both Framework checkers, which rejected the checkout as a connector product checkout.

## Security impact

The adapter bounds the number of active processing streams and waits for inbound messages for a bounded time. Observability retains the no-reply behavior when the inspector returns a disruptive decision.

Frame length checks precede payload access. Connector compilation forbids `unsafe` code. The workspace FFI and Core memory clearing still contain existing `unsafe` code.

## Runtime evidence

The generated gRPC client exercised the Rust tonic service over loopback. The tests covered independent connections, overload, EOF, both deadline causes and reuse of the released slot. The native binary also evaluated rules in all four phases. A real Envoy 1.40.2 with the streaming template returned HTTP 403 for P1, P2 and P3 and HTTP 200 for an allowed request and follow-up. The native audit log records the P4 rule match.

The stock lighttpd sidecar passed 18 HTTP/1.1 cases with the real lighttpd
origin, directly and through stock Apache and NGINX. Each route returned
403 for separate P1 through P4 decisions and 200 for the allowed and
follow-up requests. Origin access and native audit rule IDs were checked
for every request. HAProxy used the SPOP agent to allow and deny real
requests in the existing request-only profile, including a request while
another SPOP connection was idle.

The next host runs passed HTTP/1.1, HTTP/2 and HTTP/3 for Envoy ext_proc,
Envoy gRPC composite, Traefik native UDS, HAProxy request-only SPOP and the
NGINX sidecar frontend. Apache passed HTTP/1.1 and HTTP/2 in the separate
sidecar profile. The composite service retains one native transaction
across the request and response filters. The Traefik UDS service uses the
existing Go host plugin and tested the safe commit policy.

## Known limitations

The native binary requires `ENGVOYEXT_PROC_RULES_FILE` and uses a dedicated engine thread. Its proven host path uses ordered `STREAMED` events over HTTP/1.1 with TLS. P4 keeps the legacy `off` policy after the response headers pass. A permanently blocked native call can delay worker shutdown, and abort-time audit finalization remains open.

## Remaining risks

Full connector replacement requires host-profile parity. Apache and NGINX
still need native modules. The stock sidecar buffers bodies and rejects
trailers. HAProxy response processing and audit finalization for an allowed
request in the request-only profile remain open.

Envoy ext_authz and Traefik forwardAuth share a pending HTTP authorization service and response-companion lifecycle. The legacy paths still provide the reference for complete host behavior.

## Checks not run and rationale

Clippy is unavailable in the local toolchain. The Envoy run covered a single profile. H2, H3, further body modes, late host enforcement and Rust 1.88 CI remain pending.

## Final diff and review status

The scoped diff and stream ownership paths were reviewed. Results apply to the local working tree and the Envoy gRPC slice.
