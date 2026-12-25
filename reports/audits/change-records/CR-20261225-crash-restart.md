# Change Record: CR-20261225-crash-restart

**Language:** English | [Deutsch](CR-20261225-crash-restart.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-crash-restart |
| Date (UTC) | 2026-12-25 |
| Base revision | `85306f89c9f9b9809574e3ad03139869da070ea6` |

## Motivation and problem statement

A service that crashed left its private Unix socket behind. After the restart the forwardAuth and ext_authz services reported `status=ready` and answered every allowed request with `503` until an operator removed the file. The other services did not start. The operations guide described this as intended and left the cleanup to the service manager.

## Acceptance criteria

- After `SIGKILL`, every service with a private socket works again after a plain restart.
- A second instance does not take over the socket of a running one.
- Regular files, symlinks, and sockets of other users are never removed.

## Implementation decision and rationale

The new helper `msconnector_remove_stale_socket` and its Go counterpart `privatesocket.RemoveStale` run before `bind()`, after the existing check of the private parent directory. They remove the path only if it is a socket of the effective user and `connect()` reports `ECONNREFUSED`. The kernel reports this error for a Unix stream socket only when nobody listens. The device and inode numbers must be unchanged before the removal.

This replaces the earlier rule that a service never removes a path that it did not create. That rule protected against the removal of foreign files. The new conditions keep this protection. Leaving the cleanup to the service manager was rejected, because one missed setting turns a crash into a lasting outage.

## Changed files

- `common/include/msconnector/stale_socket.h`, `common/runtime/response_companion_transport.c`, `common/tests/common_contract_test.c`
- `connectors/traefik/src/traefik_engine_service.c`
- `connectors/envoy/ext_proc/internal/privatesocket/`, `connectors/envoy/ext_proc/internal/compositetraefik/uds.go`, `connectors/envoy/ext_proc/cmd/msconnector-envoy-response-observer/main.go`
- `docs/operations-and-security.md` and `docs/operations-and-security.de.md`
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Start, second start, `SIGKILL`, and restart of the Traefik engine, the Envoy response observer, and the SPOE agent | The second start fails and the first service stays reachable; the restart listens; a normal stop removes the socket |
| Traefik with forwardAuth: `SIGKILL` of the service, then restart | `200`; before the change `503` |
| `make test-common-unit` | exit 0 |
| `go test ./internal/privatesocket` | exit 0 |
| `make test-common-runtime-concurrency` | exit 0, no data race reported |
| Test groups `inventory`, `common`, `protocol`, `envoy`, `traefik`, and `haproxy` | exit 0 |
| `make check-bilingual-docs check-doc-links` | exit 0 |

## Security impact

The services now remove a file in one more case. The parent directory must be private, so only the same user could have placed the socket there. A connection attempt to a running service has no effect on its transactions.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

Two instances that start with the same socket path at the same moment are not coordinated. ext_authz uses the same code as forwardAuth but was not restarted behind Envoy.

## Remaining risks

None known beyond the limitation above.

## Checks not run and rationale

- Host and runtime campaigns: they need a separate authorization.
- RTK and the local Sonar secrets scan: the tools are not available in this environment.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a separate commit in a draft pull request.
