# Change Record: CR-20261204-b2-remove-stale-core-evidence

**Language:** English | [Deutsch](CR-20261204-b2-remove-stale-core-evidence.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261204-b2-remove-stale-core-evidence |
| Date (UTC) | 2026-12-04 |
| Base revision | `8ab5f1e3125ee7a2a2ae8c4271a46f3485b9f22a` |

## Motivation and problem statement

Review item B2: `reports/current/readiness.md` and
`reports/current/core-completion.md` (EN/DE) quoted `PASS` results of the
selected-core run of 2026-07-12 (evidence revision `e16e7f1`). `common/` and
`connectors/` changed after it, so the reports carried `status=stale`. Readers
still saw six rows of `PASS` for sources that no longer exist in that form. The
operator decided not to rerun the core for now and to delete the stale
evidence.

## Acceptance criteria

- `reports/current/core-completion.md` and its German companion are removed;
  the reports index links the revision that still contains them.
- The readiness report states that no selected-core run is on record, shows
  `NOT EXECUTED` for every connector and keeps its claim boundary.
- The readiness stamp reads `status=none`. `check-readiness-evidence.py`
  accepts it only without core completion reports and without a `PASS` table
  cell, and still requires both core completion reports for a stamp with an
  evidence revision.
- The repository concept no longer cites the removed run as a current
  statement.

## Implementation decision and rationale

- The readiness report stays: the Framework claim checks, the connector guides
  and the reports index rely on it as the current status authority.
- `status=none` makes the absence of evidence explicit and machine-checked, so
  a later edit cannot reintroduce a `PASS` without a stamp and a core
  completion report.
- The Framework checks `check-no-crs-doc-consistency` and
  `check-remaining-connectors-claim-policy`, which `make lint` runs, required
  the core completion pair. They learned the no-run mode in a separate
  Framework change (`CR-20261204-b2-readiness-without-core-run` in the
  Framework). This pull request inherits that Framework revision from `master`
  through the dedicated submodule update and changes no gitlink.
- `scripts/generate_repository_organization_inventory.py` still maps historical
  six-connector report names to `reports/current/core-completion.md`. It is a
  migration inventory generator that no check or workflow runs; its Framework
  test fixtures expect that mapping, so it stays unchanged.
- `make check-six-connector-core-completion` stays: it validates the finalized
  artifacts of a future run.

## Changed files

- `reports/current/core-completion.md`, `reports/current/core-completion.de.md`
  (deleted)
- `reports/current/readiness.md`, `reports/current/readiness.de.md`
- `reports/README.md`, `reports/README.de.md`
- `docs/repository-concept.md`, `docs/repository-concept.de.md`
- `ci/tools/check-readiness-evidence.py`
- `reports/audits/change-records/CR-20261204-b2-remove-stale-core-evidence.md`
  (EN/DE)

## Commands executed

- `python -P ci/tools/check-readiness-evidence.py`: ok.
- The same check against temporary copies outside the checkout: `status=none`
  with core completion reports, `status=none` with a `PASS` cell, a stale stamp
  without core completion reports and a missing German stamp each fail; the
  previous `master` layout still passes.
- With the Framework change: `make check-no-crs-doc-consistency` and
  `make check-remaining-connectors-claim-policy` pass for this branch and for
  `master`. With the previous Framework, `check-no-crs-doc-consistency` fails on
  this branch because the core completion report is missing.
- Further checks: see the pull request; this record lists only commands that
  ran.

## Security impact

No product, CI permission or security check change. The readiness report no
longer suggests a runtime result for current sources; the stamp check still
rejects any `PASS` without recorded evidence.

## Runtime evidence

None; the operator deferred a new selected-core run.

## Known limitations

Until a new run, the repository has no current runtime evidence for the
selected core. Source contracts, unit tests and CI builds remain the current
evidence.

## Remaining risks

A future run must add the core completion pair again and stamp both reports
with its evidence revision; the checks enforce this.

## Checks not run and rationale

- Selected-core run with real servers: deferred by the operator.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped diff was reviewed file by file before the commit. Pull request CI,
review and the SonarQube Cloud Quality Gate are read back on the pull request;
this record makes no claim about them.
