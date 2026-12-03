# Change Record: CR-20261202-b10-parser-fuzz-ci

**Language:** English | [Deutsch](CR-20261202-b10-parser-fuzz-ci.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-b10-parser-fuzz-ci |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

Review item B10 asked for fuzzers for the SPOP payloads, the Traefik engine
protocol and the HTTP authorization parser, and for the header fuzzer to run
daily. The daily header fuzz run exists since #476. Framework #218 adds the
three parser targets; this change runs them every day in Parent CI and
documents both fuzz targets.

## Acceptance criteria

- `fuzz-common.yml` has a second job `connector-parser-fuzz` that:
  1. sets up the canonical Python with `check-latest: false` and verifies the
     interpreter contract;
  2. runs `make setup-dev`;
  3. provisions the pinned libModSecurity with `make prepare-runtime-components`;
  4. runs `make check-connector-parser-fuzz` with `ON_DEMAND_TESTS=1` and
     `FUZZ_SECONDS=60`.
- The job runs on the existing daily schedule and on manual dispatch, with
  read-only permissions and a 60-minute timeout.
- `docs/testing-and-evidence.md` and `.de.md` list both fuzz targets, the
  libModSecurity requirement and the result boundary.

## Implementation decision and rationale

- The provisioning steps match `common-runtime-concurrency.yml` (#482) and the
  Framework action: default verified run root, snapshot, and
  `ALLOW_RUNTIME_BUILDS`/`ALLOW_RUNTIME_DOWNLOADS`.
- The workflow name becomes "Common and connector parser fuzzing". The
  existing header fuzz job is unchanged.
- The failure output shows only the runner's summary lines and sanitizer
  `ERROR`/`SUMMARY` lines. The full log stays in the run's temporary
  directory.

## Changed files

- `.github/workflows/fuzz-common.yml`
- `docs/testing-and-evidence.md`
- `docs/testing-and-evidence.de.md`
- `reports/audits/change-records/CR-20261202-b10-parser-fuzz-ci.md`
- `reports/audits/change-records/CR-20261202-b10-parser-fuzz-ci.de.md`

## Commands executed

Run ID `b10-parser-fuzz-ci-20261202`, Framework `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654`.

| Command | Result |
| --- | --- |
| `make check-connector-parser-fuzz ON_DEMAND_TESTS=1 FUZZ_SECONDS=20` with `TEST_ROOT` set to Framework #218 (run `b10-fuzzers-20261202`) | passed for all three targets |
| `rtk make check-ci-security-contract` | passed |
| `lint_workflows.py` (actionlint + ShellCheck), `zizmor --offline .github/workflows/fuzz-common.yml` | passed, no findings |
| `run-active-tests.py` with the `lint.yml` groups | passed |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | passed |

## Security impact

None on product behavior. The job adds daily sanitizer-backed fuzzing of
three network-facing parsers. Permissions stay `contents: read`, and the
checkout does not persist credentials.

## Runtime evidence

None from this repository. The local fuzz evidence is recorded in Framework
#218.

## Known limitations

- The new job needs Framework #218 and #215 pinned. Until then it fails on
  its scheduled run, because the target and the Python job entry are missing.
  Pull request CI does not run this workflow.
- Each run builds libModSecurity.

## Remaining risks

Short campaigns (60 s per target per day) can miss deep parser defects.

## Checks not run and rationale

- The job has not run on GitHub, because it depends on the Framework pin.
- `check-python-version-contract` lists the job only after Framework #215 is
  pinned.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull request
CI, review and the SonarQube Cloud Quality Gate are read back on the pull
request; this record makes no claim about them.
