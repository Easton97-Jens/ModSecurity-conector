# Native Rust NGINX module

**Language:** English | [Deutsch](README.de.md)

The crate implements a native HTTP module using the official `ngx` bindings,
the shared Core Runtime and `modsecurity-rs`. The bounded H1 lane has loaded the
real module and exercised rule decisions, worker replacement and cleanup.
Complete host/profile acceptance and production readiness remain open. The
retained C connector remains the differential reference.

## Build against the selected host

The workspace selects `ngx` 0.5.1 and pins `nginx-sys` to the official ngx-rust
commit `1070e741708843c0b1c8fa740df7abf4e0c89e3f`. Its bindgen 0.73.2 generator
correctly represents the canonical NGINX 1.31.8 request bitfields. A module ABI
must match the actual host's sources, generated headers, configuration flags
and patches. The version string and `--with-compat` alone do not prove this.

Select the existing external SDK with `MODSECURITY_INCLUDE_DIR` and
`MODSECURITY_LIB_DIR`; current validation uses the unmodified official GitHub
libModSecurity v3.0.19 release. The wrapper's API minimum remains 3.0.18.
Set an external `CARGO_TARGET_DIR`, `NGINX_SOURCE_DIR` and `NGINX_BUILD_DIR`:

```sh
rtk bypass cargo build --locked -p modsecurity-connector-nginx
```

The build directory must contain the selected host's `Makefile` and generated
headers. The result is `debug/libmodsecurity_connector_nginx.so` below the Cargo
target. Give different ABI configurations different target directories. Install
and select Cargo, a C toolchain, make, pkg-config, clang/libclang and the selected
host's development prerequisites through the approved environment workflow.
`LIBCLANG_PATH` selects an existing libclang when discovery needs it.

Without explicit source/build directories, the vendored build provides NGINX
1.30.4 for tests/CI. This is a separate host build, not a deployment ABI promise.
The crate exports the actual `ngx_http_modsecurity_module` descriptor and NGINX
module-name/order tables. There is no C implementation shim.

## Configuration

Load the resulting library through NGINX `load_module`. Use `http`, `server` or
`location` scope for these directives:

| Directive | Current behavior |
| --- | --- |
| `modsecurity on\|off` | Explicit child `off` survives parent `on`; default off. |
| `modsecurity_rules 'inline rules'` | Repeatable ordered inline source. |
| `modsecurity_rules_file path` | Repeatable local file, resolved against the NGINX configuration prefix. Inherited sources precede child sources. |
| `modsecurity_rules_remote key url` | Rejected; no implicit network rule loading. |
| `modsecurity_transaction_id value` | Core-validated literal ID; dynamic `$variable` expressions are explicitly rejected in this revision. Default IDs contain the worker PID and a worker-local counter. |
| `modsecurity_phase4_mode off\|safe\|strict` | Default off selects legacy late handling and keeps configured engine body inspection. Safe may continue an eligible committed P4 rule response; Strict stops that output. |
| `modsecurity_phase4_log path` | Shared Core JSONL events, opened privately by the master. |
| `modsecurity_event_run_id token` | Optional trusted launcher/configuration identity validated by Core; never copied from a client header. |
| `modsecurity_engine_call_budget_ms number` | 0 disables the budget; maximum 600000. Measured after synchronous calls return, including Core bookkeeping. No hard interruption; exact legacy timing parity remains open. |
| `modsecurity_use_error_log on\|off` | Core/native engine error-log policy; default on. |

Enabled scopes require rules. Duplicate scalar directives, empty/NUL-bearing
values, invalid modes and unsupported dynamic IDs fail configuration. Private
rules/event paths are opened before workers fork/drop privileges; workers do
not reopen them. A configuration-test pass remains distinct from host execution.

## Ownership and phase handling

The host event loop remains authoritative; the module creates no Tokio runtime
or additional engine threads. The master prepares distinct policies sharing a
thread-affine native instance. Each forked worker owns its Runtime references;
reload generations use weak ownership without extending a dead engine's life.
`LoadedEngine` has no unchecked Send/Sync implementations. Core and the native
bridge forbid their own unsafe code.

NGINX pools own configuration values and exactly one cleanup for each request
context. `self_cell` binds an owned Runtime reference to its borrowed transaction.
Internal redirects recover the same context by request identity; a subrequest
cannot adopt its parent's context just because they share a pool.

P1 runs in preaccess; P2 completes after the asynchronous body reader. Memory
buffers are borrowed; existing file descriptors are duplicated/read in bounded,
zeroized chunks without consuming host offsets. Header/body filters drive P3/P4
and observe EOS and commitment. P5/finalization run once through the common
Runtime, followed by native cleanup.

Safe continuation requires the exact Core rule/phase/commit eligibility guard.
The observed host action records accepted output and `log_only`; it does not
claim client acknowledgement. Strict's engine decision and truncated client
response are separate evidence; the adapter does not invent an unobserved reset
or abort event. An error after P3 cannot resume the rejected response body.

## Verification and remaining acceptance

The separate Framework's `connector_native_tests/nginx_native.py` performs
same-context preflight, actual DSO loading, H1 requests, initial/reloaded worker
identity checks, source/artifact/input rebinding and bounded process cleanup.
It checks Common event hashes/links, ordered phases, EOS and a single successful
logging/cleanup per transaction. See the [current Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md)
for the exact tested source and host tuple. The Parent Framework gitlink is
updated only through its dedicated workflow.

Full C differential parity, all supported versions/configurations, subrequests,
HTTP/1.0 without Host, Unix listeners, compression, H2/H3, trailers, large-body/
limit equivalence, fault/cancel/timeout paths, complete Strict transport metadata,
sanitizers, fuzzing, long-duration load and resource measurements remain required.
No C reference is removed by this package.
