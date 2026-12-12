# Change Record

**Sprache:** [English](CR-20261211-nginx-h1-sonar-followup.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-nginx-h1-sonar-followup |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `97020285` |

## Motivation und Problemstellung

SonarCloud meldete für Parent-PR #520 C:S5955 für eine Schleifenvariable und C:S995 für einen schreibgeschützten Request-Parameter.

## Akzeptanzkriterien

Deklariere den Schleifencursor an seiner Verwendungsstelle und qualifiziere den schreibgeschützten Request-Zeiger. Prüfe dieselbe NGINX-Struktur und dasselbe native Verhalten.

## Implementierungsentscheidung und Begründung

Begrenze den Request-Chain-Cursor auf die Schleife und verwende const für den Eingang des begrenzten Response-Chain-Prädikats.

## Geänderte Dateien

Die beiden Deklarationen ändern sich im NGINX-Access-Code und im Response-Body-Filter.

## Ausgeführte Befehle

Die lokale NGINX-Common-Strukturprüfung akzeptierte die Folgeänderung mit dem aktualisierten Framework-Prüfer.

## Security-Auswirkung

Die Deklarationen erhalten die Body-Verarbeitung, die Grenze der ersten Chain und den Streaming-Pfad.

## Runtime-Evidence

Der gepinnte H1-Workflow liefert die Laufzeitevidenz nach der Integration.

## Bekannte Einschränkungen

Phase-1-Drop ergibt bei der gepinnten Engine weiter eine Deny-Intervention.

## Verbleibende Risiken

SonarCloud und der abschließende gepinnte H1-Lauf prüfen die integrierte Revision.

## Nicht ausgeführte Prüfungen mit Begründung

Die offizielle H1-Abnahme folgt nach dem Merge dieses Parent-PRs.

## Finaler Diff- und Review-Status

Der Parent übernimmt den Framework-Prüfer über den dedizierten Gitlink-PR.
