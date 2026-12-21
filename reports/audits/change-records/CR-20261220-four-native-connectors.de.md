# Vier native C/C++-Connectoren

**Sprache:** [English](CR-20261220-four-native-connectors.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261220-four-native-connectors |
| Datum (UTC) | 2026-12-20 |
| Basis-Revision | fc1fe1e27729d2a60496c42d3ed97a11ef0ec9ab |

## Motivation und Problemstellung

Das Produkt wählte sechs Hostfamilien und externe Kompatibilitätswege. Der
gewünschte Umfang besteht aus vier C/C++-Integrationen als Modul oder direkt
im Host: Apache APXS, NGINX-HTTP-Modul, HAProxy HTX und gepatchtes lighttpd.

## Akzeptanzkriterien

Nur diese vier Produkt-Connectoren bleiben. Root-Build, aktive CI,
Profilregister, Konfigurationsbeispiele und Dokumentation wählen native
Pfade. Gitlink, Versions-Lock und CI-Workflows müssen dieselbe Framework-
Revision binden.

## Implementierungsentscheidung und Begründung

Envoy, Traefik, externe HAProxy-Agentenwege und Stock-/Sidecar-lighttpd-
Produktwege entfallen. Der direkt einkompilierte HAProxy-HTX-Filter und das
gepatchte lighttpd-Modul bleiben. Ein separater Framework-PR begrenzt die
aktive Testauswahl; historische Spezialdefinitionen bleiben außerhalb der
Standardsuite erhalten.

## Geänderte Dateien

Connector-Verzeichnisse, Root-Makefile, Profilregister, Beispiele,
englische/deutsche Connector-Dokumentation, aktive CI-Workflows,
Versions-Lock, Framework-Gitlink und aktuelle Readiness-Notizen wurden
angepasst. Die Framework-Änderung ist für die gepinnte Revision Voraussetzung.

## Ausgeführte Befehle

Lokale Prüfungen bestanden für die generierte Konfigurationsreferenz und
Compiler-Anleitungen, die Beispielmatrix mit vier Profilen und zwölf
Varianten, das aktive Inventar mit vollständigem Spezialistenarchiv,
Python-Workflow-Vertrag mit 46 Jobs, native Capabilities,
No-CRS-Dokumentation, CRS-Matrix-Semantik, Syntax der geänderten Dateien
und git diff --check.

## Security-Auswirkung

Es wird keine neue Host-Security- oder CRS-Qualifikation behauptet.
Evidenz externer Wege wird nicht als Beleg für HAProxy HTX oder einen
anderen nativen Host verwendet.

## Runtime-Evidence

Das ausgewählte With-CRS/No-MRTS-Gate nutzt Apache und gepatchtes lighttpd.
NGINX und HAProxy HTX bleiben bis zu eigenen nativen CRS-Receipts blockiert.
Dieser Nachweis enthält kein neues Ergebnis eines vollständigen Host-Laufs.

## Bekannte Einschränkungen

Historische Spezialfälle verbleiben im Framework-Archiv für eine ausdrücklich
gewählte On-Demand-Ausführung. Aktives Produkt und Standardtests wählen
vier native Hosts.

## Verbleibende Risiken

Host-Builds und Live-Transportverhalten benötigen gesonderte Integrationsläufe.
GitHub Actions bleibt das plattformübergreifende Gate für den PR.

## Nicht ausgeführte Prüfungen mit Begründung

Volle Host-Laufzeittests mit ON_DEMAND_TESTS=1 wurden nicht gestartet, weil
die Repository-Regel dafür eine gesonderte Freigabe verlangt.

## Finaler Diff- und Review-Status

Lokaler Diff, Gitlink und CI-Pins wurden geprüft. Die Änderung ist als
Draft-PR für CI- und Maintainer-Review eingereicht.
