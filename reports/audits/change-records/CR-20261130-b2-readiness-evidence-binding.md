# Change Record: CR-20261130-b2-readiness-evidence-binding

**Language:** English | [Deutsch](CR-20261130-b2-readiness-evidence-binding.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261130-b2-readiness-evidence-binding |
| Date (UTC) | 2026-11-30 |
| Base revision | `48407429d730f151bf299dff368f668a658bd5f7` |

## Motivation and problem statement

Review item B2: `reports/current/readiness.md` and `core-completion.md` report
PASS for all six hosts from run
`six-connectors-core-final-20260712T164725Z-e16e7f1`. Since that evidence
revision, 100 commits changed `common/` or `connectors/`, but the reports did
not say so. Nothing prevented a reader from taking the PASS rows as evidence
for the current `master`.

## Acceptance criteria

- The four current reports (`readiness` and `core-completion`, EN/DE) carry
  one identical machine-readable stamp with the evidence revision, the
  `common/` and `connectors/` tree IDs at that revision, and `status=stale`.
- Each report shows the run, the full evidence revision with date, and a
  visible stale status; the readiness core column names `e16e7f1`.
- `ci/tools/check-readiness-evidence.py` fails when a stamp is missing,
  duplicated or differs between reports, when `status=stale` lacks the visible
  status, and when `status=current` no longer matches the checked-out `common/`
  or `connectors/` tree.
- `lint.yml` runs the check on every pull request and push.

## Implementation decision and rationale

- The check compares Git tree IDs of `HEAD:common` and `HEAD:connectors` with
  the recorded IDs. These IDs exist in the shallow `actions/checkout` clone used
  by `lint.yml`, so no history fetch is needed.
- Once a product change lands while `status=current`, the next pull request
  must either record a new evidence run or switch to `status=stale`. This is the
  "replace or mark as outdated" rule of B2 without a generated report.
- The recorded tree IDs are `56db71e31774a0d90ecdebb6bbe6e4ab928d8637`
  (`common/`) and `a502e5560254a552d02540ab82c591f02a8a9954` (`connectors/`) at
  `e16e7f1ac5bb43e087f5edde88ce4f4f9ffd3edf`.
- A scheduled six-host core run is not added here: the selected core needs
  patched hosts and the protected NGINX runners. The weekly five-host No-CRS
  workflow `all-connectors-no-crs.yml` remains the regular `master` runtime
  signal; its lighttpd failure is fixed in a separate Framework change.

## Changed files

- `ci/tools/check-readiness-evidence.py` (new)
- `.github/workflows/lint.yml`
- `reports/current/readiness.md`
- `reports/current/readiness.de.md`
- `reports/current/core-completion.md`
- `reports/current/core-completion.de.md`
- `reports/audits/change-records/CR-20261130-b2-readiness-evidence-binding.md`
- `reports/audits/change-records/CR-20261130-b2-readiness-evidence-binding.de.md`

## Commands executed

Run ID `b2-readiness-20261130`, Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Command | Result |
| --- | --- |
| `python3 -I ci/tools/check-readiness-evidence.py` on the worktree | exit 0 (`status=stale`) |
| Scenario repository: shipped stale stamp / current with matching trees / current after a `common/` change / stale without visible status / differing stamps / missing stamp | exit 0 / 0 / 1 / 2 / 1 / 2 as intended |
| `git rev-list --count e16e7f1..48407429 -- common connectors` | 100 |
| `rtk make check-ci-security-contract` | passed |
| `lint_workflows.py` (actionlint + ShellCheck), `zizmor --offline .github/workflows/lint.yml` | passed, no findings |
| `run-active-tests.py --group supply-chain` | passed |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | passed |
| `rtk make check-remaining-connectors-claim-policy` | passed |
| `rtk make check-six-connector-core-completion` | not executable: requires `NO_CRS_RUN_ID` and the raw run artifacts |
| `ci/tools/new-change-record.py check`, `git diff --check` | passed |

## Security impact

None on product behavior. The change prevents outdated runtime evidence from
being presented as current.

## Runtime evidence

None collected. The change marks existing evidence as stale; it does not add or
replace runtime evidence.

## Known limitations

- The check binds evidence to whole `common/` and `connectors/` trees; a
  documentation-only change inside these directories also invalidates
  `status=current`.
- Recording a new run still requires a person or agent to update the stamp.

## Remaining risks

The PASS rows stay visible for the stale revision. Readers who skip the status
table could still misread them.

## Checks not run and rationale

- `check-six-connector-core-completion`: needs the raw artifacts of an
  evidence run, which do not exist for the current revision.
- No new core run: out of scope for this change.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull request
CI, review and the SonarQube Cloud Quality Gate are read back on the pull
request; this record makes no claim about them.
