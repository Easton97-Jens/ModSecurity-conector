# Change Record: CR-20261203-b5-b10-common-unit-tests

**Language:** English | [Deutsch](CR-20261203-b5-b10-common-unit-tests.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-b5-b10-common-unit-tests |
| Date (UTC) | 2026-12-03 |
| Base revision | `b409eb5e7519b3ca5c50f6a2f43ac63e9e395ee3` |

## Motivation and problem statement

Review item B5 added a warning line and two rejection counters for an
exhausted response companion registry (#479), but no test fills the registry
and checks them. Review item B10 asked for unit tests of the request parsers
next to the fuzzers; the Common authorization request parser had only fuzz
coverage (Framework #218, Parent #484).

## Acceptance criteria

- `common/tests/runtime_companion_capacity_test.c` fills one registry through
  the public Runtime API to its pending limit (64) and to its total limit
  (128). Each rejected handoff increments exactly one counter, keeps the live
  entries and writes one bounded warning line with the exact expected text.
- `common/tests/http_authorization_request_test.c` runs 30 table cases through
  the static parser chain of `common/runtime/http_authorization_service.c`:
  request line, header syntax, body framing, URI override, duplicate security
  headers and Host. Each case names the stage that must reject it, or none.
- `make test-common-unit` builds both tests against the pinned libModSecurity
  in a plain build and an ASan/UBSan build; any failure or sanitizer report
  fails the run. Outputs stay outside the checkout.
- The existing job `common-runtime-concurrency.yml:runtime-concurrency` runs
  the target before the benchmark.
- Each test fails when the behavior it guards is removed (mutation check).

## Implementation decision and rationale

- The tests live in the Parent next to the B1 harness, as decided for B10;
  the fuzzers stay in the Framework.
- The parser test includes the service source with a literal relative
  `#include`, so the static parser functions run unchanged. The Framework
  fuzzer uses an `AUTH_SOURCE` macro instead; the Common architecture check
  rejects non-literal include operands under `common/`.
- The capacity test uses a test-local transaction profile and a private work
  directory. It captures stderr through `dup2` to compare the warning line.
- A new step in the existing job reuses its libModSecurity provisioning. The
  Framework records only the job identity, so no Framework change is needed.

## Changed files

- `.github/workflows/common-runtime-concurrency.yml`
- `Makefile`
- `common/README.md`
- `common/README.de.md`
- `common/tests/run-unit-tests.sh`
- `common/tests/runtime_companion_capacity_test.c`
- `common/tests/http_authorization_request_test.c`
- `reports/audits/change-records/CR-20261203-b5-b10-common-unit-tests.md`
- `reports/audits/change-records/CR-20261203-b5-b10-common-unit-tests.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| `sh common/tests/run-unit-tests.sh` with the pinned libModSecurity prefix, GCC 15.2 | PASS: both tests in the plain and the ASan/UBSan build |
| `nm` on the ASan parser binary | ASan and UBSan runtime symbols present |
| Capacity test against two mutants of `msconnector_runtime.c` (warning line suppressed, total counter not incremented) | both fail |
| Parser test against three mutants of `http_authorization_service.c` (URI override without leading slash, chunked framing accepted, duplicate Host accepted) | all fail (1, 2 and 1 cases) |
| `make test-common-unit` | PASS (same result through the Make target) |
| `make check-repository-architecture`, `check-common-security-contract`, `check-ci-security-contract` | passed; a first run rejected the non-literal `#include AUTH_SOURCE`, fixed with the literal include |
| `shellcheck` on the runner, `actionlint` on the workflow | no findings |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `git diff --check` | passed |

The mutants were built with `-Wno-error=unused-function`, because the
chunked-framing mutant leaves a helper unused.

## Security impact

None on product behavior. The parser test pins fail-closed rejections of
request smuggling shapes (conflicting or unsupported framing, duplicate Host,
untrusted URI override); the capacity test pins the B5 diagnostics.

## Runtime evidence

Local Common Runtime and parser code with the real libModSecurity, no host,
connector or CRS traffic.

## Known limitations

- The parser test covers the Common authorization parser only. Unit tests for
  the Traefik engine protocol, the HAProxy SPOP payload and further runtime
  paths remain open under B10.
- The capacity limits are compile-time constants; a configurable capacity
  (B5) is not part of this change.

## Remaining risks

A parser change that keeps the 30 cases green can still change behavior for
inputs outside the table; the fuzzers cover that space.

## Checks not run and rationale

- The workflow step has not run on GitHub yet; it runs on this pull request.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.
