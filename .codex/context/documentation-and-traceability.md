# Documentation and Traceability

## Bilingual documentation

Versioned reader-facing technical documentation uses English as the technical primary and a complete German companion, normally `name.md` / `name.de.md`.

Maintain both in the same task with equivalent features, prerequisites, warnings, examples, commands, limitations, evidence boundaries, risks, links/tables, and actual status.

Keep technical literals unchanged between languages: code, identifiers, paths, commands/options, config keys, protocol names, hashes/IDs/URLs, exact error messages, and machine-readable content.

Local `AGENTS.md` and `.codex/` control-plane files do not require German companions unless explicitly requested.

## Generated material

Generated documentation/reports must be changed through their documented source/generator. Do not hand-edit generated output as a substitute.

## Change Records

Every non-trivial versioned product change uses the repository's current `docs/change-traceability.md` convention and the established `reports/audits/change-records/` location/templates.

The EN/DE Change Record must truthfully describe scope, old/new behavior, actual changed files/tests, executed commands/results, checks not run, security/compatibility impact, documentation pairs, generated artifacts, limitations/residual risk, and real delivery facts when they exist.

Never invent SHA, PR number, CI/review/Sonar result, merge status, runtime evidence, or delivery outcome.

A pull request adds at most one report to `reports/`: its EN/DE Change Record. Later commits, review rounds, and CI or SonarQube Cloud results of the same pull request update that record; they add no second record, audit, or evidence file. A report whose last change on `master` is more than seven days old is removed from the tree and linked by revision in the change-record index; files that active checks read keep their paths. `reports/README.md` holds the details.

## Local task reports

Task and analysis reports under `.codex/Analyse/` and `.codex/reports/` are local and not versioned. Keep one report per pull request, named with repository and PR number, and update it for later runs instead of adding another; an investigation without a pull request keeps one report. Move reports whose last change is more than seven days old to the folder's `archive/` with the same subpath; never delete or overwrite them. The `README.md` of each folder holds the naming scheme and the archive command.

## PR lifecycle evidence

For actual authorized PR lifecycle work retain only observed repository-scoped facts: ownership/authorization, current head SHA, dependencies/order, required checks/reviews/conversations/Sonar, merge/closure result, resulting master SHA where applicable, restoration, and branch-cleanup disposition.

Parent, Framework, and MRTS lifecycle evidence remain separate even when cross-repository ordering is described.
