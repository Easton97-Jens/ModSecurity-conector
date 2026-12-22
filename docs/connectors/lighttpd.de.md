# Gepatchter nativer lighttpd-Connector

**Sprache:** [English](lighttpd.md) | Deutsch

Das ausgewählte Profil `lighttpd-patched` besteht aus dem repository-eigenen
C-Modul `mod_msconnector.so` und einem passenden gepatchten lighttpd-Core.
Das Modul wird im Hostprozess geladen und nutzt Common Runtime und
libModSecurity. Der Core-Patch stellt ausgeliehene Request-Body- und
HTTP/1.1-Identity-Response-Entity-Hooks bereit; ein eigenständiger
Connector-Dienst gehört nicht dazu.

## Build

Hostversion und Quellprüfsumme stehen in
[`lighttpd-version.contract`](../../connectors/lighttpd/lighttpd-version.contract).
Mit vorbereiteten Host- und libModSecurity-Build-Eingaben und `BUILD_ROOT`
außerhalb des Checkouts
`make -C connectors/lighttpd build-lighttpd-patched-host` ausführen.
`check-lighttpd-patched-host` prüft Binary-/Modul-Identität und
Konfigurationsladen. `runtime-smoke-lighttpd-patched` ist ein getrennt
freigegebener echter Host-Smoke.

## Annahme der Request-URI

Das Modul akzeptiert eine gemappte Request-URI mit bis zu `16383` Byte in
den Common-Transaktionsmetadaten. Eine längere URI erhält HTTP `414`, bevor
eine native Transaktion startet. Das Modul erhält einen terminalen
Request-Kontext, damit spätere Callbacks die Prüfung nicht neu starten oder
die Antwort ersetzen. Lighttpds eigene Request-Feldgrenze kann eine Anfrage
früher abweisen.

## Laufzeitgrenze

Ein passender Build und `lighttpd -tt` belegen noch nicht P1–P4,
Body-Streaming oder späte Aktionen. Der gepatchte Quellweg ist auf den
dokumentierten HTTP/1.1-Identity-Entity-Bereich begrenzt; gzip, brotli,
HTTP/2 und HTTP/3 brauchen getrennte Quellen- und Hostverträge. Den
aktuellen Nachweisumfang unter [Tests](../testing-and-evidence.de.md),
[Body-Inspection](../body-inspection-review-matrix.de.md) und
[Capabilities](../../connectors/lighttpd/capabilities.json) prüfen.
