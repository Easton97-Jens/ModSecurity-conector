# HAProxy HTX examples

**Language:** English | [Deutsch](README.de.md)

These examples configure the native `haproxy-htx` filter compiled into a
patched HAProxy binary. Choose [off](off/haproxy-htx.cfg),
[safe](safe/haproxy-htx.cfg), [strict](strict/haproxy-htx.cfg), or
[all](all/haproxy-htx.cfg) as a starting layout. The selected Phase-4
mode does not replace libModSecurity rules or engine body limits.

Build the host with
[`build-htx-overlay`](../../connectors/haproxy/README.md) before loading a
configuration. Replace host paths, rules, listeners, and artifact paths with
local values. A successful configuration load is separate from traffic
and capability evidence; see the [HAProxy guide](../../docs/connectors/haproxy.md).
