# Gepatchter nativer lighttpd-Connector

**Sprache:** [English](lighttpd.md) | Deutsch

Das ausgewählte Profil `lighttpd-patched` besteht aus dem repository-eigenen
C-Modul `mod_msconnector.so` und einem passenden gepatchten lighttpd-Core. Das
Modul wird im Hostprozess geladen und nutzt Common Runtime und libModSecurity.
Der Core-Patch ergänzt Hooks für den Request-Body und für den Response-Body,
bevor dieser komprimiert oder in Chunks verpackt wird. Ein eigenständiger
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

Das Modul akzeptiert eine gemappte Request-URI mit bis zu `16383` Byte in den
Common-Transaktionsmetadaten. Eine längere URI erhält HTTP `414`, bevor eine
native Transaktion startet. Das Modul erhält einen terminalen Request-Kontext,
damit spätere Callbacks die Prüfung nicht neu starten oder die Antwort
ersetzen. Lighttpds eigene Request-Feldgrenze kann eine Anfrage früher
abweisen.

## Laufzeitgrenze

Das Modul führt Phase 1 bis 4 für HTTP/1.1 und HTTP/2 aus. Die
[Tabelle in der README](../../README.de.md#was-jeder-connector-kann) zeigt, was
an einem laufenden Server getestet wurde. Ein passender Build und
`lighttpd -tt` allein belegen kein P1–P4-Verhalten. Den aktuellen
Nachweisumfang unter [Tests](../testing-and-evidence.de.md),
[Body-Inspection](../body-inspection-review-matrix.de.md) und
[Capabilities](../../connectors/lighttpd/capabilities.json) prüfen.
