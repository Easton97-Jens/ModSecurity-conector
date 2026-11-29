# Change Record: CR-20261129-haproxy-framework-pin

**Language:** English | [Deutsch](CR-20261129-haproxy-framework-pin.de.md)


## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-haproxy-framework-pin |
| Date (UTC) | 2026-11-29 |
| Base revision | `9166e4efc8b4c08dd1f06a621164df91f9f3505d` |

## Motivation and problem statement

The merged Framework fixes from PR #208 must be available to Parent HAProxy checks. The prior selection was `0c065dc6ae6a5bb3f0584e15695eb70305d2b6df`; the new selection is merged Framework master `b8c1f7d68818d6ec539de239950f332688deb9ca`, containing PR #208 and PR #211.

## Acceptance criteria

The Framework gitlink, revision lock and registered workflow references must select the same immutable candidate; native synchronization and candidate-contract checks must pass. Preserve MRTS `488e75388d917615feecab91650c3278b9c78b1e`. Validate focused pin contracts and Parent compatibility before delivery.

## Implementation decision and rationale

Use the Parent-native synchronizer with the candidate committed `ci/lib/common.sh`, read as data. Its fixed registry updates the lock and 22 workflows. Component versions remain unchanged. No Framework, MRTS, connector or Common source changes are included.

## Changed files

`modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json`, 22 registered `.github/workflows/*.yml` projections, and this English/German Change Record pair. The generated workflow references change only the Framework SHA.

## Commands executed

All commands run through `rtk bypass`, from the isolated Parent worktree. The Framework interpreter is `/var/tmp/codex/ModSecurity-conector/venvs/framework/bin/python`. Native `sync-framework-component-versions.py --validate`, `--sync`, `--check` and `--verify-primary --base 924f4ebe42e8eddf8a09b93a89d63f31e8e5e22b` passed with explicit candidate SHA, object root and extracted common file. `verify-framework-candidate-contract.py` passed before and after synchronization. Detailed terminal logs are retained under `/var/tmp/codex/ModSecurity-conector/runs/chat05-parent-pin-20261129`.


Parent-native `make check-project-versions check-active-inventory check-haproxy-common-adoption check-haproxy-c-standard-wiring` passed. `make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check` and `git diff --check` passed. The first setup attempts lacked PyYAML in system Python, the fixed-path Framework object repository, an explicit test profile or an existing test output directory; the corrected invocations use the established Framework interpreter, detached candidate worktree, profile `h1` and external output directory.


Focused Framework pin validation passed: `test_framework_revision_pins`, `test_update_framework_versions`, `test_verify_framework_candidate_contract`, `test_validate_submodule_candidate_state` and `test_update_submodules_local_git`: 130 tests, 212.463 seconds, OK. Tests ran with explicit `CONNECTOR_TEST_PROFILE=h1`, `ON_DEMAND_TESTS=1`, external output root and the established Framework interpreter.

## Security impact

This updates an immutable test/tooling dependency selection without changing runtime controls. MRTS remains pinned. Local Sonar execution is waived by the user; existing CI security checks and the current-head SonarQubeCloud requirement of zero open new issues remain mandatory before merge.

## Runtime evidence

No new host runtime run was performed for this pin. Static checks and unit tests establish only their checked contracts; full HTX/SPOP profile acceptance remains separate.

## Known limitations

This record covers Parent pin integration only. Separate host-runtime correlation evidence, full `test-active`, CRS execution and remaining HAProxy profile acceptance are not certified here.

## Remaining risks

CI and SonarQubeCloud have not yet evaluated this Parent branch. Delivery and merge remain subject to current-head checks. The independent Framework PR #211 Traefik changes are included because the selected SHA is the actual merged Framework master.

## Checks not run and rationale

Host builds, host lifecycle runs, full `test-active`, CRS and local Sonar were not run: this is a tooling pin update, and the user waived local Sonar. No runtime acceptance is inferred.

## Final diff and review status

Native generated projections were checked against the trusted Parent base. The local change remains unpublished during preparation; no Parent PR, CI result or merge is claimed.


Delivery-base reconciliation: Parent master advanced to `9166e4efc8b4c08dd1f06a621164df91f9f3505d` through PR #470 before upload. It was integrated by a normal merge, preserving the original pin commit and upstream Traefik changes. The identity table records this final delivery base; the original validation base was `924f4ebe42e8eddf8a09b93a89d63f31e8e5e22b`. The final PR diff against `9166e4efc8b4c08dd1f06a621164df91f9f3505d` retains only the 26 pin/record paths.


After the normal merge, native primary verification against delivery base `9166e4efc8b4c08dd1f06a621164df91f9f3505d` and the candidate contract passed. Parent project versions, active inventory, HAProxy Common adoption/C-standard wiring, Traefik and lighttpd Common adoption, bilingual docs, path references, doc links and Change Record checks passed again. The capability collector passed for 6 connectors and 60 capabilities; its 19 unit tests passed in 4.405 seconds. Its first invocation rejected a nonmatching revision; the corrected invocation used the actual merge HEAD. Final scope review confirmed exactly 26 paths against the new base, with only SHA substitutions in generated files and unchanged MRTS.
