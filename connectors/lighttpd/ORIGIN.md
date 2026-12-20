# lighttpd Connector Origin

**Language:** English | [Deutsch](ORIGIN.de.md)

The retained integration is the repository-owned native
`mod_msconnector.so` built with the matched patched lighttpd core.
The module, mapper, patch, and build scripts are repository source; no
upstream connector implementation is imported. The host source selection
and checksum are in [`lighttpd-version.contract`](lighttpd-version.contract).
The Framework prepares that host source outside this repository.

`build/build_patched_host.sh` builds the patched core and ABI-matched
module. A successful build or `lighttpd -tt` does not establish P1–P4,
streaming, or late-action behavior. Those claims require current host runs
and matching artifacts; historical results apply only to their recorded
revision.
