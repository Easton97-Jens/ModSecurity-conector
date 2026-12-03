# Change Record: CR-20261130-b5-companion-exhaustion-diagnostics

**Language:** English | [Deutsch](CR-20261130-b5-companion-exhaustion-diagnostics.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261130-b5-companion-exhaustion-diagnostics |
| Date (UTC) | 2026-11-30 |
| Base revision | `763757393d7ad60d4fc048bf5552a0821222d773` |

## Motivation and problem statement

Review item B5: when the response-companion registry is full, the handoff
fails with `response companion registry capacity is exhausted`, and the
request is rejected fail-closed. Operators could not see this condition
separately. With `use_error_log`, the authorization service only printed the
generic `runtime_error=RUNTIME_UNAVAILABLE`, and without it nothing was
printed. No counter existed. Per the user's decision, this change adds the
diagnostics first; the capacities stay fixed.

## Acceptance criteria

- Each rejected handoff increments exactly one registry counter:
  `pending_limit_rejections` (64 pending handoffs) or `total_limit_rejections`
  (all 128 positions occupied).
- A distinct line `msconnector warning: response companion capacity exhausted: …`
  reaches `stderr` at most once per second per registry. It shows the limit,
  pending and occupied counts with capacities, both counters, and the number
  of suppressed lines. It carries no request data or handle.
- `msconnector_runtime_response_companion_registry_stats()` returns the current
  occupancy, capacities and both counters.
- Error code `RUNTIME_UNAVAILABLE` and the existing message are unchanged.

## Implementation decision and rationale

- Counters and the rate-limit state live in the registry and are updated
  under the existing registry lock at the rejection point. The line is
  written after the lock is released.
- The rate limit uses the monotonic clock already read by the handoff and
  allows one line per 1000 ms. `suppressed` reports the withheld lines.
- The counters are exposed through the log line and the stats accessor. The
  JSONL event schema is not changed, because it is validated by the Framework.
  A JSONL record or a metrics endpoint can follow separately.
- Configurable capacities were deferred by user decision. The registry uses
  fixed stable storage, and the MRC1 transport runs one worker thread per
  companion connection.

## Changed files

- `common/runtime/msconnector_runtime.h`
- `common/runtime/msconnector_runtime.c`
- `common/docs/transaction-phase-contract.md`
- `common/docs/transaction-phase-contract.de.md`
- `reports/audits/change-records/CR-20261130-b5-companion-exhaustion-diagnostics.md`
- `reports/audits/change-records/CR-20261130-b5-companion-exhaustion-diagnostics.de.md`

## Commands executed

Run ID `b5-companion-20261130`; libModSecurity `v3.0.17` with bundled PCRE2
from the Codex cache (verified with `ldd`); Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Command | Result |
| --- | --- |
| gcc and clang, `-std=c17`/`-std=c23`, `-Wall -Wextra -Werror -c common/runtime/msconnector_runtime.c` | passed |
| Framework `transaction_phase_runtime_companion_test.c`, run-private copy with B5 assertions, against this tree | B5 assertions passed (see below); the run then stopped at the known `test_strict_profile_admission_is_fail_closed` assertion |
| Unmodified test against master `48407429` | the same assertion fails at the same line (pre-existing, also reported in #469) |
| Both variants without that one pre-existing call | base: exit 0, no warning line; candidate: exit 0, `B5 pending stats ok`, `B5 total stats ok`, exactly two warning lines |
| `EngineResponseLimits.test_native_response_transport_precommit_release_and_reuse` (`ON_DEMAND_TESTS=1`) against this tree | passed |
| `rtk make check-remaining-connectors-c-standards` | passed (c17, c23, c2y) |
| `rtk make check-common-security-contract check-common-sdk-contract` | passed |
| `run-active-tests.py --group common` | passed |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | passed |

The B5 assertions cover the following:
- The pending-limit rejection and a second rejection within one second give
  `pending_limit_rejections=2` but only one line.
- After a pause longer than one second, 128 claimed sessions plus one handoff
  give `limit=total`, `occupied=128/128`, `total_limit_rejections=1` and
  `suppressed=1`.
- Stats report the occupancy before and after the sessions are cancelled.

Observed lines:

```text
msconnector warning: response companion capacity exhausted: limit=pending pending=64/64 occupied=64/128 pending_limit_rejections=1 total_limit_rejections=0 suppressed=0
msconnector warning: response companion capacity exhausted: limit=total pending=0/64 occupied=128/128 pending_limit_rejections=2 total_limit_rejections=1 suppressed=1
```

## Security impact

Admission stays fail-closed with the same error. The log line contains only
counts and capacities. Rate limiting keeps an overload from turning into a
flood of log lines.

## Runtime evidence

Local Common Runtime with real libModSecurity and real companion handoffs and
claims, as listed above. No host (Envoy or Traefik) traffic was run.

## Known limitations

- The capacities (64 pending, 128 total, 144 MRC1 workers) are unchanged and
  not configurable.
- The counters are per registry and per process, and they reset on restart.
- The warning goes to `stderr` regardless of `use_error_log`.

## Remaining risks

Sustained slow responses can still exhaust the fixed capacity. This change
makes the condition visible but does not prevent it.

## Checks not run and rationale

- The B5 assertions are not yet part of the Framework test. They need a
  Framework change after this Parent API is on `master`.
- No Envoy or Traefik host traffic; local Sonar is suspended at the operator's
  direction.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull request
CI, review and the SonarQube Cloud Quality Gate are read back on the pull
request; this record makes no claim about them.
