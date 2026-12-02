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

Add the pure, const-input `msc_config_effective_phase4_mode` inline helper in `msc_config.h`. Six runtime reads in `mod_security3.c` and `msc_filters.c` use the resolver. The seventh read is the direct committed-response Strict predicate `conf->common_config.phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT`. This predicate is equivalent to comparing the resolved mode with Strict because Common maps `UNSET` to `OFF`; it also preserves the pinned Framework's static contract. Only `UNSET` maps to the Common default. Parser assignment, configuration creation and Common merge semantics stay raw so an unset child can inherit its parent. Defaulting during configuration creation would incorrectly turn an unset child into an explicit `OFF` override.

CI exposed that the pinned Framework's native extraction fixture includes `mod_security3.h` and needs the resolver declaration through that header. Include `msc_config.h` there so the fixture and native code see the same inline helper. This follow-up corrects the header visibility and preserves the exact Strict predicate required by the pinned static oracle. The equivalence depends on Common's default remaining `OFF`.

## Changed files

`connectors/apache/src/msc_config.h`, `connectors/apache/src/mod_security3.h`, `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c`, and this English/German Change Record pair. No Common, Framework, MRTS, gitlink, dependency or workflow file changes.

## Commands executed

The following checks passed for the original Parent fix qualified as `05fc652ba9d047e24f1522e654bcbac0aa926feb`: `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Icommon/include -Iconnectors/apache/src <run>/phase4-default-regression.c common/src/config.c common/src/block_statuses.c common/src/http_status.c -o <run>/phase4-default-regression` and the resulting executable. The run-private regression covers nine expanded scenarios: unmerged default/no mutation; three explicit modes; two inherited modes; two explicit child overrides; merged default/source preservation. `rtk bypass bash <run>/run-compile-checks.sh` invoked the selected Framework `check-apache-c-standards.sh` using the pinned HTTPD/APR/libModSecurity headers; C17, C23 and c2y all compiled. `<run>` is `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/parent-default-phase4-validation`. `rtk bypass bash <run>/run-doc-checks.sh` passed `ci/tools/new-change-record.py check`, `make check-bilingual-docs check-doc-links` (including repository path references), and `git diff --check`. The unpopulated worktree initially caused missing Framework link targets; checking out the exact Parent gitlink `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` locally without MRTS recursion resolved setup. These prior results retain their source binding.

For the CI-follow-up candidate, the task coordinator ran the exact pinned Framework `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` checks with explicit isolated Connector/Framework/interpreter roots and external outputs: `make check-apache-common-adoption ON_DEMAND_TESTS=1` exited 0 (27 checker tests), `run-active-tests.py --group apache` exited 0, and `make check-apache-c17` exited 0. The direct native lifecycle fixture passed three tests. The active-group receipt is `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/ci-fixture-temp/apache-active.log`. These local results validate the CI remediation layer; final-revision host requalification remains separate.

## Security impact

The changed boundary is the response-body intervention policy and its bounded event metadata. Omitted configuration must select native `Off`; explicit/inherited `Safe` and `Strict` must retain their policy. The helper allocates nothing, changes no configuration and accepts only already-parsed internal configuration. Invalid values retain existing validation behavior. Local Sonar scanning is suspended by the direct user instruction; Cloud Quality Gate remains a separate delivery requirement.

## Runtime evidence

The pre-fix diagnostic host run at Parent `d056959c8c6ee7ff79d816ed6932481c0b58b963` showed no `modsecurity_phase4_mode` directive, a full 44-byte response and native `response_committed_safe`/`log_only` metadata instead of the expected native `Off` result. This motivates the fix.

The original fix at Parent `05fc652ba9d047e24f1522e654bcbac0aa926feb` with Framework `f6bfe1ca8a1bd23d0c9230ffeffcc1c0947260d2` completed native H1 r6 (21/21, launcher and original evidence check 0), H2 r5 (15/15, original verification 0) and all five supplemental groups with preflight/execute/verify/launcher exits 0. The independent combined audit, 115-port host cleanup (0 busy ports, 0 live task processes) and exact 7/7 ACL restoration passed. Receipts under `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/` include `final-independent-evidence-audit-r6.json`, `final-host-cleanup-r6.json` and `final-acl-restoration-r6.json`.

Those receipts qualify the exact original pair. The subsequent header-visibility and Strict-predicate CI follow-up changes the Parent source and requires native requalification on its new final HEAD; equivalence reasoning alone does not transfer the original host PASS.

## Known limitations

The focused native regression uses the real Common initialization and merge implementation plus the production Apache mode resolver; it does not start HTTPD or execute a complete request. The compiler check proves source compilation with pinned headers, not successful host lifecycle or client transport behavior. The run-private regression is outside automatic default selection; persistent reusable regression ownership belongs to Framework.

## Remaining risks

The CI follow-up needs fresh local and native evidence on its final revision. Mandatory current-head CI and SonarQube Cloud zero-new-Issue/Quality-Gate results remain delivery requirements. No master integration is claimed.

## Checks not run and rationale

New-head native host requalification and CI/Cloud checks are coordinated after the CI follow-up source revision is frozen. The completed original-pair host acceptance is recorded above. An optional archived event-sink fixture was attempted but could not link because its local fixture lacked Apache symbols `ap_bucket_error_create` and `ap_pass_brigade`; no pass is claimed for that diagnostic, which is outside the active CI selection. Local Sonar scanning was not run because the user suspended it. Unrelated connectors, the frozen historical I12 campaign, sanitizers and broad matrices were not run for this bounded Apache default-mode correction.

## Final diff and review status

The cumulative diff is restricted to four Apache source/header files and the paired Change Record. Six runtime phase4 mode reads use the effective resolver; the remaining direct Strict predicate has the same result under the Common `OFF` default. Parser/create/merge source semantics are preserved. The original task branch was pushed for PR/CI validation; this record does not claim delivery or native requalification of the subsequent CI follow-up. Earlier documentation and whitespace checks retain their original source binding. Manual review of this update confirms the four-file scope and equivalent English/German facts. Fresh final-head checks and host requalification remain required.
