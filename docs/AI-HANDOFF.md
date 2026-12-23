# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-23 UTC** (Claude Code). Goal: `master` keeps only the four
native C/C++ connectors Apache, NGINX, HAProxy (HTX) and lighttpd with
`common/`, and the findings of the C review are corrected. The first step
contains corrections only. Removals follow in separate pull requests.

- Parent branch: `claude/master-c-findings-20261223`, base
  `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef`.
- Framework branch: `claude/connector-c-findings-20261223`, base
  `c8a56db5ead33bf7e00fdef61e46c768286ab8b9`.

Both are delivered as Draft PRs. Read back their current head, CI and Sonar
state before continuing. No merge is authorized.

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
[CR-20261222-common-c-findings](../reports/audits/change-records/CR-20261222-common-c-findings.md).

## Changes selected for the PR

Common, the four connectors, `examples/haproxy/`, the Apache compiler guide,
the Change Record pair and this handoff pair. No gitlink, workflow or MRTS
change. The Framework PR contains test repairs only.

## Decisions, rejected approaches and open work

- The Apache output filter stays before `mod_headers`. Behind `mod_deflate`,
  Phase 4 would inspect compressed bodies.
- Phase 4 results are documented per host and not unified, because the hosts
  differ in how long they can hold a response.
- Do not change the branches `ModSecurity-conectoren`, `master2`, `rust` and
  `codex/rust-migration-20261222`.
- Open: the list of files to keep, to remove or to clarify needs approval
  before any deletion. Create a new archive branch from `master` in both
  repositories before the first deletion; `master_archiv` is outdated.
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

1. Read back both Draft PRs: head, CI, reviews and Sonar Quality Gate.
   Remediate only task-owned findings with follow-up commits.
2. After approval, merge the Framework PR and update the pin through the
   `Update submodules` workflow.
3. After approval of the list, create the archive branches and prepare the
   removals as separate Draft PRs.
