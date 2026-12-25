# lighttpd connector: state and open work

**Language:** English | [Deutsch](TODO.de.md)

Status: native lighttpd module for a patched host, tested with HTTP/1.1 and HTTP/2

The [README table](../../README.md#what-each-connector-can-do) compares all
four connectors. This page lists what is done and what is missing for lighttpd.

## Done

Tested on 2026-12-25 on a running lighttpd 1.4.85 with the connector patches
and libModSecurity 3.0.18:

- [x] Allow, deny, and redirect in Phases 1 to 4
- [x] Phase 4 result for small and large responses in `safe`, `strict`, and
  `off`
- [x] HTTP/1.1 and HTTP/2, with and without TLS
- [x] Responses that the host compresses with gzip. lighttpd compresses only a
  response that is already complete, so backend responses over 64 KiB can
  reach the client uncompressed.
- [x] OWASP CRS 4.30.0: normal requests pass, attacks are blocked
- [x] Audit log, reload under traffic, and refusal of a broken rules file
- [x] Aborted client connections leave no open descriptors behind

Code and build:

- [x] The patched host and the native module are built together and checked for
  a matching version.
- [x] The build can include `mod_openssl` for HTTP/2 over TLS
  (`LIGHTTPD_PATCHED_OPENSSL=1`).

## Open

- [ ] Run `make no-crs-baseline-lighttpd` and `make evidence-check-lighttpd` on
  the current revision and keep the artifacts. Both are **NOT EXECUTED**. Until
  then `capabilities.json` says `implemented_not_asserted` and not `verified`.
- [ ] Define capability flags for audit log and reload. The flag catalog
  belongs to the Framework.
- [ ] Load tests with many parallel connections.

The labels `link_verified`, `minimal_runtime_smoke`, and `partial_runtime_path`
in `metadata.c` describe the build. They are no result of a canonical run.
