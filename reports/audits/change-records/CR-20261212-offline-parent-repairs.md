# Restore Parent offline review and publisher coverage

**Language:** English | [Deutsch](CR-20261212-offline-parent-repairs.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261212-offline-parent-repairs |
| Date (UTC) | 2026-12-12 |
| Base revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation and problem statement

Eight registered Apache I12 offline selectors failed during import because the
retained final-review procedure still froze and loaded seven sources at their
former Parent paths. The current source map assigns those validators to the
Framework. A separate publisher selector found two current workflows missing
from both the explicit updater allowlist and its matching staging command.

## Implementation decision and rationale

Resolve the same seven logical Apache source IDs through the checked
`source_path(..., root=ROOT)` mapping for both hash freezing and batch import.
Keep the bytecode bypass, physical source hashes and loaded-versus-frozen
validator comparison. Add only `common-runtime-concurrency.yml` and
`fuzz-common.yml` to the publisher's explicit path allowlist and staging list.

## Acceptance criteria

- The eight Apache offline selectors import and preserve the source/hash
  validation and existing decisions.
- The publisher allows every current workflow and stages exactly its approved
  files, without directory-wide additions.
- The nine registered selectors have terminal PASS receipts under the official
  dispatcher on a source-bound candidate.

## Changed files

The retained Apache final-review procedure, the workflow updater source and
its workflow staging list change. The Framework gitlink is unchanged.

## Commands executed

Both Apache review test modules passed: 47/47. The publisher allowlist
regression passed. The official selected dispatcher completed nine/nine
selectors and nine/nine cases with no unrecorded ID. This is diagnostic
evidence from a changed Parent worktree, not a clean PR revision.

## Security impact

Apache review still hashes every validator before import and verifies the
actual loaded paths. Publisher write scope remains file-specific; its added
paths are two already present, pinned workflows. No process guard, auth or
host evidence requirement was relaxed.

## Runtime evidence

Run-private dispatcher and unit logs remain outside Git. These checks cover
offline review and publisher contracts, not actual Apache or Lighttpd host
acceptance.

## Known limitations

The full offline partition and H1/H2/H3 host inventories remain to be rerun on
a final clean Parent/Framework revision pair. A separate Framework change
repairs its own offline revision cache and subcase inventory.

## Remaining risks

Integration must preserve the separate Framework source binding and pass the
current-head CI and SonarCloud gates. An independent host attestation cannot
be inferred from these offline results.

## Checks not run and rationale

The complete 987-selector partition and host matrix require the final pair;
this candidate changed both Parent and Framework worktrees during diagnosis.

## Final diff and review status

The focused diff passed whitespace checks. A separate read-only security
review found no concrete flaw. PR and clean-head review remain required.
