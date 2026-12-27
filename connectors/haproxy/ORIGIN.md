# HAProxy Connector Origin

**Language:** English | [Deutsch](ORIGIN.de.md)

The retained HAProxy integration is the repository-owned native HTX filter.
`htx-overlay/build-overlay.sh` copies the filter, its C binding and mapper,
the Common sources, and the narrow Makefile patch into an isolated,
version-checked HAProxy source tree. The filter is compiled into that host and
links to libModSecurity. This repository does not vendor the upstream HAProxy
source or headers.

| Source | Origin | Role |
| --- | --- | --- |
| `htx-overlay/haproxy_modsecurity_htx_filter.c` | Repository-authored | Host HTX hooks and ModSecurity transaction bridge |
| `htx-overlay/haproxy-makefile.patch` | Repository-authored | Additive HAProxy build integration |
| `src/haproxy_modsecurity_binding.c` and `src/haproxy_modsecurity_mapper.c` | Repository-authored | libModSecurity and Common mapping used by the filter |
| `metadata.c`, `capabilities.json`, and `Makefile` | Repository-authored | Declared scope and local build entry points |

The upstream host version and source identity are pinned in
[`htx-overlay/version-contract.json`](htx-overlay/version-contract.json).
No upstream connector implementation is imported. A current host build and
matching run artifacts are required before claiming P1–P4 behavior, late
actions, or protocol support. Historical runs belong to their recorded
revisions and are not current qualification.
