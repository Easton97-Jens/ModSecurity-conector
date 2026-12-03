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

The changed boundary is the response-body intervention policy and its bounded event metadata. Omitted configuration must select native `Off`; explicit/inherited `Safe` and `Strict` must retain their policy. The helper allocates nothing, changes no configuration and accepts only already-parsed internal configuration. Invalid values retain existing validation behavior. The user later resumed local Sonar Secrets scanning; the Cloud Quality Gate remains a separate delivery requirement.

## Runtime evidence

The pre-fix diagnostic host run at Parent `d056959c8c6ee7ff79d816ed6932481c0b58b963` showed no `modsecurity_phase4_mode` directive, a full 44-byte response and native `response_committed_safe`/`log_only` metadata instead of the expected native `Off` result. This motivates the fix.

The original fix at Parent `05fc652ba9d047e24f1522e654bcbac0aa926feb` with Framework `f6bfe1ca8a1bd23d0c9230ffeffcc1c0947260d2` completed native H1 r6 (21/21, launcher and original evidence check 0), H2 r5 (15/15, original verification 0) and all five supplemental groups with preflight/execute/verify/launcher exits 0. The independent combined audit, 115-port host cleanup (0 busy ports, 0 live task processes) and exact 7/7 ACL restoration passed. Receipts under `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/` include `final-independent-evidence-audit-r6.json`, `final-host-cleanup-r6.json` and `final-acl-restoration-r6.json`.

Those historical r6/r5 receipts qualify only the exact original pair. The subsequent header-visibility and Strict-predicate CI follow-up changed the Parent source; its later acceptance was measured separately.

Native r15 acceptance on the pushed Parent `9fb3b786949cb0be92cdec9b49c2dfba3ae34d01` / Framework `0033f1c8936bd9b5c5dc6484e84acde5d61f5fcf` pair passed H1 21/21 with launcher and separate original evidence checker exits 0, H2 15/15 with all four original stages exiting 0, and all four supplemental groups (`h1-config`, `h1-current`, `h1-error`, `h2-error`) with preflight/execute/verify/launcher exits 0. The five scoped ACLs were restored byte-for-byte; an independent fresh ACL dump matched the baseline. Host cleanup observed 81 checked ports, 0 busy ports and 0 live task processes. The corrected independent audit passed in `r15-final-independent-audit-after-strict-fix.json`; the first `r15-final-independent-audit.json` remains `NOT_VERIFIED` because its additional Strict predicate incorrectly required all 45 target bytes. The correction follows the pinned original oracle's authenticated 18–45-byte prefix range; original runtime evidence and the original validator were unchanged.

In r15 Strict, the client received 18 of 45 fixture bytes before `RST_STREAM` code 2. Peer and follow-up streams each received HTTP 200 and 26 bytes on the same h2 connection. This proves the measured prefix and reset, without a general prevented-disclosure claim. Exact P5/F4 CI completed successfully: Parent 59 terminal checks (54 success, 5 skips), 25/25 workflows and 6/6 required checks; Framework 21 terminal checks (18 success, 3 skips) and 14/14 workflows. Both primary SonarQube Cloud analyses bound those exact heads and reported 0 new Issues and Quality Gate OK. `r15-current-head-ci-cloud.json` retains those observations.

Later master integrations change the Parent and/or Framework SHA. The r15 receipts remain evidence for P5/F4 and are not final-head proof for those later revisions. Current-head validation and delivery facts are maintained in the run-scoped PR report; no master integration is claimed here.

## Known limitations

The focused native regression uses the real Common initialization and merge implementation plus the production Apache mode resolver; it does not start HTTPD or execute a complete request. The compiler check proves source compilation with pinned headers, not successful host lifecycle or client transport behavior. The run-private regression is outside automatic default selection; persistent reusable regression ownership belongs to Framework.

## Remaining risks

Validation is revision-bound: the completed r15 acceptance qualifies P5/F4, while later source or master-integration revisions require their own applicable evidence. Current-head CI and SonarQube Cloud zero-new-Issue/Quality-Gate results remain delivery requirements. The run-scoped PR report records the observed current-head disposition. No master integration is claimed.

## Checks not run and rationale

The historical original-pair host acceptance and the later r15 host/CI/Cloud acceptance are recorded above with their exact revisions. An optional archived event-sink fixture was attempted but could not link because its local fixture lacked Apache symbols `ap_bucket_error_create` and `ap_pass_brigade`; no pass is claimed for that diagnostic, which is outside the active CI selection. Local Sonar scanning was not run during that earlier suspension; the later resumed Secrets checks are recorded in the run-scoped report. Unrelated connectors, the frozen historical I12 campaign, sanitizers and broad matrices were not run for this bounded Apache default-mode correction.

## Final diff and review status

The cumulative diff is restricted to four Apache source/header files and the paired Change Record. Six runtime phase4 mode reads use the effective resolver; the remaining direct Strict predicate has the same result under the Common `OFF` default. Parser/create/merge source semantics are preserved. The task branch was pushed for PR/CI validation, and the later P5/F4 r15 acceptance is recorded above. Earlier documentation and whitespace checks retain their original source binding. Manual review of this update confirms the four-file task scope and equivalent English/German facts. Later master integrations and documentation follow-ups retain separate final-head validation facts in the run-scoped PR report.
