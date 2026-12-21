# Herkunft des HAProxy-Connectors

**Sprache:** [English](ORIGIN.md) | Deutsch

Die verbleibende HAProxy-Integration ist der repository-eigene native
HTX-Filter. `htx-overlay/build-overlay.sh` kopiert Filter, C-Binding, Mapper,
Common-Quellen und den schmalen Makefile-Patch in einen isolierten,
versionsgeprüften HAProxy-Quellbaum. Der Filter wird in diesen Host
einkompiliert und mit libModSecurity verbunden. Der Upstream-HAProxy-Quellcode
und seine Header werden hier nicht vendort.

| Quelle | Herkunft | Rolle |
| --- | --- | --- |
| `htx-overlay/haproxy_modsecurity_htx_filter.c` | Repository-eigen | Host-HTX-Hooks und ModSecurity-Transaktion |
| `htx-overlay/haproxy-makefile.patch` | Repository-eigen | Zusätzliche HAProxy-Build-Integration |
| `src/haproxy_modsecurity_binding.c` und `src/haproxy_modsecurity_mapper.c` | Repository-eigen | Vom Filter genutzte libModSecurity- und Common-Abbildung |
| `metadata.c`, `capabilities.json` und `Makefile` | Repository-eigen | Deklarierter Umfang und lokale Build-Einstiege |

Hostversion und Quellidentität stehen in
[`htx-overlay/version-contract.json`](htx-overlay/version-contract.json).
Es wurde keine Upstream-Connector-Implementierung importiert. Für Aussagen zu
P1–P4, späten Aktionen und Protokollen sind ein aktueller Host-Build und
passende Laufartefakte erforderlich. Historische Läufe gelten nur für ihre
aufgezeichneten Revisionen.
