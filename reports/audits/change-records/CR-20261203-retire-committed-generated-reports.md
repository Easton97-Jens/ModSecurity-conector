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

## Changed files

- `.github/workflows/lint.yml`
- `.gitignore`
- `reports/README.md`
- `reports/README.de.md`
- `reports/testing/test-coverage-overview.md` (removed)
- `reports/testing/test-coverage-overview.de.md` (removed)
- `reports/testing/runtime-validation-snapshot.json` (removed)
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.md`
- `reports/audits/change-records/CR-20261203-retire-committed-generated-reports.de.md`

## Commands executed

| Command | Result |
| --- | --- |
| `git grep` for both file names in Parent and Framework | only `lint.yml` and Framework generators/checks reference them; no inventory binding |
| `git check-ignore -v` on the three output paths | matched by the new rules |
| `check-connector-test-matrix.py` against this branch with Framework `8d5e7025` (current pin) and `98937062` (master) | PASS for both: generation, freshness, stable outputs, unchanged source checkouts |
| `ci/tools/new-change-record.py check`, `make check-bilingual-docs`, `make check-doc-links`, `git diff --check` | passed |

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
