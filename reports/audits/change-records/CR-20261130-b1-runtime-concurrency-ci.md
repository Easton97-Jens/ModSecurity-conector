# Change Record: CR-20261130-b1-runtime-concurrency-ci

**Language:** English | [Deutsch](CR-20261130-b1-runtime-concurrency-ci.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261130-b1-runtime-concurrency-ci |
| Date (UTC) | 2026-11-30 |
| Base revision | `763757393d7ad60d4fc048bf5552a0821222d773` |

## Motivation and problem statement

Review item B1: #471 removed the process-wide engine lock. The review asked for
a 1-to-N-thread benchmark and a ThreadSanitizer run in CI, so that a returning
global lock or a data race on the shared runtime and event chain becomes
visible. Until now the only parallel check was the deterministic Framework
overlap probe. Per the user's decision, tests for Common code live in the
Parent next to the code.

## Acceptance criteria

- `common/tests/runtime_concurrency_bench.c` runs complete transactions on one
  shared runtime with real libModSecurity. The mix is allowed with a response
  body, a P1 URI block and a P2 body block. It covers 1 to N threads after
  one unmeasured warm-up round. Each thread count prints one JSON line with
  errors, throughput and speedup. Any unexpected decision fails the run.
- `common/tests/run-runtime-concurrency.sh` does the following:
  - builds an optimized binary and a `-fsanitize=thread` binary;
  - writes the JSONL event log;
  - verifies its hash chain and event count;
  - fails on any ThreadSanitizer report.
- `make test-common-runtime-concurrency` runs both builds.
- `.github/workflows/common-runtime-concurrency.yml` provisions the pinned
  libModSecurity and runs the target on four threads. It runs weekly, on manual
  dispatch and for pull requests that change `common/`.

## Implementation decision and rationale

- The harness uses only the public Common Runtime API and a test-local
  transaction profile with every phase direct. It includes no connector code,
  so `check-repository-architecture` keeps `common/` host-neutral.
- Throughput is reported in the step summary, not asserted: shared CI runners
  vary too much for a stable threshold.
- ThreadSanitizer runs the same harness with up to four threads and the event
  log enabled. The libModSecurity build is not instrumented, so races inside
  libModSecurity are out of scope.
- The workflow follows the Framework action pattern:
  1. `setup-python` from `.python-version` with `check-latest: false`;
  2. the interpreter contract;
  3. `make setup-dev`;
  4. `make prepare-runtime-components` with `RUNTIME_COMPONENT_TARGET=shared`
     and a snapshot, so the build never uses a system libModSecurity.
- The runner step `sysctl vm.mmap_rnd_bits=28` is the upstream remedy for
  ThreadSanitizer mapping failures on high-entropy ASLR runners.
- The job must be listed in the Framework Python version contract (Framework
  PR #215). Parent `lint.yml` groups already pass with the current pin.

## Changed files

- `common/tests/runtime_concurrency_bench.c` (new)
- `common/tests/run-runtime-concurrency.sh` (new)
- `Makefile`
- `.github/workflows/common-runtime-concurrency.yml` (new)
- `common/README.md`
- `common/README.de.md`
- `reports/audits/change-records/CR-20261130-b1-runtime-concurrency-ci.md`
- `reports/audits/change-records/CR-20261130-b1-runtime-concurrency-ci.de.md`

## Commands executed

Run ID `b1-concurrency-20261130`, libModSecurity `v3.0.17` with bundled PCRE2
from the Codex cache, gcc and clang on a 16-CPU host.

| Command | Result |
| --- | --- |
| `MODE=bench THREADS=8 TRANSACTIONS=600 sh common/tests/run-runtime-concurrency.sh` (before warm-up) | exit 0; speedup 1.82 (2 threads), 3.74 (4), plateau about 12k–14k transactions/s; 14400 linked events |
| `MODE=tsan THREADS=4 TSAN_TRANSACTIONS=60` | exit 0, no ThreadSanitizer report, 400 linked events |
| Mutation: event lock removed in a run-private copy, same TSan run | exit 66, `ThreadSanitizer: data race … in emit_integrity_chained_event_locked` |
| `THREADS=4 rtk make test-common-runtime-concurrency` (final, with warm-up) | exit 0; bench speedup 1.95 (2), 2.81 (3), 2.61 (4); TSan no race; chains of 2200 and 440 events; step summary written |
| `shellcheck common/tests/run-runtime-concurrency.sh` | passed |
| `rtk make check-repository-architecture` (after removing the connector include) | passed |
| SonarQube Cloud findings `shell:S131`, `shell:S7679` (2) and `c:S1764` from the first pull request run | fixed in a follow-up commit |
| `rtk make check-ci-security-contract` | passed |
| `lint_workflows.py`, `zizmor --offline` on the new workflow | passed, no findings |
| `run-active-tests.py --check` and the `lint.yml` groups (inventory, supply-chain, common, protocol) | passed (23 executions) |
| `rtk make check-python-version-contract` | the new job is reported as unlisted until Framework #215 is pinned. A second message about `reusable-five-connectors-profile.yml` line 254 also appears on unchanged `master` |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | see final section |

## Security impact

None on product behavior. The ThreadSanitizer run detects the class of
regression that B1 removed (shared runtime state without synchronization), as
the mutation check shows.

## Runtime evidence

Local Common Runtime with real libModSecurity, concurrent transactions and the
event log, as listed above. No host, connector or CRS traffic. The benchmark is
not host or CRS performance evidence.

## Known limitations

- libModSecurity itself is not instrumented by ThreadSanitizer.
- CI throughput is informational; no speedup threshold fails the job.
- The workflow builds libModSecurity on each run (no cache), which takes
  several minutes.

## Remaining risks

Races that need more than four threads or longer runs may stay undetected.

## Checks not run and rationale

- The workflow has not run on GitHub yet; it runs on this pull request.
- The full Python version contract needs Framework #215 pinned.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull request
CI, review and the SonarQube Cloud Quality Gate are read back on the pull
request; this record makes no claim about them.
