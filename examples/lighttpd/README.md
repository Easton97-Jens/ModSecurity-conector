# lighttpd patched native examples

**Language:** English | [Deutsch](README.de.md)

The [patched](patched/) layouts configure the native
`mod_msconnector.so` built with a matching patched lighttpd core.
Choose [off](patched/off/lighttpd.conf),
[safe](patched/safe/lighttpd.conf),
[strict](patched/strict/lighttpd.conf), or
[all](patched/all/lighttpd.conf). Keep the core and module ABI matched
and adapt local paths, rules, and listeners before loading the configuration.

Build with
[`build-lighttpd-patched-host`](../../connectors/lighttpd/README.md).
A configuration check establishes loading only; use the
[lighttpd guide](../../docs/connectors/lighttpd.md) and current run
artifacts for runtime behavior.
