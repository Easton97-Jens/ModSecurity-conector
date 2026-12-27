# Project version pins

**Language:** English | [Deutsch](version-pins.de.md)

## Canonical Parent configuration

Maintain ordinary Parent revision and toolchain selections in
[`ci/tooling/project-versions.lock.json`](../../ci/tooling/project-versions.lock.json).
The merge working-tree lock currently has five fields. The strict parser also
admits authenticated historical four-field locks and validates `go_version`
when present. Check every selected field before reporting a revision:

| Key | Meaning |
| --- | --- |
| `schema_version` | Integer schema identifier |
| `framework_sha` | Exact ordinary Framework revision |
| `mrts_sha` | Exact nested MRTS revision |
| `python_version` | Stable Python 3.15 patch toolchain |
| `go_version` | Stable Go patch toolchain for the remaining Go integrations |

Read the selected values directly from the linked JSON record; this reference
does not maintain another copy of them.
[`.python-version`](../../.python-version) is a generated view retained for
setup actions and existing consumers. Do not maintain it as independent
configuration.

## Rust toolchain and libModSecurity

The Rust workspace keeps its pins next to the code:

| Pin | Where | Meaning |
| --- | --- | --- |
| Minimum supported Rust version 1.90 | `rust-version` in the root [`Cargo.toml`](../../Cargo.toml) and `channel` in [`rust-toolchain.toml`](../../rust-toolchain.toml) | The `test-rust` workflow runs this toolchain and the current stable one |
| Crate dependencies | [`Cargo.lock`](../../Cargo.lock) | Exact versions and checksums; builds use `--locked`. Dependabot proposes updates |
| Selected libModSecurity v3.0.19 | `LIBMODSECURITY_VERSION` and `LIBMODSECURITY_SHA256` in [`test-rust.yml`](../../.github/workflows/test-rust.yml) | CI builds the checksum-verified release tarball |
| Minimum libModSecurity API v3.0.18 | `MINIMUM_VERSION` in [`modsecurity-rs/build.rs`](../../modsecurity-rs/build.rs) | The build script refuses older headers; this minimum does not select the CI release |

Read the selected Framework SDK separately from its own source. Historical
Framework and host results do not qualify the merged Rust head. The merge
working-tree lock and generated `.python-version` now select Python 3.15.3;
exact committed provenance and CI checks are still pending.

## Revision provenance

The ordinary workflow reader validates bounded, data-only JSON and rejects
duplicate/unknown keys, malformed or non-ASCII values, and symlinked inputs.
It independently requires the lock bytes to match the exact Parent commit's
regular Git blob, the Parent Framework gitlink to match `framework_sha`, and
the Framework MRTS gitlink to match `mrts_sha`. Initialized, independent
Framework/MRTS repositories must have those exact materialized HEADs. Git
replacement objects are disabled for provenance checks. Changing a lock field
alone cannot override a conflicting gitlink or checkout.

The ordinary caller view is a separate `framework-inline-caller` projection in
`ci/tools/sync-framework-component-versions.py`. It reads only the fixed regular
canonical caller blob from the exact selected Framework Git commit and requires
its reviewed source SHA-256. Generation changes `workflow_call` to
`workflow_dispatch` and adds provenance comments; the five jobs, protected tuple,
permissions and admission gates retain their original bytes. The synchronizer
reconstructs the previous projection before its normal transactional update.
Only the exact historical delegated wrapper is allowed for the one-time
migration. An isolated check can select an existing read-only Framework object
repository with `--framework-object-root`; candidate Python is never executed.
This view repair does not authorize a protected dispatch or claim runtime PASS.

## Component and security-tool ownership

Component versions, official source URLs, checksums and approved release tuples
remain canonical in the selected Framework's
[`ci/lib/common.sh`](../../modules/ModSecurity-test-Framework/ci/lib/common.sh).
The Parent lock selects that complete immutable Framework source; it does not
copy every component definition into a second authority. Framework component
updates belong to that repository. The reviewed Parent submodule updater then
selects the new Framework gitlink/lock and synchronizes its explicit Parent
projections. No MRTS source change follows implicitly.

Action pins and security-tool release/digest records remain in the distinct
[`ci/tooling/security-tools.lock.yml`](../../ci/tooling/security-tools.lock.yml)
under their constrained workflow/tool updater. Dedicated protected release
contracts retain their own review boundary. Centralizing ordinary selections
does not combine these authorities or expand publisher write permissions.

## Updating and checking

After an authorized toolchain selection change in the JSON lock, regenerate
its view and check it with the repository-native targets:

```sh
make sync-project-versions
make check-project-versions
```

Execute these authorized native commands directly. `ci/tools/sync-project-versions.py --sync` and `--check`
implement these targets. `--check` reports drift and fails instead of silently
repairing it. Exact committed revision provenance is a separate check: the
ordinary workflow reader runs
`ci/tools/read-framework-revisions.py --parent-sha <exact-parent-sha>` after
materializing the selected repositories.

The Python updater changes only its own lock field and the corresponding view;
it retains existing metadata, monotonic-version and publication guards.
Publisher guards check the central lock's field scope for existing branches and
new candidates. The Framework updater changes the approved ordinary Framework
selection and its registered projections, preserving toolchain/MRTS fields.
Its workflow target registry must be reconciled with the Rust CI surface before
the next pin update; removed C-era workflows cannot be silently skipped.

Writers share a `flock` on the `ci/tooling` directory, check file identity and
contents before replacement, and track replacements before directory fsync so
an operational failure can roll them back safely. Rollback preserves unrelated
concurrent edits. Individual file replacement does not make a multi-file
filesystem transaction crash-atomic; a crash can leave detectable view drift.
Rerun the checks before publication and repair only task-owned drift.

## Evidence boundaries

A synchronized view, provenance check or unit-test pass proves its own layer.
Real connector runtime results must bind to the delivered exact head.
Framework, Parent and MRTS delivery remain separate; a Parent revision change
never merges a Framework PR.
