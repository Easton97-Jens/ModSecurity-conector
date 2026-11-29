# Change Record: CR-20261129-envoy-overlay-cleanup-error

**Sprache:** [English](CR-20261129-envoy-overlay-cleanup-error.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-envoy-overlay-cleanup-error |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Das Framework-Go-Overlay referenziert `processor.ErrCommonRuntimeTransactionCleanupTimeout` in Tests ohne Build-Tag. Vor der Änderung stoppte der Standardbuild in `internal/composite` und `internal/compositetraefik` wegen eines undefinierten Symbols. Der Fehlerwert war ausschließlich in der mit `libmodsecurity` ausgewählten CGo-Quelle deklariert.

## Akzeptanzkriterien

Beide Buildvarianten entdecken und bestehen die Envoy-Go-Overlaytests. Der getaggte Lauf prüft die echte Common-Runtime mit dem gepinnten ModSecurity-3.0.17-SDK.

## Implementierungsentscheidung und Begründung

Der bestehende Fehlerwert für das Cleanup-Zeitlimit steht beim Transaktionsvertrag des Processors. Beide Varianten verwenden dieselbe Fehleridentität und Meldung. Der Fehlerwert für das native Herunterfahren bleibt in der nativen Engine-Quelle.

## Geänderte Dateien

- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`
- `connectors/envoy/ext_proc/internal/processor/processor.go`
- Dieser Change Record und sein englisches Gegenstück

## Ausgeführte Befehle

- `rtk bypass python -P -B connector_native_tests/go_invoke.py` mit `ON_DEMAND_TESTS=1` und `GOFLAGS=-json`. Der Ausgangslauf endete mit Exit 1, 305 bestandenen Blatttests und zwei Paketen mit Kompilierfehler. Der korrigierte Standardlauf endete mit Exit 0 und 391 bestandenen Blatttests.
- Derselbe Einstieg mit `GOFLAGS=-json -tags=libmodsecurity`, `CGO_ENABLED=1`, dem Common-Archiv und dem verifizierten ModSecurity-3.0.17-SDK endete mit Exit 0 und 437 bestandenen Blatttests.
- `rtk bypass gofmt -l` für beide Go-Dateien gab nichts aus. `rtk bypass git diff --check` bestand für die Go-Änderung.

## Security-Auswirkung

Die Änderung erhält die Identität des Cleanup-Zeitlimits und das Signal zum kontrollierten Neustart. Beide Companion-Pakete können dieses Signal im Standardbuild prüfen.

## Runtime-Evidence

Die getaggte Suite prüfte die vier Phasen der Common-Runtime und den Cleanup-Fehler nach dem Öffnen einer echten nativen Transaktion. Die separaten Envoy-Hostläufe verwendeten die unveränderte Parent-Basis und Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`.

## Bekannte Einschränkungen

Laufzeitresultate für die unveränderte Basis und Testergebnisse für die Arbeitsänderung haben getrennte Revisionsbelege.

## Verbleibende Risiken

Die vollständige Connectorabnahme hängt von den separaten Lifecycle- und Protokollbelegen je Envoy-Route ab.

## Nicht ausgeführte Prüfungen mit Begründung

Repository-weite CI und gehostete Analysen lagen außerhalb dieses lokalen Testlaufs.

## Finaler Diff- und Review-Status

Die Go-Änderungen wurden lokal in einem isolierten Checkout geprüft. Auslieferung und externe Prüfung stehen aus.
