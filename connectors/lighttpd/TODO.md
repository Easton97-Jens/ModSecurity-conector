# lighttpd native connector work

**Language:** English | [Deutsch](TODO.de.md)

- [x] Keep the matched patched host and native module build.
- [x] Remove the external sidecar and bridge starter from the selected product.
- [ ] Requalify the four-host No-CRS inventory against the patched host and
  retain exact run artifacts.
- [x] Retain the selected native With-CRS block case and its scoped receipt.
- [ ] Verify request and response body hooks, late actions, and transport
  boundaries with current host evidence before promoting capabilities.

A build alone leaves `no-crs-baseline-lighttpd` and `evidence-check-lighttpd`
**NOT EXECUTED**. `capabilities.json` remains declarative; capabilities
marked `implemented_not_asserted` are not verified.

The `metadata.c` labels `link_verified`, `minimal_runtime_smoke`, and
`partial_runtime_path` do not establish current host-run evidence for this
change. The four-host run remains **NOT EXECUTED**.
