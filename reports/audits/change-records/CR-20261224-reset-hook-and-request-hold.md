# Change Record: CR-20261224-reset-hook-and-request-hold

**Language:** English | [Deutsch](CR-20261224-reset-hook-and-request-hold.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261224-reset-hook-and-request-hold |
| Date (UTC) | 2026-12-24 |
| Base revision | `f2eda8d42c62e61b16d08157ded885cd522ce441` |

## Motivation and problem statement

A review reported a stability problem in the patched lighttpd host and missing answers in the Traefik plugin. Both were reproduced locally before this change.

- **lighttpd:** the server stops its request reset hooks at the first result other than `HANDLER_GO_ON`. The connector returned an error there after some requests, so the reset of other modules was skipped.
- **Traefik:** the plugin limits held requests with a buffered channel. Yaegi, the Go interpreter that Traefik uses for plugins, blocks when a deferred call runs a stored function that receives from a channel. The compiled middleware does not have this problem.

## Acceptance criteria

- The reset hook of the connector never stops the reset of other lighttpd modules.
- Failures during the reset stay visible in the log or in the transaction event.
- The Traefik plugin answers rejected requests with the configured status under Yaegi.
- The limit of eight held requests stays unchanged.
- No existing test loses its result.

## Implementation decision and rationale

| Area | Change |
| --- | --- |
| lighttpd | The new hook `mod_msconnector_request_reset_hook()` calls the existing reset function and always returns `HANDLER_GO_ON`. The existing function keeps its result, because tests use it. |
| Traefik | An atomic counter replaces the channel. `acquireHoldSlot()` and `releaseHoldSlot()` keep the limit, and each admitted request releases its slot exactly once. |

The review suspected the core patch in `gw_backend.c` as the cause of the lighttpd problem. The reproduction did not confirm this, so the patch stays unchanged.

## Changed files

- `connectors/lighttpd/module/mod_msconnector.c`
- `connectors/traefik/native_middleware/middleware.go`
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Module build with `-Wall -Wextra -Werror` and AddressSanitizer against lighttpd 1.4.85 | exit 0 |
| Patched lighttpd on 127.0.0.1 with AddressSanitizer, about 89,000 requests with the corrected module | no sanitizer report. The module before the change failed under the same load |
| Plugin source under Yaegi v0.16.3 with the real engine service | rejected requests get 403, clean requests get 200, no file stays in the hold directory. Before the change, rejected requests got no answer |
| Active test groups for Envoy, Traefik and lighttpd, and 4 Go modules | exit 0 |
| Archived lighttpd test modules and adapter tests | no failing case more than on the base revision |
| 44 repository check scripts for Common, connectors and documentation | same result for every script as on the base revision |

## Security impact

The change improves availability. No rule check, limit or redaction becomes weaker.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed. Traefik itself was not started; the check used its interpreter version directly.

## Known limitations

No permanent regression test covers the two cases yet. One needs a patched lighttpd host, the other needs Yaegi, and neither is part of the active test groups.

## Remaining risks

A later change could bring back a channel receive in a stored and deferred function. A code comment explains why the counter is used.

## Checks not run and rationale

- Traefik host campaign: it needs a separate authorization.
- Local Sonar secrets scan: the scanner host was not reachable. `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
