# Change Record: CR-20261230-rust-updater-product-contract

**Language:** English | [Deutsch](CR-20261230-rust-updater-product-contract.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261230-rust-updater-product-contract |
| Date (UTC) | 2026-12-30 |
| Base revision | `adf2e28fcb74a407b0476d755607bcc68802e50f` |

This is the Parent implementation record. Framework tests and their generated
metadata have a separate change and delivery boundary. No hosted CI or merge
result is claimed by this local snapshot.

## Motivation and problem statement

Updater run `52697203689` applied the legacy candidate contract to the Rust
product and required retired C-NGINX workflows. The validator needs an explicit
product choice while preserving its existing default for legacy callers.
The workflow must pass that same product choice through validation and
publication, including the check before and after component synchronization.

## Acceptance criteria

The default `legacy-c` route and its existing checks remain intact. Explicit
`rust-product-v1` checks the current Cargo workspace, NGINX module manifest and
official `ngx-rust` dependency/lock bindings. Unknown product contracts are
rejected. The candidate NGINX tuple must match the immutable baseline from the
Framework gitlink in committed Parent `HEAD`, rather than the candidate or an
updated lock. Existing framework/MRTS identity checks still precede the product
branch. Product companion paths and selected release identities remain unchanged.

The scoped Rust and legacy tests, updater assertions, metadata checks and
separate documentation checks must be reported with their actual status.

## Implementation decision and rationale

`verify_contract` adds a keyword-only product argument with `legacy-c` as its
default; the CLI exposes the same two choices. The Rust branch checks
`Cargo.toml`, `modsecurity-connectors/nginx/Cargo.toml` and `Cargo.lock`, including
the direct vendored `ngx` dependency and the full-revision official
`https://github.com/nginx/ngx-rust` patch and matching lock identity.

The Rust NGINX handoff reads bounded common data from the immutable Framework
blob selected by the committed Parent `HEAD` gitlink. Candidate-controlled
common data and a synchronization-updated lock cannot redefine that baseline.
The existing legacy verification tail, 36 other existing definitions and
factored parser guards remain byte-identical in the supplied preservation
receipt. No NGINX release is changed.

The resolver emits an explicit product-contract output consumed by validation
and publication; all three candidate-validator calls carry the selected
contract. The six permitted production companions remain unchanged. The paired
CI README explains this API, immutable baseline, the distinction between Cargo
versions and host NGINX versions, and the retired C-document sealing expectation.

## Changed files

- `.github/workflows/update-submodules.yml`: explicit product-contract routing.
- `ci/tools/verify-framework-candidate-contract.py`: legacy/Rust API and committed-baseline validation.
- `ci/README.md` and `ci/README.de.md`: maintained command and contract description.
- This Parent English/German Change Record pair, created with the native scaffold.

Framework-owned test additions, inventories, archive and Framework record are
outside the Parent commit. No source revision pin, Framework/MRTS gitlink,
requirement or dependency lock is updated by this change.

## Commands executed

The following results were supplied by their respective execution owners;
this documentation worker did not rerun their functional tests or CLI probe.
Evidence belongs to private run `merge-rust-prs-20261230/candidate-contract`.

| Command or check | Observed result | Evidence boundary |
| --- | --- | --- |
| Native `ci/tools/new-change-record.py create` with name `rust-updater-product-contract`, date `2026-12-30` and the base revision above | Exit 0; both Parent records created. | Documentation scaffold only. |
| One new Rust positive test before implementation | RED retained: its two subtests errored with `TypeError` at `06:58:11`; before/after original source hashes unchanged. The other five Rust methods were added afterward, before GREEN. | Integrator-supplied TDD evidence. |
| Six Rust and ten existing legacy Git-context tests | All 16 PASS reported by the test owner. | Scoped validator contract tests. |
| Three updater static tests, first replay | Two PASS; one structural digest drift after the explicit product arguments. The original failure is retained. | Earlier result, separate from the final replay. |
| Three updater static tests, final replay | All three PASS after the reviewed exact-source approval update. | Frozen test receipt; no tests skipped or mocked. |
| Actual explicit Rust candidate CLI against Parent base above and Framework `78b315011089482e9e2f1d2b6062bb5989876d4d` | Exit 0 in `0.582` seconds; `status=verified`, `nginx_release_tag=release-1.31.11`. | `root-cli-probe.json` retains the literal full argv for the actual invocation. |
| Root workflow Actionlint and ShellCheck | PASS reported for the scoped workflow change. | Workflow syntax/static checks only. |
| Full validator Ruff before and after the change | FAIL with the same seven diagnostics in both snapshots; zero new diagnostics. | No full Ruff PASS is claimed. |

The actual CLI used the expected committed Parent Framework SHA
`42f34b33aeec5751ebc6829edf23996f11f3d23f` and the unchanged candidate MRTS
identity. Its supplied receipt SHA-256 is
`8395ebb8edd32816199b208fa141740a93ec5860cce07821162988d57fe6e66a`.
The frozen validator SHA-256 is
`b0af598ea5008fac3d30eac9789fa31f8c5f14313a2c47b81cd801e01b839b3f`;
the workflow SHA-256 is
`18456a481195cfe850aa4daf4c75fb68e65db75bdf950d0e16f480db2fa16da2`.
The supplied validator preservation receipt has SHA-256
`105eea49ecb60050bcd8ca959384bca112d943d22c9c6b3d01e4e1f311d9deb0`.

## Security impact

This is a product-contract compatibility fix. Existing identity, parser and
rejection checks remain active; no connector security assessment is claimed.

## Runtime evidence

No connector host, native transaction, protocol or lifecycle run was performed
for this updater-contract change. CLI source validation does not qualify
NGINX runtime behavior or a new release.

## Known limitations

The final supplied results are 16 context tests and three static updater tests
PASS, with two-file Ruff and AST checks also PASS. The separate full validator
Ruff invocation remains FAIL with seven unchanged pre-existing diagnostics.
Hosted checks and normal integration must be verified separately.

## Remaining risks

The Parent and Framework changes require separate review and delivery. A local
verified candidate receipt proves only the selected source contract; it does
not establish hosted updater publication or connector acceptance. Later
source changes require a fresh exact-source check.

## Checks not run and rationale

This documentation worker runs no unit, native/host/C++ suites, installation,
network operation or scanner. Parent root Make was not invoked because its
automatic environment/tool provisioning is unnecessary for record maintenance.
Final native Parent record validation and Framework documentation results are
recorded separately after the respective source/document freeze.

## Final diff and review status

The Parent record pair was created by the native author and filled with the
observed and explicitly attributed facts above. The frozen test receipt has SHA-256
`eedaebd2abfd71eca6b34d675dc75394981790eabc1d3950643a7410b03ccb4b`.
Its final results replace the earlier in-progress status; the original failure
remains distinct. Final metadata/documentation checks and hashes belong to the
separate delivery receipt. Git diff review, commit, push and merge belong to the
integrator. This snapshot claims none of those delivery actions.
