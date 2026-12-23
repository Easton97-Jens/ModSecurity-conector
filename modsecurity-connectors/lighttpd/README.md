# Rust stock-lighttpd sidecar

**Language:** English | [Deutsch](README.de.md)

`lighttpd_stock_sidecar` owns the HTTP/1.1 exchange and uses Core
`Runtime`/`RuntimeTransaction` with libModSecurity through modsecurity-rs.
Requests stream into a private disk spool before replay to one fixed origin;
responses stream progressively in 2 KiB blocks. The native patched-lighttpd
plugin is a separate, unfinished profile.

Build with explicit SDK include/library directories and an external
`CARGO_TARGET_DIR` using `cargo build --locked -p modsecurity-connector-lighttpd`.
The operator configuration and rules are trusted inputs. For canonical CLI
startup, use a private, effective-user-owned directory with mode 0700:

```sh
MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID=operator-run \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar" \
  --config /private/lighttpd/runtime.conf \
  --listen 127.0.0.1:8081 --upstream 127.0.0.1:8082 \
  --spool-directory /private/lighttpd/spool \
  --spool-capacity-bytes 268435456 \
  --spool-free-reserve-bytes 67108864 --timeout-ms 10000
```

CLI endpoints must be distinct literal `127.0.0.1` addresses with nonzero ports.
The first three options are required; the spool defaults to the configuration
parent. Explicit CLI startup ignores legacy input-selection environment variables.
With no arguments, select exactly one nonempty `LIGHTTPD_STOCK_RUNTIME_CONFIG`
or `LIGHTTPD_STOCK_RULES_FILE`. The latter preserves streaming native body APIs,
`phase4_mode=off` and `x-request-id`. Legacy listener/upstream variables remain:

| Environment setting | Behavior |
| --- | --- |
| `LIGHTTPD_STOCK_LISTEN` | Default `127.0.0.1:8081`; loopback only; ephemeral port zero allowed |
| `LIGHTTPD_STOCK_UPSTREAM` | Required distinct loopback socket address with nonzero port |
| `LIGHTTPD_STOCK_SPOOL_DIRECTORY` | Private 0700 directory; defaults to selected input's parent |
| `LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES` | Aggregate reserved request disk bytes; default 256 MiB |
| `LIGHTTPD_STOCK_SPOOL_FREE_RESERVE_BYTES` | Filesystem free-space reserve; default 64 MiB |
| `LIGHTTPD_STOCK_TIMEOUT_MS` | Total admitted exchange deadline; default 10000 ms |
| `MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID` | Optional trusted operator provenance; at most 80 ASCII alphanumeric/`._-` bytes; empty/unset omits it |

All numeric options are checked positive decimal values. An actual Runtime
configuration can contain:

```ini
enabled=on
rules_file=/private/lighttpd/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/lighttpd/events.jsonl
```

Both body modes must be `streaming`. Core owns configuration, ordered P1-P5,
native finalization and cleanup. Header/event budgets and the configured
128-byte transaction-ID policy apply. Transport headers are additionally
bounded to 256 fields and 65536 bytes. Event identity is connector `lighttpd`,
integration `stock-lighttpd-sidecar`, profile `lighttpd-stock`. Request headers
cannot select operator run provenance.

The spool pins a validated private directory without following symlinks,
holds its exclusive lifetime lock, and creates unlinked private 0600 files.
It reserves aggregate disk and real extents before native ingestion, checks
available blocks/free reserve, and releases reservations on every owned exit.
Full replay follows accepted P2, including native `ProcessPartial`; inspection
limits do not silently truncate the origin request. Native Reject may return
403. Resource admission may return 503. These policies are distinct. There is
no retained 1 MiB transport assembly limit.

The HTTP parser preserves header bytes/case, validates Host/origin-form targets,
rejects CONNECT/upgrades, unsupported hop headers, ambiguous framing, Expect
(417) and trailers. Chunked requests are decoded for spool/replay; responses
retain chunked, fixed-length or close framing. Interims precede final P3.
HEAD and 304 retain representation metadata; 204 has no body.

Response commitment is recorded after positive socket writes, including partial
writes followed by failure. P4 completes at actual EOS after progressive output.
Ordinary late rules continue under Off/Safe; Strict performs an observed owned
shutdown. Native response Reject remains terminal even in Safe. The final
chunk terminator is sent only after accepted P4. All fixture payload bytes may
already have arrived before a late stop; incomplete chunk framing does not
prove withheld payload or TCP RST. A host outcome is carried by the original
event type with nonempty `actual_action`, not a separate `host_action` event.
Upstream/client failures, timeouts and owned shutdown keep distinct causes.

SIGTERM/SIGINT stops admission and cancels pending local exchanges. One
current-thread LocalSet/`Rc` owner keeps native handles non-Send, with 16 local
I/O futures and backlog 64. Deadlines cover awaited operations and checks around
native/file calls; synchronous calls are not hard-preemptible. CPU workers,
hard native-hang isolation and reload remain required migration work.

Optional `STOCK_SIDECAR_RECEIPT_PATH` and a 64-lowercase-hex operator
`STOCK_SIDECAR_RECEIPT_BINDING` publish one private atomic no-replace JSON
receipt from the finalized live snapshot. Both hashes use standard SHA-256.
Allow requires completed P1-P4, cleanup and completed socket output; non-allow
retains actual contract state without inventing a host outcome. Receipts persist
neither bodies nor opaque handles, and are not an authentication mechanism.

Twenty-three component tests and seventeen actual executable/SDK tests cover
private spool/path/quota behavior, HTTP framing, real first-byte-before-EOS
delivery, Off/Safe/Strict/native Reject, large replay/ProcessPartial, receipts,
half-close/reset, timeout, signal cleanup and startup controls. Event tests
check original identities, global chain links and one cleanup per transaction;
they do not independently recompute the Common event hash. Qualification used
libModSecurity 3.0.19. Complete lighttpd-host/version/protocol/configuration,
C differential, fault/fuzz/mutation/load and multicore acceptance remain open.
Retained reference code is not retired by this checkpoint.
