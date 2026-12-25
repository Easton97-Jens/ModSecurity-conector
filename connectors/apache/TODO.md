# Apache connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native Apache module, tested with HTTP/1.1 and HTTP/2

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page lists what is done and what is missing for Apache.

## Done

Tested on 2026-12-25 on a running Apache 2.4.72 and libModSecurity 3.0.18:

- [x] Allow, deny, and redirect in Phases 1 to 4
- [x] Phase 4 result for small and large responses in `safe`, `strict`, and
  `off`
- [x] HTTP/1.1 and HTTP/2, with and without TLS
- [x] Responses that the host compresses with gzip
- [x] OWASP CRS 4.30.0: normal requests pass, attacks are blocked
- [x] Audit log, reload under traffic, and refusal of a broken rules file
- [x] Aborted client connections leave no open descriptors behind

Code and build:

- [x] The Autotools/APXS build works with Apache development tools.
- [x] License of the imported code: Apache-2.0, recorded per file in
  [ORIGIN.md](ORIGIN.md) and `SOURCE_MAP.json`. Check each further import.

## Open

- [ ] Hold the request body until Phase 2 is decided. Today the backend can
  receive body bytes before the decision. Design:
  [pre-forward verdict gate](../../docs/connectors/apache-phase-gate-plan.md).
- [ ] Run `make no-crs-baseline-apache` and `make evidence-check-apache` on the
  current revision and keep the artifacts. Both are **NOT EXECUTED**. Until
  then `capabilities.json` says `implemented_not_asserted` and not `verified`.
- [ ] Define capability flags for audit log and reload. The flag catalog
  belongs to the Framework.
- [ ] Load tests with many parallel connections.
