# Change Record: CR-20261203-b11-spop-runtime-split

**Language:** English | [Deutsch](CR-20261203-b11-spop-runtime-split.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-b11-spop-runtime-split |
| Date (UTC) | 2026-12-03 |
| Base revision | `d53dff08949dcf5e73bbd01fad951eea8438b589` |

## Motivation and problem statement

Review item B11: `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
had 6154 lines. Wire codec, NOTIFY parsing, configuration, decision log,
transaction cache, owner queue, native bridge, connection handling and agent
start-up all lived in one file, which made review and navigation hard.

## Acceptance criteria

- The runtime is split by responsibility into thirteen private parts
  `connectors/haproxy/src/haproxy_spop_runtime_<area>.h`. Each part is a
  contiguous slice of the original file in its original order, plus a header
  comment.
- `haproxy_spop_diagnostic_runtime.c` keeps the includes, includes the parts
  in a fixed order and keeps the command line. The agent stays one
  translation unit; no function changes its linkage.
- The preprocessed source (`gcc -E -P`) and the compiled object are identical
  before and after the split.
- The SPOA runtime rebuilds when a part changes.
- `SOURCE_MAP.json`, `ORIGIN.md`/`.de.md` and `src/README.md`/`.de.md` name
  the parts. The generated configuration inventory names the part that holds
  the configuration parser.

## Implementation decision and rationale

- One translation unit with included parts keeps all functions `static`.
  Separate translation units would need exported declarations for the
  functions that white-box tests and Framework contracts call.
- The parts use `.h`: the SonarQube Cloud C/C++ analysis indexes `.c` and `.h`
  only, so `.inc` parts would drop about 5000 lines from analysis, and `.c`
  parts would be compiled standalone by tools that scan all `.c` files.
- The parts have no include guards: each is a slice that is valid only at its
  include position, and a header comment says so.
- A one-shot tool cut the file at thirteen unique anchor lines and checked the
  round trip before it wrote anything. The tool is not part of the repository.
- The Framework reads the runtime through the includes (Framework PR #226,
  change record `CR-20261203-b11-spop-runtime-reader`). Until the bot pin brings
  that Framework revision, Framework source contracts read only the main
  file.
- Follow-up: SonarQube Cloud treats the moved code as new. In `master` the
  log-injection finding `csecurity:S5145` in `config_set()` was resolved as a
  false positive on the old file; the resolution does not follow the move.
  The retired-key diagnostic now prints a constant that names the three
  retired keys instead of echoing the caller's `key`. This is the only
  intended difference from the cut.

## Changed files

- `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
- `connectors/haproxy/src/haproxy_spop_runtime_*.h` (13 new files)
- `connectors/haproxy/Makefile`
- `connectors/haproxy/SOURCE_MAP.json`
- `connectors/haproxy/ORIGIN.md`
- `connectors/haproxy/ORIGIN.de.md`
- `connectors/haproxy/src/README.md`
- `connectors/haproxy/src/README.de.md`
- `reports/connector-configuration-inventory.json` (generated)
- `reports/audits/change-records/CR-20261203-b11-spop-runtime-split.md`
- `reports/audits/change-records/CR-20261203-b11-spop-runtime-split.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| One-shot split tool with round-trip check; its 5 self-tests (include order, mismatch aborts before writing, rollback on write failure, foreign temporary file kept, existing part not overwritten) | PASS |
| `gcc -E -P` of the runtime with the flags of `build-spoa-runtime`, on the base revision and on this branch | identical preprocessed output (9170 lines) |
| `make -C connectors/haproxy build-spoa-runtime` with the pinned libModSecurity, on the base revision and on this branch | PASS without warnings; runtime objects identical after `objcopy --strip-debug -R .comment` (debug data holds the checkout path) |
| `make check-connector-parser-fuzz` with `ON_DEMAND_TESTS=1` and the Framework branch | PASS; the SPOP payload target ran 692252 inputs in 30 s and reports the functions in their part files |
| `ci/tools/generate-connector-config-reference.py`, its `--check` and `check-connector-config-reference.py` with the Framework branch | 30 `source_file` entries now name `haproxy_spop_runtime_config.h`; both checks PASS |
| Active test runner `--check` with the Framework branch | PASS |
| `make check-repository-architecture`, `check-bilingual-docs`, `check-doc-links`, `ci/tools/new-change-record.py check`, `ci/tools/spdx-headers.py --check` | PASS |
| Framework HAProxy contract selection (`ON_DEMAND_TESTS=1`, 535 tests) with Framework PR #226, on the base revision and on this branch | the same 48 failing tests on both |
| Same selection on this branch with a local, unpushed simulation of the bot pin to #226 | 37 failing tests, each also failing with Framework `master` on the unsplit Parent; the other 11 are workflow contracts that need the pin |

## Security impact

None on product behavior: apart from the retired-key diagnostic, the
compiler sees the same token stream. That diagnostic still rejects the three
retired keys with `-1`; its text names them as constants and no longer echoes
the caller's key.

## Runtime evidence

No new host traffic. The identical object of the cut and the Framework source
contracts show that the runtime behavior is unchanged apart from the
retired-key diagnostic text. After that follow-up, `build-spoa-runtime`
passed without warnings, `check-haproxy-common-adoption.py` and the
configuration reference `--check` passed, and the HAProxy configuration and
Sonar reliability test modules showed the same five failures as `master`.

## Known limitations

- The parts depend on their order: each part needs the definitions of the
  parts before it. The header comment and `src/README.md` say this.
- `capabilities.json` and the example configurations still name the main file
  as the runtime source; it remains the entry point.

## Remaining risks

A later edit can move code into the wrong part. The parts are still one
translation unit, so this affects readability, not behavior.

## Checks not run and rationale

- Live HAProxy runs: the compiled object is unchanged, so no host run was
  repeated.
- Framework source contracts with the currently pinned Framework: they read
  only the main file and are expected to fail until the bot pin brings the
  Framework change. This pull request stays red until then.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.
