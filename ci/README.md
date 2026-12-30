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
(`-I`). The `legacy-c` contract expands Parent workflow wrappers using parser
code from the committed Parent Framework gitlink and reads action and producer
data from the exact Framework revision in the checked Parent lock. These checks
are independent of the active Framework checkout and `FRAMEWORK_REVISION`.

The official Rust route explicitly selects `--product-contract rust-product-v1`
for the validator and both publisher checks. It verifies the active Cargo
workspace, NGINX crate and official `ngx-rust` revision against `Cargo.lock`.
The candidate NGINX release tuple must match `ci/lib/common.sh` read as data from
the **committed Parent HEAD's Framework gitlink**, before and after pin
synchronization. An updated lock or staged gitlink cannot approve a different
NGINX tuple. A NGINX release change requires its separate reviewed update path.
Missing active Rust sources fail; removed C workflows are not substituted.
Cargo dependency versions do not establish the running host version. Candidate
Python is not imported, and this contract check does not qualify a host runtime.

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
| `master` | `refs/heads/master` | `chore/update-submodules`, with the existing checked maintenance-state handling |
| `rust` | `refs/heads/rust` | `chore/update-submodules-rust-<run-id>-<run-attempt>`, created fresh for each run/attempt |

The Rust route captures the dispatched full Parent SHA once. The validator and
publisher check out that same revision, rather than a later default-branch tip.
The publisher checks the official Parent `rust` tip before obtaining its App
credential and again during publication preparation. A changed baseline fails
the run. Official Framework ref resolution, descendant checks, candidate-state
validation, the read-only sandbox and registered component-data, pin, mode
and path checks remain required.

Rust publication accepts only an absent maintenance branch and no matching open
PR. An existing branch or PR fails; Rust cannot enter the existing Master
update/reuse paths or their lease-bound pushes. A successful future publication
creates a separate Draft PR targeting `rust` with its own title and marker. No
automatic merge is enabled.

`validate_only` remains non-publishing. It accepts protected official `master`
or `rust` refs and the existing exact repair ref
`fix/ci-enforce-readonly-submodule-validation`; the repair path retains the
Master Framework source. Its publisher is skipped.

Workflow contract tests belong to Framework and must be delivered separately.
The selected official Framework revision must satisfy the current candidate
contracts before an update can be published. A feature-branch commit is never
substituted for the official Framework ref. Preparing this route does not
update a gitlink or revision pin, dispatch an updater, or authorize a merge.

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
