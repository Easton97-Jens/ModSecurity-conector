# Rust stock-lighttpd sidecar

**Language:** English | [Deutsch](README.de.md)

`lighttpd_stock_sidecar` uses Core `Runtime`/`RuntimeTransaction` and the
libModSecurity backend through modsecurity-rs. The current HTTP/1 transport
buffers each request and response up to 1 MiB and completes P4 before sending
the response. Canonical C streaming, private spool/replay, CLI and physical
write/late-action parity remain required migration work. The patched-lighttpd
native plugin is a separate profile and remains unfinished.

Select exactly one nonempty operator input:

- `LIGHTTPD_STOCK_RUNTIME_CONFIG`: an actual shared Runtime configuration;
- `LIGHTTPD_STOCK_RULES_FILE`: the retained rules-only entry, selecting
  streaming native body APIs, `phase4_mode=off` and `x-request-id`.

With the explicit SDK include/library directories and external
`CARGO_TARGET_DIR` configured, build with `cargo build --locked -p
modsecurity-connector-lighttpd`. For example:

```sh
LIGHTTPD_STOCK_RUNTIME_CONFIG=/private/lighttpd/runtime.conf \
LIGHTTPD_STOCK_LISTEN=127.0.0.1:8081 \
LIGHTTPD_STOCK_UPSTREAM=127.0.0.1:8082 \
MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID=operator-run \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar"
```

Unset the other input when changing selection. A configuration can contain:

```ini
enabled=on
rules_file=/private/lighttpd/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/lighttpd/events.jsonl
```

Both native body modes must be `streaming`, matching the canonical integration.
This names the Core/native API mode; the current HTTP transport still assembles
the complete body. Use trusted configuration files and Core's existing private
event-parent/path requirements. Core header/event budgets apply in addition
to the transport limits. Native inspection limits and Reject/ProcessPartial
policy belong to libModSecurity. Native body Reject can return 403; the current
1 MiB HTTP assembly limit returns 413 for a request and 502 for a response.
These are different policies.

| Setting or limit | Current behavior |
| --- | --- |
| `LIGHTTPD_STOCK_LISTEN` | Default `127.0.0.1:8081`; loopback only; port zero is allowed |
| `LIGHTTPD_STOCK_UPSTREAM` | Required loopback socket address with nonzero port; cannot equal the listener |
| `MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID` | Optional operator-only provenance, at most 80 ASCII alphanumeric/`._-` bytes; empty/unset omits it |
| Concurrent connections | 16 local I/O futures on one current-thread executor |
| Exchange / connection deadline | 10 seconds / 20 seconds; synchronous native calls cannot be preempted |
| HTTP headers | 128 fields, 128 KiB parser buffer, plus actual Core budgets |
| Body assembly | At most 1 MiB per body; no disk spool or progressive response delivery yet |

Native handles remain non-Send on that executor through `Rc`; this is I/O
concurrency, not qualified multicore workers or hard native interruption.
Event identity is connector `lighttpd`, integration `stock-lighttpd-sidecar`,
canonical profile `lighttpd-stock`. Operator run identity enters Core's trusted
API and cannot be selected by a request. Transaction ID selection now follows
the configured Core policy, including its 128-byte bound, replacing the older
prototype's hard-coded 64-byte `x-request-id` selector. Copied operator identity
uses the already selected zeroize 1.9.2.

The transport keeps one fixed origin, validates Host/origin-form targets,
rejects CONNECT/upgrades, removes hop-by-hop fields and refuses trailers.
HEAD, 204 and 304 responses have no body. HEAD preserves a declared length;
the existing Hyper transport omits the optional 304 length. This is valid under
[RFC 9110 section 8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6),
and does not prove complete reference-header parity. Chunked bodies without
trailers are accepted and reassembled before inspection/forwarding.

Core owns ordered processing, P5/finalization and native cleanup. Known framing
errors and body limits retain their own cause; an expired exchange records
timeout. SIGTERM/SIGINT stops admission and cancels pending local connections;
unfinished owners record connector failure without inventing a client or
upstream disconnect. Enforceable native denials survive a logging failure.
Startup/native diagnostics omit raw rule text and operator file paths.

Twelve actual executable/SDK tests exercise P1-P4, redirects, legacy selection,
configured IDs/header budgets and recovery, native Reject, host body limits,
chunked/trailer/bodyless HTTP behavior, protocol failure, timeout, SIGTERM and
startup refusal. JSON checks cover original identities, cross-transaction event
links and one cleanup per transaction. They do not independently recompute
hashes. The test-only serde_json edge reuses the already reviewed locked graph.

The current transaction finalizes before Hyper writes the assembled response.
There is no physical write acknowledgment or host-action event. These tests
do not establish an actual lighttpd host, canonical streamed/spooled transport,
full C differential, faults/fuzz/mutation/load, reload or multicore acceptance.
All remain required; retained reference code is not retired by this checkpoint.
