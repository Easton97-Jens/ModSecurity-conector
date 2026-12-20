# Vier native C/C++-Connectoren

**Sprache:** [English](CR-20261220-four-native-connectors.md) | Deutsch

Das ausgewählte Produkt enthält nun Apache APXS, das NGINX-HTTP-Modul,
HAProxy HTX direkt im gepatchten Host und ein Modul für gepatchtes lighttpd.
Envoy, Traefik, externe HAProxy-Agentenwege sowie Stock-/Sidecar-lighttpd-
Produktwege und Beispiele wurden entfernt. Root-Build und aktive CI-Einstiege
wählen die vier nativen Hosts.

Die Framework-Änderung ist eine getrennte Voraussetzung. Ihr No-CRS-Inventar
deckt die vier nativen Hosts ab. Das aktuelle With-CRS/No-MRTS-Gate führt nur
Apache und gepatchtes lighttpd aus; NGINX und HAProxy HTX bleiben bis zu
qualifizierten nativen CRS-Laufzeit-Receipts blockiert. Ein altes
Agentenergebnis wird nicht als HTX-Ergebnis umbenannt.

Lokale Prüfungen: generierte Connector-Konfiguration und Compiler-Anleitungen,
logische Beispielmatrix, aktives Testinventar, Python-Workflow-Vertrag, native
Capabilities, No-CRS-Dokumentation, CRS-Matrix-Semantik, Syntax und
git diff --check. Vollständige Host-Laufzeittests wurden für diesen
Änderungsnachweis nicht ausgeführt; sie benötigen einen ausdrücklich
freigegebenen On-Demand-Lauf.
