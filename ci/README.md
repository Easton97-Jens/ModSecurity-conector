# Connector CI entrypoints

**Language:** English | [Deutsch](README.de.md)

## Ownership and invocation

This directory retains product maintenance/build helpers and small authenticated
CI entrypoints. All tests, fixtures, harnesses, inventories, provisioning,
evidence processing and test-report generators belong to the independent
Framework. See [the interface](../docs/test-ownership-migration.md) and
[testing and evidence](../docs/testing-and-evidence.md).

The Connector root Makefile delegates test targets to
`$FRAMEWORK_ROOT/connector_suite/connector.mk`. CI calls pinned Framework
composite actions or reusable workflows. Supply the explicit Connector checkout,
exact revision, Framework checkout, profile and existing external output root;
do not infer a product checkout from the test script's directory.

Before a delegated target runs locally, `tools/ensure-python-env.py` provides the
interpreter: it keys a virtual environment by the exact `.python-version` and the
hashes of the pinned Framework's reviewed locks and installer, and fills it only
through that Framework installer. Likewise `tools/ensure-security-tools.py`
installs the locked release and Go security tools at run time into the
run-private `$RUNNER_TEMP/security-tools`; see
[CI security tooling](../docs/security/ci-security-tooling.md). Neither helper is
a test or provisioning harness, and neither runs in CI. See the
[variable reference](../docs/reference/variables.md).

## Product and trust boundaries

Product configuration, dependencies, build, installation and deployment remain
Connector-owned. Product binaries have no Framework runtime dependency.
`ci/run-trusted-framework.py` and the gate-required `ci/runtime/broker/`
entrypoints authenticate the protected Parent base and its Framework gitlink
before selecting privileged test code. Candidate source is not trusted code.
The fixed tool allowlist and protected-host gate remain mandatory; an absent
host prerequisite is `BLOCKED`, never an automatic fallback or PASS.

The submodule updater runs its candidate-contract verifier with isolated Python
(`-I`). It expands Parent workflow wrappers using parser code from the committed
Parent Framework gitlink and reads action and producer data from the exact
Framework revision in the checked Parent lock. This keeps pre-sync and post-sync
checks independent of the active Framework checkout and `FRAMEWORK_REVISION`.
Candidate Python is not imported; incompatible NGINX handoffs still fail.

The updater selects an exact descendant Framework commit. Framework owns its
nested MRTS revision; Parent makes no independent MRTS release or ancestry
decision and never fetches MRTS. The existing gitlink reader derives `mrts_sha`
from that exact Framework commit and passes it explicitly to the verifier and
synchronizer, keeping the revision lock consistent. Nested topology and URL
allowlists remain enforced; an initialized MRTS checkout is not required.

## Official updater routes

Run [Update submodules](../.github/workflows/update-submodules.yml) from the
official Parent branch to select one fixed repository pair. There is no free
branch or source-URL input.

| Parent branch | Official Framework ref | Maintenance branch |
| --- | --- | --- |
| `master` (the repository default branch) | `refs/heads/master` | `chore/update-submodules`, with the existing checked maintenance-state handling |
| `rust` | `refs/heads/rust` | `chore/update-submodules-rust-<run-id>-<run-attempt>`, created fresh for each run/attempt |

The Rust route captures the dispatched full Parent SHA once. The validator and
publisher check out that same revision, rather than a later default-branch tip.
The publisher checks the official Parent `rust` tip before obtaining its App
credential and again during publication preparation. A changed baseline fails
the run. Official Framework ref resolution, descendant checks, candidate-state
validation, the read-only sandbox, document sealing and registered pin/path
checks remain required.

Rust publication accepts only an absent maintenance branch and no matching open
PR. An existing branch or PR fails; Rust cannot enter the existing Master
update/reuse paths or their lease-bound pushes. A successful future publication
creates a Draft PR targeting `rust` with its own title and marker. No automatic
merge is enabled.

`validate_only` remains non-publishing. It accepts protected official `master`
or `rust` refs and the existing exact repair ref
`fix/ci-enforce-readonly-submodule-validation`; the repair path retains the
Master Framework source. Its publisher is skipped.

Workflow contract tests belong to Framework and must be delivered separately.
The selected official Framework revision must satisfy the current candidate
contracts before an update can be published. A feature-branch commit is never
substituted for the official Framework ref. Preparing this route does not
update a gitlink or revision pin, dispatch an updater, or authorize a merge.

## Selection and evidence

The Framework inventory preserves 100 standard cases / 80 executions and the
original 1893 on-demand cases / 839 executions. New migration regressions remain
on demand. The standard cap is 100; selection is validated before execution.
Retries do not create additional distinct cases. A static check, native suite,
workflow success, build or configuration load does not establish hosted traffic
or product promotion. Keep run artifacts outside both source checkouts.

## Maintenance

Add test implementation and test-only dependencies to Framework. Keep only
small pinned integration calls here. Update both language documents and the
repository's Change Record when these contracts change. Framework and Connector
have separate branches, commits and PRs; integrate Framework first and then the
Connector gitlink and full-SHA CI references. No merge is implied by a test run.
