# HAProxy connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native HAProxy HTX filter, tested with HTTP/1.1, HTTP/2, and HTTP/3

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page lists what is done and what is missing for HAProxy.

## Done

Tested on 2026-12-25 on a running HAProxy 3.2.28 with the HTX overlay and
libModSecurity 3.0.18:

- [x] Allow, deny, and redirect in Phases 1 to 4
- [x] Phase 4 result for small and large responses in `safe`, `strict`, and
  `off`
- [x] HTTP/1.1, HTTP/2 (with and without TLS), and HTTP/3
- [x] Responses that the host compresses with gzip
- [x] OWASP CRS 4.30.0: normal requests pass, attacks are blocked
- [x] Audit log, reload under traffic, and refusal of a broken rules file
- [x] Aborted client connections leave no open descriptors behind

Code and build:

- [x] The version-checked HTX overlay and the libModSecurity binding are the
  only product path in the host.
- [x] `haproxy -c` loads the rules file and reports a broken rule.

## Open

- [ ] Remove the `response-companion-socket` path. It served the external
  agent, which no longer exists.
- [ ] Accept rules directly in the HAProxy configuration. Today only
  `rules-file` works.
- [ ] Repair the opt-in HTTP/2 acceptance run of the Framework, which cannot
  start since the Envoy files were removed.
- [ ] Run `make no-crs-baseline-haproxy` and `make evidence-check-haproxy` on
  the current revision and keep the artifacts. Both are **NOT EXECUTED**. Until
  then `capabilities.json` says `implemented_not_asserted` and not `verified`.
- [ ] Define capability flags for audit log and reload. The flag catalog
  belongs to the Framework.
- [ ] Load tests with many parallel connections.
