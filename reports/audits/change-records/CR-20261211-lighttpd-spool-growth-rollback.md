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

After the dedicated Framework pin update, the Parent native Sonar workflow
also failed before scanning: it selected `/var/tmp/codex/ModSecurity-conector`
while the Framework now admits native CI outputs only below its private
`TEST_STORAGE_ROOT` (or `RUNNER_TEMP`). The same SDK-step failure appeared on
Parent `master` and this pull request.

## Acceptance criteria

- After any unsuccessful allocation attempt, no grown spool remains open with
  uncharged blocks.
- The old shared reservation is released exactly once when that exchange's
  spool is discarded.
- Successful request framing and the existing spool-limit behavior continue to
  pass their component contracts.
- The native CI SDK and analysis jobs use a private, canonical storage child
  selected by the same-run producer receipt, without relaxing the Framework
  path validator.

## Implementation decision and rationale

Mark the allocation attempt immediately before `posix_fallocate()`. If that
attempt later fails, close the descriptor even when it existed before growth,
clear the descriptor and exchange reservation, and subtract its old charge
under the existing budget lock. Closing the entire spool is necessary because
the failed post-check cannot safely distinguish the newly allocated extent
from the previous one. The exchange is already failing on this path.

The SDK step now selects a private `native-ci-storage` child of the runner's
temporary directory and publishes the exact native root as an output. The
analysis and report steps set the same storage root and consume that output.
Runner context is used only at step scope, where GitHub Actions permits it.

## Changed files

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `.github/workflows/sonar-native-security.yml`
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
- Re-ran that suite after the Framework master pin update on this PR head:
  75 tests, 74 PASS, one service-UID environment skip, 0 failures.
- The native CI SDK step on both Parent master and the first PR head failed
  with `native CI root must be a canonical private external project child`.
  `actionlint` and a direct call to the Framework's `external_root()` using
  the new private-child layout passed locally. The hosted SDK and target
  analysis must still run on the next PR head.
- `git diff --check`: PASS before this record was filled.

## Security impact

The rollback now restores the shared disk-budget invariant after a failed
growth. No framing, authentication, or rule-decision policy changes. The
normal exchange cleanup still closes a successful spool.
The workflow keeps the Framework's private-root check and SDK provenance
handoff intact. It changes only where task-owned native analysis data lives.

## Runtime evidence

The red/green harness exercises the production C helper with a real temporary
spool and an injected post-allocation stat failure. The Framework loopback
suite exercises the C sidecar. Neither is a qualified Stock lighttpd host run.
The native Sonar workflow correction has a local path-contract check, not yet
a successful hosted SDK or scanner run on its changed head.

## Known limitations

The service-UID case remains skipped locally because only UID 0 is mapped.
The official Stock real-host runner still requires an independent operator
attestation of the exact host/sidecar artifacts.
The hosted native Sonar workflow remains unverified until the updated PR head
finishes its SDK and per-target Quality Gates.

## Remaining risks

The injected failure is a run-private regression harness rather than a
versioned Framework test. A future regression could reintroduce the bug
unless the contract suite gains this specific failure-path case.
The native SDK and scanner jobs run on separate hosted runners; their selected
absolute storage root must remain compatible with the same-run artifact
transfer. The new path is checked locally and awaits hosted confirmation.

## Checks not run and rationale

The official Stock host qualification and the service-UID test were not run to
PASS for the reasons above. PR CI, review, and SonarQube Cloud results will be
recorded only after those checks have actually completed.

## Final diff and review status

The scoped source diff was reviewed; this record describes observed local
checks only. Pull request #521 is open; its checks must be repeated on the
forthcoming workflow-fix head before any integration.
