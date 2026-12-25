# Change Record: CR-20261225-service-robustness

**Language:** English | [Deutsch](CR-20261225-service-robustness.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-service-robustness |
| Date (UTC) | 2026-12-25 |
| Base revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation and problem statement

Four services ended when `accept` reported a temporary error, for example when no file descriptor was free: the HAProxy SPOP agent, the Traefik engine, the common authorization service and the lighttpd Stock sidecar. The Common runtime also accepted every printable character in a transaction ID that comes from a request.

## Acceptance criteria

- The four services keep running during a temporary shortage and accept connections again afterwards.
- A permanent listener error still ends the service.
- A transaction ID from a request contains only characters that are plain text in file names and log lines. Otherwise the transaction uses a generated ID.
- Rule decisions and limits do not change.

## Implementation decision and rationale

- One small header of the Common runtime classifies the errors of `accept`, so all four services behave the same. After a shortage they wait 100 ms, because the waiting connection would otherwise cause a busy loop.
- The SPOP agent and the Traefik engine treat a failed worker start the same way. They close only that connection.
- Log lines about a shortage are limited to about one every five seconds.
- An unsuitable transaction ID is not rewritten, because two different values could then become the same ID. The generated ID replaces it.
- Rejecting the request was considered. It would block clients whose ID was accepted before.

## Changed files

- `common/runtime/accept_retry.h`
- `common/src/transaction_id.c`
- `common/runtime/http_authorization_service.c`
- `connectors/haproxy/src/haproxy_spop_runtime_connections.c`
- `connectors/haproxy/src/haproxy_spop_runtime_internal.h`
- `connectors/traefik/src/traefik_engine_service.c`
- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `common/tests/common_contract_test.c`
- `docs/connectors/runtime-failure-policy.md` and `runtime-failure-policy.de.md`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 or on a private Unix socket.

| Command | Result |
| --- | --- |
| `make test-common-unit` with libModSecurity 3.0.17, plain and with AddressSanitizer and UndefinedBehaviorSanitizer | all seven tests passed in both modes |
| 40 parallel connections to each of the four services with a low limit for file descriptors, then a new connection | before: no service accepted the new connection; after: every service kept running and accepted it |
| Common authorization service with four different request IDs and a blocking rule | before: three audit entries; after: four audit entries; all requests received 403 in both cases |
| Active test groups `inventory`, `supply-chain`, `common`, `protocol`, `haproxy`, `traefik` and `lighttpd` with Python 3.13 | exit 0 |
| Bilingual documentation, SPDX, readiness evidence, configuration reference and Common SDK contract checks | exit 0 |
| Archived test module `test_sonar_reliability_contract` (on demand) | 11 of 15 tests passed, 3 failures and 1 error; one failure concerns Traefik code that this change does not touch, the others were not examined, and there was no comparison with the base revision |

## Security impact

The change improves availability and the completeness of audit logs. It does not change a rule decision, a default value of the configuration or a limit.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- During a shortage, new connections wait until descriptors are free. The services do not raise their own limits.
- A client can still choose its own suitable ID, and two requests can use the same ID.
- NGINX and Apache use an ID only when the operator configures one. Their check of this value did not change.

## Remaining risks

None beyond the limitations above.

## Checks not run and rationale

- Host campaigns of the Framework with HAProxy, Traefik and lighttpd: they run on demand.
- `make lint`: it needs Python 3.15, which this environment does not have. The workflow runs it.
- Other archived tests of the changed services: they run on demand.
- Local Sonar secrets scan: the scanner is not available in this environment.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
