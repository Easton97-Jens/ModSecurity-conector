# Change Record: CR-20261224-remove-retired-paths

**Language:** English | [Deutsch](CR-20261224-remove-retired-paths.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261224-remove-retired-paths |
| Date (UTC) | 2026-12-24 |
| Base revision | `1f76da80311ddbeade218b1a69a914c37cac5079` |

## Motivation and problem statement

`master` contains the four native connectors Apache, NGINX, HAProxy (HTX) and lighttpd. It still carried files of the retired Envoy, Traefik and HAProxy SPOE routes, and Common modules that no connector reaches. The daily parser fuzz job failed since 2026-12-21, because it tested sources that `master` no longer contains.

## Acceptance criteria

- No build list, test, workflow or licence duty needs a removed file.
- All four hosts build and pass the same request tests as before.
- Every removed file stays available on the branch `master_archiv_20261224`.

## Implementation decision and rationale

The object files of the four host builds were used to compute which Common sources a connector reaches through symbols, also over several steps. Makefiles, scripts, workflows, tests and the active test inventory were checked separately.

| Removed | Reason |
| --- | --- |
| `common/runtime/http_authorization_service.c/.h` | The service belonged to Envoy `ext_authz` and Traefik `forwardAuth`. No connector reaches it. |
| `common/tests/http_authorization_request_test.c` | It includes and tests only that service. |
| 15 modules in `common/src/` with their headers: `adapter`, `adapter_contract`, `artifact_layout`, `artifacts`, `blocking`, `build_contract`, `capability_matrix`, `connector_manifest`, `lifecycle_status`, `origin_governance`, `rule_error`, `rule_event`, `rule_merge`, `runtime_paths`, `runtime_report` | No connector uses a symbol or a header of them. HAProxy compiled five of them without using them. |
| `connectors/haproxy/poc/spoe/` | Examples for the retired SPOE route. |
| `.codex/context/security/connectors/envoy.md`, `traefik.md` | The products are not on `master`. |
| Job `connector-parser-fuzz` in `fuzz-common.yml` | It fuzzed the SPOP and authorization parsers. The header fuzz job stays. |
| Envoy and Traefik sections in the failure policy, the body hold policy, the protocol parity matrix and `common/README` | They described retired routes as current. Dated history sections stay. |
| 67 Change Records, last changed before 2026-12-17 | `reports/README.md` requires the archive after seven days. |

`common/runtime/response_companion_transport.c` stays. The HAProxy HTX filter still offers `response-companion-socket`, and this file is the only counterpart of its client.

Pull request 595 was merged while this one was open. It corrected `adapter.h` and `adapter_contract.c`, which this change removes. The removal stays, because nothing else uses them. The new tests `common_contract_test` and `transaction_lifetime_test` stay in `run-unit-tests.sh`.

## Changed files

- `common/`, `connectors/haproxy/`, `docs/`, `.codex/` and `.github/workflows/fuzz-common.yml` as listed above
- `reports/audits/change-records/README.md` with its German companion
- `docs/AI-HANDOFF.md` with its German companion
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| `common/tests/run-unit-tests.sh`, plain and with AddressSanitizer/UndefinedBehaviorSanitizer | exit 0, 2 tests in both modes |
| Build of Apache, NGINX, HAProxy overlay and patched lighttpd on `1f76da80` and on this branch | all build; no new compiler warning |
| Live HTTP/1.1 requests against each of the four real hosts, both builds: Apache 83, NGINX 71, HAProxy 42, lighttpd 66 checks | same result lists before and after. One lighttpd response depends on timing and varies on both builds |
| 46 parts of `make lint` with the new Framework | exit 0 for all 46 |
| 12 Common, HAProxy and connector checks of the Framework | exit 0 for all 12 |
| All 412 remaining connector test modules of the Framework | no new failing test compared with `87d2ba32`. 160 modules do not pass, and they did not pass before either |
| `.codex` structure and inheritance checks with 22 tests | exit 0 |
| `make runtime-smoke-<host>` in the CI directory layout, one run per host | Apache 2 of 2, lighttpd 2 of 2 and HAProxy 10 of 10 cases pass. NGINX passes 1 of 2, with the same case and reason failing on `87d2ba32`. NGINX therefore ends with exit 2. HAProxy and lighttpd end with exit 2 at the evidence validation. Both also happen without this change |
| After the merge with `master` (595): Common unit tests, plain and with sanitizers | exit 0, 4 tests in both modes |
| After the merge: build of all four hosts and live HTTP/1.1 requests (Apache 84, NGINX 72, HAProxy 43, lighttpd 67 checks) | all build without a compiler warning; result lists equal to pull request 595 alone. Four lighttpd checks with malformed chunks fail on both |
| After the merge: 46 parts of `make lint` and all 413 connector test modules, with the merged Framework branch | exit 0 for all 46 parts; no new failing test. 258 modules pass, 155 do not, and those 155 did not pass before either. Three more modules in sub-packages, which the earlier runs missed, fail only tests that also fail on `master` |

## Security impact

No connector behaviour changes. The removed code was not part of any host build, except for five unused object files in HAProxy. No check, limit or redaction becomes weaker.

## Runtime evidence

The local host runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

The change needs the Framework revision that no longer builds the removed files. With the current pin the Framework checks still look for them.

## Remaining risks

An external project that used the removed headers from `common/include/msconnector/` no longer compiles. The repository contains no such user.

## Checks not run and rationale

- `make test-with-crs` and the MRTS campaign: the pull request CI runs the CRS workflow.
- HTTP/2 and HTTP/3 traffic: outside the local test profile.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
