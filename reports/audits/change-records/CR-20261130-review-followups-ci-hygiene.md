# Change Record: CR-20261130-review-followups-ci-hygiene

**Language:** English | [Deutsch](CR-20261130-review-followups-ci-hygiene.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261130-review-followups-ci-hygiene |
| Date (UTC) | 2026-11-30 |
| Base revision | `0c8252d118b40afe680eab7f5cc88913568b8ba7` |

## Motivation and problem statement

A repository review listed follow-ups B1 to B11. B1 (parallel Common
transactions, #471), the root Apache-2.0 `LICENSE` (#467) and the separate
pending and live companion budgets (#469) are already on `master`. This change
takes the bounded, Parent-only parts of the remaining items:

- `msconnector_runtime_destroy()` discarded the result of closing the event log,
  so a failed final close went unnoticed.
- 26 workflow jobs that run on a runner had no `timeout-minutes` (B11).
- The Dependabot `pip` entry pointed to `/`, where no pip manifest exists; the
  only one is `ci/requirements/sonar-coverage.txt` (B11).
- The Common HTTP header fuzz workflow ran only on manual dispatch (B10).
- Two internal network addresses were versioned in `AGENTS.md`, the Sonar
  policy and the EN/DE Sonar analysis guide (B8).
- The Traefik guide did not say that a trusted client copy of
  `X-Forwarded-Uri` decides the URI that ModSecurity inspects (B4, documentation
  part).

## Acceptance criteria

- A non-zero `fclose()` result in `msconnector_runtime_destroy()` writes one
  `msconnector warning:` line with `strerror(errno)` to `stderr`; destruction
  otherwise continues unchanged.
- Every runner job in `.github/workflows/` has `timeout-minutes`. Reusable
  workflow calls keep their timeouts in the called workflow.
- The Dependabot `pip` entry scans `/ci`, whose `requirements/` child directory
  holds the pip manifest.
- `fuzz-common.yml` also runs daily on the default branch; manual dispatch and
  the existing 5-minute job timeout remain.
- No versioned file outside `modules/` contains a `192.168.x.y` address.
- The Traefik guide (EN/DE) names the URI-selection order, the `400` answer for
  an invalid present field and the risk of `trustForwardHeader: true`.

## Implementation decision and rationale

- Destruction has no error channel, so the event-log close failure is reported
  on `stderr` in the same `msconnector warning:` form as the existing optional
  late Safe event-log warning. Each event write is already flushed; the new
  line covers only a failing final close.
- Timeouts are three to five times the longest of the last three successful
  runs per job (structure jobs: 30 or 45 minutes; security scans: 10 to 45
  minutes; submodule validation: 45 minutes). Jobs that call a reusable
  workflow cannot carry `timeout-minutes` and are unchanged.
- Dependabot uses `/ci` instead of `/ci/requirements`: in the child
  directory the file path contains `requirements` and is recognized as a pip
  manifest by name, not only by its content.
- The fuzz schedule (`23 4 * * *`) reuses the existing job unchanged.
- The internal addresses are replaced by a neutral description; the starter
  `/usr/local/bin/sonar-with-env` holds the host address locally. Path
  literals such as `/var/tmp/codex/ModSecurity-conector` stay, because the
  configtest driver contract and `sonar-native-security.yml` use them
  functionally.
- B4 code change deferred: Traefik forwardAuth sends only its endpoint in the
  request line, so a fallback to the request line would inspect the wrong URI.
  Removing the `X-Original-Uri` fallback would change Framework tests that send
  that field and needs a separate Framework change.

## Changed files

- `common/runtime/msconnector_runtime.c`
- `.github/dependabot.yml`
- `.github/workflows/ci-security-codeql.yml`
- `.github/workflows/ci-security-osv.yml`
- `.github/workflows/ci-security-scorecard.yml`
- `.github/workflows/ci-security-secrets.yml`
- `.github/workflows/ci-security-workflow-lint.yml`
- `.github/workflows/fuzz-common.yml`
- `.github/workflows/protocol-contract.yml`
- `.github/workflows/test-apache.yml`
- `.github/workflows/test-common.yml`
- `.github/workflows/test-full-smoke-sequential.yml`
- `.github/workflows/test-haproxy.yml`
- `.github/workflows/test-lighttpd.yml`
- `.github/workflows/test-nginx.yml`
- `.github/workflows/test-traefik.yml`
- `.github/workflows/update-submodules.yml`
- `AGENTS.md`
- `.codex/context/sonarqube-policy.md`
- `docs/sonarqube-analysis.md`
- `docs/sonarqube-analysis.de.md`
- `connectors/traefik/README.md`
- `connectors/traefik/README.de.md`
- `reports/audits/change-records/CR-20261130-review-followups-ci-hygiene.md`
- `reports/audits/change-records/CR-20261130-review-followups-ci-hygiene.de.md`

## Commands executed

All commands ran from a task worktree with run-private `TMPDIR` and
`RUNNER_TEMP` below `/var/tmp/codex/ModSecurity-conector/runs/followups-b1-b11-20261130`
and Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Command | Result |
| --- | --- |
| `gcc` and `clang`, `-std=c17` and `-std=c23`, `-Wall -Wextra -Werror -c common/runtime/msconnector_runtime.c` with libModSecurity `v3.0.17` headers | passed, no diagnostics |
| `rtk make check-ci-security-contract` (before and after the workflow changes) | passed |
| `lint_workflows.py` (pinned actionlint `1.7.12` with ShellCheck, all workflows) | passed |
| `zizmor --offline .github/workflows/` (pinned run-private tool) | passed, no findings |
| `run-active-tests.py --group supply-chain` | passed |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | passed |
| `ci/tools/new-change-record.py check` | passed (structure only) |
| `git diff --check` | passed |

## Security impact

- The event-log change adds an operator-visible warning; no request decision,
  event content or file permission changes.
- Job timeouts bound runner time for hung jobs; no permission, trigger, action
  pin or check selection changes, except the added daily fuzz trigger, which
  keeps `permissions: {}` at workflow level and `contents: read` for the job.
- Removing the addresses reduces internal network information in the public
  repository. The Sonar procedure itself is unchanged.
- The Traefik text documents an existing trust boundary; service behavior is
  unchanged.

## Runtime evidence

None. The changed runtime path runs only when closing the event log fails at
destruction; this was not provoked. No host, connector or workflow run was
executed for this change.

## Known limitations

- The `fclose()` warning path is compiled but not exercised.
- Timeout values are derived from recent successful run durations; a slower
  runner may need higher values.
- The daily fuzz run reports failures only through the GitHub workflow status.
- Open review items that this change does not cover: B1 benchmark with 1 to N
  threads and a ThreadSanitizer CI run; B2 HEAD-bound readiness evidence and
  the failing weekly five-connector No-CRS baseline (lighttpd and HAProxy jobs);
  B3 SPDX headers and modification notices; B4 configurable trusted URI
  headers (Parent and Framework); B5 configurable companion capacity, metric
  and rate-limited log line; B7 note in the lighttpd example guide; B9
  generated reports as release artifacts and removal of PR checklists (open
  #462 and #463); B10 Common runtime and parser unit tests and SPOP, Traefik
  protocol and authorization HTTP parser fuzzers; B11 split of the SPOP
  runtime.

## Remaining risks

A timeout that is too tight can fail a slow but healthy run; the chosen
margins make this unlikely. Dependabot detection of the pip manifest is
verified only after the change reaches the default branch.

## Checks not run and rationale

- Local Sonar remains suspended at the operator's direction.
- No libModSecurity link test, host test or connector matrix: the only product
  code change is a destruction-time diagnostic.
- The new schedule and Dependabot path can only run on GitHub after merge.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. All local
checks listed above passed. Pull request CI, review and the SonarQube Cloud
Quality Gate are read back on the pull request; this record makes no claim
about them.
