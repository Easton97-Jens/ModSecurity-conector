# Change Record: CR-20261129-lighttpd-ci-contract-reconciliation

**Language:** English | [Deutsch](CR-20261129-lighttpd-ci-contract-reconciliation.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261129-lighttpd-ci-contract-reconciliation |
| Date (UTC) | 2026-11-29 |
| Base revision | `cd3833c6791632e5ccaf8344ca73ce2bfdad0537` |

## Motivation and problem statement

Hosted PR #472 lint rejected the former private Sonar action pin after Framework 0c065dc selected the independently reviewed ed2 bootstrap. Separate native documentation checks found the September aggregate capability catalog stale against the current six manifests, including the Lighttpd H1/P4 candidate states.

## Acceptance criteria

The complete live Parent scan step must match the trusted Framework parent contract at ed2de63098effb27933506a043cc7c55b7620568. Producers must preserve that role during ordinary updates. Only complete historical blocks may normalize from an immutable trusted base; old or altered working-tree blocks must fail. Generate the aggregate JSON and EN/DE from current manifests without runtime promotion. Required current-head CI and Cloud readback follow publication.

## Implementation decision and rationale

Change only the private action SHA in the actual workflow and the two Parent producer/validator constants. Keep the complete token boundary, scanner version, upstream action, arguments, exact revision, Gate wait and C++17-required/C++20/C++23-advisory matrix. The synchronizer recognizes exact prior complete blocks only for trusted-base reconstruction. Only the evidenced previous `9ae8ecc4` action with upstream `v8.4.1` and historical `9ae8ecc4` action with upstream `v8.4.0` complete blocks may normalize. The unevidenced `ed2de630` action with upstream `v8.4.0` is rejected even from a trusted base. Regenerate the full source-contract catalog with the native collector; the broader Apache/Envoy/Traefik changes reflect already checked-in manifests rather than new product changes.

## Changed files

`.github/workflows/sonarqube.yml`, `ci/tools/sync-framework-component-versions.py`, `ci/tools/update-workflow-tools.py`, `reports/testing/generated/canonical/connector-capabilities.generated.json`, its `.md` / `.de.md` companions, and this EN/DE Change Record pair. Framework gitlink, manifests, product source, protected broker and central Action/tool lock are unchanged.

## Commands executed

The native connector_capabilities.py generate command refreshed the three checked-in aggregate files without runtime input. Capability manifest check (six connectors, 60 capabilities), no-crs-doc-consistency and the mandatory selected Sonar standard-matrix test passed. After independent review removed an unevidenced mixed predecessor tuple, direct offline migration/mutation proof passed 10 tests. An earlier-draft 13-method focused security/updater run had 12 passes and one archived updater error caused by the unchanged fuzz-common.yml publisher inventory. The earlier-draft archived 14-method projection suite reported two failure records and one subtest error in two legacy-9ae-dependent methods; it is not a selected default gate. Native sync validate/check and trusted-base primary reconstruction passed. Actual-workflow Actionlint, native bilingual/path/link checks, Python AST and diff checks passed. Ruff was unavailable and was not installed; no Ruff pass is claimed.

## Security impact

The immutable ed2 action metadata and implementation were independently checked against the Framework frozen review. The only 9ae-to-ed2 implementation change is the Framework-only FIXTURE constant; Parent mode behavior is unchanged. No token, permission, fork guard, Gate, compiler warning, exclusion or protected broker control is relaxed. Historical normalization never admits a stale or mutated working-tree role. No local Sonar CLI, hook or scanner ran.

## Runtime evidence

No new runtime or canonical qualification is claimed. Native generation is source-contract-only: runtime_promotion=false and no verified/PASS capability is introduced. Prior bounded Stock/patched host diagnostics keep their original source and artifact bindings.

## Known limitations

Archived projection tests retain the historical 9ae expectation and archived updater inventory rejects the pre-existing fuzz-common.yml workflow. Their non-passes are retained, without editing Framework tests or broadening publisher allowlists. Required live Parent contract and selected CI controls are checked separately.

## Remaining risks

Fresh hosted checks and complete PR-specific Cloud readback must bind to the next published head. Source-state catalog regeneration is not host acceptance. Stock operator attestation, patched namespace lifecycle and genuine host engine-failure qualification remain open under the accepted candidate scope.

## Checks not run and rationale

Local Sonar remains suspended by the user. This prepared follow-up has no fresh hosted CI or Cloud analysis; the earlier cd3833c6 gate/zero-finding result is not reused for these changes. No new connector runtime campaign is required for this CI/catalog repair.

## Final diff and review status

The eight-file candidate was reviewed for one local task-branch commit; publication remains deferred for batched CI remediation. Commit and publication identities are recorded separately in task evidence. No push or merge is asserted. Independent security and catalog reviews confirm the narrow action migration and source-faithful aggregate; final local checks and the next exact-head hosted results remain separate evidence.
