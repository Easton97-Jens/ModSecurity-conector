# CI entrypoints

**Language:** English | [Deutsch](README.de.md)

## Ownership and invocation

This directory holds the Parent's CI helpers: the Rust test script, version
and maintenance tools, and small authenticated entrypoints into the pinned
Framework. Test implementations, fixtures, inventories and report generators
belong to the independent Framework. See
[testing and evidence](../docs/testing-and-evidence.md).

| Path | Purpose |
| --- | --- |
| `tools/run-rust-tests.sh` | Rust workspace checks behind `make test-rust` and the `test-rust` workflow |
| `tools/spdx-headers.py` | SPDX header check (`--check`) and repair (`--apply`) for Parent sources |
| `tools/ensure-python-env.py`, `tools/ensure-security-tools.py`, `tools/fetch_security_tool.py` | Local provisioning of the managed Python environment and of the locked security tools |
| `tools/sync-project-versions.py`, `lib/maintenance_changes.py`, `tooling/project-versions.lock.json` | Python version contract and the checks of its updater |
| `tools/update-workflow-tools.py`, `lib/workflow_action_pins.py`, `tooling/security-tools.lock.yml` | Pinned workflow actions and security tools |
| `run-trusted-framework.py` | Runs a fixed Framework tool from the Framework gitlink of an authenticated Parent base |
| `tools/sync-framework-component-versions.py`, `tools/verify-framework-candidate-contract.py`, `tools/validate-submodule-candidate-state.py`, `tools/submodule-document-projection.py`, `tools/read-framework-revisions.py`, `lib/framework_revision_pins.py` | Framework submodule update chain (`update-submodules` workflow) |
| `tools/new-change-record.py` | Creates an EN/DE Change Record pair |

The root Makefile runs `make test-rust` itself and delegates every other target
to `$FRAMEWORK_ROOT/connector_suite/connector.mk`. CI calls pinned Framework
composite actions or reusable workflows. Supply the explicit Connector
checkout, exact revision, Framework checkout, profile and existing external
output root; do not infer a product checkout from a script's directory.

Before a delegated target runs locally, `tools/ensure-python-env.py` provides the
interpreter: it keys a virtual environment by the exact `.python-version` and the
hashes of the pinned Framework's reviewed locks and installer, and fills it only
through that Framework installer. Likewise `tools/ensure-security-tools.py`
installs the locked release security tools at run time into the run-private
`$RUNNER_TEMP/security-tools`; see
[CI security tooling](../docs/security/ci-security-tooling.md). Neither helper is
a test or provisioning harness, and neither runs in CI. See the
[variable reference](../docs/reference/variables.md).

## Product and trust boundaries

Product source, dependencies, build, installation and deployment remain
Connector-owned. The Rust crates have no Framework runtime dependency.
`ci/run-trusted-framework.py` authenticates the protected Parent base and its
Framework gitlink before it selects Framework code. Candidate source is not
trusted code. An absent prerequisite is `BLOCKED`, never an automatic fallback
or PASS.

The submodule updater runs its candidate-contract verifier with isolated Python
(`-I`). It expands Parent workflow wrappers using parser code from the committed
Parent Framework gitlink and reads action and producer data from the exact
Framework revision in the checked Parent lock. This keeps pre-sync and post-sync
checks independent of the active Framework checkout and `FRAMEWORK_REVISION`.
Candidate Python is not imported.

The updater selects an exact descendant Framework commit. Framework owns its
nested MRTS revision; Parent makes no independent MRTS release or ancestry
decision and never fetches MRTS. The existing gitlink reader derives `mrts_sha`
from that exact Framework commit and passes it explicitly to the verifier and
synchronizer, keeping the revision lock consistent. Nested topology and URL
allowlists remain enforced; an initialized MRTS checkout is not required.

## Rust CI and analysis

`test-rust.yml` keeps the workspace's Stable/MSRV checks and strict Clippy.
`test-rust-framework-contract.yml` separately checks the exact recorded
Framework gitlink's Rust API, authenticated product sources and Common catalog
selection on `rust` pull requests and pushes. It requires a standard recorded
combination, runs zero cases and changes no revision pins. The inherited
`42f34b33aeec5751ebc6829edf23996f11f3d23f` dependency does not yet expose the
required Rust API; it must arrive through the dedicated submodule-update process.

`sonarqube.yml` owns the Rust Sonar integration, with scope in the root
`sonar-project.properties`. Required checks are inline in workflow YAML. Only
the pinned official scan step receives the token, and it waits for the terminal
Quality Gate. It produces no coverage or Clippy report; the retired standalone
Sonar coverage CLI is not a supported entrypoint. A local Sonar scan is not a
repository-read prerequisite. Existing OSV, Gitleaks and Actions/Rust CodeQL PR
checks also select `rust`. See [CI security tooling](../docs/security/ci-security-tooling.md)
for scope, trust boundaries and unverified hosted-analysis prerequisites.

## Evidence

A static check, build, workflow success or configuration load proves only its
own layer. Framework Rust source/catalog admission and its explicitly selected
Common probe are separate from Parent workspace checks and native host evidence.
The new recorded-contract workflow writes source/catalog evidence with zero
executed cases. Development combinations cannot qualify a recorded standard
pair. Keep run artifacts outside both source checkouts.

## Maintenance

Add test implementation and test-only dependencies to Framework. Keep only
small pinned integration calls here. Update both language documents and the
repository's Change Record when these contracts change. Framework and Connector
have separate branches, commits and PRs; integrate Framework first and then the
Connector gitlink and full-SHA CI references. No merge is implied by a test run.
