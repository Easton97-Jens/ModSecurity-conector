# Change Record: CR-20261228-rust-submodule-updater-route

**Language:** English | [Deutsch](CR-20261228-rust-submodule-updater-route.de.md)

Workflow code preparation; the delivery checkpoint is below. Dependency integration remains a separate step.

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261228-rust-submodule-updater-route |
| Date (UTC) | 2026-12-28 |
| Base revision | `4348834dbeb4deaf400981abe203be2010ee5fdd` |

## Motivation and problem statement

The updater admitted publication only from Parent `master` and selected official
Framework `refs/heads/master`. The migration requires `rust/rust` without placing
Framework gitlink or revision-pin changes in the dependent migration PR.

## Acceptance criteria

Select only the existing `master/master` or the explicit `rust/rust` pair. Keep
the four existing jobs and their validation/credential boundaries. Pass one full
Parent SHA through the Rust resolver, validator and publisher; reject official
Rust baseline drift. Give Rust a fresh run/attempt branch and Draft PR identity,
with no legacy branch reuse or force-push path. Preserve existing source,
descendant, sandbox, inventory, document and pin/path validation. Demonstrate
the changed behavior with actual inline shell and local Git fixtures; keep
durable tests in Framework. Update operational documentation in both languages.

## Implementation decision and rationale

The route step derives fixed values from the official workflow ref, rather than
accepting arbitrary branch or source inputs. Rust uses the dispatched SHA and
`chore/update-submodules-rust-<run-id>-<run-attempt>`. Follow-up jobs check out the
resolved SHA. The Rust publisher checks the official Parent tip before App
configuration and again after its later fetch; the final existing drift check
still applies. Both maintenance-state selectors restrict states B/C to `master`.
Existing Master identity and checked reuse behavior remain. Protected official
`master`/`rust` validation-only runs and the existing exact repair ref cannot
publish. Parent-base SHA and official Framework ref are included in a future
updater PR body.

## Changed files

- `.github/workflows/update-submodules.yml`
- `ci/README.md` and `ci/README.de.md`
- `reports/audits/change-records/CR-20261228-rust-submodule-updater-route.md` and its `.de.md` companion

No Framework, MRTS, product source, dependency, gitlink or revision pin is edited.

## Commands executed

Private logs are retained under run
`rust-migration-20261222/rust-dependency-updater-20261228/worker` outside the
source checkout. Tests use explicit `CONNECTOR_ROOT` and
`CONNECTOR_REVISION=4348834dbeb4deaf400981abe203be2010ee5fdd` with installed
Python 3.15.3; local Git fixtures never contact a publisher.

| Check | Observed result |
| --- | --- |
| Private `route_functional_test.py` against the original workflow | RED: 4 failed proposed Rust-route contracts, 1 existing Master identity control passed |
| Same five tests against the first changed workflow | GREEN: 5 passed in 1.822 seconds; actual ref selection, baseline/drift checks and Rust reuse rejection |
| Same five tests after the run/attempt correction | GREEN: 5 passed in 1.858 seconds against final workflow SHA-256 `5fa603148162d38d5718a19d470b32071dcec9ec977ac1dd9c91abc6d95ee393` |
| Installed `actionlint` with ShellCheck on `.github/workflows/update-submodules.yml` | Passed, exit 0; actionlint 1.7.12 and ShellCheck 0.11.0 |
| `python -P ci/tools/new-change-record.py create --name rust-submodule-updater-route --date 2026-12-28 --base-revision 4348834dbeb4deaf400981abe203be2010ee5fdd` | Created this pair using the existing generator and an explicit read-only Framework checkout |
| `python -P ci/tools/new-change-record.py check` | Passed; structure only |
| `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 FRAMEWORK_ROOT="$FRAMEWORK_ROOT" PYTHON="$PYTHON" check-bilingual-docs` | Failed, exit 2: existing missing German Sonar companion/targets and links into the deliberately uninitialized Framework submodule |
| `make PYTHON_ENV_AUTO=0 SECURITY_TOOLS_AUTO=0 FRAMEWORK_ROOT="$FRAMEWORK_ROOT" PYTHON="$PYTHON" check-doc-links` | Failed, exit 2: existing links into the deliberately uninitialized Framework submodule |
| Unchanged native `ordinary_pair_errors` and `local_link_errors` APIs on the changed documents | Passed: 2 EN/DE pairs, 4 files; no global-gate PASS claimed |
| `git diff --check` | Passed |
| Configured `storage-budget check --run-root "$RUN_ROOT" --json` | Passed under the existing temporary-exceed registration; task data stay below the conservative 2 GiB allocation |

The separate Framework functional tests found that a multi-line attempt value
`1\n2` passed the first line-oriented run/attempt check. The implementation now
checks each complete positive decimal value with its own Bash expression. The
same six Framework tests then passed in 4.118 seconds: actual official local
refs, context/validation-only selection, shared baseline, drift, a real private
bare-repository Rust A push, and rejection of injected Rust B/C states before
any push. Those fixtures do not publish to GitHub. Original failing evidence is
retained by that Framework task.

The original resolver job did not admit Rust; initial RED failures describe the
proposed route contract, not an existing admission bypass. The global
documentation failures are retained; no unrelated file or submodule was changed
to obtain a pass.

## Security impact

This changes workflow routing and baseline handling. Existing official-source
and candidate controls remain active; the App credential stays in the isolated
publisher. No scanner, credential, protection or Quality Gate is changed. No
additional security assessment was performed under the current user scope.

## Runtime evidence

Only workflow-function fixtures ran. No connector host, candidate namespace,
actual updater publication or deployment ran. These results do not qualify a
connector/profile or complete the Rust migration.

## Known limitations

The official Framework `rust` revision recorded by this Parent base is
`42f34b33aeec5751ebc6829edf23996f11f3d23f`. Its existing workflow contracts still
enforce Master-only routing. Required contract changes are being prepared in a
separate Framework task; this Parent change does not replace that official ref
with an unmerged feature commit. Actual dependency integration waits for an
official compatible Framework revision and separate authorized workflow use.

Global documentation gates are not green in this isolated checkout. The
changed pairs pass their native scoped checks; missing baseline Sonar documents
and deliberately absent Framework worktree targets remain unchanged.

## Remaining risks

A local functional pass does not prove a hosted run, configured publisher App,
candidate compatibility or current-head CI. A changed official Parent/Framework
tip or an occupied Rust maintenance identity can fail a future run. No merge
authority is implied.

## Checks not run and rationale

No workflow dispatch, GitHub publisher, merge, pin update, native runtime or
security scan was run. Those actions are outside this code-preparation task.
Separate Framework contract delivery and hosted acceptance remain open. The
initial hosted failures are recorded below. Global documentation failures are
recorded above rather than skipped or weakened.

## Final diff and review status

The final workflow SHA-256 is
`5fa603148162d38d5718a19d470b32071dcec9ec977ac1dd9c91abc6d95ee393`.
The implementation worker reviewed the five-file scope and EN/DE facts. A
separate functional review of code commit
`d305b3c7870a49f07ae1d3a123999d382f05cd58` found no functional findings. It
confirmed 30 unchanged existing steps, 12 unchanged publisher functions and six
unchanged Parent helpers. The three checkout jobs use the resolver SHA; the
fourth outcome job has no checkout and retains its control logic. All 25 read
files stayed unchanged through the 2026-12-28T16:44:22.415434Z reader cutoff,
with zero remaining reviewer processes. Existing six routing tests are included
in the 20 local Git tests; the review did not rerun them.

## Root delivery checkpoint

Root normally pushed the code commit and opened
[Draft PR #628](https://github.com/Easton97-Jens/ModSecurity-conector/pull/628)
with base `rust`. Independent readback confirmed local HEAD, remote branch and
the initial PR head equal the full code SHA above, and the prepared description
matched exactly. This later reader update preserves that reviewed workflow
SHA-256 and source binding.

At that code SHA, hosted
[Lint 52339243427](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/52339243427)
and
[Report Governance 52339243309](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/52339243309)
are FAILURE. The Lint documentation output confirms the existing missing
`docs/sonarqube-analysis.de.md` companion; no additional cause is inferred from
that message. Later reader-head CI is separate evidence. Global documentation
failures, the pending separate Framework contract and the unchanged official
Framework pin remain explicit. No updater dispatch, merge or pin update ran;
this Draft is not a verified PR or connector/profile acceptance.
