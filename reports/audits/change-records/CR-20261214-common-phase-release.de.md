# Änderungsnachweis: CR-20261214-common-phase-release

**Sprache:** [English](CR-20261214-common-phase-release.md) | Deutsch

## Umfang und Umsetzung

Ergänzt eine optionale, connector-unabhängige Freigaberegel für ein
Blocking-Profil mit fester Phasenfolge. Vor der Weitergabe ans Backend
müssen P1 und P2 endgültig freigegeben sein. Die Antwort darf erst nach
P3 zum Client. P4 hält die Ausgabe nicht auf; Prüfung und späte Aktionen
bleiben beim Host. Falsche Reihenfolge und negative Ergebnisse sperren
die Freigabe. Bestehende Adapter, Standards, Transport und Pufferung
bleiben unverändert.

Ein Adapter darf eine Freigabe nur nach vollständiger Prüfung eintragen.
Teilprüfung gilt nicht als Freigabe. Der Adapter muss `WAIT` und `STOP`
an seiner tatsächlichen Ein-/Ausgabegrenze durchsetzen. Der Helfer
beweist allein kein bestimmtes Host-Verhalten.

## Dateien und Prüfung

Geändert sind Common-Header, gezielter C-Unit-Test, Common-Testinventar
und dieser zweisprachige Nachweis. Der neue Test bestand unter GCC C17
und C2X, C++17 sowie ASan/UBSan mit in der Sandbox deaktivierter
Leak-Prüfung. Das Runner-Skript bestand die Shell-Syntaxprüfung. Die
vollständige gelinkte Suite, Host-Matrix, exakte GitHub-CI und SonarCloud
wurden lokal nicht ausgeführt. Es wurde kein Laufzeitnachweis freigegeben.
