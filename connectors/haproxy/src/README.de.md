# Native HAProxy-Binding-Quellen

**Sprache:** [English](README.md) | Deutsch

`haproxy_modsecurity_binding.c/.h` und
`haproxy_modsecurity_mapper.c/.h` werden vom
[HTX-Overlay](../htx-overlay/build-overlay.sh) in den gepatchten HAProxy-Host
einkompiliert. Das Binding ruft die libModSecurity-C-API auf; der Mapper
liefert Common-Transaktionsdaten. `make -C connectors/haproxy
build-modsecurity-binding` baut ein Zwischenarchiv und prüft die gewählte
Engine-API. Das Archiv allein ist kein Host-Laufzeitnachweis.
