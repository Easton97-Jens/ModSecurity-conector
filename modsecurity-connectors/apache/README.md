# Native Rust Apache module

**Language:** English | [Deutsch](README.de.md)

The crate exports the real `security3_module` data descriptor. Its current
admission accepts successful known Prefork/Worker/Event threading queries for
server/vhost and Directory/Location policies. Dynamic .htaccess policies are
explicitly rejected. The new owner-thread candidate still needs its own actual
MPM host qualification. This is bounded H1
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
cargo build --locked -p modsecurity-connector-apache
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

Server/vhost and Directory/Location scopes accept `modsecurity on|off`, ordered
`modsecurity_rules`/`modsecurity_rules_file`, `modsecurity_use_error_log`,
`modsecurity_transaction_id` or `modsecurity_transaction_id_expr`,
`modsecurity_phase4_mode off|safe|strict`, `modsecurity_phase4_log`,
`modsecurity_event_run_id` and `modsecurity_engine_call_budget_ms`.
Remote rule loading is rejected. Scalars are inherited without losing explicit
off; rule sources remain parent first. Static and expression IDs conflict in
one scope. Expression/runtime-ID parity still needs a dedicated host matrix.

The master validates rule fragments and opens private event destinations, then
destroys its native validation state on the same thread. The child starts one
native owner thread in `drop_privileges`, before unixd changes credentials, and
waits for all static rule sources to load there. `child_init` attaches shutdown
to the actual child pool; Event passes its configuration pool to the earlier
privilege hook. Apache configuration and directory merges contain only owned
data and synchronized shared configuration. Request hooks address prepared
server/fragment identities without reopening rule/event paths. Every configured event
destination in an applicable server/global scope must pass private-file checks
at startup when any scope is enabled. Explicit Off stops request transactions;
a child can enable inspection again. A missing native directory merge fails
closed instead of falling back to server rules. An enabled server/vhost still
requires its own rule source under current Core validation; configurations with
rules exclusively in directories need separate qualification.

Rc and self_cell keep engine, rules and original transactions solely on that
owner thread. Apache frontend and resumed callbacks carry copied data and a
transaction identity. Native execution is serialized within each child process;
multiple Apache child processes provide native parallelism. The mailbox holds
at most 32 pending calls and 1,024 active transactions; copied body pieces use a
16 KiB working buffer, without a cumulative inspection-byte limit. Submission
and reply share a 60-second deadline. Shutdown closes admission and makes its
decision within 60 seconds. A native C call cannot be interrupted as a Rust
thread: a deadline failure is reported, and a child that cannot drain requires
process termination. APR shutdown failures prevent host acceptance.

Each admitted native transaction also owns one scalar cleanup intent, separate
from the payload queue. A failed Finish submission or APR teardown cannot lose
its native slot: the original owner performs deferred finish/cancellation/error
cleanup. APR Drop records the intent without a second blocking RPC. Host
completion is confirmed only after successful native P5; a failed Finish is not
reported as successful by a later call. Owner Drop does not repeat an already
expired shutdown wait.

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

The owner-thread candidate builds and passes native unit and warnings-denied
Clippy checks with the installed physical Rust 1.100.1 and 1.90.0 tools. Its unit
checks cover actual native allow/deny, cross-thread continuation, exactly-once
cleanup and bounded full-mailbox/shutdown decisions. This is build/unit evidence;
the candidate still needs its own frozen-source host runs. Explicit user approval
now enables successful known threading-query values 0/1; failed or unknown queries
remain rejected. The runner retains six invalid-configuration controls and records
two MPM syntax acceptances as configuration evidence with runtime NOT_RUN. No
measured coverage percentage or new MPM runtime qualification is claimed here.

The retained earlier Prefork checkpoint for Framework profile
`apache-rust-native-prefork-h1` exercises actual module loading,
two nobody/nogroup workers, P1/P2/P3, static and progressive Safe P4, Strict/Off
chunked truncation, HEAD, disabled vhost, byte-preserving redirect, 32,014-byte
spool/replay, keepalive, parallel requests and graceful reload. The bounded run
has 47 HTTP cases, 203 checked events and 44 logging/cleanups across two private
event destinations. Directory/Location inheritance, nested Off/On, a directory
enabled inside an Off vhost, server-before-directory-before-location rule order,
scoped P2/P4, parallel scopes and reload are observed. A worker-readable
.htaccess file is rejected even with an explicit host AllowOverrideList. Remote
loading, ID conflicts, invalid run IDs, unsafe scoped log destinations and
threaded MPMs have eight configuration rejection checks. Private same-context preflight and clean teardown are
required. See the [Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Complete directory/regex/vhost combinations, .htaccess support, Worker/Event host qualification, normal internal
redirect and custom ErrorDocument parity, subrequests, all input/filter modes,
streaming/limit faults, cancellation, complete audit/error-log forwarding,
ID-expression cases, TLS/H2, broad differential, sanitizer/fuzz/mutation/load and
long-duration resource qualification remain open. No retained implementation is
retired and no full production readiness is claimed.
