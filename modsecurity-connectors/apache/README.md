# Native Rust Apache module

**Language:** English | [Deutsch](README.de.md)

The crate exports the real `security3_module` data descriptor. Its current
candidate supports server/vhost policies with the Prefork MPM. Directory policies
and threaded Worker/Event MPMs are explicitly rejected. This is bounded H1
integration, not complete Apache or whole-migration acceptance. The retained
[C reference](../../connectors/apache/README.md) remains available.

## Build and ABI selection

Select the desired SDK with `APACHE_APXS`. The build queries its Apache and APR
include directories and generates declarations with bindgen 0.73.2. Optional
`APACHE_INCLUDE_DIR` and `APR_INCLUDE_DIR` overrides must identify matching
headers. Keep Cargo targets separate for different SDK/header configurations;
the Framework native lane derives its target identity from the selected headers.
`LIBCLANG_PATH` can select an existing libclang installation.

Set external `CARGO_HOME`/`CARGO_TARGET_DIR` and the selected
`MODSECURITY_INCLUDE_DIR`/`MODSECURITY_LIB_DIR`, then run:

```sh
rtk bypass cargo build --locked -p modsecurity-connector-apache
```

Load the resulting `libmodsecurity_connector_apache.so` with
`LoadModule security3_module`. The historical
`IfModule mod_security3.c` identifier remains for existing configurations. The final DSO selects the same external engine
SDK as the services; engine access stays behind modsecurity-rs.

The observed SDK is unchanged official httpd 2.4.72, APR 1.7.6, APR-util 1.6.6,
PCRE2 10.50 and Expat 2.11.0. Official archive digests were checked before the
external build. The engine is the unchanged official GitHub libModSecurity
3.0.19 release. This explicit native SDK does not update the separate Framework
canonical host pins or qualify every older C/profile combination.

## Directives and lifecycle

Server and virtual-host scope accepts `modsecurity on|off`, ordered
`modsecurity_rules`/`modsecurity_rules_file`, `modsecurity_use_error_log`,
`modsecurity_transaction_id` or `modsecurity_transaction_id_expr`,
`modsecurity_phase4_mode off|safe|strict`, `modsecurity_phase4_log`,
`modsecurity_event_run_id` and `modsecurity_engine_call_budget_ms`.
Remote rule loading is rejected. Scalars are inherited without losing explicit
off; rule sources remain parent first. Static and expression IDs conflict in
one scope. Expression/runtime-ID parity still needs a dedicated host matrix.

The master prepares rules and private event handles before fork/setuid.
Rc/Weak and self_cell keep native handles on their owning Prefork thread/process.
APR request cleanup owns exactly one Rust context. P1 starts in fixups, matching
the retained route's request-construction/keepalive boundary. A private,
delete-on-close APR file replays the inspected request body for its host handler;
inspection uses bounded zeroized scratch and adds no connector body-size option.
Engine rules own inspection limits. Unknown replay modes fail closed; GETLINE
and the complete filter-mode matrix remain open.

Output inspection borrows APR data/file buckets, preserves the progressive
prefix and evaluates P4 at EOS. Safe requires the exact completed, committed
rule guard and records accepted continuation. Strict and Off stop a disruptive
late response; technical errors/limits cannot become Safe continuation. An
intentional transport stop retains its rule cause. Host-action events preserve
an explicitly unknown HTTP status as zero; a prepared status is not wire proof.
The synchronous budget is checked after return, not a hard engine interruption.

## Observed verification and remaining work

Framework profile `apache-rust-native-prefork-h1` exercises actual module loading,
two nobody/nogroup workers, P1/P2/P3, static and progressive Safe P4, Strict/Off
chunked truncation, HEAD, disabled vhost, byte-preserving redirect, 32,014-byte
spool/replay, keepalive, parallel requests and graceful reload. The bounded run
has 28 HTTP cases, 131 checked events and 27 logging/cleanups. Remote loading,
conflicting IDs, invalid run IDs, directory policies and threaded MPMs have
explicit rejection checks. Private same-context preflight and clean teardown are
required. See the [Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Directory/Location/.htaccess merging, Worker/Event ownership, normal internal
redirect and custom ErrorDocument parity, subrequests, all input/filter modes,
streaming/limit faults, cancellation, complete audit/error-log forwarding,
ID-expression cases, TLS/H2, broad differential, sanitizer/fuzz/mutation/load and
long-duration resource qualification remain open. No retained implementation is
retired and no full production readiness is claimed.
