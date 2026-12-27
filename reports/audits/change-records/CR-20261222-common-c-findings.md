# Change Record: CR-20261222-common-c-findings

**Language:** English | [Deutsch](CR-20261222-common-c-findings.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-common-c-findings |
| Date (UTC) | 2026-12-22 |
| Base revision | `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef` |

## Motivation and problem statement

A comparison of the Common C code with its Rust port produced a list of security, correctness and maintenance findings (S1–S7, K1–K31, W1–W20). Most of them affect Common contracts that every native connector uses. This change corrects them in the C code. It also works through those items of the connector TODO lists that need no host run.

The Common part was developed on `8a42a3b54c38c73fb5b95d16039f5d1cb74de020` and merged on 2026-12-23. A review of the four native connectors on `master` then added host findings (H3–H10 and H14–H16 below). They were reproduced with real Apache, NGINX, HAProxy and lighttpd processes. The matching test repairs are a separate Framework pull request.

## Acceptance criteria

- Each finding is corrected, was already corrected on `master`, or is listed under known limitations with the reason.
- An event with a long URI is written with a shortened, marked URI instead of being dropped, and the integrity chain hashes the same text.
- Rules set and native engine outlive every transaction that uses them, also when threads end transactions during shutdown.
- Contradictory decisions, headers with an embedded NUL byte and more than 256 headers fail closed.
- The Common unit tests pass as an optimized build and with ASan/UBSan. The NGINX and Apache modules build without project warnings.
- No active test case loses its result compared with the base revision.
- Apache answers a static-file request with an unread body normally, and reports a malformed or oversized body with 400 or 413 instead of 500.
- All four connectors build without warnings in project code against libModSecurity 3.0.18 and the pinned hosts.
- Each connector README states the visible result of a Phase 4 match.

## Implementation decision and rationale

**Events and log text (S1, S3, S5, K16, K17, K19, W3, W9, W11).** Common now owns the bounded URI representation that only NGINX had. JSONL, the integrity chain and all connectors shorten a URI in the same way and keep the redaction marker. The size limit applies to the line that is written. JSON escapes DEL, U+2028 and U+2029. Log text replaces C1 and bidirectional control characters. The Common runtime and Apache ask libModSecurity 3.0.18 or newer for the rule ID when its message text is ambiguous. The integrity chain hashes flags as 0 or 1, as JSONL publishes them.

**Input boundaries (S2, K5, K10, K11, K30, K31).** Mappers and the Common runtime reject headers with an embedded NUL byte, and the runtime rejects configuration lines with one. The default header limit is the Common maximum of 256, and a limit of 0 accepts no headers. Content types accept only HTTP token characters. The hostname has its own limit of 1024 bytes. The response companion client accepts only valid commit flags and rejects a success status for a denied or failed response.

**Lifetime (S6, K28, W15).** The engine counts its live transactions together with its closing state in one atomic word. Closing admits no further transaction, and the last transaction releases rules set and native engine. The rules set cannot be replaced while transactions use it. If a host destroys the runtime with live transactions, the runtime keeps its memory and writes a warning.

**Decisions (K1, K2, K12–K15, K20).** Kind, status and HTTP status of one decision no longer contradict each other. A redirect needs a target and a status that follows `Location`. An error always blocks. A blocked status combined with an allowing kind is an invalid engine response.

**Contracts and helpers (K3, K4, K6–K9, K18, K21–K27, K29, W2, W4–W6, W8, W12, W14, W16).** Mappers and metadata calls write everything or nothing. Logging before completion fails without ending the transaction. Companion phases need a bound contract. The correlation registry separates connector and host and never releases the entry of a newer transaction. Allocator accounting and the event sequence stop at an error instead of wrapping. Directive entries are immutable. Comments now state unused fields, borrowed pointers and callback rules.

**Already corrected on `master` by #578:** S4, S7 and W20.

**Apache request bodies (H3).** httpd skips `ap_discard_request_body()` when the connection is about to close, for example after `Transfer-Encoding` and `Content-Length` arrived together. Phase 2 had then not run when the response started, and the output filter failed closed with 500. The output filter now reads the remaining body itself, so Phase 2 decides before the response. Errors of the HTTP input filter return to the reader instead of starting Phase 2 and Phase 3 inside the read.

**Apache build (H5).** `apxs-wrapper` uses `-O2` instead of `-O0`. `-O0` disabled `_FORTIFY_SOURCE` and overrode the level of the installed httpd.

**NGINX transaction ID (H8).** The fallback ID now also contains the request start time and the worker PID, because the connection counter restarts with the master process.

**lighttpd body files (H7).** The mapper opens them with `O_CLOEXEC`.

**HAProxy build (H9, H10, H15, H16).** Declarations are at the start of their block, `_GNU_SOURCE` is defined once, `TEST_ROOT` defaults to the pinned Framework checkout, and the patch check names the release from the version contract.

**HAProxy examples.** Three example configurations had `request-body-mode buffered` between `rules-file` and its path. HAProxy rejected them; the arguments are now in the right order.

**Documented instead of changed (H4, H6, H14).** The Apache filter stays before `mod_headers`, because behind `mod_deflate` Phase 4 would inspect compressed bodies. The visible Phase 4 result depends on how long each host can hold a response, so each README has a table for it. The lighttpd README states that a redirect rule blocks with 403 and sends no `Location`.

**TODO lists.** Apache and NGINX entries for licence, build strategy, capability flags and filter order are complete. The Apache compiler guide now exports `CONNECTOR_REVISION` and `TEST_ROOT`; its materialization step fails without them. Two status notes on phase 4 denial matched an older revision and are corrected. The HAProxy, lighttpd and template lists contain only items that need a host run, so they are unchanged.

## Changed files

- Common sources and headers in `common/src/`, `common/include/msconnector/` and `common/runtime/`.
- `connectors/apache/src/mod_security3.c`, `connectors/nginx/src/ngx_http_modsecurity_event_uri.h`, `connectors/lighttpd/module/mod_msconnector.c`, `connectors/lighttpd/src/lighttpd_modsecurity_mapper.c`.
- New tests `common/tests/common_contract_test.c` and `common/tests/transaction_lifetime_test.c`, registered in `common/tests/run-unit-tests.sh`.
- `connectors/apache/src/msc_filters.c`, `connectors/apache/src/mod_security3.h`, `connectors/apache/build/apxs-wrapper.in`, `connectors/nginx/src/ngx_http_modsecurity_module.c`.
- `connectors/haproxy/Makefile`, `connectors/haproxy/src/haproxy_modsecurity_binding.c`, `connectors/haproxy/htx-overlay/verify-makefile-patch-context.py` and `examples/haproxy/{all,safe,strict}/haproxy-htx.cfg`.
- The README of each connector, `connectors/apache/TODO.md`, `connectors/nginx/TODO.md`, `docs/build/compilers/apache.md` and `docs/AI-HANDOFF.md`, each with its German version.
- This Change Record pair.

## Commands executed

Common part, on its development base:

| Command | Result |
| --- | --- |
| `common/tests/run-unit-tests.sh` with `MODE=plain` and `MODE=asan` against libModSecurity 3.0.18 | exit 0 |
| `transaction_lifetime_test` with ThreadSanitizer | exit 0, no report |
| `check-common-helpers.sh` | exit 0 |
| Repository check scripts for Common, connectors and documentation (44 scripts) | 38 pass; 3 fail in the same way on the base revision (generated report layout, Go version contract, authorization service timeout fixture); 3 are blocked by missing local host headers or downloads |
| Framework test modules that use the Connector checkout (155 modules, 1418 tests) | 279 failing cases, base revision 277; the difference is the two archived cases below |
| NGINX 1.31.8 dynamic module and Apache 2.4.66 module, built against libModSecurity 3.0.18 | exit 0, no project warnings, no undefined Common symbols |

Complete change, on `87d2ba32` with the pinned Framework `c8a56db5`:

| Command | Result |
| --- | --- |
| `make -k quick-check` with Python 3.15.3 | exit 0; the optional NGINX C17 lint is blocked without NGINX sources |
| `common/tests/run-unit-tests.sh` with `MODE=plain` and `MODE=asan` against libModSecurity 3.0.18 | exit 0 |
| Builds of all four connectors for httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.28 with HTX overlay and lighttpd 1.4.85 | exit 0, no warnings in project code; HAProxy had 9 before |
| `haproxy -c` for the three corrected example configurations | valid; rejected before |
| 427 Framework test modules, 4908 tests, on the base revision and on this change | 250 modules pass on both. The change adds one failing module: the two archived Apache cases below. A second difference comes from the virtual environment of the checkout |
| 20 Framework adapter test files, on the base revision and on this change | same result in every file. A pinned Makefile line that this change had altered first is restored |
| Active no-CRS group of Apache with the pinned Framework | exit 0 |
| Active no-CRS groups of NGINX, HAProxy and lighttpd with the pinned Framework | exit 2. The hosts answer 2 of 2, 10 of 10 and 2 of 2 cases as expected; the Framework evidence check rejects the runs, see below |
| `gitleaks` 8.30.1 for the new commits and the tree | no leaks |

## Security impact

The change closes gaps in audit events, input validation and object lifetime. Every new rejection fails closed. No check, limit or redaction becomes weaker, and diagnostics contain no request data.

## Runtime evidence

Run-private scripts sent real requests to local host processes on 2026-12-23. They covered blocking in Phases 1 to 4, redirect, body limit, chunked bodies, `Transfer-Encoding` with `Content-Length`, a NUL byte in a header, a long URI, parallel requests and HTTP/2 where the build supports it.

| Host | Passed checks |
| --- | --- |
| Apache | 83 of 83 |
| NGINX | 71 of 71 |
| HAProxy | 42 of 42 |
| lighttpd, in each of `safe`, `strict` and `off` | 62 of 66; the 4 others are the malformed chunk under known limitations |

On the base revision, Apache answered 12 static-file requests with both length headers with 500, and NGINX repeated fallback IDs after a restart. The lighttpd build has no `mod_h2`, so HTTP/2 was not tested there. These results establish the listed requests only, not a complete host matrix. The raw logs are in the external run root `master-c-findings-20261223`.

## Known limitations

**Changed behaviour**

- NGINX and Apache reject a request or response with more than 256 headers. The previous default was 1024.
- `client_cancel` and `upstream_disconnect` events have the level `error`, which matches their published status.
- Events with a long URI appear with `truncated: true` instead of being absent.

- NGINX fallback transaction IDs are longer.

**Open on the hosts**

- lighttpd answers a malformed later chunk with 500 instead of 400. The request is still rejected; the base revision behaves in the same way.
- The HAProxy fallback ID `haproxy-htx-N` still repeats after a restart, because Framework tests depend on its present structure.
- The NGINX and Apache example rules `p1-p4-safe.conf` and `request-only.conf` use `IncludeOptional`, which libModSecurity v3 does not know. The correction belongs in the Framework generator.

**Open, because the pinned Framework contract fixes the current behaviour.** Each of these needs a Framework change first.

- S1 for NGINX and HAProxy: their sources are bound by Framework source checks.
- S3: invalid UTF-8 bytes are not marked separately in JSON.
- K1: a redirect status of 399 is kept.
- K23: a foreign caller of the registry receives `CORRELATION_MISMATCH`, not `CORRELATION_MISSING`.
- W1 and W10: the unused definitions stay.
- W19: `body_bytes_inspected` stays 0 for request bodies, which the contract documents as unknown.
- Two archived Apache cases expect that an event with an oversized URI is dropped: `test_oversized_serialization_never_opens_sink` and one fault of `test_phase4_postcommit_safe_sink_failures_continue_without_second_response`. They are not part of the active selection. The Framework pull request adapts them.

**No code change:** W7 describes the port plan. W13 is documented: no connector uses the correlation registry. W17 describes checks that remain as invariants. W18 is libModSecurity behaviour. The R findings concern the Rust code.

## Remaining risks

Draft #564 edits the same TODO files and needs a merge with this change. The lifetime rule is proven with a mock engine and threads, not during a server reload.

## Checks not run and rationale

- HTTP/3 and long load tests: no local build or run was prepared for them.
- Removal of unused Common code and of remaining retired paths: it needs an approved list first and is not part of this change.
- Header and parser fuzzing scripts were not part of the local run.
- `make test-no-crs` does not pass for all four hosts, for two reasons in the Framework. The evidence check for HAProxy and lighttpd recognizes the selected profile only by a different `integration_mode`; both values are equal, and this change does not alter the capability files. The NGINX harness does not enable the event log in this stage, so the rule ID is missing; the base revision gives the same NGINX result.

## Final diff and review status

The complete diff was reviewed against both finding lists. The change is delivered as a draft pull request for CI and SonarQube Cloud.
