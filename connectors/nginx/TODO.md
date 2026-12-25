# NGINX connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native NGINX module, tested with HTTP/1.1, HTTP/2, and HTTP/3

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page lists what is done and what is missing for NGINX.

## Done

Tested on 2026-12-25 on a running NGINX 1.31.11 and libModSecurity 3.0.18:

- [x] Allow, deny, and redirect in Phases 1 to 4
- [x] Phase 4 result for small and large responses in `safe`, `strict`, and
  `off`
- [x] HTTP/1.1, HTTP/2 (with and without TLS), and HTTP/3
- [x] Responses that the host compresses with gzip
- [x] OWASP CRS 4.30.0: normal requests pass, attacks are blocked
- [x] Audit log, reload under traffic, and refusal of a broken rules file
- [x] Aborted client connections leave no open descriptors behind

Code and build:

- [x] The dynamic module is the
  [supported build](../../docs/build/compilers/nginx.md). `config` keeps a
  static branch for the test-only body-buffer fixture.
- [x] License of the imported code: Apache-2.0, recorded per file in
  [ORIGIN.md](ORIGIN.md) and `SOURCE_MAP.json`. Check each further import.
- [x] Filter ordering is documented under
  [Filter order](README.md#filter-order).

## Open

- [ ] Bind the HTTP/2 and HTTP/3 tests to a Framework runner. Until then five
  protocol flags in `capabilities.json` stay `not_implemented`, although the
  live test passed; the flags state this as their reason.
- [ ] Run `make no-crs-baseline-nginx` and `make evidence-check-nginx` on the
  current revision and keep the artifacts. Both are **NOT EXECUTED**. Until
  then `capabilities.json` says `implemented_not_asserted` and not `verified`.
- [ ] Define capability flags for audit log and reload. The flag catalog
  belongs to the Framework.
- [ ] Load tests with many parallel connections.
