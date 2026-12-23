# Change Record: CR-20261222-common-c-findings

**Language:** English | [Deutsch](CR-20261222-common-c-findings.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-common-c-findings |
| Date (UTC) | 2026-12-22 |
| Base revision | `6f060187840c7e09ce9ecdc418aefef30f15d6e0` |

## Motivation and problem statement

A comparison of the Common C code with its Rust port produced a list of security, correctness and maintenance findings (S1–S7, K1–K31, W1–W20). Most of them affect Common contracts that every native connector uses. This change corrects them in the C code. It also works through those items of the connector TODO lists that need no host run.

## Acceptance criteria

- Each finding is corrected or is listed under known limitations with the reason.
- An event with a long URI is written with a shortened, marked URI instead of being dropped, and the integrity chain hashes the same text.
- Rules set and native engine outlive every transaction that uses them, also when threads end transactions during shutdown.
- Contradictory decisions, headers with an embedded NUL byte and more than 256 headers fail closed.
- The Common unit tests pass as an optimized build and with ASan/UBSan. The components of all connectors build without project warnings.
- `ModSecurity-conectoren` keeps every connector. The change deletes no file and brings in no commit from `master`.
- No active test case loses its result compared with the base revision.

## Implementation decision and rationale

**Events and log text (S1, S3, S5, K16, K17, K19, W3, W9, W11).** Common now owns the bounded URI representation that only NGINX had. JSONL, the integrity chain and all connectors shorten a URI in the same way and keep the redaction marker. The size limit applies to the line that is written. JSON escapes DEL, U+2028 and U+2029. Log text replaces C1 and bidirectional control characters. The Common runtime and Apache ask libModSecurity 3.0.18 or newer for the rule ID when its message text is ambiguous. The integrity chain hashes flags as 0 or 1, as JSONL publishes them.

**Input boundaries (S2, K5, K10, K11, K30, K31).** Mappers and the Common runtime reject headers with an embedded NUL byte, and the runtime rejects configuration lines with one. Error messages for the configuration file no longer quote its keys, as on `master` since #585. The default header limit is the Common maximum of 256, and a limit of 0 accepts no headers. Content types accept only HTTP token characters. The hostname has its own limit of 1024 bytes. The response companion client accepts only valid commit flags and rejects a success status for a denied or failed response.

**Lifetime (S6, K28, W15).** The engine counts its live transactions together with its closing state in one atomic word. Closing admits no further transaction, and the last transaction releases rules set and native engine. The rules set cannot be replaced while transactions use it. If a host destroys the runtime with live transactions, the runtime keeps its memory and writes a warning.

**Decisions (K1, K2, K12–K15, K20).** Kind, status and HTTP status of one decision no longer contradict each other. A redirect needs a target and a status that follows `Location`. An error always blocks. A blocked status combined with an allowing kind is an invalid engine response.

**Contracts and helpers (K3, K4, K6–K9, K18, K21–K27, K29, W2, W4–W6, W8, W12, W14, W16).** Mappers and metadata calls write everything or nothing. Logging before completion fails without ending the transaction. Companion phases need a bound contract. The correlation registry separates connector and host and never releases the entry of a newer transaction. Allocator accounting and the event sequence stop at an error instead of wrapping. Directive entries are immutable. Comments now state unused fields, borrowed pointers and callback rules.

**Rule loading and decision text (S4, S7, W20).** A failed rule load always reports an error, even when the backend sets none. A failed transaction start returns its own message instead of a pointer to text of the destroyed native transaction. `master` contains the same correction from #578; this branch does not depend on it.

**TODO lists.** Apache and NGINX entries for licence, build strategy, capability flags and filter order are complete. The Apache compiler guide now exports `CONNECTOR_REVISION` and `TEST_ROOT`; its materialization step fails without them. Two status notes on phase 4 denial matched an older revision and are corrected. For HAProxy and Traefik, the origin files now document upstream source, license and integration API, and the matching items are closed. The remaining items of these lists and all open items for Envoy, lighttpd and the template need a host run, build logs or a concrete new connector.

## Changed files

- Common sources and headers in `common/src/`, `common/include/msconnector/` and `common/runtime/`.
- `connectors/apache/src/mod_security3.c`, `connectors/nginx/src/ngx_http_modsecurity_event_uri.h`, `connectors/lighttpd/module/mod_msconnector.c`, `connectors/lighttpd/src/lighttpd_modsecurity_mapper.c`.
- New tests `common/tests/common_contract_test.c` and `common/tests/transaction_lifetime_test.c`, registered in `common/tests/run-unit-tests.sh`. `common/tests/runtime_companion_capacity_test.c` additionally covers a failed transaction start.
- `TODO.md` of Apache, NGINX, HAProxy and Traefik, `ORIGIN.md` of HAProxy and Traefik, `connectors/nginx/README.md` and `docs/build/compilers/apache.md`, each with its German version.
- `connectors/traefik/SOURCE_MAP.json` and `scripts/generate_compiler_guides.py`, the generator of the compiler guides.
- This Change Record pair.

## Commands executed

| Command | Result |
| --- | --- |
| `common/tests/run-unit-tests.sh` with `MODE=plain` and `MODE=asan` against libModSecurity 3.0.18 and 3.0.19 | exit 0 |
| `transaction_lifetime_test` with ThreadSanitizer | exit 0, no report |
| `check-common-helpers.sh` | exit 0 |
| Repository check scripts for Common, connectors and documentation (44 scripts) | 37 pass; 4 fail in the same way on the base revision; 3 are blocked by missing local host headers or downloads |
| 263 test modules of the pinned Framework `534acc1e` (3500 tests) | two failing cases more than on the base revision: the archived cases below |
| Suites `contract_api`, `no_crs` and `security_regression` of Framework `534acc1e` | no failing case more than on the base revision |
| Active test groups for Envoy, Traefik and lighttpd, 7 native self-tests and 4 Go modules with Framework `534acc1e` | exit 0 |
| Build scripts of the Envoy, Traefik, HAProxy and lighttpd components | exit 0, no warnings |
| HAProxy 3.2.28 with the HTX overlay, NGINX 1.31.8 dynamic module and Apache 2.4.66 module, built against libModSecurity 3.0.18 | exit 0, no new warnings, no undefined Common symbols |

## Security impact

The change closes gaps in audit events, input validation and object lifetime. Every new rejection fails closed. No check, limit or redaction becomes weaker, and diagnostics contain no request data.

## Runtime evidence

No runtime evidence was collected or claimed. No web server handled a request with this change.

## Known limitations

**Changed behaviour**

- NGINX and Apache reject a request or response with more than 256 headers. The previous default was 1024.
- `client_cancel` and `upstream_disconnect` events have the level `error`, which matches their published status.
- Events with a long URI appear with `truncated: true` instead of being absent.
- The messages for an unknown, removed or too long configuration entry no longer name the key. The diagnostic tool of the archived lighttpd host campaign (`diagnostic_configuration.py`) still expects the old text.

**Open, because the pinned Framework contract fixes the current behaviour.** Each of these needs a Framework change first.

- S1 for NGINX and HAProxy: their sources are bound by Framework source checks.
- S3: invalid UTF-8 bytes are not marked separately in JSON.
- K1: a redirect status of 399 is kept.
- K23: a foreign caller of the registry receives `CORRELATION_MISMATCH`, not `CORRELATION_MISSING`.
- W1 and W10: the unused definitions stay.
- W19: `body_bytes_inspected` stays 0 for request bodies, which the contract documents as unknown.
- Two archived Apache cases expect that an event with an oversized URI is dropped: `test_oversized_serialization_never_opens_sink` and one fault of `test_phase4_postcommit_safe_sink_failures_continue_without_second_response`. They are not part of the active selection.

**No code change:** W7 describes the port plan. W13 is documented: no connector uses the correlation registry. W17 describes checks that remain as invariants. W18 is libModSecurity behaviour. The R findings concern the Rust code.

## Remaining risks

Draft #564 edits the same TODO files on `master`. A later merge between the two branches has to combine both versions. The lifetime rule is proven with a mock engine and threads, not during a server reload.

## Checks not run and rationale

- Host and runtime campaigns: they need a separate authorization.
- Local Sonar secrets scan: the scanner host was not reachable. The diff was reviewed for credentials by hand.
- CI secret scan, CodeQL and OSV: these workflows run only for pull requests against `master`, not against `ModSecurity-conectoren`.
- Header and parser fuzzing scripts were not part of the local run.

## Final diff and review status

The complete diff was reviewed against the finding list. The change is delivered as a draft pull request for CI and SonarQube Cloud.
