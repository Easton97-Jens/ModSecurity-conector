# HAProxy native HTX connector

**Language:** English | [Deutsch](haproxy.de.md)

The selected `haproxy-htx` profile is a C filter compiled directly into a
version-checked patched HAProxy source tree. The repository-owned filter,
libModSecurity binding, mapper, and Common sources are copied by
[`htx-overlay/build-overlay.sh`](../../connectors/haproxy/htx-overlay/build-overlay.sh).
There is no separately running connector service.

## Build

Select a verified HAProxy source tree matching
[`version-contract.json`](../../connectors/haproxy/htx-overlay/version-contract.json),
the matching libModSecurity headers/library, and an external `BUILD_ROOT`. Then
run `make -C connectors/haproxy build-htx-overlay`. The Makefile builds the
binding archive, checks the overlay, and compiles the patched host.
`make -C connectors/haproxy check-htx-overlay` checks the source overlay
without running host traffic.

## Request URI admission

The native HTX filter accepts a request URI of up to `8192` bytes. A longer URI
receives HTTP `414` before the filter copies its request snapshot or starts a
native transaction. The configured event sink records a correlated protocol
error without retaining the oversized URI. HAProxy's own parser and buffer
limits can reject a request earlier.

## Placement

- Declare `filter modsecurity-htx` in the frontend and before
  `filter compression`. Behind the compression filter the rules would only see
  compressed bytes, so HAProxy refuses to start when the order is wrong within
  one proxy.
- `haproxy -c` loads the rules file and names the file and line of an error.
- `tune.bufsize`, the request-body settings, and the HTTP/3 build option are
  described in the [connector README](../../connectors/haproxy/README.md).

## Runtime boundary

The filter runs Phases 1 to 4 in HAProxy. The
[README table](../../README.md#what-each-connector-can-do) shows what was
tested on a running host. A compile, link, or declared capability is not a
P1–P4 runtime result. Current host evidence must record the selected binary,
rules, status/action observations, and run identity. See
[testing](../testing-and-evidence.md),
[body inspection](../body-inspection-review-matrix.md), and
[capabilities](../../connectors/haproxy/capabilities.json).
