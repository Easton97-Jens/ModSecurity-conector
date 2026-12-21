# HAProxy native binding sources

**Language:** English | [Deutsch](README.de.md)

`haproxy_modsecurity_binding.c/.h` and
`haproxy_modsecurity_mapper.c/.h` are compiled into the patched HAProxy
host by [the HTX overlay](../htx-overlay/build-overlay.sh). The binding
calls the libModSecurity C API; the mapper supplies Common transaction data.
`make -C connectors/haproxy build-modsecurity-binding` builds an
intermediate archive and checks the selected engine API. An archive alone
is not host runtime evidence.
