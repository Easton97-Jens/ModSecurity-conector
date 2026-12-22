# Native Framework pin synchronization

**Language:** English | [Deutsch](CR-20261222-native-pin-sync.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261222-native-pin-sync |
| Date (UTC) | 2026-12-22 |
| Base revision | 8a42a3b54c38c73fb5b95d16039f5d1cb74de020 |

## Motivation and problem statement

The synchronizer still required deleted Envoy product files and absent workflow projections. That prevented adoption of native-only Framework source data.

## Acceptance criteria

Accept both Framework 412e200b common data and the native cleanup candidate; retain atomic writes, rollback, path ownership and candidate validation; leave the Framework gitlink and version pins unchanged.

## Implementation decision and rationale

Remove only retired Envoy source/projection slots and absent Envoy, Traefik and open-connector workflow projections from the finite registries. Keep the candidate and reviewed-handoff allowlists synchronized. This is the independent prerequisite for separate Framework retirement and dependent Parent cleanup.

## Changed files

`ci/tools/sync-framework-component-versions.py`, `ci/tools/verify-framework-candidate-contract.py`, `ci/tools/prepare-reviewed-framework-handoff.py`, and this paired record.

## Commands executed

`rtk bypass "$FRAMEWORK_PYTHON" -P -m unittest -v modsecurity_connector_tests.test_update_framework_versions modsecurity_connector_tests.test_verify_framework_candidate_contract modsecurity_connector_tests.test_prepare_reviewed_framework_handoff`: 102 tests passed with the reviewed native Framework fixtures. Both `sync-framework-component-versions.py --validate --framework-common <run-owned-common-copy>` invocations passed with `changed=[]`, one for current and one for candidate data. Ruff F821/F822/F823 and `git diff --check` passed.

## Security impact

Native inputs still require the same closed parser, official provenance, source ownership, atomic replacement, concurrent-change rejection and rollback controls. Removing an unused slot does not execute unregistered source text.

## Runtime evidence

This prerequisite changes no host runtime code. The local tests prove synchronizer behavior; they do not prove a connector runtime or current-head hosted acceptance.

## Known limitations

The 102-test run used the separate native Framework cleanup fixtures, not a claim that the cleanup commit is already the Parent's selected gitlink.

## Remaining risks

Framework retirement and its dedicated submodule-update workflow remain separate delivery steps. Current-head CI and Quality Gate must pass before integration.

## Checks not run and rationale

No new host matrix was run for this updater-only prerequisite. Live latest-library compatibility is recorded with the dependent cleanup, where the native source was tested.

## Final diff and review status

Reviewed the three source diffs and explicit five-file staged set. Uploaded as PR #582. The first CI attempt identified the record format; this revision supplies the required bilingual sections and identity table. Current-head revalidation remains pending.

