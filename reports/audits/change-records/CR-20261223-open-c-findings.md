# Change Record: CR-20261223-open-c-findings

**Language:** English | [Deutsch](CR-20261223-open-c-findings.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261223-open-c-findings |
| Date (UTC) | 2026-12-23 |
| Base revision | `496aab3f0560d25d3bdea3b9d56c116e5c29db29` |

## Motivation and problem statement

`CR-20261222-common-c-findings` left S1 (NGINX and HAProxy), S3, K1, K23, W1, W10 and W19 open, because the Framework tests required the previous behaviour. The Framework change `CR-20261223-connector-correction-contracts` now accepts the corrected behaviour. This change makes the corrections.

## Acceptance criteria

- Each of the seven findings is corrected.
- The Common unit tests pass as an optimized build and with ASan/UBSan. The components of all connectors build without project warnings.
- No active or archived test case loses its result compared with the base revision.
- `ModSecurity-conectoren` keeps every connector.

## Implementation decision and rationale

| Finding | Correction |
| --- | --- |
| S1 | NGINX and HAProxy use the same Common helper as Apache and the Common runtime. If the message text is ambiguous, the helper asks libModSecurity 3.0.18 or newer for the rule ID. An older library keeps the previous result. |
| S3 | JSON writes a byte that is not valid UTF-8 as the visible text `\\xHH`. Before, it looked the same as the valid character with that number. |
| K1 | A redirect keeps only the statuses 301, 302, 303, 307 and 308. Every other status becomes 302, because clients do not follow `Location` for it. |
| K23 | The correlation registry answers a caller with a different connector or host with `CORRELATION_MISSING`, as if the entry did not exist. |
| W1 | The unused macro `MSCONNECTOR_RESPONSE_BODY_LIMIT_REJECTION_LOG` is removed. |
| W10 | The unused module `rule_event` is removed from the sources and from the HAProxy build lists. |
| W19 | The overflow check for request bodies no longer reads `bytes_inspected`, which is always 0 there. The documented meaning "unknown" stays. |

## Changed files

- `common/include/msconnector/intervention.h`, `common/include/msconnector/transaction_contract.h`, `common/src/json_escape.c`, `common/src/transaction_state.c`, `common/runtime/msconnector_runtime_transaction.c`
- Removed: `common/include/msconnector/rule_event.h`, `common/src/rule_event.c`
- `connectors/nginx/src/ngx_http_modsecurity_module.c`, `connectors/haproxy/src/haproxy_modsecurity_binding.c`
- `connectors/haproxy/Makefile`, `connectors/haproxy/htx-overlay/build-overlay.sh`, `connectors/haproxy/htx-overlay/haproxy-makefile.patch`
- Tests `common/tests/common_contract_test.c` and `common/tests/transaction_lifetime_test.c`
- This Change Record pair

## Commands executed

The Framework tests ran with the revision that contains `CR-20261223-connector-correction-contracts`. They compare this change with the base revision.

| Command | Result |
| --- | --- |
| `common/tests/run-unit-tests.sh` with `MODE=plain` and `MODE=asan` against libModSecurity 3.0.19 | exit 0 |
| Twelve build scripts and make targets of the Envoy, Traefik, HAProxy and lighttpd components | exit 0, no warnings |
| Apache 2.4 module, NGINX 1.31.8 dynamic module and HAProxy 3.2.29 with the HTX overlay, built against libModSecurity 3.0.19 | exit 0, no new warnings (the HAProxy build flags report the same 9 style warnings as before), no undefined Common symbols |
| Repository check scripts for Common, connectors and documentation (44 scripts) | 37 pass; the other 7 fail or are blocked in the same way on the base revision |
| 519 archived test modules of the Framework (6884 tests) | no failing case more than on the base revision |
| Active test groups for Envoy, Traefik and lighttpd, 7 native self-tests and 4 Go modules | exit 0 |

## Security impact

Events name the rule more reliably and no longer show an invalid byte as a valid character. The registry reveals less to a foreign caller. No check, limit or redaction becomes weaker.

## Runtime evidence

No runtime evidence was collected or claimed. No web server handled a request with this change.

## Known limitations

- Programs that read the events must accept `\\xHH` in text fields. A request that contains exactly this text produces the same output; the two cases cannot be told apart.
- A rule that sets the redirect status 399 now produces 302.
- External code that includes `rule_event.h` or uses the removed macro no longer builds. No file in this repository used them.

## Remaining risks

The Framework still accepts the older behaviour as well. Until a later Framework change removes these alternatives, its tests would not notice a return to the older behaviour. The Common unit tests of this repository do notice it for S3, K1 and K23.

## Checks not run and rationale

- Host and runtime campaigns: they need a separate authorization.
- Local Sonar secrets scan: the scanner host was not reachable. `gitleaks` checked the commits instead.
- CI secret scan, CodeQL and OSV: these workflows run only for pull requests against `master`, not against `ModSecurity-conectoren`.

## Final diff and review status

The complete diff was reviewed against the seven findings. The change is delivered as a draft pull request for CI and SonarQube Cloud.
