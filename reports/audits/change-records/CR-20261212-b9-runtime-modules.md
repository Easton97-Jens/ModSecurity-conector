# Change Record: CR-20261212-b9-runtime-modules

**Language:** English | [Deutsch](CR-20261212-b9-runtime-modules.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-b9-runtime-modules |
| Date (UTC) | 2026-12-12 |
| Base revision | `5de01ac998aed9419a5693b574d1495b8d518723` |

## Motivation and problem statement

Review item B9, second part: `common/runtime/msconnector_runtime.c` had grown to 5,218 lines and compiled as one translation unit. The change splits it into a main file (the private directory check and the 21 helpers that modules share) and eight separately compiled modules — `msconnector_runtime_config.c`, `_engine`, `_events`, `_transaction`, `_response`, `_host_action`, `_companion`, `_completion` — with a shared private header `msconnector_runtime_internal.h`. Every function keeps its text and its source order; the expanded text of the split is byte-identical to the former single file except that 37 functions lose `static` and gain hidden-visibility prototypes (`MSCONNECTOR_RUNTIME_INTERNAL`), so they stay out of connector dynamic symbol tables. Framework #279/#291/#296 teach both layouts first; the submodule pin on this branch is current on master.

The change affects the shared runtime used by every connector: native decisions, event integrity, response-companion capability lifetime, body-limit rejection, trusted provenance, and the transaction contract. The public surface (`msconnector_runtime.h`) is unchanged; shared functions stay internal to the runtime modules, and a broken split (module listed but absent, present but unlisted, private header missing, empty file) fails closed in the Framework reader and the Parent builds.

## Acceptance criteria

All 231 former function bodies are byte-identical to the pre-split file (normalized line diff, 4,725 lines; only `static` removed on shared definitions). Per-file compilation is clean under gcc and clang with `-Wall -Wextra -Werror -Wconversion -Wmissing-prototypes -Wshadow`. The default-visible symbol set of the compiled objects is identical to the single-file object; `nm -D` of a built connector module exports none of the 37 shared names. Every consumer build compiles each unit, and the Framework tests give byte-identical results against the single-file Parent and this layout.

## Implementation decision and rationale

The main file keeps the private directory check and the 21 shared helpers; the modules carry the configuration parser, engine callbacks and lifecycle, event emission, transaction begin/contract/request body, response observation, host actions, the response-companion registry, and completion. `msconnector_runtime_internal.h` holds the feature macros, includes, size macros, internal types, the visibility macro, and the 37 shared prototypes grouped by defining module. Consumer builds compile every unit: the Common unit test and concurrency scripts use the `msconnector_runtime*.c` glob, the HAProxy Makefile names the nine units in `RESPONSE_COMPANION_SRCS`, and the lighttpd module build produces one object per unit while the stock sidecar adds the private header to its source receipt. Source maps and the repository concept name the runtime units; the configuration reference examples keep their runtime source labels. Hidden visibility keeps the shared functions out of connector dynamic symbol tables, which strictly narrows the callable surface of deployed artifacts; the alternatives (single unit, unity build, `static inline` helpers in the header) would not resolve B9 or would duplicate code.

## Changed files

- `common/runtime/msconnector_runtime.c` (slimmed) and the eight new modules plus `msconnector_runtime_internal.h`.
- `common/tests/run-unit-tests.sh` and `common/tests/run-runtime-concurrency.sh`.
- `connectors/haproxy/Makefile`, `connectors/lighttpd/build/build_module.sh`, `connectors/lighttpd/build/build_stock_sidecar.sh`.
- `connectors/envoy/SOURCE_MAP.json`, `connectors/lighttpd/SOURCE_MAP.json`, `connectors/traefik/SOURCE_MAP.json`, `docs/repository-concept.md`, `docs/repository-concept.de.md`.
- `reports/audits/change-records/CR-20261212-b9-runtime-modules.md` and `.de.md`.

## Commands executed

Per-file gcc/clang compilation of all nine units with `-Wmissing-prototypes -Wshadow` produced 18 warning-free objects. `readelf` over the original and module objects shows identical default-visible symbols with the 37 shared names hidden. `MODE=all common/tests/run-unit-tests.sh` passes plain and ASan (SPOP 77 cases, Traefik 60 cases); `run-runtime-concurrency.sh` passes including TSan with no data race. HAProxy SPOA, the lighttpd module and stock sidecar, both Envoy binaries and both Traefik binaries build with zero warnings, and `nm -D` of the built lighttpd module shows no shared-name export. The Framework suite gives byte-identical results against both Parent layouts (44/87 files with the same environmental failures). Evidence under `/var/tmp/codex/ModSecurity-conector/runs/b9rt` (run ID `b9rt`).

## Security impact

None at runtime: the same functions in the same order. Hidden visibility removes the shared functions from connector dynamic symbol tables and thereby narrows the callable surface of deployed artifacts. A broken split fails closed in the Framework reader and the Parent builds.

## Runtime evidence

The Common unit, concurrency and TSan runs and the six connector builds listed above are the runtime evidence for this change. No host runtime run took place; builds and suites cover the compiled behavior. Raw logs live under `/var/tmp/codex/ModSecurity-conector/runs/b9rt` (unit, conc, build-*, sym-*, obj/).

## Known limitations

The sealed Traefik i12 capture contract and the Envoy i12 inventory pin content digests of the current runtime file; both need a regeneration pass by their capture pipelines after this change. clang with `-std=c2y` still rejects the glibc `O_WRONLY` macro in per-file compilation, as on `master` (pre-existing, low).

## Remaining risks

The module list in the main file is the single source of the build order; the Framework reader fails closed on every mismatch, so a future module addition that skips the list is caught by CI. The capture and inventory pins listed above remain drifted until their regeneration run.

## Checks not run and rationale

The SonarQube Cloud native capture runs on this PR's CI with the module layout and is not duplicated locally. Host runtime runs with lighttpd or HAProxy were not executed; the builds and the Common suites cover the compiled behavior.

## Final diff and review status

The diff is the mechanical split plus the consumer build updates; the submodule pin on this branch is current on master (#561/#562). Framework #279/#291/#296 verify both layouts byte-identically.
