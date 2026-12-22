# NGINX Connector Origin Map

**Language:** English | [Deutsch](ORIGIN.de.md)

Status: adapter-owned source migration complete

Local reference: `<external-source-root>/ModSecurity-nginx`
Upstream source: https://github.com/owasp-modsecurity/ModSecurity-nginx
Source branch: `master`
Source commit: `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`
Source describe: `v1.0.4-14-g9eb44fd`
License: Apache-2.0, retained in `licenses/nginx/LICENSE`
Default imported path: `connectors/nginx`

| Repository | Local reference | Upstream | Observed commit | Observed version/tag | License |
| --- | --- | --- | --- | --- | --- |
| ModSecurity-nginx | `<external-source-root>/ModSecurity-nginx` | https://github.com/owasp-modsecurity/ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | `v1.0.4-14-g9eb44fd` | Apache-2.0 |

Central attribution: `licenses/nginx/`

## Adapter-Owned Source

NGINX now builds from a materialized source tree generated under
`$BUILD_ROOT/nginx-build/connector-src`. The module `config` is adapter-owned
at `connectors/nginx/config`, and productive module source is adapter-owned in
`connectors/nginx/src/`. The former
`connectors/nginx/upstream/` reference tree was removed in phase 10 after the
source migration, materialized-source build, and real NGINX smokes passed.

| Adapter-owned path | Original upstream path | Repo | Base commit | Extra provenance | License | Import reason |
| --- | --- | --- | --- | --- | --- | --- |
| `connectors/nginx/config` | `config` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | none | Apache-2.0 | NGINX dynamic module build metadata |
| `connectors/nginx/src/ngx_http_modsecurity_access.c` | `src/ngx_http_modsecurity_access.c` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | PR #384 `65de4cd8739209f22d924d85548bd012a4d94607`; PR #386 `a7fd4fcc18dc442b1b093d253f457b9317b7f588`; PR #410 `8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`; PR #411 `69ebc9d0b5b0928b3abc23fe230858e620cea93d` (context check only) | Apache-2.0 | NGINX access phase integration plus selected final-processing, ProcessPartial-compatible, address, and header-registration handling; interventions are final under `satisfy any` |
| `connectors/nginx/src/ngx_http_modsecurity_body_filter.c` | `src/ngx_http_modsecurity_body_filter.c` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | PR #377 `3d72b004ff27a78ea19c6b945870e2cae62a97ac`; PR #384 `65de4cd8739209f22d924d85548bd012a4d94607`; PR #385 `471a2a54843bb8f560758a7e75b146db2243ab29`; PR #386 `a7fd4fcc18dc442b1b093d253f457b9317b7f588`; Parent FND-PARENT-0006; Parent FND-PARENT-0080; Parent Phase-3 connector-owned `Location` provenance gate | Apache-2.0 | NGINX response/body filter integration plus phase-4, final-processing, redirect-body replacement only after connector-owned `Location` provenance, terminal-loop handling, bounded file-only ingestion, and a Common reject body-limit plan before downstream forwarding |
| `connectors/nginx/src/ngx_http_modsecurity_common.h` | `src/ngx_http_modsecurity_common.h` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | PR #377 `3d72b004ff27a78ea19c6b945870e2cae62a97ac`; PR #385 `471a2a54843bb8f560758a7e75b146db2243ab29`; Parent Phase-3 connector-owned `Location` provenance state | Apache-2.0 | Shared NGINX connector declarations plus phase-4 fields and response-replacement state that distinguishes a connector-installed `Location` from an upstream one |
| `connectors/nginx/src/ngx_http_modsecurity_header_filter.c` | `src/ngx_http_modsecurity_header_filter.c` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | PR #384 `65de4cd8739209f22d924d85548bd012a4d94607`; PR #385 `471a2a54843bb8f560758a7e75b146db2243ab29`; PR #386 `a7fd4fcc18dc442b1b093d253f457b9317b7f588`; Parent Phase-3 connector-owned `Location` provenance gate; open PR #421 head `34e21211287b00e885b73c3fcb70ddbba91079cc`; open PR #423 head `44522ef29ac7489f8074f9c46f01e70cbc5376ef` | Apache-2.0 | NGINX header filter integration plus selected intervention, protocol/header, redirect, and registration hardening; a status-only intervention with an upstream `Location` finalizes rather than replacing the response; rules see the `Transfer-Encoding`, `Connection`, `Content-Length` and absolute `Location` that NGINX sends |
| `connectors/nginx/src/ngx_http_modsecurity_log.c` | `src/ngx_http_modsecurity_log.c` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | none | Apache-2.0 | NGINX log phase integration |
| `connectors/nginx/src/ngx_http_modsecurity_module.c` | `src/ngx_http_modsecurity_module.c` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | PR #377 `3d72b004ff27a78ea19c6b945870e2cae62a97ac`; PR #384 `65de4cd8739209f22d924d85548bd012a4d94607`; PR #385 `471a2a54843bb8f560758a7e75b146db2243ab29`; Parent redirect URL CR/LF rejection | Apache-2.0 | NGINX module entrypoint/config plus phase-4 directives, transaction lifecycle, and redirect-response handling that fails closed before allocation or `Location` installation when a redirect URL contains CR or LF |
| `connectors/nginx/src/ddebug.h` | `src/ddebug.h` | repo-owned compatibility header | n/a | replaces imported upstream debug helper | Apache-2.0-compatible project code | Keeps the NGINX module build dependency satisfied without retaining the imported debug helper in `upstream/` |
| `connectors/nginx/metadata.c` | n/a | repo-owned adapter metadata | n/a | none | Apache-2.0-compatible project code | Report/build-summary origin metadata |
| `connectors/nginx/metadata.h` | n/a | repo-owned adapter metadata | n/a | none | Apache-2.0-compatible project code | Report/build-summary origin metadata |
| `connectors/nginx/harness/run_nginx_smoke.sh` | n/a | repo-owned Parent harness | n/a | Parent root-only distinct-worker, private-output, and worker-leaf ownership hardening | Apache-2.0-compatible project support file | Direct NGINX harness with `NGINX_MEMCHECK_EVIDENCE_DIR` private below `LOG_DIR/memcheck-evidence/<case>` and only worker-owned state/server access/error/audit leaves below the worker-traversable harness root |
| `connectors/nginx/SOURCE_MAP.json` | n/a | repo-owned provenance manifest | n/a | records base, PR #377, selected PRs #384--#386, PRs #410/#411/#421/#423, scoped #387/#388/#389 disposition, and Parent/Finding evidence boundaries including current response and harness hardening | Apache-2.0-compatible project metadata | Source migration and PR provenance map |

## Parent adaptation for issue #401

[Issue #401](https://github.com/owasp-modsecurity/ModSecurity-nginx/issues/401)
is design input for a Parent-owned correction in
`src/ngx_http_modsecurity_common.h`, `src/ngx_http_modsecurity_access.c`, and
`src/ngx_http_modsecurity_mapper.c`; it is not an imported upstream commit.
The adapter exposes received raw HTTP/3 authority as one inspection-only Host
when no explicit Host exists, preserving port/IPv6, hostname mapping, P1 input,
and header metrics without changing NGINX's header list. This follows NGINX's
raw-authority HTTP/2 shim rather than its normalized routing hostname.
Status on 2026-10-24: `implemented_not_runtime_verified`; tests, builds, and
runtime validation are deferred at the user's request.

## Phase 13 Layout Moves

| Former path | Current path | Materialized path |
| --- | --- | --- |
| `connectors/nginx/src/config` | `connectors/nginx/config` | `config` |
| `connectors/nginx/src/metadata.*` | `connectors/nginx/metadata.*` | not materialized |
| `connectors/nginx/src/SOURCE_MAP.json` | `connectors/nginx/SOURCE_MAP.json` | not materialized |
| `connectors/nginx/src/README.md` | `connectors/nginx/README.md` and docs | not materialized |

## PR #377 Intake

PR: https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/377

Observed PR head commit: `3d72b004ff27a78ea19c6b945870e2cae62a97ac`

The PR source changes were applied only to adapter-owned NGINX source files:

- `connectors/nginx/src/ngx_http_modsecurity_body_filter.c`
- `connectors/nginx/src/ngx_http_modsecurity_common.h`
- `connectors/nginx/src/ngx_http_modsecurity_module.c`

The imported PR tests/docs were not copied into the active smoke suite.
Phase-4 / `RESPONSE_BODY` remains non-promoted; the focused NGINX-only evidence
recorded below does not add `RESPONSE_BODY` to `verified_variables` or replace
a separate Apache+NGINX real-world promotion.

## Selective PR #384--#387 Intake

The imported base remains `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`, and
the earlier local PR #377 provenance remains
`3d72b004ff27a78ea19c6b945870e2cae62a97ac`. The following upstream material
is selectively adapted into the adapter-owned Parent source; it is not a
claim that the upstream pull requests are merged or that their test evidence
ran in this repository.

| Upstream input | Observed head | Parent selection |
| --- | --- | --- |
| [PR #384](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/384) | `65de4cd8739209f22d924d85548bd012a4d94607` | Retains fail-closed handling for unambiguous final request/response processing and unsafe intervention failures. `msc_append_request_body()`, `msc_request_body_from_file()`, and `msc_append_response_body()` remain nonfatal because `ProcessPartial` uses the same return signal for by-design truncation; the subsequent final processing remains responsible for inspection. |
| [PR #385](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/385) | `471a2a54843bb8f560758a7e75b146db2243ab29` | Selects response-header fidelity and Phase-3 redirect replacement: retain `Location`, clear discarded entity metadata, and drain the replaced body. The Parent follow-up treats replacement as valid only after the connector installs its own `Location`; an upstream `Location` on a status-only intervention instead finalizes the response. Redirect URLs containing CR or LF fail closed before allocation or `Location` installation. The Parent also suppresses fictitious synthetic `Connection`/`Keep-Alive` headers for native HTTP/3, alongside the selected negotiated-protocol mapping; these are task-local controls, not live HTTP/3 evidence. |
| [PR #386](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/386) | `a7fd4fcc18dc442b1b093d253f457b9317b7f588` | Selects value-free warning visibility for header-registration failure, empty-address guarding, and a terminal body-filter stop that still forwards the remaining NGINX chain. |
| [PR #387](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/387) | `4c1f0362ca0f25ef216ce59cad5fa6c9703c1438` | Selects the test-design direction for a Parent-owned opt-in bounded native soak (`make soak-nginx`) and opt-in H1 Memcheck diagnostic (`make memcheck-nginx`) through the existing harness. Both remain outside default smoke/test/CI and write bounded payload-free summaries. The source-controlled soak selector permits from one to eight unique IDs from its explicit canonical catalog and rejects empty, duplicate, or noncatalog selections before case discovery. Upstream Dockerfiles, workflows, Valgrind/Helgrind configuration, and soak tooling are not imported. The retained direct H1 artifact below is pre-hardening and noncanonical, not final proof; no canonical Memcheck, Helgrind, or soak success is asserted. |

### Parent Phase-4 content-type ingestion restoration

This task restores a pre-task Parent regression in the body filter: bounded
response bytes reach ModSecurity irrespective of configured connector
Content-Type scope. Scope is applied when mapping a detected intervention; an
out-of-scope intervention becomes `log_only` with
`content_type_not_in_scope`. The repair does not weaken the selected #384
final-processing boundary: a final `msc_process_response_body()` result other
than `1` remains fail-closed, while `ProcessPartial` append/from-file behavior
remains intentionally nonfatal. The connector-owned Phase-4 body limit is a
separate Common reject boundary: an over-limit current buffer fails before the
original NGINX chain can forward an uninspected tail.

### Parent Phase-3 response-replacement hardening

This Parent-only follow-up is not an upstream-attribution claim. A Phase-3
response is replaced only when the connector redirect helper has installed its
own `Location` and set `intervention_redirect_location_installed`; a retained
upstream `Location` accompanying a status-only intervention instead follows
NGINX finalization. A redirect URL containing CR or LF fails closed with
`NGX_HTTP_BAD_REQUEST` before a response buffer is allocated or `Location` is
installed.

### Parent direct-harness and Memcheck-evidence hardening

This Parent-only harness work is likewise not an upstream import. The direct
harness requires root execution and fails closed unless root resolves and
verifies `NGINX_WORKER_USER` as a distinct local account, resolves its group,
and renders `user <resolved-user> <resolved-group>;` in the generated NGINX
configuration. Root-owned private runtime/harness output,
`NGINX_PHASE4_LOG_FILE`, and `NGINX_MEMCHECK_EVIDENCE_DIR` remain separate from
the worker-owned `NGINX_WORKER_STATE_ROOT` and
`NGINX_SERVER_LOG_ROOT` access/error/audit leaves.
`NGINX_MEMCHECK_EVIDENCE_DIR` is private below
`LOG_DIR/memcheck-evidence/<case>`; only the distinct `worker-state` and
`server-logs` trees are below the worker-traversable harness root.
The opt-in docroot projection described below is a separate root-owned static
boundary, not another worker-owned harness output.

The Parent Memcheck summarizer accepts clean evidence only from effective-UID-
owned, group/other-nonwritable real root and parent directories. Metadata,
logs, and outputs must be direct children; inputs must be private single-link
regular files opened with no-follow protection and checked for replacement
while read. Unsafe evidence is rejected or incomplete, not clean.

The retained receipt
`$RUN/evidence/direct-nginx-h1-memcheck-evidence-remediation-20260801.md`
(SHA-256
`37f01fe3d1851d43ae21d2b705b02bf01f204ff5cb19b41354e5b801a4b158a8`)
records `passed_noncanonical_diagnostic` for one bounded three-second
`allow_without_marker` no-CRS H1 case under deliberate `umask 022`. The root
run used the distinct verified `nobody` worker, private mode-`0700` output,
and mode-`0700` `nobody:nogroup` worker state/server-log leaves. The summarizer
accepted two private Valgrind inputs, wrote role/lifecycle/JSON/text outputs
mode `0600`, and recorded 28 requests with no request or worker-summary
failures plus a complete clean summary with zero errors and zero
definitely/indirectly lost bytes.

This is direct runtime evidence for the remediated harness/evidence boundary,
not current C redirect behavior: it uses the retained SHA-verified NGINX
`1.31.2` pre-current-C diagnostic artifact. A separate fresh C-source build
validated the prior C code, but this receipt does not execute that code. The
exact final security scan and final PR-head CI/Sonar evidence remain pending.

### Parent NGINX harness output-path authority

This Parent-only remediation records `FND-PARENT-0084` as `validated`, with
the task remediation `in_progress`; it is not an upstream import. Before any
root-harness `mkdir`, install, `chown`, `chmod`, `rm`, or output redirection,
every generic/private bootstrap, parent multi-case, and per-case work/output
root must validate as a strict descendant of `VERIFIED_RUN_ROOT`. Configurable
diagnostic, worker-preflight, protocol-artifact, lifecycle-evidence, and curl
response/error outputs pass through the same authority gate. `/dev/null` is
the only explicit internal bounded-soak sink.

The sole deliberate exception is opt-in `NGINX_DOCROOT_PROJECTION=1`.
`NGINX_DOCROOT_PROJECTION_PARENT` is an explicit external parent supplied by a
trusted lifecycle/operator caller, outside the private runtime roots. It must
already exist, be root-owned and symlink-free, disallow group/other read or
write, and be worker-traversable in a `0711`-safe form with traversable
ancestors. The harness validates those structural properties; it does not look
up or enforce lifecycle-manifest registration for either projection value.
`NGINX_DOCROOT_PROJECTION_ROOT` must be its exact fresh direct static child.
The projection helper validates the parent and creates only that child, copies
the allowlisted static files, and makes the child worker-traversable. Generic
harness ownership/mode setup never `chown`s or `chmod`s the external parent;
no generic output is authorized there.

The retained Parent receipt
`$RUN/evidence/nginx-harness-path-authority-remediation-20260801.md`
(SHA-256
`e1b09454d3dc823b78d83bdae960d431951b432cad57aa05df4434a8bd905c7b`)
records a real parent multi-case (`RUN_ONE_CASE=0`) `LOG_DIR=/etc` negative
control. It exited `77` before normal runtime assertion; `/etc` was mode
`0755`, owner/group `0:0`, both immediately before and after, and no system
output, NGINX process, or listener was created. The focused authority suite
passed 5/5 for out-of-root, sibling/symlink escape, and in-root controls.

This receipt validates only the output-path boundary. `PYTHON`/`PATH` launch
resolution remains a trusted operator/CI assumption outside this finding.
Canonical runtime remains blocked, and the fresh C build validates prior C
code rather than this shell-harness hardening. The retained generic-path
receipt does not promote the new projection exception to canonical runtime
evidence; final security-scan and PR-head evidence remain pending.

Focused task evidence is deliberately narrower than promotion evidence. The
strict isolated rebuild and C17, C23, and c2y passed; the newly materialized
build-source SHA matched the task filter; and the selected native
no-CRS/no-MRTS H1 out-of-scope case passed. The task-worktree correction is
not canonical finding closure: FND-PARENT-0080 remains recorded as
`validated` because current `master` retains the earlier behavior. This origin
map neither closes it nor asserts a final integrated task head.

The selected Parent Safe/Strict outcomes were also observed: Safe retained
`log_only` with the already-visible status unchanged, and Strict used
`abort_connection` after commitment. The full selected runner still exits
nonzero because read-only Framework fixture assertions expect the Safe mode as
the reason and jointly expect a stable `403`/obsolete action despite the
Strict connection abort. FND-FRAMEWORK-0058 is therefore `blocked` and
`out_of_scope` here; no Framework change is asserted.

The Phase-4 modes remain unchanged by this intake: Safe late handling records
`log_only` with the already-visible status unchanged, while Strict late
handling uses `abort_connection` rather than fabricating a second response.
The focused H1 observations above do not establish canonical lifecycle,
transport, or broad promotion evidence.

### Retained pre-hardening H1 Memcheck evidence and local suppression

The initial direct H1 Valgrind Memcheck diagnostic observed one 8-byte
`definitely lost` NGINX-core worker-exit allocation. It is not a connector or
ModSecurity security finding. The exact generated stack was verified against
an independently SHA-verified official `nginx-1.31.2` archive (observed
SHA-256 prefix/suffix `af2a957...473c`).

The retained pre-hardening direct H1 O7 artifact
`direct-nginx-h1-memcheck-suppressed-20260801T234500Z-c8d9e0f1` recorded a
clean result only within its then-current direct diagnostic boundary:
`status=clean`, `complete=1`, `errors_detected=0`, `error_count=0`,
`definitely_lost_bytes=0`, `indirectly_lost_bytes=0`,
`possibly_lost_bytes=28160`, and `still_reachable_bytes=329918`. Its selected
connector-loaded benign case recorded `48` completed requests with
`request_failures=0`, `worker_summary_failures=0`, and `server_alive=1`. The
isolated lifecycle recorded `shutdown=graceful`, `wait=exited`,
`wrapper_exit_code=0`, and `containment=isolated`; no residual NGINX or
Valgrind process, `nginx.pid`, or test-port binding remained. These historical
values are retained for provenance only, not final proof after the current
root/worker and evidence-trust hardening.

`connectors/nginx/harness/valgrind-nginx-core-1.31.2.supp` is a local,
source-controlled task file; it is not copied from upstream. It matches only
`Memcheck:Leak` with `match-leak-kinds: definite` and this exact NGINX-core
stack:

```text
malloc -> ngx_alloc -> ngx_set_environment -> ngx_worker_process_init
-> ngx_worker_process_cycle -> ngx_spawn_process
-> ngx_start_worker_processes -> ngx_master_process_cycle -> main
```

The artifact records `suppressed: 1 from 1`. Possible losses remain visible in
the payload-free summary, rather than being suppressed. A changed stack, a
connector/libmodsecurity diagnostic, or an invalid-access diagnostic cannot
match this local suppression and remains a failing Memcheck result.

This source-controlled suppression is used only in opt-in `NGINX_MEMCHECK=1`
mode after root verifies the distinct worker identity and all three
binary/archive identity gates pass: the selected `NGINX_BINARY` equals
`$NGINX_PREFIX/sbin/nginx`; its `nginx -v` output is exactly
`nginx version: nginx/1.31.2`; and
`$NGINX_BUILD_DIR/verified-archives/nginx-1.31.2.tar.gz` has the
source-controlled SHA-256
`af2a957c41da636ddc4f883e4523c6d140b4784dbce42000c364ae5092aa473c`.
Outside Memcheck mode, normal harness calls retain the existing
caller-selected `NGINX_BINARY` override behavior.

This retained direct H1 diagnostic remains pre-hardening and noncanonical.
Canonical provisioning and lifecycle containment, including the worker-visible
docroot projection, remain in progress; therefore it does not establish
`runtime-smoke-nginx`, H2/H3, remote-rule, remote-CI, SonarQube, pull-request,
or delivery success. The separate retained remediation receipt above covers
only the harness/evidence boundary with a pre-current-C artifact; it does not
replace the exact final security scan or final PR-head CI/Sonar evidence. A
separate fresh C build validated prior C code, not this noncanonical historical
diagnostic or canonical lifecycle.

## Upstream sync 2026-11-28: PRs #410, #411, #421 and #423

The base stays `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`. Upstream master
was observed at `8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`, 33 commits ahead.
The following material is selectively adapted into the adapter-owned source.
PRs #421 and #423 were open, not merged, when they were taken over.

| Upstream input | Observed commit | Parent selection |
| --- | --- | --- |
| [PR #410](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/410) | merge `8de0e0ec5b786d9a6f2d23133f63eced730b2f7d` | Under `satisfy any`, NGINX's access phase checker takes a 401, 403 or (since 1.31.0) 407 from a handler as one vote and serves the request when `allow`, `auth_basic` or `auth_request` admits the client. The connector now finalizes such a request itself and returns `NGX_DONE`; under `satisfy all` it still returns the status so that `auth_delay` applies. The Parent applies this once at the exit of `ngx_http_modsecurity_access_handler()`, which also covers the re-entry, header and body paths, and reports `NGX_OK` as `NGX_DECLINED` so that the connector can never grant access. |
| [PR #411](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/411) | merge `69ebc9d0b5b0928b3abc23fe230858e620cea93d` | Only the defensive context check in `ngx_http_modsecurity_request_read()` with an alert log is adopted. The `create_ctx()` error returns and ordering and the `Server` length fix were already present in Parent source. |
| [PR #421](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/421) | open head `34e21211287b00e885b73c3fcb70ddbba91079cc` | `ngx_http_modsecurity_chunked_outcome()` mirrors NGINX's chunked header filter, which runs after the connector. On HTTP/1.x the rules now see `Transfer-Encoding: chunked` when NGINX chunks, `Connection: close` when it cannot chunk a body of unknown length or the worker is shutting down, and no `Content-Length` with trailers. The existing Parent HTTP/2 and HTTP/3 hop-by-hop suppression is unchanged. |
| [PR #423](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/423) | open head `44522ef29ac7489f8074f9c46f01e70cbc5376ef` | `ngx_http_modsecurity_location()` builds the absolute `Location` that NGINX's terminal HTTP/1, HTTP/2 and HTTP/3 header filters send when `absolute_redirect` is on (`server_name_in_redirect`, `Host` or local address; `port_in_redirect`; `https` over TLS or HTTP/3). The rules receive it as `Location`; NGINX's own header is unchanged. Behavior change: `RESPONSE_HEADERS:Location` now holds the absolute URL that clients receive. |

Upstream #366, #379 and the remaining #411 changes were already covered by
Parent source. Upstream documentation, CI workflows, `.oss-scanner` files and
Test::Nginx files are not imported. The cross-connector review, the commands
and the before/after runtime results are recorded in
[CR-20261128-nginx-upstream-access-and-response-headers](../../reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.md).

## Upstream sync on 2026-12-11

The review used upstream master at `e661e1231f110450a1df45e6fa258f2d2114b397`.

| Upstream change | Parent adaptation |
| --- | --- |
| [#442](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/442) | Run request inspection in precontent for main requests when `satisfy any` has completed and the normal access handler did not start a transaction. Resume the same transaction after an asynchronous request-body read. |
| [#414](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/414) and [#417](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/417) | Mirror the terminal NGINX filters for entity headers on HTTP 204 and synthetic connection headers on HTTP/0.9. |
| [#416](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/416) | Report the configured NGINX build string for `server_tokens build`. Header deduplication remains a separate change because it must match the Parent response-header accounting. |
| [#428](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/428) | Initialize the link in a newly installed `Location` field on NGINX versions with linked headers. |

The Parent already checks native request results and owns the once-only logging
attempt. The precontent fallback uses the existing Parent request and cleanup
paths.

## Scope Separation

- [#388](https://github.com/owasp-modsecurity/ModSecurity-nginx/issues/388) is
  `not_applicable` to this Parent adapter-source intake.
- [PR #389](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/389)
  is `out_of_scope` for this Parent-only NGINX connector task.

## Durable Attribution Files

| Attribution path | Original path | Repo | Commit | License | Import reason |
| --- | --- | --- | --- | --- | --- |
| `licenses/nginx/LICENSE` | `LICENSE` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | Apache-2.0 | License text for NGINX-derived adapter source |
| `licenses/nginx/AUTHORS` | `AUTHORS` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | Apache-2.0 | Upstream attribution |
| `licenses/nginx/CHANGES` | `CHANGES` | ModSecurity-nginx | `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` | Apache-2.0 | Upstream change context |

## Excluded Upstream Files

The NGINX test harness, `.git`, `.github`, CI files, release scripts, Windows
build files, raw upstream tests, and build/runtime artifacts are not imported.
In particular, the upstream PR #387 Dockerfiles, workflow, Valgrind/Helgrind
configuration, and soak script remain upstream-only.
The previous upstream `config` and `src/*` files were migrated to
`connectors/nginx/src/`; the former `connectors/nginx/upstream/` directory was
removed after passing materialized-source NGINX smokes.

## Central Attribution Copies

The NGINX upstream `LICENSE`, `AUTHORS`, and `CHANGES` files are mirrored under
`licenses/nginx/` for repository-level license review. The central license
directory is the durable attribution source; this origin map records how those
files relate to the adapter-owned source tree.

## Pruning Review

The Framework's current [connector integration guide](../../modules/ModSecurity-test-Framework/docs/connector-integration.md)
records the applicable source/catalog boundary.

`connectors/nginx/upstream/` was removed in phase 10. Future NGINX source
reductions should update `connectors/nginx/SOURCE_MAP.json`,
`licenses/nginx/`, and this origin map, then prove `smoke-nginx` and
`smoke-all` still pass.

## v1.0.5 advisory intake (2026-12-15)

Source: [PR #452](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/452),
merged at `8fc992d721b82261831f986d76187aa57d84ec95`. The original import
base remains unchanged. See `SOURCE_MAP.json` and the Change Record for
the exact changed files and limitations.

| Advisory | Parent disposition (source review, not runtime verification) |
| --- | --- |
| GHSA-7748-q8qp-wp28 | Release body-read reference at initiation. |
| GHSA-h468-rphv-32xj | Resolve stale read wait; finish observed prefix and fail closed on incomplete allow. |
| GHSA-x7j5-xv47-cxxw | Already reads validated host descriptor; no name re-open. |
| GHSA-r356-2ww2-r69w | Existing null-safe retained body path; reject refused framing and incomplete retained reads. |
| GHSA-278m-3w2f-cc2q | Existing error-page disposition does not suppress rules; prevent technical-error backend fallthrough and retain original method. |
| GHSA-3456-jqw9-4gr4 | Existing policy identity and independent cleanup/audit for changed locations. |
| GHSA-7hhv-x783-78j8 | Guard unflushed replacement page and unsafe content handlers. |
| GHSA-jqxg-36p5-9cm3 | Inspect incomplete response at audit only, without host EOS claim or late host action. |
| GHSA-4p43-6vgc-x9j9 | Materialize subrequest output and preserve main-response terminal boundary. |
| GHSA-qhmw-95pf-vvf2 | Reject incomplete request metadata before native URI; no null method reaches native call. |
| GHSA-92w2-mw7w-rqh4 | Clear local Range/If-Range pointers after P1 and suppress Accept-Ranges. |
| GHSA-mqhv-6cqv-jxp6 | Skip encoded bytes explicitly; do not claim inspected bytes. |

Also selected: [#439](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/439)
Early Hints default drop and [#398](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/398)
configuration error ownership. No upstream Windows CI, full suite, or
release version bump is imported.

## Upstream sync 2026-12-22

The upstream `master` at `a09a58221eff802d6afd61665fa248cc20a74152`
includes PR #460, merged as `ffd7b66cad586e8eb54e8cd010f8c2a0b4a6aa21`.
The Parent port preserves numbered NGINX regex captures when a configured
`modsecurity_transaction_id` evaluates a regex-backed variable. The import
base and Parent transaction ID validation remain in effect. The source map
records this individual port. [Upstream PR #460](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/460)
