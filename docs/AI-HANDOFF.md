# AI handoff

**Language:** English | [Deutsch](AI-HANDOFF.de.md)

## Snapshot and goal

Snapshot **2026-12-25 UTC** (Claude Code). Goal: all four native connectors,
Apache, NGINX, HAProxy (HTX), and lighttpd, work and answer alike where the
hosts allow it, and the documentation says what each of them can do.

- Merged: the corrections of the C review (Parent #595, Framework #314) and
  the removal of the retired connectors (Parent #602, Framework #316, #318).
- Merged: the common Phase 4 behavior, HTTP/2 and HTTP/3, the same request view
  for rules, and the tables in the [README](../README.md) (Parent #607).
- Merged: Apache holds the request body until Phase 2 is decided (Parent #613).
- In this change: the unused response companion is removed. HAProxy inspects
  everything in its own process.
- Archive: the branch `master_archiv_20261224` in both repositories keeps
  every removed file.

Read back the current head, CI and Sonar state before continuing. On
2026-12-24 the owner allowed merging the pull requests of this task in both
repositories once CI and Sonar are green.

## Relevant components and completed work

- Common: `response_hold.h` holds the limit of 64 KiB and the media types that
  are never held.
- Apache: `connectors/apache/src/msc_filters.c` holds the response and
  `msc_request_hold.c` the request body;
  `msc_apache_mapper.c` maps the path and the accepting address.
- NGINX: `ngx_http_modsecurity_body_filter.c` and
  `ngx_http_modsecurity_header_filter.c`.
- HAProxy: `htx-overlay/haproxy_modsecurity_htx_filter.c`.
- lighttpd: the core patch with stream hook interface 3 and
  `module/mod_msconnector.c`.

What the client sees is described in
[phase4-response-result.md](phase4-response-result.md), the protocols in
[protocol-parity.md](protocol-parity.md), and the request view in
[connectors/README.md](connectors/README.md#what-rules-see). Results are in
[CR-20261225-connector-parity](../reports/audits/change-records/CR-20261225-connector-parity.md).

## Decisions, rejected approaches and open work

- Owner decision of 2026-12-24: every connector holds a response of up to
  64 KiB until Phase 4 is decided. HTTP/2 and HTTP/3 are wanted where the host
  offers them.
- The Apache output filter stays before `mod_headers`. Behind `mod_deflate`,
  Phase 4 would inspect compressed bodies.
- Five NGINX protocol flags stay `not_implemented`, although the live test
  passed. A positive state requires a runner in the Framework.
- Do not change the branches `ModSecurity-conectoren`, `master2`, `rust` and
  `codex/rust-migration-20261222`.
- Approved by the owner for later pull requests, each with proof that nothing
  needs the files: `connectors/_template`, the Go tool files, unused Common
  sources and a shorter `.gitleaksignore`. Since 2026-12-25 also the outdated
  product facts in `.codex/context/`; the rules in those files stay unchanged.

## Repository-derived start, build and test commands

Use current `AGENTS.md`, routed policies, the root `Makefile` and the pinned
Framework. Relevant checks: `rtk make quick-check`,
`common/tests/run-unit-tests.sh`, `rtk make check-bilingual-docs`,
`rtk make check-doc-links`, `ci/tools/new-change-record.py check` with the
Framework in `PYTHONPATH`, and `rtk bypass git diff --check`.

## Next steps

1. Deliver the approved removals, Framework references first.
2. Remove the branches for the earlier Connector from the Framework tests.
3. Repair the opt-in HTTP/2 acceptance run for HAProxy in the Framework.
4. Run the canonical evidence targets of all four hosts.
