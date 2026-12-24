# Change Record: CR-20261224-slow-clients

**Language:** English | [Deutsch](CR-20261224-slow-clients.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261224-slow-clients |
| Date (UTC) | 2026-12-24 |
| Base revision | `932dcb3b3f41564fbb73bdc748da5b7cf0213ce9` |

## Motivation and problem statement

A review reported that slow clients can occupy the fixed number of workers in the Stock lighttpd sidecar and in the Traefik engine service. Local measurements confirmed it for both.

- **Sidecar:** when slow clients held all 16 workers, other clients received `503` until the exchange deadline of 10 seconds.
- **Traefik:** a request keeps its engine worker until the response is complete. When all 64 workers were busy, other requests failed with `500`.
- **Traefik request hold:** the `503` for a full request hold did not reach the client. The engine refused to finish the unread request, and the middleware then closed the connection.

## Acceptance criteria

- A slow client no longer blocks other sidecar clients for the whole exchange deadline.
- While a worker is free, the behavior of the sidecar does not change.
- The limit of 16 workers and all options stay unchanged.
- The `503` for a full request hold reaches the client.
- No existing test loses its result.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| Sidecar | Only while all workers are busy, the sidecar disconnects the client that is furthest behind a rate of 16 bytes per millisecond, once it is behind by at least one second of waiting. Time spent on the upstream or the engine does not count. The new client waits at most 100 ms for the place. |
| Traefik middleware | A request that the hold does not accept is marked as incomplete before the response is written. The middleware then skips the finish call that the engine would refuse. |
| Documentation | The README files describe the new behavior, its limits, and the Traefik settings that limit slow clients. |

A configurable worker limit for the sidecar was not added, because it needs a change in the Framework first. In Traefik the engine cannot tell a slow client from a slow upstream, and Traefik has its own settings for this. Therefore only the documentation changes there.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` and `README.de.md`
- `connectors/traefik/native_middleware/middleware.go`
- `connectors/traefik/README.md` and `README.de.md`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only.

| Command | Result |
| --- | --- |
| Sidecar with 16 slow clients that connect once, 15 seconds, four kinds of slow clients | 96 % of the ordinary requests succeed, 35 % before the change |
| The same with slow clients that reconnect at once | 28 % to 96 % succeed, 0 % to 35 % before the change |
| 16 parallel uploads at 30 and 100 kB/s each | all uploads complete |
| 16 parallel uploads at 8 kB/s each | 15 uploads complete, 32 before the change; 114 of 153 ordinary requests succeed, 7 of 157 before the change |
| Throughput with 4 parallel clients, two runs each | no loss |
| Sidecar with ThreadSanitizer and with AddressSanitizer under slow clients | no sanitizer report |
| Traefik middleware with a full request hold, compiled and under Yaegi v0.16.3 | clients receive `503`; before the change the connection closed without a response |
| Active test groups for Envoy, Traefik and lighttpd, and 4 Go modules | exit 0 |
| Archived lighttpd adapter tests | the same failing cases as on the base revision |
| 44 repository check scripts for Common, connectors and documentation | same result for every script as on the base revision |

## Security impact

The change improves availability. No rule check, limit or redaction becomes weaker. A disconnected request never reaches the upstream unless it was already complete, and rejected requests stay rejected.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed. Traefik itself was not started; the checks used the middleware with the real engine service.

## Known limitations

- Clients that reconnect at once or stay above the rate can still occupy all sidecar workers. A connection limit in front of the sidecar is still necessary.
- While all workers are busy, honest clients below 16 kB/s can be disconnected.
- The Traefik engine keeps its behavior. The limit must be set in Traefik.
- No permanent regression test covers the new behavior yet. It belongs to the Framework.

## Remaining risks

The rate and the waiting time are fixed values. A deployment with many very slow clients may need other values.

## Checks not run and rationale

- Traefik host campaign: it needs a separate authorization.
- Local Sonar secrets scan: `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
