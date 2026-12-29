# Rust lighttpd adapters

**Language:** English | [Deutsch](README.de.md)

`lighttpd_stock_sidecar` owns the HTTP/1.1 exchange and uses Core
`Runtime`/`RuntimeTransaction` with libModSecurity through modsecurity-rs.
Requests stream into a private disk spool before replay to one fixed origin;
responses stream progressively in 2 KiB blocks. The native patched-lighttpd
plugin is a separate opt-in adapter described below.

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

## Native patched plugin

Feature `native-patched` builds the actual `mod_msconnector_plugin_init` loader
entry against generated bindings from the selected external lighttpd 1.4.85
ABI-2 SDK. Stock headers and incompatible hook ABIs are refused. This artifact
contains no legacy null loader entry and uses no project C plugin or C shim.
The external server and its existing approved hook patch remain prerequisites.

Build the external SDK with the existing
`connectors/lighttpd/build/build_patched_core.sh`, following its checked-in
version/archive contract. Then select protected libModSecurity include/library
paths, an external Cargo target and build root, and invoke:

```sh
"$PYTHON" modsecurity-connectors/lighttpd/tools/build-native.py \
  --sdk-build-info "$SDK_BUILD_INFO" \
  --sdk-build-info-sha256 "$SDK_BUILD_INFO_SHA256" \
  --archive "$LIGHTTPD_ARCHIVE" --build-root "$BUILD_ROOT/native-review" \
  --jobs 4
```

The helper verifies the official archive, unchanged approved patch and patched
release bytes, generated configuration, exact host/hooks, selected native
library, compiler, Rust source and lockfile. A closed list of SDK bootstrap
outputs is separately hashed; independent reproduction of those generated
outputs is not claimed. Optional `--cargo-target` reuses a protected, exclusively
leased task cache. The review retains an immutable compiled module and an
external-module directory containing `mod_msconnector.so`. A successful build
review alone proves no HTTP behavior.

Load the reviewed module directory with the actual host's `-m` option. Native
configuration uses these global directives:

```lighttpd
server.modules += ( "mod_msconnector" )
msconnector.enabled = "enable"
msconnector.config-file = "/private/lighttpd/runtime.conf"
msconnector.request-body-gate = "pre-upstream"
msconnector.expose-host-transaction-id = "disable"
```

The existing Core configuration selects `lighttpd`, rules, events and body/phase4
policy. Request and response modes support `none` or `streaming`; buffered modes
are refused. Streaming requests require the explicit `pre-upstream` gate; a
nonempty gate with request mode `none` is refused. Strict requires streaming
response inspection. Disabled modules do not load a missing runtime file.

Thread-owned shared `HostRuntime`/`HostSession` retain the original Core runtime
through native transaction cleanup. Bindings use actual SDK structures and
typed callbacks. Memory/file body ranges are consumed synchronously, with
bounded scratch for file slices and no mutation of the host file cursor.
Reentrant host calls run after Rust borrow guards are released. P1/P2 enforce
before upstream dispatch; P3 sees parsed final headers before lent entity bytes.
Complete HEAD/204/304 metadata establishes an empty logical entity. Informational
and previous-response writes are excluded from final-response commitment.

P4 uses observed host commitment: Safe continuation follows Core policy, Strict
calls the selected native abort hook, and native Reject remains terminal under
Safe. An ordinary premature upstream EOF retains its typed cause without
fabricating EOS. Reset removes one native slot before dropping its owner;
unknown unfinished resets remain connector failures. Event identity is connector
`lighttpd`, integration `patched-native-lighttpd`, profile `lighttpd-patched`.
Optional trusted `MSCONNECTOR_LIGHTTPD_NATIVE_RUN_ID` is operator provenance;
requests cannot supply it. Exposed host IDs are an opt-in diagnostic.

The Framework's separate `lighttpd_patched_native` lane checks actual host/module/
library mappings, twelve startup controls, 22 HTTP cases/22 original transactions/
108 original events, rule outcomes, native limits, actual client-prefix-before-EOS
Safe/Strict decisions, upstream truncation, recovery and unforced cleanup. Stable
and actual Rust 1.90 runs use libModSecurity 3.0.19. This qualifies bounded
single-process, identity-encoded H1 only. Full version/protocol/configuration,
reload/worker/multicore, encoding, C differential, fault/fuzz/mutation/load and
hard native-hang acceptance remain required.

### Original P1 catalogue source candidate (2026-12-29)

The Framework now provides an explicit `connector_native_tests.lighttpd_catalog`
caller for separate `--route stock` and `--route patched` original-case runs.
It preserves both original No-CRS P1 YAML definitions, rules/preamble, input
bytes, HTTP 403/429 expectations and audit IDs 1100001/1100002/messages. It adds
no request correlation header. Stock uses a fresh one-shot service for each
case and binds Core fallback `lighttpd-1` through the owned process/event file/
snapshot; patched joins its native response ID and host PID. Existing Stock
429 `rate_limit` and patched `deny` host actions remain distinct.

The minimal existing host-preparation extracts preserve all original statement
sequences and checks, including 12 patched configuration controls. Both routes
retain streaming body modes and refuse buffered-P2 cases before native work.
The [Framework native caller documentation](../../modules/ModSecurity-test-Framework/connector_native_tests/README.md)
provides the explicit profiles, original paths, build-review/SDK/source
prerequisites and command. Default75 selectors/98 cases are unchanged.

This increment changes Framework callers and paired reader documentation;
Parent Rust, SDK, dependencies and version/pointer contracts remain unchanged.
The 43 focused methods (16 new/27 existing) pass, including original request
serialization, audit failure, event ownership/normal cleanup and one-shot
process sequencing. Native/compiler builds, hosted original-case execution,
canonical acceptance, independent review and publication have not run for this
candidate. Earlier host evidence stays at its original source pair. Coverage
is NOT_RUN because the already-owned environments lack `coverage.py`; no tool
is installed. Full-profile acceptance remains 0/10; stock protected attestation,
P2 buffering, Strict/late action, threads, reload and whole-heap claims stay open.

The two affected real metadata guards also pass: 45 focused methods in total.
Official Rust/default binding checks and archive generation/check pass with
125 Framework sources, 311 Parent sources and all 14 rows referencing the exact
436-source graph. The archive records 10181 available definitions/767 sources,
not executed WAF cases.


### Stock snapshot expectation follow-up (2026-12-29)

Historical native evidence stays at Parent `a25c0906` / Framework `0ef8a501`.
The Stable Rust 1.100.1 patched original-case run passed with two HTTP requests,
two native transactions, six events, two normal P5 cleanups and zero origin
requests. The first Stable stock run completed all seven preparation stages,
both original HTTP 403/429 and audit 1100001/1100002 assertions, six events and
two normal P5 cleanups in separate sidecar processes. Its overall result remains
FAIL: the final 429 snapshot reports `engine_decision=rate_limit`, while the new
caller requested `block`. Both original failure packages, including the earlier
private `nlink == 1` assumption failure, remain retained without relabelling.

This source-only correction changes that one caller argument to `rate_limit`
for the original 429 status and `block` otherwise. The shared strict snapshot
verifier, original YAML/rules/requests/audits/status expectations, Stock
`contract_action=rate_limit` and patched host action `deny` remain unchanged.
Two genuine RED regressions exercise the actual Stock execution and snapshot
reader with the unchanged strict verifier; identical test bytes then pass GREEN.
A wrong 429 block snapshot remains rejected. These two source checks accompany
the unchanged 45 methods. The source graph remains 125 Framework plus 311 Parent
inputs across all 14 rows, with 75 default selectors/98 cases and 13 core plus
one offline row. No native/Cargo/retry or canonical run is part of this source
correction; historical patched PASS does not qualify its new source revision.
Independent Root review, checkpoint/canonical verification and a separately
authorized stock retry remain pending. Full-profile acceptance remains 0/10.
