# Change Record: CR-20261130-retire-obsolete-report-artifacts

**Sprache:** [English](CR-20261130-retire-obsolete-report-artifacts.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-retire-obsolete-report-artifacts |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `0c8252d118b40afe680eab7f5cc88913568b8ba7` |

## Motivation und Problemstellung

Das Repository entwickelt sich schneller als die eingecheckten Berichtssnapshots. Der bisherige Generated-Ordner enthielt 111 Dateien aus Juni oder Juli 2026 und drei Capability-Dateien aus November, die auf früheren Quellrevisionen basieren.

## Akzeptanzkriterien

Sieben UTC-Tage datierter Audit-Records im Checkout behalten, frühere Records als Historie verlinken und den gespeicherten Generated-Ordner entfernen. Ursprüngliche Blob-Identitäten und erforderliche Framework-Eingaben erhalten.

## Implementierungsentscheidung und Begründung

Die veröffentlichte Parent-Revision `0c8252d118b40afe680eab7f5cc88913568b8ba7` dient als historisches Archiv. Das Sieben-Tage-Fenster umfasst den 2026-11-24 bis einschließlich 2026-11-30. Erforderliche Audit-Fixtures behalten ihre Pfade und sind als historische Eingaben gekennzeichnet.

## Geänderte Dateien

Der Checkout archiviert 448 Dateien, darunter 310 ältere Change-Record-Dateien, alle 114 generierten Ausgaben und die beiden alten generierten Indizes. Der zweisprachige Wochenindex und das Testbericht-Archiv führen zu den Originalrevisionen.

## Ausgeführte Befehle

GitHub-Tree und lokales `git ls-tree -rl` stimmen bei Archiv-Blob-IDs und Größen überein. `make check-active-inventory` bestand im Prüfmodus mit 100 aktiven Fällen. `check-generated-report-layout.py --governance-only` endete mit Exit 1 und 105 fehlenden Pflichtausgaben der Registry, darunter die Refresh-Manifest-Pfade.

## Security-Auswirkung

Das veröffentlichte Archiv erhält die dokumentierten Ergebnisse und ihre Herkunft. Der eigenständige Workflow `verified-report-governance` startet manuell. Lint ruft die bestehende Report-Governance-Prüfung weiterhin auf.

## Runtime-Evidence

Die archivierten Reports dokumentieren ihre historischen Revisionen. Kein Connector- oder historischer Matrixlauf hat neue Messungen erzeugt.

## Bekannte Einschränkungen

Die erweiterte Entfernung ist in Draft-PR #462 zur Prüfung vorgesehen. Das aktuelle Framework `b8c1f7d68818d6ec539de239950f332688deb9ca` verlangt registrierte Pfade und Manifest auch für die statische Governance.

## Verbleibende Risiken

Die Veröffentlichung der erweiterten Bereinigung erfordert einen kompatiblen Report-Lebenszyklusvertrag, der die strikte Prüfung neuer Laufzeitnachweise erhält.

## Nicht ausgeführte Prüfungen mit Begründung

Der Benutzer hat den neuen Lauf verschoben und lokales Sonar ausgesetzt. Vollständige Runtime-Evidence-Prüfung und Report-Neugenerierung wurden verschoben.

## Finaler Diff- und Review-Status

GitHub hat Parent-PR #462 auf Master `0c8252d1` aktualisiert. Die erweiterte Bereinigung folgt auf den aktualisierten PR-Head `c9a99ea90b74e19293cbf236fdd2ed85f1971e54` und erhält das Record-Paar vom 24. November im Sieben-Tage-Fenster.
