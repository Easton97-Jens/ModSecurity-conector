# Change Record: CR-20261230-rust-profile-completion

**Language:** English | [Deutsch](CR-20261230-rust-profile-completion.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261230-rust-profile-completion |
| Date (UTC) | 2026-12-30 |
| Base revision | `5c93451466c71a910254f68ee67d14451f488ca0` |

Status: `IN_PROGRESS`. Full profile acceptance: `0/9`.
This record follows the current Parent migration PR and will be updated for
later packages in that same PR. No final migration or delivery result is claimed.

## Motivation and problem statement

The user requires complete replacement of project-owned C/C++/Go implementations
with functionally equivalent Rust and completion of all nine retained profiles.
The current worklist contains 273 inventoried C-family/Go paths, with embedded
implementations and patches requiring continued classification and replacement
review. Inventory and source removal alone do not prove equivalence.

The first selected Parent package is the Apache response-filter delta in
`modsecurity-connectors/apache/src/ffi/response.rs`, identified by the prepared
source transition `d409` → `8b5`. It addresses `AP_FILTER_ERROR` and empty data
brigades. The delta is integrated in the current source. The associated Framework GET/P4 caller
and regression work remain a separate repository change.

## Acceptance criteria

The Apache package needs current-source compilation, focused native tests,
Clippy and applicable actual-host observations before it can be qualified.
Framework-only results cannot substitute for those Parent checks.

The continuing migration must preserve capabilities and establish matching
behavior for Apache native, NGINX native, HAProxy HTX, Envoy ext_proc,
Envoy ext_authz, Traefik native-UDS, Traefik forwardAuth, lighttpd patched native
and lighttpd stock sidecar. Retire each project implementation only after its
Rust replacement has the applicable equivalence and host evidence; retain
exact-revision references outside the retired active tree. Full completion
requires all remaining implementation work and `9/9` accepted profiles.

## Implementation decision and rationale

Continue from the existing Rust implementations and reconcile concrete missing
behavior package by package. HAProxy direct Rust already exists; HAProxy SPOP
has been removed and is outside the retained nine-profile scope. Traefik's
project-owned Go implementation and lighttpd's project-owned hook implementation
remain replacement work. These facts do not qualify their full profiles.

The selected Apache response package handles output-filter failure and empty
data brigades through the existing Rust/native callback contract. Its prepared
delta is a source change, not an observed successful host fix. Root maintains
separate Framework caller/tests and official source metadata through their
owners. The external libModSecurity engine remains accessed through
`modsecurity-rs`; it is not replaced by this migration.

## Changed files

- Selected Parent implementation: `modsecurity-connectors/apache/src/ffi/response.rs`; integration is owned by Root.
- `reports/audits/change-records/CR-20261230-rust-profile-completion.md` and `reports/audits/change-records/CR-20261230-rust-profile-completion.de.md`: this paired progress record.

Later Parent packages update this same record and its file list. Framework
GET/P4 caller, tests and metadata belong to their separate change and are
not Parent source-file edits by this documentation task. This task changes
only the two records and preserves unrelated work.

## Commands executed

Current results cover the Framework regression and changed-source formatting.
Compilation and actual-host checks remain pending at this source checkpoint.

| Command or procedure | Actual status | Evidence layer |
| --- | --- | --- |
| Native `ci/tools/new-change-record.py create` with name `rust-profile-completion`, date `2026-12-30` and the base above | Exit 0; both record scaffolds created. | Documentation structure only. |
| Native `ci/tools/new-change-record.py check` | Exit 0; record structure PASS. | Record schema only; no Parent code evidence. |
| Root-reported Framework Apache regression | RED: one failure, `47 != 48`. | Framework caller/test regression; no Parent PASS. |
| Framework Apache native/catalogue unit modules after the port | Exit 0; all 51 PASS. | 23 native-caller and 28 catalogue unit tests. |
| Ruff on both changed Framework Python files | Exit 0. | Scoped Python lint. |
| Physical Rust 1.90 rustfmt, changed response.rs, edition 2021 | Exit 0. | Source formatting only. Stable rustfmt is not installed. |
| Current Parent Apache native regression/build | `NOT_RUN`; Root must supply results. | New Parent source only. |
| Current Parent Clippy | `NOT_RUN`; Root must supply results. | New Parent source only. |
| Current-source compiler/Stable/MSRV checks | `NOT_RUN`; Root must supply identities and results. | Compilation and toolchain evidence. |
| New-source actual-host/protocol acceptance | `NOT_RUN`; Root must supply run-bound results. | Actual profile/runtime evidence. |

Framework PR `345` results retain their own source and repository boundary.
No Parent native, Clippy, compiler or host PASS is inferred from that PR.
Current records and private task evidence are maintained under the ongoing
`finish-nine-profiles-20261230` work; Root adds exact new result references
when those checks actually run.

## Security impact

This package concerns migration behavior and evidence tracking. No C findings
or new security assessment are included. Existing validation and test requirements
remain applicable.

## Runtime evidence

No current-source Parent native or actual-host result has been supplied for
this Apache package. Historical runs keep their original source/artifact/profile
identities. The Framework assertion RED and a prepared source patch establish
no runtime acceptance. Full profile acceptance remains `0/9`.

## Known limitations

The full migration is unfinished. The 273-path worklist plus embedded and patch
implementations remains open. The first Apache delta still lacks the Parent
checks listed above; Framework GET/P4 work is separate. Other profile packages
and their equivalence/retirement decisions remain outstanding.

## Remaining risks

Source, caller and host behavior may still differ until the exact current
combination is executed. A local package PASS, when obtained, will cover only
its recorded conditions. It cannot close all profile, protocol, lifecycle,
concurrency, load or remaining implementation obligations.

## Checks not run and rationale

Parent native/build/Clippy/compiler and actual-host checks are `NOT_RUN` here;
Root must execute them in a funded, current-source context and record actual
results. This documentation task ran no builds, tests, network operations or
scans. Hosted CI, updater replay, full-repository bilingual/link checks and Git
diff review remain `NOT_RUN` in this record and are owned by Root. The native
record-structure check does not replace those broader documentation checks. No coverage percentage,
final migration completion or merge is claimed.

## Final diff and review status

This English/German pair uses the native scaffold's required headings and
identity fields. The content records only the observed Framework RED and
explicitly unexecuted Parent checks. Both files are updated together as Root
adds further packages/results. Current status remains `IN_PROGRESS`, `0/9`.
Root owns final validation, commit, push and integration; this document pair
does not close the migration.
