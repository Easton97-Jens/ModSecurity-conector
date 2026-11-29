# Change Record: CR-20261128-nginx-upstream-access-and-response-headers

**Language:** English | [Deutsch](CR-20261128-nginx-upstream-access-and-response-headers.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261128-nginx-upstream-access-and-response-headers |
| Date (UTC) | 2026-11-28 |
| Base revision | `48c4672dc07458411288570515bb8357f1e9e581` |

## Motivation and problem statement

Upstream ModSecurity-nginx master moved 33 commits beyond the imported base
`9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846`, to
`8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`. A review against the
adapter-owned source found one security defect and two rule-visibility
defects that also affect the Parent NGINX connector:

1. Upstream #410: the connector runs in `NGX_HTTP_ACCESS_PHASE` and returned a
   rule's 401/403/407 status to `ngx_http_core_access_phase()`. Under
   `satisfy any` that checker treats the status as one vote and serves the
   request when `allow`, `auth_basic` or `auth_request` admits the client.
   A request that a rule denied was then served (WAF bypass), while the
   error and audit logs recorded a denial.
2. Open upstream PR #421: NGINX's chunked filter runs after the connector, so
   rules saw `Transfer-Encoding`/`Connection`/`Content-Length` values that
   differ from what NGINX sends.
3. Open upstream PR #423: NGINX's terminal header filters turn a relative
   `Location` into an absolute URL after the connector, so rules saw the
   relative value.

In addition, the defensive request-body post-handler context check of
upstream #411 was missing. The user asked to take over #410, the context
check, #421 and #423, and to apply them to every connector where the same
defect exists.

## Acceptance criteria

- Under `satisfy any`, a request-phase intervention is enforced, including
  request-body and body-limit cases; under `satisfy all` the status is still
  returned to the checker, so `auth_delay` applies.
- The connector never reports `NGX_OK` to the access phase checker.
- On HTTP/1.x the rules see the `Transfer-Encoding`, `Connection` and, with
  trailers, absent `Content-Length` that NGINX sends; HTTP/2 and HTTP/3 keep
  the existing hop-by-hop suppression.
- With `absolute_redirect on`, `RESPONSE_HEADERS:Location` holds the absolute
  URL that NGINX sends over HTTP/1.1, HTTP/2 and TLS; with
  `absolute_redirect off` the relative value is kept.
- `ngx_http_modsecurity_request_read()` handles a missing context with an
  alert log and a 500 instead of a NULL dereference.
- The other five host families are reviewed for the same defect classes.
- The native NGINX C17, C23 and c2y compile check passes with
  `-Wall -Wextra -Werror`.

## Implementation decision and rationale

- `ngx_http_modsecurity_access_result()` is applied once at every exit of
  `ngx_http_modsecurity_access_handler()` instead of at the five upstream
  call sites, because the Parent access handler funnels header, body and
  re-entry results through `ngx_http_modsecurity_request_result()` and
  `ngx_http_modsecurity_request_terminal_status()`. A status of at least 300
  is finalized with `ngx_http_finalize_request()` and reported as `NGX_DONE`
  under `satisfy any`, and returned unchanged under `satisfy all`.
  `NGX_OK` is reported as `NGX_DECLINED`: under `satisfy any`, `NGX_OK` would
  grant access and skip `deny`/`auth_basic`. The current handler does not
  return `NGX_OK`; the mapping prevents a future regression.
- The context check runs after `r->main->count--`, as upstream does, so that
  the following `ngx_http_finalize_request()` releases the reference that
  `ngx_http_read_client_request_body()` took.
- `ngx_http_modsecurity_chunked_outcome()` and `ngx_http_modsecurity_location()`
  follow upstream #421/#423 with `const` adjustments. They are used by the
  existing Parent resolvers and by the response-header loop built on
  `ngx_http_modsecurity_next_header()`. The Parent HTTP/2 and HTTP/3 guards in
  the `Connection` and `Transfer-Encoding` resolvers remain in front.
- Upstream #366, #379 and the `create_ctx()`/`Server` parts of #411 were
  already covered by Parent source and are not reapplied. Upstream
  documentation, CI, `.oss-scanner` and Test::Nginx files are not imported.
- Cross-connector review, with the result that no other connector needs a
  change:
  - Apache runs phase 1 in `post_read_request` and phase 2 in `fixups`
    (`connectors/apache/src/mod_security3.c`). Both are outside the
    `Satisfy Any` access/authentication combination, and an error status
    from them is final. Its body filters already check the context. Apache
    does not synthesize hop-by-hop response headers for the rules and does
    not rewrite `Location` after inspection.
  - The HAProxy native HTX filter enforces with `http_reply_and_close()`.
    For the SPOE profile the operator's `http-request` rule order decides;
    that is configuration, not connector code. No synthetic hop-by-hop
    headers.
  - The Envoy ext_proc/ext_authz and Traefik native/forwardAuth paths enforce
    through an immediate or local response; no later access module can admit
    the request. Envoy filters hop-by-hop headers out, and Traefik sets
    `Location` only for its own redirect.
  - lighttpd has no OR combination of access modules. Its request-body hook
    already checks the context, and the Stock sidecar strips
    `Connection`/`Keep-Alive`.

## Changed files

- `connectors/nginx/src/ngx_http_modsecurity_access.c`
- `connectors/nginx/src/ngx_http_modsecurity_header_filter.c`
- `connectors/nginx/SOURCE_MAP.json`
- `connectors/nginx/ORIGIN.md`, `connectors/nginx/ORIGIN.de.md`
- `connectors/nginx/README.md`, `connectors/nginx/README.de.md`
- `reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.md`,
  `reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.de.md`
- `docs/AI-HANDOFF.md`, `docs/AI-HANDOFF.de.md`

## Commands executed

All commands ran from the task worktree on branch
`claude/nginx-upstream-sync-20261128` with the run-private environment from
`.codex/bin/msc-test-env.sh` (`MSC_RUN_ID=nginx-upstream-sync-20261128`).

| Command | Result |
| --- | --- |
| `SECURITY_TOOLS_AUTO=0 rtk make check-nginx-c-standards` | passed: C17, C23 and c2y compile with `-Wall -Wextra -Werror` |
| `rtk bypass sh modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh` (`NGINX_PROTOCOL_PROFILE=h1` and `h1-h2`, fix and `origin/master` baseline) | passed: four NGINX 1.31.8 builds with the pinned libModSecurity v3.0.17 prefix; `ldd` resolves `libmodsecurity.so.3` and `libpcre2-8.so.0` from the Codex component cache, not `/usr/lib` |
| run-private H1 regression client (39 checks), fix and baseline | fix 35/39, baseline 20/39; the four remaining deviations are local Common policy (see below) |
| run-private H2/TLS checks with `curl` (8 checks), fix and baseline | fix 8/8, baseline 4/8 |
| `rtk make check-bilingual-docs` | passed |
| `rtk make check-doc-links` | passed |
| `rtk make check-variable-documentation` | passed |
| `rtk make check-nginx-c-standard-wiring` | passed |
| `ci/tools/new-change-record.py check` | passed (structure only) |
| `rtk bypass git diff --check` | passed |
| `rtk make check-nginx-common-adoption` with the pinned Framework `b4d619127a3fbd2a4074998e874c592d693413b9` | failed: "reviewed validated wrapper surface" and "reviewed synthetic and chained traversal"; the pinned contract requires chained headers to be submitted unchanged, which #423 deliberately changes for `Location` |
| the same checker from Framework branch `claude/nginx-location-contract-20261128` | passed (77/77) for this branch and for `origin/master` |
| local pin preparation: `ci/tools/sync-framework-component-versions.py --validate`/`--sync`/`--check` and `--verify-primary --staged` for Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`; `.codex/bin/validate-codex-inheritance.py --check`; `rtk make check-nginx-common-adoption` with that pin | all passed; the commit was refused by the Sonar pre-commit hook, which admits a staged gitlink only with an operator-owned admission, so the local preparation was discarded |
| `update-submodules.yml` workflow dispatch (run `46236663674`) | success; Parent PR #465 with the identical pin diff, merged as `master` `0c2698a2f75993510be85403827524f3d1958b77` |
| SonarCloud on this PR at `f8f4bfa0234511794a79774807ff0a522f33b986` | Quality Gate passed with two new MINOR `c:S1659` code smells in `ngx_http_modsecurity_header_filter.c` (`ngx_uint_t port, https;`, `ngx_str_t key, value;`) |
| Framework PR #195 (contract accepts one declaration per inspected copy), Parent pin PR #466 from `update-submodules.yml`, server-side branch update of this PR | merged as Framework `master` `987cd75434a7fd46d18b5140cc35e45ec36a57c7` and Parent `master` `252991a5aeb045683d0b0bc14ce44894658a9005`; this branch at `51fbad1860b9fe601ccd9e1499cf920674a7953c` |
| `rtk make check-nginx-c-standards`, `check-nginx-common-adoption`, `check-nginx-c-standard-wiring` with Framework `987cd75434a7fd46d18b5140cc35e45ec36a57c7` after splitting both declarations | passed (compile-level; the change is declaration-only, so no new runtime run) |

## Security impact

Boundary: the NGINX access phase. Precondition for the bypass: a location
with `satisfy any` and an access module that admits the client (trusted
address, Basic-Auth user, successful `auth_request`). Impact before the fix:
such a client was served despite a ModSecurity 401/403/407 decision in phase
1 or 2, including request-body rules and `SecRequestBodyLimitAction Reject`,
and the response was not inspected. Unauthenticated clients that no access
module admits were rejected anyway. After the fix such interventions are
final in both modes. The connector can no longer grant access through
`NGX_OK`.

The #421/#423 changes improve rule fidelity. Behavior change:
`RESPONSE_HEADERS:Location` now holds the absolute URL when
`absolute_redirect` is on. Rules written against a relative path (for
example `@beginsWith /admin`) must be adjusted. NGINX's own response headers
are not modified. No credentials, request bodies or payloads are recorded.

## Runtime evidence

Run ID `nginx-upstream-sync-20261128`, NGINX 1.31.8 built from the pinned
archive (SHA-256 `0652b760b3b772d2ec17b47c2fc15d9a95e6fe35cd5b877eadc1a62d9bc75af1`),
libModSecurity `1925753989ccce977cdaae417b55c9726c7cf02c` (v3.0.17), no CRS
or MRTS rules. The scenarios mirror upstream `tests/modsecurity-satisfy.t`
and the test files of PRs #421/#423. Baseline is the unchanged
`origin/master` connector source.

| Scenario | Baseline | Fix |
| --- | --- | --- |
| `satisfy any`, rule 401/403 in phase 1 and 2 | 200 (served) | 401/403 |
| `satisfy any`, rule 407 in phase 1 and 2 | 200 (served) | 403 (Common normalization) |
| `satisfy any`, request-body rule 403 | 405 (reached the static handler) | 403 |
| `satisfy any`, body-limit reject in one and two buffers | 405 | 403 |
| `satisfy any`, redirect 302 and clean requests | 302/200/405 | unchanged |
| `satisfy all`, rule 401 with `auth_delay 1s` | 401 after 1.003 s | 401 after 1.001 s |
| HTTP/1.1 chunked response, rule on `Transfer-Encoding: chunked` | 200 (not seen) | 403 (seen) |
| `chunked_transfer_encoding off` / HTTP/1.0 keep-alive, rule on `Connection != close` | 403 | 200 |
| trailers: `Transfer-Encoding` seen / `Content-Length` absent | 200 / 403 | 403 / 200 |
| HTTP/1.0, HEAD, known length, HTTP/1.1 keep-alive guards | unchanged | unchanged |
| absolute `Location` (Host, `server_name_in_redirect`, `port_in_redirect off`) | 301 (relative seen) | 403 (absolute seen) |
| `absolute_redirect off`, different Host | unchanged | unchanged |
| HTTP/2: `satisfy any` block 403 | 200 | 403 |
| HTTP/2: no `Transfer-Encoding`/`Connection` seen | 200 | 200 |
| HTTP/2 and HTTP/1.1 over TLS: `https://` absolute `Location` | 301 | 403 |
| HTTP/1.1 over TLS: chunked seen | 200 | 403 |

Four upstream expectations do not apply to this connector: the Common
block-status table does not allow 407 and substitutes the default 403, which
is still enforced; and the Common request mapper rejects an HTTP/1.0 request
without `Host` with 400 (`missing hostname`), so the "local address"
`Location` branch is unreachable while ModSecurity is on. Raw results:
`/var/tmp/codex/ModSecurity-conector/runs/nginx-upstream-sync-20261128/rt-{fix,base}/results.json`
and `rt-h2-{fix,base}/results.txt`.

## Known limitations

- HTTP/3 was not built or exercised. The HTTP/3 branch of
  `ngx_http_modsecurity_location()` (`https` scheme) and the unchanged H3
  hop-by-hop guard are source-level only.
- The request-body post-handler context check is defensive; no test reaches
  a missing context.
- The graceful-shutdown branch of the `Connection` resolver
  (`ngx_terminate`/`ngx_exiting`) was not exercised.
- Filters that run after the connector and change the length (gzip, range)
  are still not mirrored, as upstream #421 documents.
- The runtime checks ran with `master_process off` and no CRS/MRTS rules.
  They are focused run-private evidence, not a canonical lifecycle,
  Framework case or matrix result.

## Remaining risks

- PRs #421 and #423 were still open upstream. Their final upstream form may
  differ and need a follow-up sync.
- Deployments with rules on relative `Location` values change behavior.
- Upstream PRs #414, #416 and #417 touch the same resolvers; a later intake
  needs a careful merge.

## Checks not run and rationale

- `make smoke-nginx` and other specialist smokes: archived catalog that
  needs explicit `ON_DEMAND_TESTS=1` authorization; the focused before/after
  checks cover the changed behavior.
- No new Framework case: the NGINX `satisfy any`, chunked and `Location`
  scenarios need host-specific directives, the I12 path is frozen, and the
  compact default suite was not expanded.
- HTTP/3 runtime: requires the QUIC build with the pinned OpenSSL source
  download, outside this scope.
- Sanitizer, Valgrind and static-analysis runs: not requested for this
  intake.
- Other connectors: no source change was necessary, so no build or runtime
  run was performed for them.

## Final diff and review status

The diff covers the eleven files listed above and was reviewed before each
commit. With the Framework pinned at `b4d619127a3fbd2a4074998e874c592d693413b9`,
`check-nginx-common-adoption` failed by design of its pre-#423 contract. The
companion Framework change (paired Framework Change Record
`CR-20261128-nginx-location-collection-contract`, PR #189) was merged as
Framework `master` `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`. The gitlink
was then updated on Parent `master` by Parent PR #465 from the protected
`update-submodules.yml` workflow, merged as `0c2698a2f75993510be85403827524f3d1958b77`;
this branch takes `master` in through server-side branch updates
(`f8f4bfa0`, `51fbad18`), and its diff against `master` contains no gitlink
change. The two `c:S1659` code smells are fixed by splitting both
declarations after Framework PR #195 and Parent pin PR #466. At the user's
direction the local Sonar integration is suspended for the follow-up commit
and push; the pull-request CI secret scanning and SonarCloud remain in force. No merge of this PR is authorized; CI, review and
Sonar results are read back on the pull request.
