# Change Record: CR-20261205-b9-spop-runtime-modules

**Language:** English | [Deutsch](CR-20261205-b9-spop-runtime-modules.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261205-b9-spop-runtime-modules |
| Date (UTC) | 2026-12-05 |
| Base revision | `a09efd0338b3bc7ce5f4fb1768979baba83ac1b8` |

## Motivation and problem statement

Review item B9: B11 split `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
into thirteen private parts (`haproxy_spop_runtime_<area>.h`), but the main
file still included them, so the runtime remained one translation unit of
about 6150 lines. The compiler, sanitizers and static analysis still saw one
unit, and every function stayed `static` to it. The review asked for real,
separately compiled modules.

## Acceptance criteria

- The twelve parts after `haproxy_spop_runtime_types.h` become modules
  `haproxy_spop_runtime_<area>.c` that compile on their own. The main file
  keeps only the command line and `main` (229 lines).
- A private header `haproxy_spop_runtime_internal.h` declares exactly what
  more than one file uses: macros, types, function prototypes and shared
  state. Everything else stays `static` in its module.
  `haproxy_spop_runtime_types.h` gets an include guard.
- The Makefile compiles each file separately and links the objects. The
  variable `SPOP_RUNTIME_SOURCES` lists the main file first and then each
  module once; the Framework reads it.
- Function bodies do not change. The Framework's expanded text of the module
  layout compiles as one translation unit.
- The SPOP payload unit test links the modules and calls the decoders through
  the private interface.
- `SOURCE_MAP.json`, `ORIGIN.md`/`.de.md`, `src/README.md`/`.de.md`, the
  example configurations and the generated configuration inventory name the
  modules.

## Implementation decision and rationale

- One shared private header instead of one header per module: the modules
  call each other in many directions (connections → production → owner queue
  → native bridge → decision log), and a single header keeps the shared
  surface in one reviewable place.
- Only names that another file uses lose `static`. The rest of a module
  keeps internal linkage, so a module still hides its helpers.
- The build order lives in one Makefile line. The Framework checks that it
  names exactly the modules on disk, so a forgotten module fails closed.
- The decoder unit test now links the modules instead of including the main
  file. This tests the decoders as the agent links them.
- The Framework learned the module layout first (Framework pull request
  #241, change record `CR-20261205-b9-spop-runtime-modules`), and the
  change reached this repository through the submodule update (#529,
  Framework `74c6c3f4`). This pull request changes no gitlink.

## Changed files

- `connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c`
- `connectors/haproxy/src/haproxy_spop_runtime_internal.h` (new)
- `connectors/haproxy/src/haproxy_spop_runtime_types.h` (include guard)
- `connectors/haproxy/src/haproxy_spop_runtime_*.c` (12 new modules; the 12
  former `.h` parts are removed)
- `connectors/haproxy/Makefile`
- `connectors/haproxy/tests/haproxy_spop_payload_test.c`
- `common/tests/run-unit-tests.sh`
- `connectors/haproxy/SOURCE_MAP.json`
- `connectors/haproxy/ORIGIN.md`, `connectors/haproxy/ORIGIN.de.md`
- `connectors/haproxy/src/README.md`, `connectors/haproxy/src/README.de.md`
- `examples/haproxy/spoe-spop/{all,off,safe,strict}/spoa-agent.conf` (comment)
- `reports/connector-configuration-inventory.json` (generated)
- `reports/audits/change-records/CR-20261205-b9-spop-runtime-modules.md`
- `reports/audits/change-records/CR-20261205-b9-spop-runtime-modules.de.md`

## Commands executed

All runs used the pinned libModSecurity on base `a09efd03` and Framework
`74c6c3f4` (the pin since #529). Raw logs are under the operator's local run directory
(`b9spop`).

| Command | Result |
| --- | --- |
| `make -C connectors/haproxy build-spoa-runtime` | PASS, no warnings |
| Each runtime file alone with gcc and clang, `-std=c17`, `-std=c23`, `-std=c2y`, `-Wall -Wextra -Werror` | 77 of 78 compile; clang `-std=c2y` rejects the glibc `O_WRONLY` octal macro in `haproxy_spop_runtime_support.c`. The single translation unit on `master` fails the same way. |
| `MODE=all common/tests/run-unit-tests.sh` | PASS, plain and ASan; SPOP payload decoders 77 cases, 0 failed |
| Framework `connector_native_tests/run.py --target haproxy-spop-runtime` | native self-test `passed` |
| Framework `check-connector-parser-fuzz.sh`, `FUZZ_SECONDS=5` | PASS, three targets |
| `ci/tools/generate-connector-config-reference.py`, its `--check` and `check-connector-config-reference.py` | 30 `source_file` entries now name `haproxy_spop_runtime_config.c`; both checks PASS |
| `check-haproxy-common-adoption.py`, `check-repository-architecture.py` | PASS |
| `ci/tools/spdx-headers.py --check`, `ci/tools/new-change-record.py check` | PASS |
| 30 Framework SPOP test files with `ON_DEMAND_TESTS=1`, on this branch and on `master` | the same 20 files pass and the same 10 files fail with the same test cases on both |

## Security impact

None on product behavior: the function bodies are unchanged. Names that
several modules share now have external linkage inside the agent binary.
They are not exported from a library, and the agent does not load plug-ins,
so this adds no attack surface. The SPOP payload decoders keep their
sanitizer unit test.

## Runtime evidence

No new host traffic. The native self-test, the decoder unit test and the
parser fuzzer ran against the module build (see Commands executed).

## Known limitations

- `haproxy_spop_runtime_internal.h` is a broad private interface. Narrower
  per-module headers can follow when module boundaries settle.
- `capabilities.json` still names the main file as the runtime source; it
  remains the entry point.

## Remaining risks

A later change can add a module without adding it to `SPOP_RUNTIME_SOURCES`.
The Framework rejects such a layout, and the link fails without the module.

## Checks not run and rationale

- `check-haproxy-c-standards.sh`: blocked locally without provisioned
  HAProxy headers (it needs runtime downloads and builds). The per-file
  compilation above covers the runtime files; pull request CI runs the check.
- Ten Framework SPOP test files already fail on `master` with the same
  test cases. Eight check extracted self-tests or source strings that this
  repository no longer contains; two come from Framework #247 and wait for
  their pull request in this repository. None is related to this change.
- Live HAProxy runs: function bodies are unchanged and the native self-test
  passed.

## Final diff and review status

The scoped diff was reviewed file by file before the commit. Pull request CI,
review and the SonarQube Cloud Quality Gate are read back on the pull request;
this record makes no claim about them.
