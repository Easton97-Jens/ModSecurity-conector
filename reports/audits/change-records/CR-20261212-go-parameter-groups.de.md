# Gleich typisierte Go-Parameter gruppieren

**Sprache:** [English](CR-20261212-go-parameter-groups.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-go-parameter-groups |
| Datum (UTC) | 2026-12-12 |
| Parent-Basis | `dae4edfa28b4be2e722bfc56b7a016df58c4ef53` |

## Motivation und Entscheidung

SonarCloud meldete neun `go:S8209`-Befunde in Envoy und Traefik. Aufeinanderfolgende Parameter desselben Typs verwenden die übliche gruppierte Go-Deklaration. Namen behalten ihre Typen und Reihenfolge. Die Ergebnistypen bleiben gleich. Die Änderung umfasst fünf Go-Dateien einschließlich der Peer-Credential-Adapter für andere Systeme als Linux.

## Abnahme und Evidenz

`gofmt` und `git diff --check` bestanden. Offline kompilierten Envoy ext_proc, die native Traefik-Middleware und der Traefik-Response-Observer mit `go test -mod=readonly ./...`. Beide Peer-Credential-Fallback-Pakete kompilierten außerdem für `darwin/amd64` mit `CGO_ENABLED=0`. Die ausgewählten Pakete enthalten keine lokalen Go-Testdateien. Sonar auf dem exakten Head und die nativen Ziel-Gates laufen in der CI.

Die gruppierten Deklarationen erhalten die Aufrufer, Transaktionsverarbeitung, Transportpfade und Build-Tags.
