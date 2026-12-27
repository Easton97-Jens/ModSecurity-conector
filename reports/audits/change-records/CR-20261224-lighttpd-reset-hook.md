# Change Record: CR-20261224-lighttpd-reset-hook

**Language:** English | [Deutsch](CR-20261224-lighttpd-reset-hook.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261224-lighttpd-reset-hook |
| Date (UTC) | 2026-12-24 |
| Base revision | `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef` |

## Motivation and problem statement

A review reported a stability problem in the patched lighttpd host. It was reproduced locally with the module from `master` before this change.

lighttpd stops its request reset hooks at the first result other than `HANDLER_GO_ON`. The connector returned an error there after some requests, so the reset of other modules was skipped.

## Acceptance criteria

- The reset hook of the connector never stops the reset of other lighttpd modules.
- Failures during the reset stay visible in the log or in the transaction event.
- No existing test loses its result.

## Implementation decision and rationale

The new hook `mod_msconnector_request_reset_hook()` calls the existing reset function and always returns `HANDLER_GO_ON`. The existing function keeps its result, because tests use it.

The review suspected the core patch in `gw_backend.c` as the cause. The reproduction did not confirm this, so the patch stays unchanged.

The same correction for `ModSecurity-conectoren` is part of pull request 599. That pull request also corrects the Traefik plugin, which `master` no longer contains.

## Changed files

- `connectors/lighttpd/module/mod_msconnector.c`
- This Change Record pair

## Commands executed

| Command | Result |
| --- | --- |
| Module build with `-Wall -Wextra -Werror` and AddressSanitizer against lighttpd 1.4.85 | exit 0 |
| Patched lighttpd on 127.0.0.1 with AddressSanitizer, two load cases of 15 seconds, about 19,000 requests with the corrected module | no sanitizer report. The module from `master` failed in both cases |
| Active test groups `common`, `inventory`, `lighttpd`, `native-unit` and `null-guard`, and the inventory check | exit 0 |
| 36 archived lighttpd test modules and adapter tests | the same failing cases as on the base revision |
| 44 repository check scripts for Common, connectors and documentation | same result for every script as on the base revision |

## Security impact

The change improves availability. No rule check, limit or redaction becomes weaker.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

No permanent regression test covers this case yet. It needs a patched lighttpd host under load, which is not part of the active test groups.

## Remaining risks

None known beyond the missing permanent regression test.

## Checks not run and rationale

- Full host and CRS campaigns: the pull request CI runs the runtime workflows.
- Local Sonar secrets scan: the scanner host was not reachable. `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
