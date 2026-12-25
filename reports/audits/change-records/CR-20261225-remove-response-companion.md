# Change Record: CR-20261225-remove-response-companion

**Language:** English | [Deutsch](CR-20261225-remove-response-companion.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-remove-response-companion |
| Date (UTC) | 2026-12-25 |
| Base revision | `b0bb1d7b5866d198a81343d66d42dfb3e4105174` |

## Motivation and problem statement

The HAProxy filter offered the option `response-companion-socket`. It let an external agent hand the response phases to the filter over a Unix socket. The agents that used it were removed with the retired connectors. The option had no counterpart any more, but its transport, client, and registry stayed in the shared runtime that all four connectors build. The owner approved the removal on 2026-12-24.

## Acceptance criteria

- No product file contains the companion any more.
- HAProxy and the shared runtime refuse the removed settings with a message.
- All four connectors build and behave as before.

## Implementation decision and rationale

- The HAProxy filter has one path: it inspects all four phases in its own process.
- The transaction contract keeps the phases that a connector handles itself. The second set of phases for a companion is gone, together with its correlation handles.
- The three settings `response_companion_pending_limit`, `response_companion_total_limit`, and `response_companion_ttl` are unknown settings now.
- `docs/migration.md` lists every removed setting and what to do instead.

Keeping the code for a possible later agent was rejected. Nobody can test it without such an agent, and it parses data from a socket.

## Changed files

- Deleted: `common/runtime/msconnector_runtime_companion.c`, `common/runtime/response_companion_client.c` and `.h`, `common/runtime/response_companion_transport.c` and `.h`, `common/runtime/response_companion_protocol.h`, and `common/tests/runtime_companion_capacity_test.c`
- `common/include/msconnector/`, `common/src/`, `common/runtime/`, `common/tests/`
- `connectors/haproxy/htx-overlay/`, `connectors/haproxy/src/`, `connectors/profile_registry.c`
- `README.md`, `docs/`, `examples/`, `common/docs/`, the connector README and TODO files, and their German companions
- `reports/connector-configuration-inventory.json`, generated
- This Change Record pair

`runtime_companion_capacity_test.c` tested only the deleted registry. The tests of the other runtime parts stay.

No build, test, workflow, or license needs the deleted files:

- The build lists of the four connectors, the unit tests, and the HAProxy overlay do not name them any more.
- The Framework accepts a Connector without them since revision `dfb33f43`.
- They were written in this repository and carry no license of another project.

## Commands executed

| Command | Result |
| --- | --- |
| Build of Apache, NGINX, HAProxy, and lighttpd with libModSecurity 3.0.18 | passed without compiler warnings |
| Live checks over HTTP/1.1 and HTTP/2 without TLS in `safe`, `strict`, and `off` | Apache 239, NGINX 221, HAProxy 171, lighttpd 227 checks per mode, 0 failed |
| Live checks over TLS in `safe`, `strict`, and `off` | the same numbers, 0 failed |
| Live checks over HTTP/3 in `safe`, `strict`, and `off` | NGINX 268 checks per mode and HAProxy 216 checks per mode, 0 failed |
| Live checks with CRS v4.30.0 | 24 checks per host, 0 failed |
| Live checks of start, reload, and stop | 8 checks per host, lighttpd 7, 0 failed |
| Live checks with compressed responses | Apache 63, NGINX 63, HAProxy 40, 0 failed; lighttpd 63 with 5 or 6 known deviations of `mod_deflate`, the same as before this change |
| `haproxy -c` with `response-companion-socket` | rejected as an unknown option |
| lighttpd start with each of the three removed settings | refused as an unknown configuration key |
| `common/tests/run-unit-tests.sh`, plain and with AddressSanitizer and UndefinedBehaviorSanitizer | passed |
| `make quick-check` with Framework `0cfd1963` | passed |
| Change-record, link, path, and SPDX checks | passed |

## Security impact

The change removes a listener and a protocol parser, so the attack surface becomes smaller. The decisions, limits, and cleanup of the four connectors do not change.

## Runtime evidence

The host runs were local development checks with libModSecurity 3.0.18. The checks over HTTP/1.1, HTTP/2, and TLS ran after the merge of Parent #613; HTTP/3, CRS, reload, and compression ran before it. #613 changes only Apache. No canonical evidence run was collected or claimed.

## Known limitations

- A configuration that still names one of the removed settings does not load.

## Remaining risks

- Code outside this repository that uses the companion functions of the shared runtime no longer compiles.

## Checks not run and rationale

- A canonical evidence run. It needs a clean Parent and Framework revision after the merge.

## Final diff and review status

The complete diff was read. Whitespace, links, and the EN/DE pairs were checked.
