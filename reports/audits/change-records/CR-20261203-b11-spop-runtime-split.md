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
- The initial mechanical split preserves preprocessed source (`gcc -E -P`)
  and compiled object identity. A subsequent diagnostic fix uses only fixed
  text when rejecting removed body-limit options; rejection stays unchanged.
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
- The removed-option diagnostic lists the three retired names in a fixed
  literal. It no longer interpolates the configuration key into stderr. The
  exact-key guards and rejection return remain unchanged.
- A one-shot tool cut the file at thirteen unique anchor lines and checked the
  round trip before it wrote anything. The tool is not part of the repository.
- The Framework reads the runtime through the includes (Framework PR #226,
  change record `CR-20261203-b11-spop-runtime-reader`). Parent master
  `5e2199dc84c2848bf05251307acdb6b2c4b9a441` brings the pin to Framework
  `5e2dfc171db9b382b40ca764aff9ff19c7bcd256`; this branch merges that master
  forward without rewriting the existing split or diagnostic fix.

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

The initial split checks below predate the fixed diagnostic and master update.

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

The following checks ran after the fixed diagnostic change with explicit
Framework `5e2dfc17` and the isolated Parent source:

| Command | Result |
| --- | --- |
| Run-private compiled `config_set()` behavioral harness | PASS: seven controls; removed-option rejection, unknown/injected keys and legitimate delegate |
| `python -m unittest` for `test_haproxy_spop_config_security_contract`, `test_haproxy_spop_resource_limits_contract`, `test_haproxy_spop_runtime_source` with `ON_DEMAND_TESTS=1` | 14 tests, 13 PASS, 1 skipped because no runtime binary was selected |
| `rtk bypass make check-haproxy-common-adoption check-connector-config-reference PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0` with explicit Python/Framework paths | PASS; 21 generated files current |
| `rtk bypass make check-bilingual-docs check-doc-links` with explicit Python/Framework paths; `new-change-record.py check`; `git diff --check` | PASS; Change Record check covers structure only |

After merging Parent master `5e2199dc` (pin `5e2dfc17`), the same focused
Framework selection again ran 14 tests (13 PASS, 1 runtime-binary skip).
Common-adoption, configuration-reference (21 generated files), C-standard
wiring, bilingual documentation, path references, doc links and Change Record
structure checks passed. The repository-native `build-spoa-runtime` passed
with `-std=c17 -O2 -Wall -Wextra -Werror -pthread` and pinned libModSecurity
3.0.17. Its library SHA256 was
`6968328f9f1b8346a214f7f067cdeb21d26869e2a54df0dd8763835d1ce1ab41`.
No built runtime was started. Expanding all 13 unique private includes and
restoring only the intended diagnostic yielded 37,985 identical lexical
tokens against current master. The master gitlink and workflow projections
were preserved; the final diff remains 23 files in total, including the
existing Change Record pair.

## Security impact

The initial split preserves the compiler token stream. The later fix for
`csecurity:S5145` emits a trusted literal when rejecting `request-body-limit`,
`response-body-limit` or `body-limit-action`. The existing exact comparisons
already restricted that branch to these three names; arbitrary injected text
could not match it. Removing the key argument also removes the ambiguous
configuration-input-to-log flow. All three options remain rejected.

## Runtime evidence

No new host traffic. Object identity applies to the initial mechanical split.
For the diagnostic fix, an extracted actual `config_set()` compiled with
`-std=c17 -Wall -Wextra -Werror` rejected all three removed options with the
fixed diagnostic, rejected three unknown/CR/LF-injected keys without output,
and accepted a legitimate endpoint through its delegate. The delegates were
stubbed; this focused check does not qualify a full native runtime.

## Known limitations

- The parts depend on their order: each part needs the definitions of the
  parts before it. The header comment and `src/README.md` say this.
- `capabilities.json` and the example configurations still name the main file
  as the runtime source; it remains the entry point.

## Remaining risks

A later edit can move code into the wrong part. The parts are still one
translation unit, so this affects readability, not behavior.

## Checks not run and rationale

- Live HAProxy runs: this follow-up changes only a rejected-option diagnostic;
  no host run was repeated. Object identity was established before this fix.
- Current-head CI and Cloud gates after the master update remain pending.
  Local checks use the pinned Framework runtime reader; the original
  single-file-parser failure on pin `3d7ac066` is historical.
- Local Sonar is suspended at the operator's direction; SonarQube Cloud on the
  pull request applies.

## Final diff and review status

The scoped Parent diff was reviewed file by file before the commit. Pull
request CI, review and the SonarQube Cloud Quality Gate are read back on the
pull request; this record makes no claim about them.
