# Apache Connector

Request- and response-body inspection limits and actions belong exclusively to libModSecurity: configure `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`, `SecResponseBodyLimit`, and `SecResponseBodyLimitAction` in the engine rules. The connector has no body-size option, default, fallback, cumulative rejection, or inspection-prefix truncation. Checked counters, pointer/file validation, and bounded scratch or transport frames remain technical safety controls.

**Language:** English | [Deutsch](README.de.md)

Status: adapter-owned source migration complete

This directory is reserved for an Apache adapter for libmodsecurity v3.

Implemented now:

- Documentation of observed local Apache connector concepts.
- Adapter-owned Apache connector layout under `connectors/apache/`, with
  productive source under `connectors/apache/src/`.
- Shared directive-name metadata from `common/include/msconnector/directives.h`.
- A PoC build-preparation helper in `modules/ModSecurity-test-Framework/ci/provisioning/prepare-apache-build.sh`.
- A local runtime smoke harness under `connectors/apache/harness/`.
- Use of all shared minimal cases under `modules/ModSecurity-test-Framework/tests/cases/`.
- Use of source-derived shared imported cases, including raw JSON body,
  simple multipart text-field, and response-body Allow-control smokes.
- A historical local source-built httpd run observed the YAML-expected HTTP
  status for all current shared minimal cases on 2026-05-15. It is not current
  canonical Phase-4 facet evidence.

Not implemented:

- No maintained Apache module rewrite beyond path ownership and provenance
  migration.
- No claim that the Apache connector is complete beyond the documented shared
  minimal/imported smokes.
- No full RESPONSE_BODY promotion. Source-level Phase-4 and strict-mode wiring
  are not canonical runtime evidence.

## Supported Directives

The adapter-owned Apache connector currently registers:

- `modsecurity on|off`
- `modsecurity_rules`
- `modsecurity_rules_file`
- `modsecurity_rules_remote` (rejected: remote rule loading is disabled by the common security policy)
- `modsecurity_use_error_log on|off`
- `modsecurity_transaction_id <string>`
- `modsecurity_transaction_id_expr <apache-expression>`
- `modsecurity_phase4_mode off|safe|strict`
- `modsecurity_phase4_log <path>`

`modsecurity_transaction_id` accepts a static string and keeps the existing
static semantics. `modsecurity_transaction_id_expr` accepts an Apache string
expression, for example `%{REQUEST_URI}`, and evaluates it per request. The two
directives are mutually exclusive in the same Apache context; normal
child-context overrides apply during config merge. If neither directive is set,
or if the expression evaluates to an empty value, the connector keeps the
existing `UNIQUE_ID` fallback and then creates a transaction without an
explicit ID if `UNIQUE_ID` is absent or empty. A runtime expression-evaluation
failure or an invalid resolved identifier is an enabled primary-request
construction error: the connector returns HTTP 500, closes keepalive, and does
not fall back to an uninspected request.

`modsecurity_use_error_log off` suppresses Apache error-log forwarding from the
libmodsecurity log callback only. It does not change audit logging,
intervention behavior, request or response handling, hooks, filters, buckets,
or transaction ownership.

The Phase-4 mode controls additional intervention handling only. No mode adds
a connector-owned cumulative response-inspection budget; configured engine
inspection remains active. There is no connector-owned MIME allowlist;
`SecResponseBodyMimeType` and `SecResponseBodyMimeTypesClear` select inspection
in libModSecurity. Phase 4 / RESPONSE_BODY remains non-promoted; source-level
strict-mode wiring does not establish a late-abort result.

Primary local reference: `<external-source-root>/ModSecurity-apache`.
Upstream source: https://github.com/owasp-modsecurity/ModSecurity-apache.

The Apache adapter-owned build layout lives under `connectors/apache/`. The
Framework-owned regression flow materializes it to
`$BUILD_ROOT/apache-build/connector-src` before that separate flow's
Autotools/APXS build. The former `connectors/apache/upstream/` tree was removed
after the Phase 11 materialized build and Apache smoke passed. Phase 13 keeps
`connectors/apache/src/` limited to productive C sources; build files live at
the connector root, retained Autotools test templates live under
`modules/ModSecurity-test-Framework/tests/upstream/connector-specific/apache/`, and durable attribution lives in
`licenses/apache/`, `connectors/apache/ORIGIN.md`, and
`connectors/apache/SOURCE_MAP.json`.

Build and runtime artifacts must stay under `BUILD_ROOT`, defaulting locally to
`/src/ModSecurity-conector-build`.

## Reproducible Parent Autotools bootstrap

The Framework materializer is a separate regression integration path. A fresh
Parent source checkout can bootstrap and build the Apache module without
materializing Framework templates. Install Autoconf, Automake, a C compiler,
`make`, Apache development files including APXS, libmodsecurity development
files, and `curl`; set `MODSECURITY_PREFIX` to the libmodsecurity installation
prefix when it is not the system default.

From `connectors/apache/` in a clean checkout, derive the Apache binary from
the selected APXS and use the tracked Autotools sources:

```sh
APXS="${APXS:-$(command -v apxs || command -v apxs2)}"
test -x "$APXS"
HTTPD_BIN="${HTTPD_BIN:-$("$APXS" -q SBINDIR)/$("$APXS" -q PROGNAME)}"
MODSECURITY_PREFIX="${MODSECURITY_PREFIX:-/usr}"
autoreconf --install
test -f configure
test -x configure
./configure --with-libmodsecurity="$MODSECURITY_PREFIX" --with-apxs="$APXS" --with-apache="$HTTPD_BIN"
make
test -f src/.libs/mod_security3.so
```

The expected module output is `src/.libs/mod_security3.so`. To validate the
entire fresh-source route, run the focused check from the Parent root:

```sh
make check-apache-autotools-bootstrap
```

It creates a source archive containing tracked files only, runs the commands
above, validates an isolated loopback Apache configuration, loads the
Autotools-built module, and checks an allowed `200` request plus a ModSecurity
`403` rule. In a clean checkout, including CI, that archive is exactly `HEAD`.
For a pre-commit local run, the check applies only `git diff HEAD` so it can
exercise tracked edits; it never imports untracked files. Its temporary server
root and non-privileged loopback port are removed at the end. A direct
`apxs -c` command is not a substitute: the Autotools-generated `configure` and
the subsequent `make` path are required.

## Test Ownership And Runtime Claims

The Framework's separate `apache_h2_acceptance.py` adapter registers eight
opt-in TLS/H2 scenarios outside the 100 standard cases. It joins actual client
streams, native H2 session tags, rule/transaction witnesses and request-pool
cleanup while a peer remains active. The H2 terminal branch sends a native
error/FLUSH brigade to mod_http2 before sealing its secondary `conn_rec`;
that flag refers to the affected stream rather than the physical TLS session.
Strict/reset qualification requires the actual target RST and healthy
peer/follow-up. The corresponding H1 connection-close path is preserved.

Executable Apache connector tests are maintained in the framework module, not
under `connectors/apache/tests`. The local connector test folder was removed
and must not be reintroduced.

Relevant framework paths:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/cases/connector-specific/apache/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`

Historical generated evidence keeps Apache `partial`:

- Default runtime smoke: `54/54 PASS`.
- Force-all runtime evidence: `133 attempted / 100 PASS / 27 FAIL /
  0 BLOCKED / 6 NOT_EXECUTABLE`.

## Coverage / Runtime Decision Matrix

See the [canonical Apache guide](../../docs/connectors/apache.md) for the
evidence boundary and current configuration reference.

Apache currently remains `partial`: default smoke is clean, force-all evidence
still records FAIL and NOT_EXECUTABLE rows, generated coverage reporting is not
automatic runtime promotion, and RESPONSE_BODY remains non-promoted.

See [configuration](../../docs/configuration.md) and
`connectors/apache/harness/README.md`.

## Common SDK adoption boundary

The Apache connector now embeds `msconnector_config` for connector-neutral
configuration values, uses Common directive names/parser helpers for the
adopted directives, and includes Apache-owned request/response mapper facades
that validate `request_rec`-derived metadata against the Common mapper
contracts. Phase-4 metadata events are written through the Common metadata-only
`msconnector_event` JSONL path; request and response body payloads are not
written to those event records.

Apache-specific code remains in the Apache connector: `command_rec`
registration, `request_rec` access, hooks, filters, APR pools, bucket brigades,
APLOG logging, return-code mapping, and APXS/autotools build inputs.

This Common SDK adoption does not claim production readiness, CRS coverage,
full-matrix coverage, or new runtime verification behavior.

## Canonical Phase-4 boundary

Apache's output filter remains EOS-only for Phase-4 rule evaluation, but it is
now a progressive response path. It appends each data bucket exactly once to
libModSecurity, preserves pre-EOS FLUSH and Apache metadata, splits at the
first EOS, and immediately passes the pre-EOS prefix to the next filter. It
does not save a complete normalized brigade across callbacks. Only the
terminal EOS fragment waits for `msc_process_response_body` and the late-action
resolution; this is not per-chunk rule evaluation.

The connector passes response buckets to libModSecurity independently of MIME
type; the engine's own `SecResponseBodyMimeType` configuration selects
inspection. There is no second connector MIME list or MIME-based intervention
downgrade.

`modsecurity_phase4_body_limit` is removed; existing configurations must remove
the directive, including formerly valid values. No Phase-4 mode enforces a
connector-configurable cumulative WAF inspection limit.
libModSecurity owns inspection limits through `SecResponseBodyLimit` and
`SecResponseBodyLimitAction`. Checked counters, lifecycle/error handling and
the fixed Apache bucket-count safety ceiling remain active. There is no
additional whole-response buffer.

At the normal decision boundary, Apache's `r->sent_bodyct` and `eos_sent` are
not commit proof: upstream modules can set them before this filter passes its
first prefix. The invocation of the next filter is the monotonic source
commitment boundary, with a separate terminal-EOS guard and Apache's
`r->bytes_sent` retained as metadata. A downstream error after progressive
forwarding seals the Phase-4 gate because a body prefix might already be
visible. P4 finishes exactly once on EOS; duplicate terminal output is
rejected.

Off preserves native intervention handling. For a genuine rule intervention
after healthy P4 completion, `log_only` in Safe preserves an already-forwarded
prefix even if only optional event logging fails; native audit and cleanup
still run. Strict uses `abort_connection` after a disruptive rule EOS result
even when its event sink fails, rather than attempting to replace emitted
bytes. Native response-limit Reject after commitment instead seals output and
aborts in every mode, retaining the native status and first cause; it is never
a Safe rule-only event. See the
[shared transaction contract](../../common/docs/transaction-phase-contract.md#optional-late-safe-rule-events). Because P4 rule evaluation occurs at EOS, this
progressive path does not claim a reliable pre-commit P4 HTTP deny or redirect;
P3 is the response-header decision point before commitment.

A normal `r->prev` internal redirect, including a pre-output ErrorDocument,
fails closed because a transaction that processed the source URI, headers, and
body cannot be safely rebound to a different target/ruleset through the public
libModSecurity C API. The sole exception is one synchronous, Apache-core-marked
local ErrorDocument hop while the terminal guard is `EMITTING`; it requires the
Apache `no_local_copy` marker and an immediate predecessor status matching
`REDIRECT_STATUS`, and the guard admits no second hop. This lets the one
legitimate terminal error body be emitted without
opening a normal redirect bypass.

The checked-in manifest intentionally declares the source-wired Phase-4 and
late-intervention facets `implemented_not_asserted` until current real-host
evidence exists. The focused H1/H2 evidence placeholder is
`ci/runtime/lifecycle/run-apache-phase4-response-regression.sh`; record only
its run-scoped artifacts after execution. This source contract does not label
either H1 or H2 as passed.

## Phase-4 result by response type

A rule such as `phase:4,deny,status:403` can only change the status while no
part of the response has been forwarded. The connectors differ in how long
they can wait, so the same rule can have a different visible result on each
host. Compare the same section in the [NGINX](../nginx/README.md#phase-4-result-by-response-type),
[HAProxy](../haproxy/README.md#phase-4-result-by-response-type) and
[lighttpd](../lighttpd/README.md#phase-4-result-by-response-type) README.

| Response | `safe` | `off` and `strict` |
| --- | --- | --- |
| The end of the response arrives together with its first data, for example a static file of any size | `403` | `403` |
| Data was already forwarded, for example a large or chunked backend response | Complete response with its original status; the match is logged | The connection is closed and the response is incomplete |

A small backend response can end up in either row. It depends on whether
`mod_proxy` passes data and end of response in one step. Do not rely on `403`
for backend responses. Bytes that were already sent cannot be recalled in any
mode.

## Phase-3 rules and `mod_headers`

Phase 3 runs before `mod_headers` applies its `Header` directives. The module
registers its output filter at `AP_FTYPE_CONTENT_SET - 3`; `mod_headers` and
`mod_deflate` run later at `AP_FTYPE_CONTENT_SET`. A `phase:3` rule therefore
sees the headers of the handler or backend. It does not see a header that
`Header set` adds, and it still sees a header that `Header unset` removes.
This order is intentional: behind `mod_deflate`, Phase 4 would inspect
compressed response bodies.

## Compiler options of the module

`build/apxs-wrapper` compiles with `-O2` after the flags that APXS reports for
the installed httpd. The earlier `-O0` disabled `_FORTIFY_SOURCE`, which needs
optimization. The wrapper adds no other hardening option. Stack protector,
`_FORTIFY_SOURCE` and RELRO come from the compiler defaults and the httpd
flags. Check the built module with `readelf` when a deployment requires them.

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
