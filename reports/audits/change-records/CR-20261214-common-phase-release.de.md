# Change Record: CR-20261214-common-phase-release

**Sprache:** [English](CR-20261214-common-phase-release.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-common-phase-release |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `b74a6c567b541fd2bce93aaadf4c94ffd27b7aad` |

## Motivation und Problemstellung

Die Connectoren brauchen dieselbe Freigaberegel, ohne Transport oder Pufferung zwischen Hosts zu teilen.

## Akzeptanzkriterien

P1 und P2 müssen vor der Weitergabe ans Backend freigeben, P3 zusätzlich vor der Ausgabe an den Client. P4 hält die Ausgabe nicht auf. Ablehnung, falsche Reihenfolge und Abbruch sperren die Freigabe.

## Implementierungsentscheidung und Begründung

Eine optionale Freigaberegel je Transaktion prüft die endgültigen Urteile in der vorgesehenen Reihenfolge. Teilprüfung ist keine Freigabe. Puffer, Grenzen und späte Aktionen bleiben beim Host.

## Geänderte Dateien

Common-Header, gezielter C-Unit-Test, Eintrag im Common-Test-Runner und dieser zweisprachige Nachweis.

## Ausgeführte Befehle

Der gezielte Test bestand unter GCC C17 und C2X, C++17 sowie ASan/UBSan mit in der Sandbox deaktivierter Leak-Prüfung. Das Runner-Skript bestand die Shell-Syntaxprüfung.

## Security-Auswirkung

Kein vorhandener Connector, Standard, Privilegiengrenze oder Sicherheitscheck ändert sich. Eine falsche Reihenfolge oder gesperrte Freigabe leitet nichts frei.

## Runtime-Evidence

Für den Helfer wurde kein Host ausgeführt. Unit-Ergebnisse beweisen keine Transportreihenfolge.

## Bekannte Einschränkungen

In diesem PR ist kein Adapter an die optionale Schnittstelle angebunden.

## Verbleibende Risiken

Adapter müssen das Ergebnis bei ihrer tatsächlichen Ein-/Ausgabe durchsetzen und vollständige P2-Prüfung vor der Freigabe bestätigen.

## Nicht ausgeführte Prüfungen mit Begründung

Gelinkte Common-Suite, Host-Matrix und SonarCloud wurden lokal nicht ausgeführt. Der isolierte Unit-Test benötigt den gepinnten Engine-Build nicht.

## Finaler Diff- und Review-Status

Entwurf zur Review. Der Folgecommit korrigiert nur das vom zweisprachigen CI-Check beanstandete Format. Keine Code- oder Prüfungsänderung.
