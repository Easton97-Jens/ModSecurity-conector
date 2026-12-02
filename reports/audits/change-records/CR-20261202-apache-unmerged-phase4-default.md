# Change Record: CR-20261202-apache-unmerged-phase4-default

**Language:** English | [Deutsch](CR-20261202-apache-unmerged-phase4-default.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261202-apache-unmerged-phase4-default |
| Date (UTC) | 2026-12-02 |
| Base revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation and problem statement

Apache can use a directory configuration created by `msc_hook_create_config_directory` without invoking its merge hook. Common initialization preserves `MSCONNECTOR_PHASE4_MODE_UNSET` for inheritance. The native runtime previously compared that raw sentinel directly against `OFF`, `SAFE`, and `STRICT`; an omitted `modsecurity_phase4_mode` therefore bypassed the default `Off` branch and fell through to Safe late-intervention behavior.

## Acceptance criteria

Resolve an unmerged `UNSET` mode as `MSCONNECTOR_DEFAULT_PHASE4_MODE` (`OFF`) without mutating its source. Preserve explicit `OFF`/`SAFE`/`STRICT`, parent `SAFE`/`STRICT` inheritance and an explicit child `OFF`. Use the same effective mode for runtime decisions and event metadata. Compile the Apache sources and retain separate final-source host acceptance evidence.

## Implementation decision and rationale

Add the pure, const-input `msc_config_effective_phase4_mode` inline helper in `msc_config.h` and use it at all seven runtime reads in `mod_security3.c` and `msc_filters.c`. Only `UNSET` maps to the Common default. Parser assignment, configuration creation and Common merge semantics stay raw so an unset child can inherit its parent. Defaulting during configuration creation would incorrectly turn an unset child into an explicit `OFF` override.

## Changed files

`connectors/apache/src/msc_config.h`, `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c`, and this English/German Change Record pair. No Common, Framework, MRTS, gitlink, dependency or workflow file changes.

## Commands executed

Passed: `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Icommon/include -Iconnectors/apache/src <run>/phase4-default-regression.c common/src/config.c common/src/block_statuses.c common/src/http_status.c -o <run>/phase4-default-regression` and the resulting executable. The run-private regression covers nine expanded scenarios: unmerged default/no mutation; three explicit modes; two inherited modes; two explicit child overrides; merged default/source preservation. Passed: `rtk bypass bash <run>/run-compile-checks.sh`, which invokes the selected Framework `check-apache-c-standards.sh` against this Parent source using the pinned HTTPD/APR/libModSecurity headers; C17, C23 and c2y all compiled. `<run>` is `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/parent-default-phase4-validation`. Passed: `rtk bypass bash <run>/run-doc-checks.sh`: `ci/tools/new-change-record.py check`, `make check-bilingual-docs check-doc-links` (including repository path references), and `git diff --check`. The unpopulated worktree initially caused missing Framework link targets; checking out the exact Parent gitlink `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` locally without MRTS recursion resolved setup and the complete documentation gate passed.

## Security impact

The changed boundary is the response-body intervention policy and its bounded event metadata. Omitted configuration must select native `Off`; explicit/inherited `Safe` and `Strict` must retain their policy. The helper allocates nothing, changes no configuration and accepts only already-parsed internal configuration. Invalid values retain existing validation behavior. Local Sonar scanning is suspended by the direct user instruction; Cloud Quality Gate remains a separate delivery requirement.

## Runtime evidence

The pre-fix diagnostic host run at Parent `d056959c8c6ee7ff79d816ed6932481c0b58b963` showed no `modsecurity_phase4_mode` directive, a full 44-byte response and native `response_committed_safe`/`log_only` metadata instead of the expected native `Off` result. This motivates the fix and does not qualify the changed source. Fresh native build and H1/H2 host acceptance on the final Parent/Framework revision pair are delegated to the task coordinator and remain outstanding at this commit.

## Known limitations

The focused native regression uses the real Common initialization and merge implementation plus the production Apache mode resolver; it does not start HTTPD or execute a complete request. The compiler check proves source compilation with pinned headers, not successful host lifecycle or client transport behavior. The run-private regression is outside automatic default selection; persistent reusable regression ownership belongs to Framework.

## Remaining risks

Final-pair H1/H2/configuration host evidence, mandatory CI and Cloud Quality Gate must be evaluated before delivery readiness. No master integration is claimed.

## Checks not run and rationale

Full native host acceptance and CI/Cloud checks are coordinated after the Parent and Framework source revisions are frozen. Local Sonar scanning was not run because the user suspended it. Unrelated connectors, the frozen historical I12 campaign, sanitizers and broad matrices were not run for this bounded Apache default-mode correction.

## Final diff and review status

The diff is restricted to the three Apache source/header files and the paired Change Record. All runtime phase4 mode reads use the effective resolver; parser/create/merge source semantics are preserved. No push, pull request or merge was performed by this worker. Change Record structure, bilingual content/structure, repository path references, documentation links and final whitespace validation passed. Manual review confirmed the restricted scope and equivalent English/German facts. Final-source host acceptance is still required separately.
