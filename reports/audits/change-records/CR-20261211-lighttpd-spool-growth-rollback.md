# Change Record: CR-20261211-lighttpd-spool-growth-rollback

**Language:** English | [Deutsch](CR-20261211-lighttpd-spool-growth-rollback.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261211-lighttpd-spool-growth-rollback |
| Date (UTC) | 2026-12-11 |
| Base revision | `931d778a64ec7ccf150bd1039a210e6883a63f9d` |

## Motivation and problem statement

The Stock sidecar's B7 request-spool growth could allocate disk blocks on an
already open spool and then fail its post-allocation free-space or deadline
check. The old rollback closed only a newly opened descriptor. An existing
grown spool could therefore remain allocated while its new blocks were absent
from the shared reservation count until exchange cleanup.

## Acceptance criteria

- After any unsuccessful allocation attempt, no grown spool remains open with
  uncharged blocks.
- The old shared reservation is released exactly once when that exchange's
  spool is discarded.
- Successful request framing and the existing spool-limit behavior continue to
  pass their component contracts.

## Implementation decision and rationale

Mark the allocation attempt immediately before `posix_fallocate()`. If that
attempt later fails, close the descriptor even when it existed before growth,
clear the descriptor and exchange reservation, and subtract its old charge
under the existing budget lock. Closing the entire spool is necessary because
the failed post-check cannot safely distinguish the newly allocated extent
from the previous one. The exchange is already failing on this path.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- This English/German Change Record pair.

## Commands executed

- Built the Stock sidecar from the changed source with its pinned SDK: PASS.
- A run-private C harness first reserves one byte, grows the same spool past
  one allocation block, and forces the post-allocation filesystem check to
  fail. The unmodified base exited 96 with the descriptor still open; the
  changed source exited 0 with descriptor closed and budget zero. Both builds
  used C17 with `-Wall -Wextra -Werror`.
- Ran the pinned Framework Stock sidecar contract suite against the changed
  source: 75 tests, 74 PASS, one environment skip. The skipped service-UID
  case requires a mapped non-root UID/GID absent from this container.
- `git diff --check`: PASS before this record was filled.

## Security impact

The rollback now restores the shared disk-budget invariant after a failed
growth. No framing, authentication, or rule-decision policy changes. The
normal exchange cleanup still closes a successful spool.

## Runtime evidence

The red/green harness exercises the production C helper with a real temporary
spool and an injected post-allocation stat failure. The Framework loopback
suite exercises the C sidecar. Neither is a qualified Stock lighttpd host run.

## Known limitations

The service-UID case remains skipped locally because only UID 0 is mapped.
The official Stock real-host runner still requires an independent operator
attestation of the exact host/sidecar artifacts.

## Remaining risks

The injected failure is a run-private regression harness rather than a
versioned Framework test. A future regression could reintroduce the bug
unless the contract suite gains this specific failure-path case.

## Checks not run and rationale

The official Stock host qualification and the service-UID test were not run to
PASS for the reasons above. PR CI, review, and SonarQube Cloud results will be
recorded only after those checks have actually completed.

## Final diff and review status

The scoped source diff was reviewed; this record describes observed local
checks only. The pull request and its final head checks are still pending.
