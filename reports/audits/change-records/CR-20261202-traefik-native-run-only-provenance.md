# Change Record: CR-20261202-traefik-native-run-only-provenance

**Language:** English | [Deutsch](CR-20261202-traefik-native-run-only-provenance.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-traefik-native-run-only-provenance |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

The native Traefik service could not attach an operator run identity to genuine Common phase-completion and cleanup events. The full trusted-provenance API also requires independently known case and connection identifiers, which this service does not possess. A run identity must not fabricate those facts.

## Acceptance criteria

Accept optional operator `--run-id` with 1–128 ASCII characters from `[A-Za-z0-9._:-]`; reject missing, empty, invalid, overlong or duplicate values and check-only usage. Copy the run identity before P1. Preserve existing behavior without it and preserve the full trusted-provenance contract. Real phase and cleanup events must omit unknown case/connection identifiers; forged request metadata must not replace the operator value.

## Implementation decision and rationale

Add `msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id` as a narrow Common API. It validates and deep-copies only the run token before native P1; existing complete provenance still requires all three identifiers. Event population copies case/connection fields only when present. Traefik accepts `--run-id` only for `--serve`, validates it before startup, copies it into service storage and uses the new API. No protocol or rule-decision semantics change. The existing Traefik README pair now states the current Framework runtime pin `TRAEFIK_VERSION=3.7.17`.

## Changed files

- `common/runtime/msconnector_runtime.c`
- `common/runtime/msconnector_runtime.h`
- `connectors/traefik/src/traefik_engine_service.c`
- `common/README.md`
- `common/README.de.md`
- `connectors/traefik/src/README.md`
- `connectors/traefik/src/README.de.md`
- `connectors/traefik/README.md`
- `connectors/traefik/README.de.md`
- This EN/DE Change Record pair. Persistent reusable C regressions belong to the separate Framework task, not this Parent commit.

## Commands executed

- `rtk bypass env BUILD_ROOT=... MODSECURITY_INCLUDE_DIR=... MODSECURITY_LIB_DIR=... sh connectors/traefik/build/build-engine-service.sh`: passed, real C17 `-Wall -Wextra -Werror` build and C++ engine link.
- Task-private C17 CLI harness `native-provenance-tests/engine_cli_test`: passed token boundaries, invalid encodings, duplicate/missing values, legacy omission and check-only rejection.
- Task-private actual-libmodsecurity C lifecycle harness `native-provenance-tests/run_only_test`: passed invalid run IDs, unchanged full-provenance rejection, maximum token, copied run identity, real P1–P4 and cleanup, forged-header isolation and legacy behavior.
- `rtk bypass env ... make framework-native-selftest NATIVE_TEST_TARGET=traefik-engine` with Framework `e828ee130968fecd8e4be6b76f7591d6dbcb84b5`: passed, specialist native service tests on the dirty Parent candidate.
- Current Framework `event_record_violation`, `sanitized_event` and `json_schema_errors` on all nine actual Common event rows: passed; unknown transport identifiers remain absent.
- First native-test launch stopped before test execution because the output directory was missing; the second stopped because the explicit short socket parent was omitted. Corrected invocation passed.

- Existing focused Common provenance and Traefik service/shutdown modules: **18/18 passed**, including prior full-provenance and deep-copy negative controls.

- `make check-bilingual-docs check-doc-links`: passed after materializing the unchanged exact pinned Framework `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` in the isolated Parent; bilingual, repository-path and link checks passed. The first run failed on missing links because that worktree submodule was uninitialized.
- `ci/tools/new-change-record.py check`: passed (structure only).
- `git diff --check`: passed.

The 3 December merge candidate normally integrates Parent master `7c498c19b16e280bb7973491a25339b2e3f56f49` (SPDX headers and report governance) into PR #487. On source merge `265766d0a5a0e2e6e3ffa2bc695318ec33fbfb39`, the explicitly bound Framework `b9d8d8b6ccbda35c49a1744f426f3c0a8069bd11` focused provenance/engine contract modules passed **19/19**, the fresh C17 warning-clean engine build passed, plain Common capacity/parser units passed, and `python3 -P ci/tools/spdx-headers.py --check` passed. The first focused invocation stopped before tests because its explicit profile was absent; the corrected `CONNECTOR_TEST_PROFILE=h1`, `ON_DEMAND_TESTS=1` invocation passed. Build, temporary and log files remain outside the checkout. After materializing the unchanged Parent-tracked Framework `3d7ac0666e924a1cb36118b3efa6a1e93e48c3be`, `make check-bilingual-docs check-doc-links` with explicit PR Framework test root, `ci/tools/new-change-record.py check`, `ci/tools/generate-connector-config-reference.py --check` and `git diff --check` passed. No Framework commit/ref, gitlink or MRTS checkout was changed.

The subsequent upstream Parent #497 merge uses `5e2199dc84c2848bf05251307acdb6b2c4b9a441` and updates only the Framework gitlink, its lock and 22 registered workflow projections from `3d7ac066` to `5e2dfc17`. MRTS remains pinned to `488e75388d917615feecab91650c3278b9c78b1e`; no Common/Traefik product source changes are introduced by this second base merge. On source merge `53ecb4b416fbb9c6c38b0737add4ae61c50d402c`, the focused 19 tests, candidate contract, native pin/projection `--check`, SPDX and EN/DE/path/link checks passed again. The first synchronizer call correctly rejected `common.sh` outside its allowed runner temporary root; the corrected call used the exact Git-extracted data blob under `RUNNER_TEMP` and passed.

Parent master advanced again through the automated #498 commit `f823be9541d053afcb82980caba2ecdd8ab89de7`. Its 24 changed paths already project the officially merged Framework `1b8a0905ea503240e471d5acece7e90890d4cfdf` into the gitlink, lock and 22 registered workflows; MRTS remains unchanged. This inherited integration obviates a duplicate Chat07 gitlink PR. The normal source merge `a0ef8c069e105c60cf8b3e3fb72cae5375a8159a` changes no Common/Traefik product bytes relative to the prior tested source merge. With the exact official Framework pin as test root, all 19 focused tests, the native projection check and candidate contract, SPDX, bilingual/path/link and generated configuration-reference checks passed. No fresh full-matrix or current-candidate host qualification is inferred.

## Security impact

Only operator command input can set the trusted run token. BEGIN data and HTTP headers remain untrusted request metadata and cannot override it. Bounded validation rejects whitespace, controls, non-ASCII and path syntax. No case or physical connection identity is inferred. Existing full provenance, error handling, socket isolation and rule decisions retain their contract.

## Runtime evidence

Private evidence is under `/var/tmp/codex/ModSecurity-conector/runs/t07-resume-20261202/native-provenance-tests/`; production build under `native-provenance-build/`. The direct Common lifecycle executes real libmodsecurity v3.0.17 and a non-disruptive P4 rule, producing P1/P2/P3/P4 phase-completion and final native/contract cleanup events with `run_id=operator-run-1` after the caller token is mutated. This is engine/service-level evidence, not a hosted Traefik canonical acceptance result.

## Known limitations

Run-only metadata does not establish a transport case, physical downstream connection, stream identity or connection reuse. Real host/client probes must supply those independent facts. A positive non-disruptive rule match still needs its separate audit-to-request correlation. The progressive Traefik route gains no precommit P4 deny capability.

## Remaining risks

Parent PR #487 is published; its earlier head `fefe862a96ab0cbbc47c64c67950212f8cd1f8cc` passed 22/22 hosted workflows, all six required contexts and three explicit SonarCloud project Quality Gates with zero new open/confirmed issues and zero new hotspots. Those observations do not qualify a later merge candidate. The normal current-base merge is local and unpushed at this record update; new exact-head hosted CI/SonarCloud and final merge approval checks remain mandatory. No master merge is claimed.

The observed host receipts on Parent `b11289710eeac443f8b71b03eb2726d0004a19b1` / Framework `b9d8d8b6ccbda35c49a1744f426f3c0a8069bd11` remain historical: selected canonical Native H1 11/11, classic MRC1 H1 6/6, Native TLS-H2 22/22, MSC2 forwardAuth TLS-H2 8/8 and three CRS-H1 controls with separate Parent attestation. The current master merge changes 168 Common/Traefik source blobs only through SPDX prefixes; exact prefix normalization reproduces their old bytes, while 44 other files are unchanged. This source comparison is not a new host execution and does not relabel old receipts as current-head runtime acceptance. Full matrix/production readiness, the generic hostruntime evidence object and direct terminal ACK reception remain outside this scoped API proof.

## Checks not run and rationale

Local Sonar CLI/hooks are suspended by the explicit user instruction. No broad connector matrix, sanitizers or unrelated default inventory expansion was run. External jsonschema is unavailable; the repository-native schema validator was used instead.

## Final diff and review status

Source diff reviewed for token bounds, lifetime, unchanged omitted-input behavior, preserved complete-provenance validation and absent unknown identity fields. Documentation is maintained as EN/DE pairs. Documentation, Change Record and diff checks passed. Independent read-only security review found no material issue. The existing passing cleanup sink-failure regression covers the same run-gated cleanup path, preserves the IO failure and prevents repeated native Free. The current local merge candidate preserves the existing published PR scope and upstream SPDX/report rules. Final current-head CI and merge disposition are recorded only after their authoritative results exist.
