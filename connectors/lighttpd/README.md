# lighttpd native connector

**Language:** English | [Deutsch](README.de.md)

The retained integration builds the C module
[`module/mod_msconnector.c`](module/mod_msconnector.c) with the matched
patched lighttpd core. The patch supplies borrowed request and HTTP/1.1
identity response entity hooks. The module maps these host inputs to
libModSecurity through [`src/lighttpd_modsecurity_mapper.c`](src/lighttpd_modsecurity_mapper.c)
and Common Runtime.

Use `make -C connectors/lighttpd build-lighttpd-patched-host` with an
external `BUILD_ROOT` and the selected lighttpd/libModSecurity build inputs.
`check-lighttpd-patched-host` checks the staged binary, matching module,
and configuration load. A build or config check is not P1–P4 runtime
qualification. The native runtime smoke is a separately gated host test;
consult the [lighttpd guide](../../docs/connectors/lighttpd.md) and
[capability declaration](capabilities.json) before relying on behavior.

The module is repository-owned. Host provenance is in
[ORIGIN](ORIGIN.md) and [the version contract](lighttpd-version.contract).
