# lighttpd patched native connector

**Language:** English | [Deutsch](lighttpd.de.md)

The selected `lighttpd-patched` profile consists of the repository-owned
C module `mod_msconnector.so` and a matched patched lighttpd core. The
module is loaded in the host process and uses Common Runtime and
libModSecurity. The core patch provides borrowed request-body and HTTP/1.1
identity response entity hooks; it does not add a separate connector service.

## Build

The host version and source checksum are selected by
[`lighttpd-version.contract`](../../connectors/lighttpd/lighttpd-version.contract).
With the host and libModSecurity build inputs ready and `BUILD_ROOT`
outside the checkout, run
`make -C connectors/lighttpd build-lighttpd-patched-host`.
`check-lighttpd-patched-host` checks the binary/module identity and
configuration load. `runtime-smoke-lighttpd-patched` is a separately
gated real-host smoke.

## Request URI admission

The module accepts a mapped request URI of up to `16383` bytes in the Common
transaction metadata. A longer URI receives HTTP `414` before a native
transaction starts. The module retains a terminal request context so later
callbacks cannot restart inspection or replace that response. Lighttpd's own
request-field limit can reject a request earlier.

## Runtime boundary

A matched build and `lighttpd -tt` do not establish P1–P4, body streaming,
or late-action behavior. The patched source path is limited to the
documented HTTP/1.1 identity entity scope; gzip, brotli, HTTP/2, and
HTTP/3 need separate source and host contracts. Consult
[testing](../testing-and-evidence.md), [body inspection](../body-inspection-review-matrix.md),
and [capabilities](../../connectors/lighttpd/capabilities.json) for the
current evidence boundary.
