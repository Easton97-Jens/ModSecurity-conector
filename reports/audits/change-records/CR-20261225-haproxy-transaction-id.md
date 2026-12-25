# Change Record: CR-20261225-haproxy-transaction-id

**Language:** English | [Deutsch](CR-20261225-haproxy-transaction-id.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261225-haproxy-transaction-id |
| Date (UTC) | 2026-12-25 |
| Base revision | `267adf73ef8692085a8a2d495af995327a597f6b` |

## Motivation and problem statement

The native HTX filter for HAProxy named a transaction `haproxy-htx-<stream number>`. HAProxy starts this counter at zero in every process. After a restart or reload the same IDs appeared again in the same event file, so an event could not be assigned to one request. A runtime test that combines two HAProxy runs rejected the duplicates.

## Acceptance criteria

- Transaction IDs stay unique when HAProxy restarts and appends to the same event file.
- The ID still comes only from the host and never from a request header.
- An access log line can be joined with the events of its request.
- Decisions and limits do not change.

## Implementation decision and rationale

- The ID is now `haproxy-htx-<start>-<stream>`. The new part is the start time of the HAProxy process in hexadecimal microseconds, which HAProxy already provides.
- The filter stores the ID in the variable `txn.modsec.transaction_id`. A `log-format` line can print it with `%[var(txn.modsec.transaction_id)]`. If HAProxy cannot store the variable, only this log field is empty.
- A random ID was considered. It would be unique as well, but the stream number that HAProxy prints as `%rt` would no longer be part of it.

## Changed files

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/haproxy/README.md` and `README.de.md`
- This Change Record pair

## Commands executed

All services listened on 127.0.0.1 only.

| Command | Result |
| --- | --- |
| Build of HAProxy 3.2.29 with the filter and libModSecurity 3.0.19 | no new compiler warning |
| Two HAProxy runs with one event file, 100 requests each, 20 in parallel | 200 different IDs in the access log, the same 200 IDs in the event file |
| The same runs: status codes | 50 requests with 200 and 50 with 403 in each run, as expected |
| Active inventory check and the groups `haproxy` and `common` | exit 0 |
| 44 repository check scripts | same result as on the base revision, except for two scripts that need the initialized Framework submodule |

## Security impact

The change improves the traceability of security events. The start time of the process appears in the events and, when configured, in the access log. It is not sent to clients or to the upstream.

## Runtime evidence

The local runs are development checks. No run-scoped runtime evidence was collected or claimed.

## Known limitations

- Two HAProxy processes that start in the same microsecond and write to the same event file could still use the same IDs.
- The stream counter of HAProxy has 32 bits and starts again after about 4 billion streams in one process.
- Tools that read the old form `haproxy-htx-<number>` need an update. This includes on-demand HAProxy tests in the Framework, which follow in a separate change.

## Remaining risks

None beyond the limitations above.

## Checks not run and rationale

- HAProxy host campaigns of the Framework: they run on demand and read the old form of the ID.
- Local Sonar secrets scan: `gitleaks` checked the change instead.

## Final diff and review status

The complete diff was reviewed. The change is delivered as a draft pull request for CI and SonarQube Cloud.
