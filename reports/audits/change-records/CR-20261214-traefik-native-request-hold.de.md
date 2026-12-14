# Change Record: CR-20261214-traefik-native-request-hold

**Sprache:** [English](CR-20261214-traefik-native-request-hold.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-traefik-native-request-hold |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation und Problemstellung

Standardmäßiges Request-Streaming bleibt erhalten. Der neue Modus wartet vor der Weitergabe auf das Urteil.

## Akzeptanzkriterien

Mit Testdaten verhindert P2-Deny den Handler-Aufruf; P3-Deny hält Anwendungs-Header und Body zurück; bei P4 kommt der erste Chunk vor EOF.

## Implementierungsentscheidung und Begründung

`requestHoldDirectory` aktiviert eine private Spool-Datei. Weitergabe erst nach EOF des prüfenden Readers. Acht parallele Slots pro Middleware-Instanz.

Der Request-Hold-Regressionstest liegt im Traefik-Go-Overlay des eingebundenen Frameworks. Die nicht im Inventar gebundene Kopie im Parent wurde entfernt; alle drei ausgewählten Fälle bleiben aktiv.

## Geänderte Dateien

- `connectors/traefik/native_middleware/README.md`
- `connectors/traefik/native_middleware/README.de.md`
- `connectors/traefik/native_middleware/middleware.go`
- dieses Change-Record-Paar EN/DE

## Ausgeführte Befehle

Die drei Fälle laufen im Framework-Spezialtest mit Go 1.26.9 und Race-Erkennung. Inventar und Archiv wurden nach Entfernung der doppelten Datei erfolgreich geprüft.

## Security-Auswirkung

Bei Lese-, Prüf-, Kapazitäts- und Spool-Fehlern kein ungeprüftes Weiterleiten. Betreiber richten privates Verzeichnis und Speicherquote ein.

## Runtime-Evidence

Nur Go-Handler, Recorder und Test-Engine. Kein echter Traefik- oder ModSecurity-Nachweis.

## Bekannte Einschränkungen

UDS weist effektive Regeln nicht nach und unterscheidet ProcessPartial nicht von vollständiger Freigabe. Blocking mit Body-Prüfung und Reject ist für den Vertrag zwingend. Modus ohne CONNECT oder Protokoll-Upgrade.

## Verbleibende Risiken

Vor Produktiventscheidung effektive native Dienstregeln, Yaegi-Laden und lokale H1-Beobachtung am Upstream und Client prüfen. Spool-Volume schützen und nach Abstürzen aufräumen.

## Nicht ausgeführte Prüfungen mit Begründung

Für diese Korrektur wurden lokal kein echter Host, keine vollständige Framework-Matrix und kein Sonar-Lauf gestartet.

## Finaler Diff- und Review-Status

Nur zur Entwurfsprüfung. Keine Änderung an Common-Engine, Framework-Pin oder generiertem Readiness-Nachweis.
