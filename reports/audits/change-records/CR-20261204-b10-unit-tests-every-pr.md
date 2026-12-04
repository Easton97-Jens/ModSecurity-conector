# Change Record: CR-20261204-b10-unit-tests-every-pr

**Language:** English | [Deutsch](CR-20261204-b10-unit-tests-every-pr.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261204-b10-unit-tests-every-pr |
| Date (UTC) | 2026-12-04 |
| Base revision | `017ba7ff6c94a99f6de7ee336976613bd44bda01` |

## Motivation and problem statement

Review item B10 noted that the Common and connector unit tests, the
concurrency benchmark and the ThreadSanitizer run start only weekly and for
pull requests that touch the listed paths. A pull request that changes other
connector code, the pinned Framework or build files does not start them, even
though the tests link Common and connector sources and run in a few minutes.

## Acceptance criteria

- `common-runtime-concurrency.yml` runs on every pull request, with no path
  filter; the weekly schedule and manual dispatch stay.
- Job, steps, permissions and pinned actions stay unchanged.
- The Common README (EN/DE) states the new trigger.

## Implementation decision and rationale

- The job took about seven minutes on #505: six for the pinned libModSecurity
  build, 33 seconds for the unit tests (plain and ASan/UBSan) and nine seconds
  for the benchmark and ThreadSanitizer. It runs in parallel with the longer
  runtime jobs, so running it on every pull request does not lengthen CI.
- Removing the path filter is simpler and harder to get wrong than splitting
  the unit tests into a second job or workflow with a duplicated provisioning
  step. A path list would also have to grow with every new test.
- The concurrency group with `cancel-in-progress` keeps one run per branch.

## Changed files

- `.github/workflows/common-runtime-concurrency.yml`
- `common/README.md`
- `common/README.de.md`
- `reports/audits/change-records/CR-20261204-b10-unit-tests-every-pr.md`
- `reports/audits/change-records/CR-20261204-b10-unit-tests-every-pr.de.md`

## Commands executed

- `actionlint` and `zizmor --offline` on the workflow: pass, no findings.
- `make check-ci-security-contract check-bilingual-docs check-doc-links
  check-repository-architecture`: pass.
- `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check`,
  `git diff --check`: pass.
- `make check-python-version-contract`, which lists this workflow's job,
  fails on a shell quote in `reusable-five-connectors-profile.yml`, a file this
  change does not touch.

## Security impact

None on product behavior. The workflow keeps `permissions: {}` at the top
level, `contents: read` for the job, pinned actions and
`persist-credentials: false`. More pull requests now run the sanitizer and
ThreadSanitizer builds.

## Runtime evidence

None; this changes when an existing CI job runs.

## Known limitations

- Connector paths that only the Framework's on-demand tests cover (Framework
  item F1) stay outside this workflow.

## Remaining risks

The job adds runner minutes to every pull request; a failure in the
libModSecurity provisioning now blocks any pull request, not only Common ones.

## Checks not run and rationale

- The workflow has not run on GitHub yet; it runs on this pull request.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.
