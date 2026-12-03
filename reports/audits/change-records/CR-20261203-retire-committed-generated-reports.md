# Change Record: CR-20261203-retire-committed-generated-reports

**Language:** English | [Deutsch](CR-20261203-retire-committed-generated-reports.de.md)

## Identity

| Field | Value |
| --- | --- |
| Change ID | CR-20261203-retire-committed-generated-reports |
| Date (UTC) | 2026-12-03 |
| Base revision | `a5e76c3a26fae4b066cc3d0fb93587dce301eaf0` |

## Motivation and problem statement

Generated reports are no longer kept in the Parent because the repository
changes faster than a generated snapshot stays current (review item B9). After
#462 three generated files were still committed under `reports/testing/`:

- `test-coverage-overview.md` and `.de.md`, marked "Generated file - do not
  edit manually";
- `runtime-validation-snapshot.json`, a runtime snapshot of 2026-06-16
  (commit `614c804`).

Pull requests also added several reports to `reports/` (up to 54 files in one
pull request, several Change Records in #462, #468 and #472), and records
stayed in the tree after they were superseded.

## Acceptance criteria

- The three files are removed.
- `lint.yml` no longer requires `reports/testing/test-coverage-overview.md`.
- `.gitignore` keeps all generator outputs out of commits:
  `reports/testing/generated/`, `test-coverage-overview{,.de}.md` and
  `runtime-validation-snapshot.json`.
- `reports/README.md` and `.de.md` state that generated reports are not
  committed.
- The Framework check `check-connector-test-matrix.py` still passes: it
  renders the matrix in a private clone and proves that generation works.
- `reports/README.md`, `.de.md` and `AGENTS.md` set two rules: a pull request
  adds at most one report, its EN/DE Change Record, and updates it for later
  commits; a report whose last change on `master` is more than seven days old
  is removed from the tree, except files that active checks read.
- The change-record index lists no records, so pull requests do not edit it,
  and it names the archive revision of every removed record.
- `20261109-02-private-sonar-callers`, last changed on 2026-11-15, is archived.
- The canonical agent policy `.codex/context/documentation-and-traceability.md`,
  which Codex and Claude read through `AGENTS.md`, carries the same rule and a
  rule for local task reports in `.codex/Analyse/` and `.codex/reports/`: one
  report per pull request, updated for later runs, archived after seven days.
- The Parent catalog `.codex/inheritance-manifest.toml` carries the new policy
  digest and corrects the `PARENT-SONARQUBE-POLICY` digest that #476 left
  stale. Framework #225 (`3d7ac066`, merged first) inherits both digests. The
  Parent pin follows through the standard `update-submodules.yml` bot pull
  request, which also moves the 28 workflow `uses:` references.

## Implementation decision and rationale

Parent-only change. The Framework already tolerates the missing files:
`check-response-body-promotion.py` skips absent inputs, the case-matrix
generator treats a missing snapshot as no runtime data, and
`current_verified_run_id()` falls back to the Git revision. The isolated
matrix check renders into a private clone, so ignored outputs never reach the
source checkout. The configuration inventory
`reports/connector-configuration-inventory.json` stays: it is derived from
source and checked for parity in CI, so it cannot go stale. The historical
lighttpd case input stays because the active inventory binds it.

The seven-day rule uses the date of the last change on `master`, which Git
records for every file. Only Change Records are affected today: `current/`,
the configuration inventory, the architecture and evidence audit and the
historical audit inputs are read by active checks. Removed records follow the
#462 convention and stay reachable through a revision link.

## Changed files

- `.github/workflows/lint.yml`
- `.gitignore`
- `.codex/context/documentation-and-traceability.md`
- `.codex/inheritance-manifest.toml`
- `AGENTS.md`
- `reports/README.md`
- `reports/README.de.md`
- `reports/testing/test-coverage-overview.md` (removed)
- `reports/testing/test-coverage-overview.de.md` (removed)
- `reports/testing/runtime-validation-snapshot.json` (removed)
- `reports/audits/change-records/README.md`
- `reports/audits/change-records/README.de.md`
- `reports/audits/change-records/20261109-02-private-sonar-callers.md` (archived)
- `reports/audits/change-records/20261109-02-private-sonar-callers.de.md` (archived)
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.md`
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| `git grep` for both file names in Parent and Framework | only `lint.yml` and Framework generators/checks reference them; no inventory binding |
| `git check-ignore -v` on the three output paths | matched by the new rules |
| `git log -1 --format=%cs` for every file under `reports/` | older than seven days: the three removed generated files, `20261109-02-private-sonar-callers`, and files read by active checks |
| `.codex/bin/validate-codex-inheritance.py --check --repository parent` | OK; before the change it reported the stale `PARENT-SONARQUBE-POLICY` digest |
| Framework #225 `[[inherit]]` entries against this Parent catalog | 21 entries, 0 mismatches |
| CI with the gitlink alone moved to `3d7ac066` (`6f957635`) | 28 checks failed: the workflow `uses:` references still named `865c3bee`; the pin was taken back out of this pull request |
| `git grep` for `20261109-02-private-sonar-callers` and `architecture-and-evidence` | the record is not referenced; the audit is read by the Framework Apache adoption check and stays |
| `check-connector-test-matrix.py` against this branch with Framework `8d5e7025` (current pin) and `98937062` (master) | PASS for both: generation, freshness, stable outputs, unchanged source checkouts |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `make lint`, `git diff --check` (after the rule change, on `4becf4d3` with Framework `865c3bee`) | passed |

## Security impact

None. No runtime or connector code changes.

## Runtime evidence

None; no runtime claim changes. The removed snapshot was historical.

## Known limitations

The Framework generators still default to writing into `reports/testing/`
during a local run; `.gitignore` keeps those outputs out of commits.

## Remaining risks

A new generator output path outside the ignored paths would show up as
untracked and could be committed by mistake.

## Checks not run and rationale

No host run; the change removes documentation artifacts only.

## Final diff and review status

The scoped Parent diff was reviewed before the commit. Pull request CI, review
and the SonarQube Cloud Quality Gate are read back on the pull request.
