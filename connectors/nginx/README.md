# NGINX Connector

Request- and response-body inspection limits and actions belong exclusively to libModSecurity: configure `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`, `SecResponseBodyLimit`, and `SecResponseBodyLimitAction` in the engine rules. The connector has no body-size option, default, fallback, cumulative rejection, or inspection-prefix truncation. Checked counters, pointer/file validation, and bounded scratch or transport frames remain technical safety controls.

**Language:** English | [Deutsch](README.de.md)

Status: adapter-owned source migration

This directory contains the NGINX proof-of-concept harness, adapter-owned NGINX
connector source, and upstream attribution files for the ModSecurity-nginx
connector. It is still validated by real-world smokes rather than a production
support claim.

Implemented now:

- Documentation of observed local NGINX connector concepts.
- Adapter-owned source under `src/`, plus root-level `config` and metadata,
  derived from ModSecurity-nginx base commit
  `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`.
- Shared directive-name metadata from `common/include/msconnector/directives.h`.
- Shared option/default metadata for enablement, error-log forwarding, and
  phase-4 mode from `common/include/msconnector/options.h`.
- `modsecurity_use_error_log off` also suppresses native libModSecurity
  callback messages in the NGINX error log; WAF evaluation and event JSONL
  output remain separate behaviors.
- Selected source changes from ModSecurity-nginx PR #377
  (https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/377) applied to
  adapter-owned source for phase-4 / late intervention handling.
- A connector-specific runtime harness under `harness/`.
- Shared YAML case consumption through `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`.
- Source-derived shared imported cases for raw JSON body matching, simple
  multipart text-field matching, and response-body pass-through.

Not implemented:

- No broad NGINX module rewrite beyond the controlled adapter-owned migration.
- No full NGINX regression suite.
- No broad runtime promotion is claimed. One selected native no-CRS/no-MRTS H1
  Phase-4 out-of-scope case passed under the focused task evidence; that result
  does not establish the canonical lifecycle, a complete matrix, or transport
  coverage.
- Full response-body promotion is not claimed. Phase 4 / RESPONSE_BODY remains
  non-promoted; source-level strict-mode wiring is not canonical runtime
  evidence.
- No HTTP/2, HTTP/3, remote-rule, Helgrind, or canonical Memcheck result is
  claimed by this source/provenance update. The retained direct H1
  post-suppression Memcheck artifact below is pre-hardening, noncanonical
  historical evidence, not final proof of the current connector or harness.

## Redirect, audit and response-event behavior

Native transactions are owned by the creating request, configuration and pool.
Ordinary internal redirects reuse a healthy transaction only when the effective
rules and connector settings agree. A location with local rules or different
settings receives its own transaction; `modsecurity off` disables inspection in
the destination. Every created transaction owns one native audit attempt before
cleanup, including transactions hidden by a later redirect. An attempted audit
write is never retried or claimed to have succeeded after a native failure.

A request-phase WAF block records the configured local `error_page` destination
and status. Only the matching internal error-page route can reuse that blocked
transaction without running the preserved hostile header through the rules
again. A generic internal redirect or `error_page` flag grants no exemption.
The original native audit transaction retains its block status even when the
configured page changes the client response status.

After response commit, a late Phase-4 rule intervention in `safe` continues the
response with the visible status unchanged. Failure of its optional event
serialization, event-only metadata allocation, write or short write is diagnosed
without sealing a transaction error or setting the connection error flag.
Pure append/completion observation events are also warning-only. `strict` still
aborts for a late rule intervention when the event sink fails. Engine processing,
body-buffer allocation, file-read, malformed-input and native limit failures
remain terminal; no mode sends a second HTTP response after commit.

Response observation counters, including the Common response-byte contract,
use saturating `uint64_t` arithmetic at `UINT64_MAX`. They describe bytes supplied
to the Engine, with retained bytes reported separately. Saturation never creates
an inspection or delivery limit; request limits and host buffer/file checks
remain independent. File-backed data is streamed in bounded chunks without
narrowing a whole file length to `size_t`.

When a response has been replaced, original body buffers are consumed. Only
separate control buffers carry flush/sync and request-appropriate termination
downstream; original empty data links are not forwarded. Repeated callbacks
cannot send the termination twice. NULL callbacks drain pending downstream
output; an empty replacement callback with no buffered work returns harmlessly.

Native response-limit `Reject` is recognized at the validated append boundary,
before EOS rule evaluation, using the rule-free disruptive 403 shape. It does
not depend on English log prose. Unexpected append interventions and actual
Engine errors remain failures. `ProcessPartial` remains nonfatal.

Duplicate `modsecurity_phase4_mode` directives in one context are rejected.
Children may inherit or explicitly override `off`, `safe` or `strict`.

Rule IDs are extracted only from the complete ordered libModSecurity metadata
record, including its hexadecimal escapes and optional error-log tail. Missing,
malformed or ambiguous records leave the ID unknown; free matched text never
supplies a substitute ID. Where a decision requires correlation, an unknown ID
fails closed. The supported C callback exposes text; newer logged-rule-ID lists
lack causal disruptive-rule attribution and are not used to guess the ID.

Focused compiled tests and native host observations are recorded separately in
[CR-20261114-nginx-fzipi-review (historical)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/CR-20261114-nginx-fzipi-review.md).
They do not promote other protocols or the full historical matrix.

## HTTP/3 authority and inspected Host

The adapter addresses [upstream issue #401](https://github.com/owasp-modsecurity/ModSecurity-nginx/issues/401)
by exposing the received HTTP/3 `:authority` as an inspection-only `Host` when
NGINX supplies no explicit Host. The request mapper, hostname, native P1 input,
and header metrics use the same value; explicit Host always takes precedence,
including an empty Host that remains subject to validation. The original port
and bracketed IPv6 authority are preserved. No configured `server_name` or
normalized routing hostname is substituted, and NGINX's own header list is not
modified. HTTP/1.x keeps its existing behavior; H3 metadata is `3.0`.

Status: `implemented_not_runtime_verified`. The 2026-10-24 update defers tests,
builds, and H3 traffic at the user's request; no H1/H2/H3 runtime success is
claimed. See the [protocol workstream](../../docs/protocol-parity.md).

## Selective Upstream Security Intake

The adapter-owned source keeps the upstream base
`9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` and the earlier local Phase-4
overlay from PR #377 `3d72b004ff27a78ea19c6b945870e2cae62a97ac`. The current
selective intake is recorded per file in [the origin map](ORIGIN.md) and
[`SOURCE_MAP.json`](SOURCE_MAP.json):

- [PR #384](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/384)
  at `65de4cd8739209f22d924d85548bd012a4d94607` distinguishes final body
  processing from partial ingestion. Final
  `msc_process_request_body()`/`msc_process_response_body()` failures fail
  closed, while `msc_append_request_body()`,
  `msc_request_body_from_file()`, and `msc_append_response_body()` retain
  nonfatal `ProcessPartial` handling because that return signal also denotes
  engine-level limit handling. Engine interventions retain their native
  meaning; the connector forwards full response chunks without a second
  inspection budget.
- [PR #385](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/385)
  at `471a2a54843bb8f560758a7e75b146db2243ab29` supplies selected
  response-header and pre-commit redirect-replacement handling. A task-local
  extension requires connector-owned `Location` provenance before it regards
  Phase-3 output as a response replacement, rejects redirect URL CR/LF before
  installation, and suppresses fictional synthetic `Connection`/`Keep-Alive`
  fields on native HTTP/3 as well as HTTP/2; these source-level changes are not
  HTTP/2 or HTTP/3 runtime proof.
- [PR #386](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/386)
  at `a7fd4fcc18dc442b1b093d253f457b9317b7f588` supplies selected
  value-free header-registration warnings, empty-address guards, and terminal
  body-filter forwarding behavior.
- [PR #387](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/387)
  at `4c1f0362ca0f25ef216ce59cad5fa6c9703c1438` informs the Parent-owned
  opt-in bounded native soak (`make soak-nginx`) and H1 Memcheck diagnostic
  (`make memcheck-nginx`) through the existing harness. Both remain outside
  default smoke/test/CI and record bounded payload-free summaries. The
  source-controlled soak selector permits from one to eight unique IDs from
  its explicit canonical catalog and rejects empty, duplicate, or noncatalog
  selections before case discovery. Upstream Dockerfiles, workflows, Valgrind/Helgrind
  configuration, and tooling are not
  imported. The retained direct H1 post-suppression artifact below is
  pre-hardening and noncanonical; no canonical Memcheck, Helgrind, or soak
  result is claimed.
- [PR #410](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/410)
  (upstream master merge `8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`) makes
  request-phase interventions final under `satisfy any`. NGINX's access phase
  checker would otherwise take a 401, 403 or 407 from the connector as one
  vote and serve the request when `allow`, `auth_basic` or `auth_request`
  admits the client. Under `satisfy all` the status is still returned, so
  `auth_delay` applies to a 401 from a rule. The connector never reports
  `NGX_OK` to the checker, so it cannot grant access either.
- [PR #411](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/411)
  (merge `69ebc9d0b5b0928b3abc23fe230858e620cea93d`) contributes only the
  defensive request-body post-handler context check; its other changes were
  already present.
- Open [PR #421](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/421)
  at `34e21211287b00e885b73c3fcb70ddbba91079cc`: on HTTP/1.x the rules see
  the `Transfer-Encoding`, `Connection` and, with trailers, absent
  `Content-Length` that NGINX's later chunked filter produces.
- Open [PR #423](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/423)
  at `44522ef29ac7489f8074f9c46f01e70cbc5376ef`: with `absolute_redirect on`
  (the NGINX default), `RESPONSE_HEADERS:Location` holds the absolute URL that
  clients receive instead of the relative value. A rule written against a
  relative path, such as `@beginsWith /admin`, must be updated.

The 2026-11-28 intake was verified with run-private before/after H1 and
H2/TLS checks; HTTP/3 was not exercised. See
[CR-20261128-nginx-upstream-access-and-response-headers](../../reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.md).

The intake does not change the documented Phase-4 result model: a Safe late
result is `log_only` with the visible status unchanged, while a Strict late
result is `abort_connection` after commit rather than a fabricated second
response.

Response-body MIME selection and WAF inspection limits belong to
libModSecurity through `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit`, and
`SecResponseBodyLimitAction`. The NGINX connector has no separate MIME
allowlist and no mode-specific cumulative inspection budget. Response buffers
are passed incrementally to the engine in every Phase-4 mode; engine policy
remains authoritative.

This does not relax #384: final `msc_process_response_body()` processing
remains fail-closed for a result other than `1`, while append/from-file
`ProcessPartial` handling remains intentionally nonfatal for accepted engine
chunks. The `modsecurity_phase4_body_limit` directive is removed; no mode adds
a connector-configurable cumulative inspection cap. Checked byte accounting, integer-overflow
guards and bounded file reads remain active.

### Historical pre-migration observations

The following observations predate removal of the connector MIME filter and
are not validation of the current source. The earlier strict isolated rebuild
and C17, C23, and c2y passed, and the materialized build-source SHA matched the
task filter. The selected native no-CRS/no-MRTS H1 out-of-scope case passed.
Parent Safe/Strict outcomes were observed as `log_only` with unchanged visible
status and post-commit `abort_connection`, respectively, but that selected
runner exited nonzero due to read-only Framework fixture contradictions
(`FND-FRAMEWORK-0058`, `blocked`/`out_of_scope`). At that time Safe expected the
mode as the reason, while Strict jointly expected a stable `403`/obsolete
action despite a connection abort. No Framework edit is asserted. These
historical observations do not establish current-source runtime behavior,
H2/H3, remote-rule, soak, a clean canonical Memcheck, or delivery evidence.

### Parent response and harness hardening

The current Parent-only Phase-3 hardening treats a response as replaced only
when `intervention_redirect_location_installed` records that the connector
redirect helper installed its own `Location`. A pre-existing upstream
`Location` on a status-only intervention is not sufficient and instead uses
NGINX finalization. A redirect URL containing CR or LF fails closed with
`NGX_HTTP_INTERNAL_SERVER_ERROR` before buffer allocation or `Location` installation; configured backend error pages are not used for this technical failure.

The direct harness requires root execution and fails closed unless root resolves
and verifies `NGINX_WORKER_USER` as a distinct local account and resolves its
group. It renders `user <resolved-user> <resolved-group>;` explicitly in the
generated NGINX configuration. It separates root-owned private runtime
material, harness logs including `NGINX_PHASE4_LOG_FILE`, and
`NGINX_MEMCHECK_EVIDENCE_DIR` from the only worker-owned paths:
`NGINX_WORKER_STATE_ROOT` and the `NGINX_SERVER_LOG_ROOT` access/error/audit
leaves. `NGINX_MEMCHECK_EVIDENCE_DIR` is private below
`LOG_DIR/memcheck-evidence/<case>`; only the separate `worker-state` and
`server-logs` trees are below the worker-traversable harness root. Overlapping
paths or worker visibility of private output block the harness. The opt-in
docroot projection described below is a separate root-owned static boundary,
not another worker-owned harness output.

The Memcheck summarizer treats evidence as trusted only when its root and
parent are effective-UID-owned real directories that are not group- or
other-writable, every metadata/log/output path is a direct child, and every
input is a private single-link regular file opened with no-follow protection
and checked for replacement while read. Unsafe evidence is rejected or marked
incomplete rather than promoted to a clean result.

The retained receipt
`$RUN/evidence/direct-nginx-h1-memcheck-evidence-remediation-20260801.md`
(SHA-256
`37f01fe3d1851d43ae21d2b705b02bf01f204ff5cb19b41354e5b801a4b158a8`)
records `passed_noncanonical_diagnostic` for one bounded three-second
`allow_without_marker` no-CRS H1 case under deliberate `umask 022`. The root
run used the distinct verified `nobody` worker, kept the private output root
mode `0700`, and kept worker state/server-log leaves mode `0700` and owned by
`nobody:nogroup`; the summarizer accepted two private Valgrind inputs and
wrote its role, lifecycle, JSON, and text outputs mode `0600`. Its 28 requests
had no request or worker-summary failures, and its clean complete summary had
zero errors and zero definitely/indirectly lost bytes.

This is direct runtime evidence for the remediated harness/evidence boundary,
not current C redirect behavior: it uses the retained SHA-verified NGINX
`1.31.2` pre-current-C diagnostic artifact. A separate fresh C-source build
validated the prior C code, but this receipt does not execute that code. The
exact final security scan and final PR-head CI/Sonar evidence remain pending.

### Parent NGINX harness output-path authority

`FND-PARENT-0084` is `validated`, with its Parent task remediation
`in_progress`. Before any root-harness `mkdir`, install, `chown`, `chmod`,
`rm`, or output redirection, every generic/private bootstrap, parent
multi-case, and per-case work/output root must validate as a strict descendant
of `VERIFIED_RUN_ROOT`. The same authority gate constrains configurable
diagnostic, worker-preflight, protocol-artifact, lifecycle-evidence, and curl
response/error output paths. `/dev/null` is permitted only as the harness's
internal bounded-soak sink.

The sole deliberate exception is opt-in `NGINX_DOCROOT_PROJECTION=1`. Its
`NGINX_DOCROOT_PROJECTION_PARENT` is an explicit external parent supplied by a
trusted lifecycle/operator caller, outside the private runtime roots: it must
already exist, be root-owned, symlink-free, non-writable and non-readable by
group or other, and worker-traversable in a `0711`-safe form with traversable
ancestors. The harness validates those structural properties; it does not look
up or enforce lifecycle-manifest registration for either projection value.
`NGINX_DOCROOT_PROJECTION_ROOT` must be the exact fresh direct static child.
The projection helper validates the parent and creates only that child, copies
the allowlisted static files, and makes the child worker-traversable; generic
harness ownership/mode setup never `chown`s or `chmod`s the external parent.
No generic harness output is authorized there.

The retained receipt
`$RUN/evidence/nginx-harness-path-authority-remediation-20260801.md`
(SHA-256
`e1b09454d3dc823b78d83bdae960d431951b432cad57aa05df4434a8bd905c7b`)
records a real parent multi-case (`RUN_ONE_CASE=0`) negative control with
`LOG_DIR=/etc`: the harness exited `77` before normal runtime assertion, and
`/etc` remained mode `0755`, owner/group `0:0`, with no system output, NGINX
process, or listener created.

This receipt proves output-path authority only. The configurable `PYTHON` and
`PATH` launch model remains a trusted operator/CI assumption outside this
finding. Canonical runtime remains blocked, and the fresh C build validates
prior C code rather than this shell-harness control; the retained generic-path
receipt does not promote the new projection exception to canonical runtime
evidence. Neither replaces the final security scan or PR-head evidence.

### Retained pre-hardening H1 Memcheck diagnostic

The initial direct H1 Valgrind run observed one 8-byte `definitely lost`
allocation on the NGINX-core worker-exit path. It is not a connector or
ModSecurity security flaw. The exact generated stack was verified against an
independently SHA-verified official `nginx-1.31.2` archive (observed SHA-256
prefix/suffix `af2a957...473c`).

The retained pre-hardening direct H1 O7 artifact
`direct-nginx-h1-memcheck-suppressed-20260801T234500Z-c8d9e0f1` recorded a
clean result only within its then-current bounded diagnostic boundary:
`status=clean`, `complete=1`, `errors_detected=0`, `error_count=0`,
`definitely_lost_bytes=0`, `indirectly_lost_bytes=0`,
`possibly_lost_bytes=28160`, and `still_reachable_bytes=329918`. Its selected
connector-loaded benign case recorded `48` completed requests with
`request_failures=0`, `worker_summary_failures=0`, and `server_alive=1`. The
isolated lifecycle recorded `shutdown=graceful`, `wait=exited`,
`wrapper_exit_code=0`, and `containment=isolated`; no residual NGINX or
Valgrind process, `nginx.pid`, or test-port binding remained. Those historical
values are retained for provenance only and are not final proof after the
current root/worker and evidence-trust hardening.

The source-controlled local file
[`harness/valgrind-nginx-core-1.31.2.supp`](../../modules/ModSecurity-test-Framework/connector_suite/adapters/nginx/harness/valgrind-nginx-core-1.31.2.supp)
is not copied from upstream. It matches only a definite `Memcheck:Leak` on
`malloc -> ngx_alloc -> ngx_set_environment -> ngx_worker_process_init ->
ngx_worker_process_cycle -> ngx_spawn_process -> ngx_start_worker_processes ->
ngx_master_process_cycle -> main`. The artifact records `suppressed: 1 from 1`.
Possible losses remain reported in the payload-free summary rather than being
suppressed. A changed stack, connector/libmodsecurity diagnostic, or
invalid-access diagnostic does not match and remains failing.

The source-controlled suppression is used only in opt-in `NGINX_MEMCHECK=1`
mode after the root-run distinct-worker check and all three binary/archive
identity gates pass: the selected `NGINX_BINARY` equals
`$NGINX_PREFIX/sbin/nginx`; its `nginx -v` output is exactly
`nginx version: nginx/1.31.2`; and
`$NGINX_BUILD_DIR/verified-archives/nginx-1.31.2.tar.gz` has the
source-controlled SHA-256
`af2a957c41da636ddc4f883e4523c6d140b4784dbce42000c364ae5092aa473c`.
Outside Memcheck mode, normal harness calls retain the existing
caller-selected `NGINX_BINARY` override behavior.

This retained diagnostic remains pre-hardening and noncanonical while canonical
provisioning/lifecycle containment and its worker-visible docroot projection
are in progress. It does not establish `runtime-smoke-nginx`, H2/H3, remote
CI, SonarQube, pull-request, or delivery success. The separate retained
remediation receipt above covers only the harness/evidence boundary with a
pre-current-C artifact. A separate fresh C build validated prior C code, but
neither receipt replaces the exact final security scan or final PR-head
CI/Sonar evidence.

## Supported Directives

The adapter-owned NGINX connector currently registers:

- `modsecurity on|off`
- `modsecurity_rules`
- `modsecurity_rules_file`
- `modsecurity_rules_remote` (rejected: remote rule loading is disabled by the common security policy)
- `modsecurity_transaction_id`
- `modsecurity_use_error_log on|off`
- `modsecurity_engine_call_budget_ms <milliseconds>` (NGINX-specific selected-call
  soft budget; decimal integer, inherited default `0` disables measurement)
- `modsecurity_phase4_mode off|safe|strict`
- `modsecurity_phase4_log <path>` (native P4 JSONL sink; the connector-owned
  descriptor is opened through the Common no-follow helper and requires a safe
  parent, regular leaf, suitable ownership, and private `0600` mode)

### Native URI metadata, trusted event provenance, and selected-call soft budget

The inspected native source bounds the event URI to a 256-byte buffer including
the terminating NUL and at most 255 bytes after JSON escaping. Queries become
`?<redacted>`; this 11-byte marker survives long or heavily escaped prefixes
(at most 244 prefix bytes for a long ASCII query URI). Redaction and truncation
flags describe the projection. Other Common fields retain strict validation.
The fixed JSONL writer buffer remains 4096 bytes; this is not a configurable
event-size directive or permission to log payload.

Physical event identity can be supplied only through the administrator-owned
process environment. `MSCONNECTOR_NGINX_EVENT_RUN_ID` and
`MSCONNECTOR_NGINX_EVENT_TRANSPORT_CASE_ID` are optional as a pair; NGINX must
preserve both in the main context:

```nginx
env MSCONNECTOR_NGINX_EVENT_RUN_ID;
env MSCONNECTOR_NGINX_EVENT_TRANSPORT_CASE_ID;
```

Each value is 1–128 ASCII
characters from `[A-Za-z0-9_.:-]`. A missing pair leaves existing event output
unchanged, while a partial or invalid pair rejects that event write. The module
never reads these values from HTTP headers. When enabled, the writer also adds
`connection_id` from NGINX's actual connection number and sets
`connection_reused` after the first request on that connection. These values
identify one administrator-defined host/campaign process; a separate case ID
on the same keepalive connection requires a separate NGINX process run.
Invalid provenance retains the existing call-site semantics: the request
metadata writer logs a warning and reports no successful write, while the
P3/P4 writer returns `NGX_ERROR`. The caller diagnoses optional P4
observation and late Safe event failures and continues; enforcement/control
failures retain their terminal semantics.

`modsecurity_engine_call_budget_ms` accepts decimal milliseconds in `http`,
`server`, and `location`. Children inherit the parent value; default `0`
disables measurement. Duplicates in the same context, negative values, unit
suffixes, and overflow are invalid. Only `msc_process_request_headers()`,
`msc_process_request_body()`, `msc_process_response_headers()`, and
`msc_process_response_body()` are measured individually with `CLOCK_MONOTONIC`.
Elapsed time strictly greater than the budget is checked after the synchronous
call returns. It cannot interrupt a blocked or hung Engine call and is neither
a hard deadline nor a transaction-wide budget.

Connection processing, URI processing, body append, logging, header-add APIs,
intervention APIs, cleanup, and getters are **not measured**. Common phase
completion requires actual native result exactly `1` and budget acceptance.
Slow invalid returns such as `0` or `2` remain invalid Engine responses, not
positive timeout evidence. Common transaction cleanup precedes the native void
`msc_transaction_cleanup()` call; HTTP status alone proves neither cleanup nor
completion of that native call.

These are source contracts, not a new native runtime pass. All-required tracking
retains 97 RequiredIDs with 45 open; the new source/build/runtime tuple is
`NOT_RUN`. Earlier case evidence does not prove this tuple.

`modsecurity_phase4_mode` defaults to `off`. `minimal` is no longer accepted.
The removed `modsecurity_phase4_content_types_file` directive must be removed
from existing NGINX configurations; configure MIME selection in libModSecurity
instead.

| Phase-4 mode | Connector WAF body budget | Late intervention handling |
| --- | --- | --- |
| `off` (default) | None | Return positive native results; negative results use the pre-PR #377 NGINX error-finalization path with `500`. |
| `safe` | None | `log_only` after response commitment; the visible status is unchanged. |
| `strict` | None | `abort_connection` after response commitment; no fabricated second response. |

`off` does not disable ModSecurity or its configured Phase-4 inspection.
`SecResponseBodyAccess`, `SecResponseBodyMimeType`, `SecResponseBodyMimeTypesClear`,
and the library's own body-limit settings still apply. This is not a claim that
all error paths are identical to an earlier upstream release.

The Parent's synchronized native First-Byte proof explicitly selects
`NGINX_SYNCHRONIZED_PHASE4_MODE=safe` and the existing native Phase-4 log scope
`server_with_location_override`. The harness retains this literal caller
policy across the portable case-environment load and applies it only for
`MSCONNECTOR_FULL_LIFECYCLE_SYNC=1`. Missing, `off`, `strict`, or invalid
synchronized policy values are rejected before NGINX starts; a synchronized
override outside that route is also rejected. Ordinary direct smoke defaults
and case-selected modes remain unchanged. A full test payload alone is not
success: the proof still requires curl exit `0`, HTTP `200`, and actual native
Phase-4 evidence. Rule `1100301` remains a disruptive rule; Safe late handling,
not a changed rule or transport waiver, preserves the committed response.

The Parent's NGINX no-CRS lifecycle stage selects
`NGINX_PHASE4_LOG_SCOPE=location_if_missing`. After each case is materialized,
the harness adds one `modsecurity_phase4_log` location directive pointing to
that case's private `LOG_DIR/phase4.log` only when the generated location
include has no such directive. Connector-specific Phase-4 fixtures retain
their own directive; direct harness defaults and the separate First-Byte
route are unchanged. The name of the directive does not limit the sink to
Phase 4: native request- and response-phase events use the same descriptor.

`modsecurity_phase4_body_limit` is removed, not silently ignored. Remove it from
existing configurations; even a formerly valid value is an unknown directive.
There is no replacement connector-configurable cumulative Phase-4 limit. Use
`SecResponseBodyLimit` and `SecResponseBodyLimitAction` for ModSecurity
inspection policy. Integer-overflow checks, file metadata/read checks, and the
reusable 32768-byte file scratch buffer remain active. An absent runtime
configuration still fails with `NGX_ERROR`.

Native NGINX Phase-4 event-file logging is available only through the
connector-owned descriptor established during configuration. It does not use
NGINX's generic `cycle->open_files` registry: unsafe symlink/non-regular-file
targets, unsafe parents/ownership, and insecure modes fail closed. A normal
configuration reload opens a safe descriptor for the new cycle and is the
supported rotation mechanism. Generic NGINX `USR1` reopening is deliberately
not supported for rotation, because it cannot preserve this no-follow contract.
Runtime proof for the Functional-A path is tracked separately; protected-B
attestation and the external FND-PARENT-1036 dependency are not claimed here.

`modsecurity_transaction_id` uses an NGINX complex value and may evaluate
per-request variables. Evaluating the ID preserves numbered regex captures
for later NGINX expressions. Apache-style `modsecurity_transaction_id_expr` is not
registered for NGINX; use `modsecurity_transaction_id` with NGINX variables
instead. The Phase 4 directives are bounded runtime controls.
Phase 4 / RESPONSE_BODY remains non-promoted. The focused H1 observations above
do not establish a broad late-abort or canonical lifecycle result.

Primary local reference: `<external-source-root>/ModSecurity-nginx`.
Upstream source: https://github.com/owasp-modsecurity/ModSecurity-nginx.

The adapter-owned build layout lives under `connectors/nginx/`: module `config`
is at `connectors/nginx/config`, productive sources are under
`connectors/nginx/src/`, and support metadata is at the connector root. The
former `connectors/nginx/upstream/` directory was removed after
materialized-source NGINX builds and smokes passed. Durable attribution stays in
`licenses/nginx/`, `connectors/nginx/ORIGIN.md`, and
`connectors/nginx/SOURCE_MAP.json`.

The build helper is `modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh`. For the monorepo default it
materializes `$BUILD_ROOT/nginx-build/connector-src` from adapter-owned
`connectors/nginx/config` and `connectors/nginx/src` files only, then builds the
connector as a dynamic NGINX module against an official `nginx/nginx` GitHub
release archive. Explicit
`MODSECURITY_NGINX_SOURCE_DIR` overrides still use a sanitized external source
copy.

## Full-smoke pinned release provenance

The Parent full-smoke workflow builds the selected direct GitHub release asset
with this atomic tuple:

```sh
BUILD_NGINX_FROM_SOURCE=1
# Framework-synchronized NGINX release tuple; do not duplicate it here.
NGINX_REQUIRE_PINNED_PROVENANCE=1
```

It resolves the direct release-asset URL from the fixed repository, tag, and
asset name. The full-smoke resolver rejects `latest` and `/releases/latest`
before any cache, network, download, or extraction operation. Its cache
identity binds the complete provenance tuple, including the tag/ref equality
and SHA-256; later updates must change and review every tuple value atomically.
`NGINX_REQUIRE_PINNED_PROVENANCE=1` rejects inherited native binary/module
overrides, so a system or MRTS NGINX binary is not accepted as full-smoke
evidence.

A managed full-smoke runtime-evidence record must identify the release, ref,
and asset; expected and actual archive SHA-256 values; source version and
directory; binary path, SHA-256, and version readback; configure arguments;
build, Framework, and Parent identifiers; and generated time. This is the
required evidence schema, not a claim that a current runtime record exists.

The current NGINX Common and profile-registry build contract passes:

```sh
MSCONNECTOR_COMMON_INC=$CONNECTOR_ROOT/common/include
MSCONNECTOR_PROFILE_REGISTRY_ROOT=$CONNECTOR_ROOT
```

`connectors/nginx/config` consumes these values when constructing NGINX include
paths. The managed exact-head build replaces `MSCONNECTOR_PROFILE_REGISTRY_ROOT`
with its cache-identity-bound staged root; direct source builds use the
canonical checkout root shown above.

Observed historically on 2026-05-15: `NGINX_RELEASE_TAG=latest` resolved to
`release-1.31.0`, built `nginx/1.31.0`, built
`ngx_http_modsecurity_module.so`, and the harness observed the YAML-expected
HTTP status for all current shared minimal cases. This is not current canonical
Phase-4 facet evidence and is not an accepted full-smoke provenance setting.

## Test Ownership And Runtime Claims

Executable NGINX connector tests are maintained in the framework module, not
under `connectors/nginx/tests`. The local connector test folder was removed and
must not be reintroduced.

Relevant framework paths:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/cases/connector-specific/nginx/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`

The Parent harness's legacy case request requires
`NGINX_DOWNSTREAM_PROTOCOL=http1`. It sends Curl with `-q --http1.1` as the
first options, so a user `curlrc` cannot change this bounded H1 request.
Custom `CURL` wrappers must accept both options. Direct H2/H3 calls to this
request function are blocked; the separate H2/H3 protocol probe remains
non-promoting. The focused command test proves the client options, not the
negotiated version of every runtime request.

Generated empty request headers are sent with Curl's `Header;` notation.
Passing the materialized `Header: ` unchanged would suppress the header,
not send a present empty value. A real loopback regression distinguishes
present-empty from absent, ordinary, and duplicate headers. The Framework's
`empty_header_value` fixture requires both presence and an empty value to
match rule `1100503`; HTTP `200` alone is insufficient. The isolated cached
host probe produced that native event and the unchanged collector/normalizer
accepted the individual case. Its aggregate remains `FAIL`; no new exact-head
E2E or full canonical PASS is claimed. See the
[empty-header Change Record](https://github.com/Easton97-Jens/ModSecurity-conector/blob/4639f982a8125f4150394e4d4f2e8af4e690f494/reports/audits/change-records/CR-20261001-nginx-empty-header-driver.md).

One isolated `transaction_id_generated_or_fallback` diagnostic observed HTTP
`200`, an actual audit request line ending in `HTTP/1.1`, a root master with a
`nobody` worker, native rule `1100502`, and a PASS for that case from the
unchanged Parent source collector. Its one-case aggregate is `FAIL`; it is not
canonical or exact-head lifecycle PASS. See the
[H1 request-binding Change Record](https://github.com/Easton97-Jens/ModSecurity-conector/blob/4639f982a8125f4150394e4d4f2e8af4e690f494/reports/audits/change-records/CR-20261001-nginx-h1-request-binding.md).

Historical generated evidence keeps NGINX `partial`:

- Default runtime smoke: `60/60 PASS`.
- Force-all runtime evidence: `140 attempted / 95 PASS / 39 FAIL /
  0 BLOCKED / 6 NOT_EXECUTABLE`.

## Coverage / Runtime Decision Matrix

See the [canonical NGINX guide](../../docs/connectors/nginx.md) for the
evidence boundary and current configuration reference.

NGINX currently remains `partial`: default smoke is clean, force-all evidence
still records FAIL and NOT_EXECUTABLE rows, generated coverage reporting is not
automatic runtime promotion, and RESPONSE_BODY remains non-promoted.

See [configuration](../../docs/configuration.md) for the current Apache/NGINX
directive matrix.

## Common SDK adoption scope

NGINX now maps connector-neutral semantics through `common/` for configuration,
directive names/specs/adapters, request/response mapper contracts, header
helpers, event/limit-facing contracts, and C-standard checks where implemented.
NGINX-specific API ownership remains in `ngx_command_t`, `ngx_http_request_t`,
`ngx_chain_t`/`ngx_buf_t`, access/header/body filters, pools, return codes, and
module build glue. The C17 check is compile-only and reports `BLOCKED`/exit 77
when NGINX or libmodsecurity headers are unavailable; optional C23/future-C
checks depend on compiler support. No production, CRS, full-matrix, or runtime
verification is claimed here.

NGINX Common SDK module builds that use a copied connector source tree must set `MSCONNECTOR_COMMON_SRC` (or `CONNECTOR_COMMON_SRC` / `COMMON_SRC_ROOT`) to the repository Common source root; `MSCONNECTOR_COMMON_INC` remains the Common include root. They must also set `MSCONNECTOR_PROFILE_REGISTRY_ROOT` to a root containing `connectors/profile_registry.c` and `connectors/profile_registry.h`. The managed exact-head coordinator supplies a cache-identity-bound staged root. If unset, the config only falls back to `$ngx_addon_dir/../..` when both registry files exist there; that fallback is for direct checkout builds, not copied trees.

Request mapping reports a typed failure status. An invalid server-owned mapped
pointer or host-pool allocation failure returns HTTP `500`; the existing
client header-count limit returns HTTP `400`. A zero header-count limit retains
its existing unlimited meaning. NGINX still owns malformed HTTP and missing
Host rejection. These technical mapping failures introduce no WAF body limit
or rule decision.

## Filter order

NGINX runs output filters in the reverse of their initialization order. The
`ngx_module_order` list in `config` places the connector so that a response
passes through the filters in this order:

1. `ngx_http_copy_filter_module` and the content filters, such as headers,
   userid, gunzip, addition, sub, image, xslt, charset, SSI, and postpone;
2. `ngx_http_modsecurity_module`;
3. gzip, range header, HTTP/2, and chunked, followed by the socket write.

Rules therefore see the response after the content filters have changed it and
before NGINX compresses or frames it. NGINX applies this list to dynamic
modules. A static build joins `HTTP_FILTER_MODULES` instead.

## Canonical Phase-4 boundary

NGINX uses a bounded native response-body filter.  Its presence does not prove
either a real Phase-4 rule evaluation or a mutable response status at the
moment of intervention.  In Safe and Strict mode the connector holds the
headers of a local main-request response with a `Content-Length` of at most
64 KiB until its first body chain.  If that chain is complete, Phase 4 decides
before any output, which is what `phase4_pre_commit_deny` describes.  Every
other response has released its headers by then.  `phase4_pre_commit_deny`,
`response_body_buffered`, `phase4`,
`phase4_rule_evaluation`, `late_intervention`, `late_intervention_log_only`,
`late_intervention_abort`, and `late_intervention_status_metadata` remain
`implemented_not_asserted` until a current canonical real-host run proves the
individual behavior.

For a file-only NGINX buffer, the filter reads the visible `file_pos..file_last`
range through one reusable 32 KiB scratch buffer and offers each bounded chunk
once to P4. NGINX's memory-first buffer semantics prevent a mixed memory/file
buffer from being counted twice. Invalid metadata, allocation failure, and a
short or failed file read return a connector error before that current chain is
forwarded; neither the scratch bytes nor response payloads enter event JSONL.

`tests/run_nginx_body_buffer_fixture.py` is a test-only native boundary
fixture. It rebuilds the selected clean connector checkout and a separate
test-only fixture into a dedicated NGINX test binary against the pinned NGINX
source, then emits real memory, file-only, and mixed `ngx_buf_t` values through
the installed filter chain. Its test-only filter is ordered immediately before
the statically linked connector and records the actual flags at that boundary.
For file-only and injected file-error controls, it selects the file-only
representation of that real buffer only for the direct connector call, then
restores the upstream representation before returning; this is an explicit
fixture boundary, not a claim about every upstream output filter. The mixed
control retains both representations and uses distinct file backing: the P4
rule confirms memory-first inspection while the separately recorded forwarded
body remains NGINX's file backing. Each fixture invocation explicitly supplies `--response-body-limit` and
`--response-body-limit-action`, which configure `SecResponseBodyLimit` and
`SecResponseBodyLimitAction` in that fixture’s engine rules. Its allocation-error case changes only the
test binary: the same test-only boundary enables a fixture wrapper for the
known 32 KiB `ngx_pnalloc` scratch request and records one wrapper hit. It
neither changes connector code nor enables a production fault-injection switch.
The retained result records only the exact head, build identities, verified
filter ordering, buffer flags, lengths, bounded forwarding hashes, and
accounting—not response payloads.

The GitHub-hosted Functional-A gate separately publishes one bounded,
payload-safe `result.json` only after both real `modsecurity_use_error_log`
On/Off cells pass. It carries the exact head, NGINX archive/build identities,
redaction/truncation/integrity/transaction facts, raw-WAF-canary observation,
callback state, and lifecycle facts, but no raw log, target, Canary, payload,
transaction identifier, timestamp, or absolute path. This is candidate-owned
integration evidence; it is not the independent protected-host attestation.

A rule match must be reported independently from a visible 403.  Canonical
events preserve the original host status, requested WAF status, visible client
status, requested action, actual action, header/commit timing, and connection
abort result.  Outside the small local-response path described above, this
NGINX body filter does not claim a pre-commit deny. A
post-commit safe result is `log_only` with an unchanged visible status; a
strict result is `abort_connection` with an already-visible status and a
confirmed aborted connection.  Neither is a disguised successful 403 case.

The canonical Phase-4 cases are evidence-gated and include rule observation,
pre-commit deny, safe log-only, strict abort, and status/action metadata.  No
response-body payload may enter an event or report.

Final processing and body ingestion have different native return contracts.
`msc_process_response_body()` must return exactly `1`; its failure remains
fail-closed in every mode. `msc_append_response_body()` rejects negative
results but retains nonfatal `ProcessPartial` handling for a zero result.
No valid Phase-4 mode adds a connector-owned cumulative response-inspection
budget; engine policy and accounting/file-read safety checks continue to apply.

## Phase-4 result by response type

A rule such as `phase:4,deny,status:403` can only change the status while no
part of the response has been forwarded. The connectors differ in how long
they can wait, so the same rule can have a different visible result on each
host. Compare the same section in the [Apache](../apache/README.md#phase-4-result-by-response-type),
[HAProxy](../haproxy/README.md#phase-4-result-by-response-type) and
[lighttpd](../lighttpd/README.md#phase-4-result-by-response-type) README.

| Response | `off` | `safe` | `strict` |
| --- | --- | --- | --- |
| Local response with a `Content-Length` of at most 64 KiB, for example a small static file | The connection is closed without a response | `403` | `403` |
| Larger local response, and every `proxy_pass` response | The connection is closed | Complete response with its original status; the match is logged | The connection is closed |

When the connection is closed, the client may have received nothing, a part of
the response or, for a backend response, already the complete body. Bytes that
were already sent cannot be recalled in any mode.

## Phase-4 mode and response-body limit ownership

Response-body inspection limit and action are configured exclusively through
`SecResponseBodyLimit` and `SecResponseBodyLimitAction`. The connector has no
option, default, fallback, or second enforcement logic for this policy.

The default mode is `off`; supported values are `off`, `safe`, and `strict`.
No valid Phase-4 mode adds a connector-owned cumulative response-inspection
budget. libModSecurity owns WAF inspection selection and limits through
`SecResponseBodyAccess`, `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit`, and
`SecResponseBodyLimitAction`.

This rule applies to native integrations and Common Runtime-backed response
paths. A request-only route still requires its supported response
observer/companion to inspect Phase 4; selecting a mode does not create a
missing response path.

There is no replacement connector inspection-byte setting. Common Runtime
storage limits are not WAF inspection policy. Independent allocation,
buffered-storage, chunk/message/frame, timeout, overflow and transport limits
remain active in every mode. A buffered sidecar may therefore still reject a
response that cannot fit its bounded host storage; that is host capacity, not
WAF inspection policy.

See [the cross-connector response-limit ownership contract](../../docs/phase4-mode-budget.md)
for the exact scope, compatibility boundary and validation limitations.

Request temp files are read from the validated host descriptor with one reusable 32768-byte scratch buffer. Each complete chunk reaches the engine; the scratch size does not limit total request size. Empty terminal and other special NGINX control buffers carry no body bytes and are skipped; the subsequent `msc_process_request_body` call is the native end-of-stream signal. Non-special memory buffers with an invalid range remain a technical error before the native body API. Append-time native Reject is retained through EOS, and append zero continues for native ProcessPartial.

## Selective v1.0.5 security intake

The [upstream v1.0.5 security changes](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/452)
(merge `8fc992d721b82261831f986d76187aa57d84ec95`) are selectively adapted
to the Parent transaction contract rather than replacing the connector.

- Asynchronous body reads release their core request reference at read
  initiation. A failed read re-entering through an internal redirect finishes
  the already inspected ingress prefix and cannot forward an incomplete body
  on an allow. Retained bodies continue to use validated descriptors.
- Original parsed method and URI remain the inspection input after an internal
  redirect. Missing required request metadata or refused body framing is
  rejected without routing a technical failure to a backend `error_page`.
  This intentionally differs from upstream empty-string inspection.
- NGINX local range handling is disabled while inspection is active; the
  original Range header remains visible to P1. A reverse proxy can still
  forward Range to its own upstream (configure `proxy_set_header Range "";`
  and `proxy_set_header If-Range "";` if a complete upstream entity is required).
- Recognized compressed `Content-Encoding` responses receive header
  inspection, but their compressed body is not supplied as inspected bytes.
  Native P4 finalization can still run on an empty body; no normal
  `phase4_completion` event claims body inspection. Configure the upstream
  to return an uncompressed body when Phase-4 content inspection is required
  (for example `proxy_set_header Accept-Encoding "";`). This is not decompression
  and response body limits do not protect the omitted encoded bytes.
- Subrequest output is kept in memory when the main request owns a
  transaction; subrequest chain boundaries do not finalize main-response P4.
  A partially delivered response with no terminal buffer is inspected for
  audit only, with no attempt to change the already committed response.
- Error-page finalization cannot continue an unsafe upstream content handler
  after its context was cleared. Redirect installation failures are technical
  HTTP 500 responses; successful redirects retain their audit status.
- On NGINX >= 1.29.0 the separate 103 Early Hints filter defaults to
  `modsecurity_early_hints drop`; `modsecurity_early_hints pass` explicitly
  allows uninspected interim headers. The setting is inherited, applies even
  to DetectionOnly when a transaction exists, and has no filter effect on
  versions without the hook.

The focused opt-in C fixture is
`python3 ci/tools/test-nginx-upstream-v105.py`. It compiles actual selected
functions with stubbed host state. Full native host build, H1/H2/H3 behavior
and CI are separate evidence and not established by this intake.
