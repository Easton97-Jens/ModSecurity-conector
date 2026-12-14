# Compile the Common runtime as separate modules

**Language** | [Deutsch](CR-20261212-b9-runtime-modules.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-b9-runtime-modules |
| UTC date | 2026-12-12 |
| Parent base revision | (set at PR creation) |

## Motivation and problem statement

Review item B9, second part: `common/runtime/msconnector_runtime.c` had grown to 5,218 lines and compiled as one translation unit. The change splits it into a main file (the private-directory check and the 21 helpers that modules share) and eight separately compiled modules — `msconnector_runtime_config.c`, `_engine`, `_events`, `_transaction`, `_response`, `_host_action`, `_companion`, `_completion` — with a shared private header `msconnector_runtime_internal.h`. Every function keeps its text and its source order; the expanded text of the split is byte-identical to the former single file except that 37 functions lose `static` and gain hidden-visibility prototypes (`MSCONNECTOR_RUNTIME_INTERNAL`), so they stay out of connector dynamic symbol tables.

Framework #279 teaches the layout first; this change is the Parent flip. The submodule pin moves to the Framework commit that reads both layouts.

## Affected components and security boundaries

The Common runtime serves every connector: native decisions, event integrity, response-companion capability lifetime, body-limit rejection, trusted provenance, and the transaction contract. The split changes no behavior — same functions in the same order — but keeps one boundary explicit: the shared functions are internal to the runtime modules, and the public surface (`msconnector_runtime.h`) is unchanged. A broken split (module listed but absent, present but unlisted, private header missing, empty file) fails closed in the Framework reader and in the Parent builds.

## Acceptance criteria

- All 231 former function bodies are byte-identical to `master` (verified by a normalized line-by-line diff, 4,725 lines, only `static` removed on shared definitions).
- Per-file compilation is clean under gcc and clang with `-Wall -Wextra -Werror -Wconversion -Wmissing-prototypes -Wshadow`.
- `readelf` on the compiled objects shows the default-visible symbol set identical to the single-file object; the 37 shared names are hidden and `nm -D` of a built connector module shows none of them.
- Every consumer build compiles each unit: Common unit tests (plain and ASan), runtime concurrency and TSan, the HAProxy SPOA agent, the lighttpd patched module and stock sidecar, both Envoy binaries, and both Traefik binaries.
- Framework #279 gives byte-identical test results against Parent `master` and this layout.

## Alternatives considered

- Keep the single translation unit: this would not resolve B9.
- A unity build in the Parent (one file including the modules): this would hide the module interface from the compiler and from SonarQube Cloud and would not produce separately compiled objects.
- Moving shared helpers into the private header as `static inline`: this would duplicate code in every module and grow the header.

## Implementation decision

- `common/runtime/`: the slim main file, eight modules, and `msconnector_runtime_internal.h` (feature macros, includes, size macros, internal types, the visibility macro, and the 37 shared prototypes grouped by defining module).
- `common/tests/run-unit-tests.sh` and `run-runtime-concurrency.sh`: compile the runtime through the `msconnector_runtime*.c` glob.
- `connectors/haproxy/Makefile`: `RESPONSE_COMPANION_SRCS` names the nine translation units.
- `connectors/lighttpd/build/build_module.sh`: one object per runtime unit; `build_stock_sidecar.sh`: the glob plus the private header in the source receipt.
- `connectors/{envoy,traefik}/SOURCE_MAP.json` and `docs/repository-concept.*.md`: name the runtime units.
- The configuration reference examples keep their `common/runtime/msconnector_runtime.c` source labels: the label names the runtime's parser surface, which the Framework reader expands from the same prefix in both layouts.

## Changed files and tests

- `common/runtime/msconnector_runtime.c` (slimmed) and eight new modules plus `msconnector_runtime_internal.h`
- `common/tests/run-unit-tests.sh`, `common/tests/run-runtime-concurrency.sh`
- `connectors/haproxy/Makefile`, `connectors/lighttpd/build/build_module.sh`, `connectors/lighttpd/build/build_stock_sidecar.sh`
- `connectors/{envoy,lighttpd,traefik}/SOURCE_MAP.json`, `docs/repository-concept.md`, `docs/repository-concept.de.md`
- `reports/audits/change-records/CR-20261212-b9-runtime-modules(.de).md`
- Regenerated generated files (inventory bindings, test archive, test selection) after the submodule pin moves.

## Commands and results

| Command | Exit code | Concise result | Run ID |
| --- | --- | --- | --- |
| gcc/clang per-file compile of all nine units with `-Wmissing-prototypes -Wshadow` | 0 | 18 objects, no warnings | `b9rt` (`obj/`) |
| `readelf -sW` original object vs. module objects | 0 | default-visible symbols identical; 37 hidden | `b9rt` (`sym-*.txt`) |
| `MODE=all common/tests/run-unit-tests.sh` | 0 | plain and ASan pass; SPOP 77 cases, Traefik 60 cases | `b9rt` (`unit.log`) |
| `common/tests/run-runtime-concurrency.sh` | 0 | PASS incl. TSan, no data race | `b9rt` (`conc.log`) |
| HAProxy SPOA, lighttpd module/sidecar, Envoy ext_proc + ext_authz, Traefik connector + engine service builds | 0 | all built with zero warnings | `b9rt` (`build-*.log`) |
| `nm -D` of the built lighttpd module | 0 | none of the 37 shared names exported | `b9rt` |
| Framework 87 test files against this layout | 1 | identical to Parent `master` (44 OK / same 43 environmental failures) | `b9rt` (`fwtest/verify-new`) |

## Security impact

None at runtime: the same functions in the same order. Hidden visibility removes the shared functions from connector dynamic symbol tables, which strictly narrows the callable surface of deployed artifacts. A broken split fails closed in the Framework reader and the Parent builds.

## Documentation and runtime evidence

`docs/repository-concept.*.md` and the connector source maps name the runtime units. No host runtime run took place; the builds and the Common unit/concurrency suites cover the compiled behavior.

## Checks not run

- The SonarQube Cloud native capture runs on this PR's CI with the module layout.
- Host runtime runs with lighttpd or HAProxy.

## Limitations and residual risk

- The sealed Traefik i12 capture contract and the Envoy i12 inventory pin content digests of the current runtime file; both are regenerated by their capture pipelines in a follow-up (documented in the Framework change record).
- clang `-std=c2y` still rejects the glibc `O_WRONLY` macro in per-file compilation, as on `master` (pre-existing, low).

## Final diff and review status

The diff is the mechanical split plus the consumer build updates. Framework #279 verifies both layouts byte-identically; the submodule pin in this PR points at the Framework commit that accepts both.
