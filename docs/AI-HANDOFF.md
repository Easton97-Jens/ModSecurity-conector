# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-24 UTC** (Claude Code). Goal: `master` keeps only the four
native C/C++ connectors Apache, NGINX, HAProxy (HTX) and lighttpd with
`common/`, and the findings of the C review are corrected. The corrections are
merged. The removals follow in separate pull requests. After that, all four
connectors get the same visible behaviour where the hosts allow it.

- Merged on 2026-12-24: Parent #595 (`d702b3fc`), Framework #314 (`90556406`),
  Framework #316 (`03227e48`) and the pin update, Parent #604 (`7423095b`).
- Open: Parent #602 on the branch `claude/remove-retired-paths-20261224`.
- Archive: the branch `master_archiv_20261224` in both repositories keeps
  every removed file.

Read back the current head, CI and Sonar state before continuing. On
2026-12-24 the owner allowed merging the pull requests of this task in both
repositories once CI and Sonar are green.

## Relevant components and completed work

- Common contracts: the reviewed branch `claude/c-findings-20261222` is merged.
- Apache: `connectors/apache/src/msc_filters.c` reads an unread request body
  before the response; `build/apxs-wrapper.in` compiles with `-O2`.
- NGINX: `ngx_http_modsecurity_module.c` builds fallback transaction IDs that
  stay unique across restarts.
- lighttpd: the mapper opens body files with `O_CLOEXEC`.
- HAProxy: no build warnings, direct overlay builds work, and three example
  configurations load again.
- Each connector README describes the visible result of a Phase 4 match.

Facts, commands and runtime results are in
[CR-20261222-common-c-findings](../reports/audits/change-records/CR-20261222-common-c-findings.md)
and, for the removals, in
[CR-20261224-remove-retired-paths](../reports/audits/change-records/CR-20261224-remove-retired-paths.md).

## Changes selected for the PR

Parent #602 removes retired Envoy, Traefik and SPOE files, 15 unused Common
modules, the job `connector-parser-fuzz` and old Change Records. Framework #316
removed the tests and tools for these products. No gitlink or MRTS change.

## Decisions, rejected approaches and open work

- The Apache output filter stays before `mod_headers`. Behind `mod_deflate`,
  Phase 4 would inspect compressed bodies.
- Owner decision of 2026-12-24: every connector shall hold a response of up to
  64 KiB until Phase 4 is decided, so that all of them answer with 403. The
  README files describe the current state, which still differs per host.
- Do not change the branches `ModSecurity-conectoren`, `master2`, `rust` and
  `codex/rust-migration-20261222`.
- `response_companion_transport.c` stays in #602, because the HAProxy filter
  still offers `response-companion-socket`. The owner has approved removing the
  complete companion path in a later pull request.
- Also approved for later pull requests, each with proof that nothing needs the
  files: `connectors/_template`, the Go tool files, unused Common sources and a
  shorter `.gitleaksignore`.
- HTTP/2 and HTTP/3 support is wanted where the host offers it.
- Open: known limitations of the hosts are listed in the Change Record.

## Executed checks and limitations

| Scope | Result and boundary |
| --- | --- |
| `make -k quick-check` | passed; optional NGINX C17 lint blocked without NGINX sources |
| `common/tests/run-unit-tests.sh`, plain and ASan/UBSan | passed |
| Builds of all four connectors against libModSecurity 3.0.18 | passed without project warnings |
| Real requests on all four hosts | Apache, NGINX and HAProxy passed; lighttpd has one known deviation for malformed chunks |

HTTP/3, load tests and Valgrind were not run. Raw results are in the external
run root `master-c-findings-20261223` and are not committed.

## Repository-derived start, build and test commands

Use current `AGENTS.md`, routed policies, the root `Makefile` and the pinned
Framework. Relevant checks: `rtk make quick-check`,
`common/tests/run-unit-tests.sh`, `rtk make check-bilingual-docs`,
`rtk make check-doc-links`, `ci/tools/new-change-record.py check` with the
Framework in `PYTHONPATH`, and `rtk bypass git diff --check`.

## Next steps

1. Check CI and Sonar of Parent #602 and merge it.
2. Deliver the common Phase 4 behaviour, Framework changes first.
3. Deliver the approved removals and the status table in `README.md`.
