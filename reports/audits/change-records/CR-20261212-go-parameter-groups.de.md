# Gleich typisierte Go-Parameter gruppieren

**Sprache:** [English](CR-20261212-go-parameter-groups.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-go-parameter-groups |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `dae4edfa28b4be2e722bfc56b7a016df58c4ef53` |

## Motivation und Problemstellung

SonarCloud meldete neun `go:S8209`-Befunde in Envoy- und Traefik-Signaturen.

## Implementierungsentscheidung und Begründung

Aufeinanderfolgende Parameter desselben Typs verwenden die übliche gruppierte Go-Deklaration. Namen, Reihenfolge, Typen und Ergebnistypen bleiben erhalten.

## Akzeptanzkriterien

- Die drei betroffenen Go-Module und beide Peer-Credential-Fallbacks für andere Systeme als Linux kompilieren.
- Formatierung, Diff und anwendbare CI auf dem aktuellen Head prüfen.

## Geänderte Dateien

Fünf Go-Dateien in Envoy ext_proc, der nativen Traefik-Middleware und dem Traefik-Response-Observer.

## Ausgeführte Befehle

`gofmt` und `git diff --check` bestanden. Offline kompilierten alle drei Module unter Linux sowie beide Fallback-Pakete für `darwin/amd64` mit `CGO_ENABLED=0` und `go test -mod=readonly ./...`.

## Security-Auswirkung

Parameterverarbeitung, Peer-Credential-Prüfung und Build-Tags bleiben erhalten.

## Runtime-Evidence

Die ausgewählten Pakete enthalten keine lokalen Go-Testdateien. Die Prüfungen deckten die Kompilierung und Modulauflösung ab.

## Bekannte Einschränkungen

Die Deklarationsänderung bearbeitet die neun genannten Befunde. Workflow-Literale und C-Shadowing stehen separat im Abnahmebericht.

## Verbleibende Risiken

Für Sonar und die nativen Ziel-Gates stehen CI-Nachweise auf dem exakten Head aus.

## Nicht ausgeführte Prüfungen mit Begründung

Die nativen Host-Nachweise stammen aus den kontrollierten Abnahmeläufen außerhalb der lokalen Go-Kompilierungsprüfung.

## Finaler Diff- und Review-Status

Die fünf Signaturänderungen wurden gegen die Basis verglichen. Namen, Typen, Reihenfolge und Ergebnisse stimmen mit den vorherigen Deklarationen überein.
