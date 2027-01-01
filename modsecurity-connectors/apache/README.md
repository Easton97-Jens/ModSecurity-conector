# Native Rust Apache module

**Language:** English | [Deutsch](README.de.md)

Current scope, 2026-12-29: HAProxy SPOP/SPOA is retired at the user's request.
Nine profiles remain; complete migration acceptance is 0/9. Ten-profile counts
in dated checkpoints below describe their historical scope.

The crate exports the real `security3_module` data descriptor. Its current
admission accepts successful known Prefork/Worker/Event threading queries for
server/vhost and Directory/Location policies. Dynamic .htaccess policies are
explicitly rejected. The selected Prefork/Worker/Event H1 cohorts now pass on
both physical compilers; the exact scope and mixed source revisions appear below.
This remains bounded H1 integration, not complete Apache or whole-migration
acceptance. The retained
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
`modsecurity_event_run_id`, `modsecurity_engine_call_budget_ms`,
`modsecurity_response_body_mode streaming|buffered` and
`modsecurity_response_capture_limit`.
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

In the default `streaming` mode, output inspection borrows APR data/file buckets, preserves the progressive
prefix and evaluates P4 at EOS. Safe requires the exact completed, committed
rule guard and records accepted continuation. Strict and Off stop a disruptive
late response; technical errors/limits cannot become Safe continuation. An
intentional transport stop retains its rule cause. Host-action events preserve
an explicitly unknown HTTP status as zero; a prepared status is not wire proof.
The synchronous budget is checked after return, not a hard engine interruption.

### Buffered response bodies (opt-in)

`modsecurity_response_body_mode` accepts `streaming` (default) or `buffered`.
The effective buffered policy requires an explicitly configured or inherited
`modsecurity_response_capture_limit`: decimal bytes in `1..=67108864`
(`64 MiB`), with no size suffix. Both settings follow the existing
server/vhost and Directory/Location scalar inheritance. A child selecting
`streaming` stops using an inherited capture limit; unknown modes, invalid
limits and duplicate directives in one scope are rejected. For an already
enabled scope with valid rules, a 1 MiB capture bound is:

```apacheconf
modsecurity_response_body_mode buffered
modsecurity_response_capture_limit 1048576
```

This capture limit bounds retained original response bytes; it does not change
the engine's `SecResponseBodyLimit` or its inspection rules. Buffered mode
spools data into an exclusive, delete-on-close APR temporary file under the
Apache runtime directory. The host must provide suitable directory access,
storage capacity and request-pool cleanup for its worker identities. Data and
FLUSH/metadata stay private: normal release waits for the original EOS and
completed final P4 inspection before this filter invokes downstream output.
On allow, one downstream pass replays the stored data/FLUSH/EOS sequence
without inspecting the body a second time. This delays normal response delivery
until that complete verdict.

Reservations are bounded by `4096` retained buckets per response. All active
captures in one Apache child share `64 MiB` of captured body bytes,
`16384` retained buckets and `256` capture slots, including empty captures.
Reservations remain charged until the stored response is discarded or the
request pool finishes; replay does not release them early. These bounds cover
capture accounting and do not replace the host's overall resource/time limits.

A disruptive P3/P4 decision discards the captured original output. HTTP
replacement decisions use Apache's existing error-response handler with the
selected status. `Drop`, `AbortConnection` and `StreamReset` use the existing
Apache connection-abort path instead of synthesizing an HTTP replacement;
a valid transport stop remains a policy interruption. An action name alone
does not prove an HTTP status reached the client or an HTTP/2 stream reset.
Upstream errors and capture/quota/I/O/ordering failures keep their existing
error or abort paths, without selecting normal allow-replay, Safe continuation
or a streaming fallback.

Real-host acceptance for original full-body P4 cases in this mode remains open.
Build/unit results and the historical streaming cohorts below do not qualify
buffered host behavior, all MPM/protocol combinations or the complete profile.

## Observed verification and remaining work

### Historical source and Prefork checkpoints, 2026-12-28

The following paragraphs retain the pre-host owner-thread checkpoint and earlier
Prefork evidence; the completed selected cohorts are recorded in the later
bounded-results section.

The owner-thread candidate builds and passes native unit and warnings-denied
Clippy checks with the installed physical Rust 1.100.1 and 1.90.0 tools. Its unit
checks cover actual native allow/deny, cross-thread continuation, exactly-once
cleanup and bounded full-mailbox/shutdown decisions. This is build/unit evidence;
at that checkpoint the candidate still needed its frozen-source host runs.
Explicit user approval enabled successful known threading-query values 0/1; failed or unknown queries
remain rejected. The runner retains six invalid-configuration controls and records
two MPM syntax acceptances as configuration evidence with runtime NOT_RUN. No
measured coverage percentage or new MPM runtime qualification was claimed at that
source-only checkpoint.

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
threaded MPMs had eight configuration rejection checks at the earlier Prefork
checkpoint. Private same-context preflight and clean teardown are
required. See the [Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.md).

Complete directory/regex/vhost combinations, .htaccess support, Worker/Event
qualification beyond the selected H1 cohorts, normal internal
redirect and custom ErrorDocument parity, subrequests, all input/filter modes,
streaming/limit faults, cancellation, complete audit/error-log forwarding,
ID-expression cases, TLS/H2, broad differential, sanitizer/fuzz/mutation/load and
long-duration resource qualification remain open. No retained implementation is
retired and no full production readiness is claimed.

## Bounded Apache H1 results, 2026-12-29

- [x] All 24 selected cohorts pass: Prefork, Worker and Event, each with the
  physical Rust 1.100.1 and 1.90.0 compilers and the selected httpd 2.4.72 /
  libModSecurity 3.0.19 SDK.
- [x] Five unchanged original YAML definitions complete 30 selected executions;
  18 catalogue readiness HTTP requests are separate. The 47 synthetic native
  legacy47 definitions complete 282 selected executions.
- [x] The selected runs total 330 HTTP requests, 312 native transactions, 1,428
  verified Common events and 312 normal P5 cleanups. The independent review
  verifies all 24 actual summaries and all 1,506 retained native raw files.
- [ ] Complete protocol, configuration/version, load, heap/resource, hard-hang
  and full C differential acceptance, and the remaining old YAML cases are open.
  Full migration profile acceptance remains 0/10.

Every successful cohort uses Parent
`567686a62c49b58a8b84fe9508cebfb316c9a64d`. The actual Framework revisions are
`c33159394ed352fb766f98c53a30d24b193f8eeb` for cohorts 1–16,
`6f3db1501da4057a90a67a785b00bf8c8a24d91f` for 17–20 and
`75778f3d5e606c0ad0cc532d3156e7b6258b6006` for 21–24: 16/4/4 successful
invocations. Later reader heads do not acquire these runtime identities.

| MPM | Physical Rust | Selected cohorts | Actual Framework | Result |
| --- | --- | --- | --- | --- |
| Prefork | 1.100.1 | 13–16 | c3315939 | 4 PASS |
| Prefork | 1.90.0 | 17–20 | 6f3db150 | 4 PASS |
| Worker | 1.100.1 | 1–3, 21 | c3315939 / 75778f3d | 4 PASS |
| Worker | 1.90.0 | 4–6, 22 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.100.1 | 7–9, 23 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.90.0 | 10–12, 24 | c3315939 / 75778f3d | 4 PASS |

Each MPM/compiler pair selects the baseline trio, the original body-pass and
header-name-pass singletons, and one synthetic legacy47 run. These are exactly
five original YAML definitions: `deny_header_marker_403.yaml`,
`deny_with_alternative_status.yaml`, `deny_request_body_marker_403.yaml`,
`response_body_pass.yaml` and `v3_request_headers_names_pass_no_match.yaml`.
Their original inputs, rules, headers and expectations remain unchanged.
The 30 original executions, 18 readiness requests and 282 synthetic executions
must not be counted as additional original definitions or a full old catalogue.

The synthetic runs qualify only their concrete H1 fixture: server/vhost and
Directory/Location inheritance, nested Off/On and ordered scoped rules,
keepalive, P1–P4 including Safe/Strict/Off outcomes, 32,014-byte spool/replay,
parallel requests and graceful reload. The six invalid controls and two
syntax-only controls remain distinct from runtime evidence. Same-context
preflight, exact source/artifact/SDK bindings, observed owner/frontend execution,
worker UID/GID/PGID/TIDs, live module/engine mappings and normal teardown remain
required. Legacy reloads retain two disjoint generations of two workers; observed
thread counts alone are not executed-owner counts.

| Final synthetic cohort | MPM / Rust | Executed frontend TIDs | Executed owner TIDs |
| --- | --- | --- | --- |
| 22 | Worker / 1.90.0 | 7 | 4 |
| 23 | Event / 1.100.1 | 6 | 4 |
| 24 | Event / 1.90.0 | 6 | 3 |

The last three runs verify 141 HTTP requests, 132 transactions, 609 events and
132 normal cleanups. All 66 recorded process/thread identities and six listener
ports are absent after teardown; the worker projection parent is empty and no
task-owned process remains.

The earlier cohort-17 initial-observation failure on `c3315939` and reload
failure on `197b44d3` retain their original evidence and unclassified causes.
The separate Worker cohort-21 failure on `6f3db150` retains its 44 passed checks,
`worker_reload_drain_timeout` and already-read snapshot containing one new,
correctly credentialed worker. The later positive cohorts do not relabel those
failed invocations. Only the Worker/Event fixture capacity changed to
`MinSpareThreads 3` / `MaxSpareThreads 5` for the unchanged two-worker guard;
Prefork, Rust, Core, SDK and the original cases did not change. This is a fixture
capacity correction, not a native Rust or C fix.

For synthetic legacy47 responses, unchanged checks compare actual bodies live;
retained metadata records lengths/framing, without stored raw bodies or body
hashes. The original YAML body assertions and baseline audit readback retain
their separate evidence. Broader body/differential claims do not follow from
the synthetic metadata.

The frozen evidence belongs to private run `finish-apache-mpm-20261228`, phase
`two-worker-spare-fixture-native`, continuation `remaining3-20261229`.
The 24-row `cohort-table.json` SHA256 is
`b9b75f2dcf51fba98d4be0730e9899fb51141f3b4ec92e812b038a13bf314d39`;
its CSV and Markdown companions preserve the same rows. The final
`final-manifest.json` SHA256 is
`cee68eaddb185776e7cb13684322aacb7dc470c7d41722787f5f14811d05c7ef`.
The independent `remaining3-independent-review` receipt `result.json` SHA256 is
`222cffba9aa6be7582dbf2d184f0da691bfbcce8f7199960eb41a37bdbb9a13a`;
it reports no findings. The selected source counts remain 316 Parent paths,
123 Framework bindings and 14 Rust rows × 439 source indices. Default
selection, inventory, archive, revision pins and MRTS are unchanged by this
reader follow-up. Complete Apache/profile acceptance remains open.


### Main source integration, 2026-12-29

The preceding host evidence remains the isolated Parent `567686a6` with
16 Framework cohorts on `c3315939`, four on `6f3db150` and four on `75778f3d`.
Its projection is 316 Parent paths, 123 Framework bindings and 439 source indices
in each of the 14 Rust rows (13 core plus one offline). The combined current Main
projection is 316 Parent paths, 126 Framework bindings and 442 source indices in
each of those 14 Rust rows. The default 75 selectors / 98 cases remain unchanged.
The shared Main reader history for HAProxy, Traefik and NGINX is preserved.

The already recorded Main source checks cover 55 Apache/infrastructure unit
checks, Ruff, official metadata and formatting. This source integration adds no
new Main host qualification: native Main host execution is NOT_RUN. The
330 HTTP / 312 transactions / 1,428 events / 312 normal P5 cleanups above retain
their actual isolated runtime source pairs. Complete profile acceptance remains
0/10. Earlier Prefork-only and unsupported-threaded-MPM paragraphs in the retained
history describe their recorded checkpoints, not the integrated caller contract.
