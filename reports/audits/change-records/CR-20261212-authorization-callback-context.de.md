# Fehlerdiagnostik der Autorisierungs-Callbacks isolieren

**Sprache:** [English](CR-20261212-authorization-callback-context.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-authorization-callback-context |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `ed597c8951ef8b2c5ee2be06ebd717758f664720` |

## Motivation und Problemstellung

Fünf native Sonar-Jobs meldeten C-Security S5145 an zwei indirekten Common-Autorisierungsaufrufen. Je Target ordneten drei Befunde die Aufrufe einer Protokollfunktion zu. Die eingesetzten Envoy- und Traefik-Callbacks verwenden die Transaktion zur Eigentumsübergabe oder zur Bestätigung der privaten Antwort. Bei Fehlern dürfen sie eine Diagnose leer lassen. Bisher teilten sie den Diagnosepuffer der Anfragenverarbeitung.

## Implementierungsentscheidung und Begründung

Jeder Callback erhält ein typisiertes Aufrufobjekt. Der Dienst initialisiert vor dem Aufruf eine eigene Diagnose. Fehler werden weiter anhand fester Code- und Quellenkennungen protokolliert. Die Callback-Sperre, Rückgabekonventionen, Eigentumsübergabe und geschützte Reservierung bleiben erhalten. Aufruf- und Diagnoseobjekt gelten für die Dauer des Aufrufs.

## Akzeptanzkriterien

- Antwortcodes, Eigentumsübergabe und Cleanup bei erfolgreichen und fehlgeschlagenen Callbacks erhalten.
- Einzeilige klassifizierte Diagnose und bestehende begrenzte Runtime-Prüfung erhalten.
- Envoy- und Traefik-Produzenten bauen und die vollständige native Matrix auf der vorgeschlagenen Revision auswerten.

## Geänderte Dateien

Common-Autorisierungsdienst und Callback-Header, beide Adapter-Anbindungen und der Common-Autorisierungsregressionstest.

## Ausgeführte Befehle

Die Common-Prüfungen im regulären Build und mit ASan/UBSan bestanden. Envoy ext_authz, ext_proc und composite sowie der Traefik-ForwardAuth-Dienst wurden mit dem gepinnten SDK gebaut.

## Security-Auswirkung

Die Callback-Diagnose wird unabhängig von vorherigen Anfragenfehlern initialisiert. Das Protokoll verwendet weiterhin feste Klassifizierungskennungen.

## Runtime-Evidence

Die Common-Regressionsprüfung erfasst den Abschluss-Callback und dessen begrenzte Klassifizierung.

## Bekannte Einschränkungen

Lokale Builds und Tests belegen die Kompatibilität der Laufzeitschnittstelle. Für die fünf erfolgreichen Sonar-Analysen sind CI-Nachweise auf dem exakten PR-Head erforderlich.

## Verbleibende Risiken

Die exakte native Analyse muss das indirekte Aufrufmodell der typisierten Callbacks prüfen.

## Nicht ausgeführte Prüfungen mit Begründung

Ein vollständiger nativer Sonar-Lauf auf der getesteten PR-Revision steht aus.

## Finaler Diff- und Review-Status

Die Common- und Connector-Änderungen wurden gegen den aktuellen Parent und den verwendeten Framework-Pin geprüft.
