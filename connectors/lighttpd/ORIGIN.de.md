# Herkunft des lighttpd-Connectors

**Sprache:** [English](ORIGIN.md) | Deutsch

Die verbleibende Integration ist das repository-eigene native
`mod_msconnector.so`, gebaut zusammen mit dem passenden gepatchten
lighttpd-Core. Modul, Mapper, Patch und Build-Skripte sind
Repository-Quellen; es wird kein Upstream-Connector importiert.
Der Core-Quellstand und seine Prüfsumme stehen in
[`lighttpd-version.contract`](lighttpd-version.contract). Das Framework
bereitet die Hostquelle außerhalb dieses Repositorys vor.

`build/build_patched_host.sh` erstellt den gepatchten Core und das
ABI-passende Modul. Ein erfolgreicher Build oder `lighttpd -tt` ist noch
kein Nachweis für P1–P4, Streaming oder späte Aktionen. Dafür sind aktuelle
Host-Läufe und passende Artefakte nötig; historische Ergebnisse gelten nur
für ihre aufgezeichnete Revision.
