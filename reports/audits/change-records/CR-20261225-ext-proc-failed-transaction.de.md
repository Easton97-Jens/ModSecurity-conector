# Change Record: CR-20261225-ext-proc-failed-transaction

**Sprache:** [English](CR-20261225-ext-proc-failed-transaction.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-ext-proc-failed-transaction |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `3e759b1a4bb7be65e909bc6fa3ca19b7a1bcce0b` |

## Motivation und Problemstellung

Der Dienst von `envoy-ext-proc` beendete sich, wenn eine Antwort `SecResponseBodyLimit` mit der Aktion `Reject` überschritt. Die Engine meldet eine solche Antwort als Verarbeitungsfehler. Beim Schließen der Transaktion behandelte der Dienst jeden gespeicherten Fehler als unsichere Freigabe und beendete sich. Envoy beantwortete danach jede Anfrage mit `500`, bis der Dienst neu gestartet wurde. Betroffen waren alle drei Phase-4-Modi.

## Akzeptanzkriterien

- Eine Antwort über der Grenze beendet nur ihre eigene Transaktion.
- Der Dienst bearbeitet andere Anfragen weiter.
- Der Fehler wird weiterhin gemeldet, und sein abschließendes Ereignis wird weiterhin geschrieben.
- Der Dienst beendet sich weiterhin, wenn er ein Ereignis nicht schreiben oder eine Transaktion nicht sicher freigeben kann.

## Implementierungsentscheidung und Begründung

- Der neue Fehler `ErrTransactionFailed` kennzeichnet eine Transaktion, die während der Verarbeitung gescheitert ist. Der Dienst verwendet ihn nur, wenn das abschließende Ereignis geschrieben und die nativen Ressourcen freigegeben sind.
- `IsTransactionLocalFailure` entscheidet an einer Stelle, welche Cleanup-Fehler nur eine einzelne Transaktion betreffen. Der Stream-Handler und der Composite-Coordinator verwenden beide diese Funktion.
- Eine bereits gescheiterte Transaktion behält beim Schließen ihre erste Ursache.
- Erwogen wurde, alle Cleanup-Fehler zu ignorieren. Das würde auch verlorene Ereignisse und nicht freigegebene native Ressourcen verdecken.

## Geänderte Dateien

- `connectors/envoy/ext_proc/internal/processor/processor.go`
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`
- `connectors/envoy/ext_proc/internal/composite/coordinator.go`
- `connectors/envoy/README.md` und `README.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1.

| Befehl | Ergebnis |
| --- | --- |
| Envoy 1.40.2 mit libModSecurity 3.0.19: je 12 Antworten mit 3 MB in den Modi Safe, Strict und Off, danach jeweils eine normale Anfrage | Der Dienst beantwortete alle 36 folgenden Anfragen mit 200. Die Basisrevision beendete sich nach einer bis drei solcher Antworten |
| `go test` für alle Pakete des Moduls mit dem Tag `libmodsecurity` | Exit 0 |
| Neuer Regressionstest: zwei Transaktionen über der Grenze, danach eine normale | Exit 0 |
| `go vet` | keine Meldung |

## Security-Auswirkung

Die Änderung verbessert die Verfügbarkeit des Dienstes. Entscheidungen, Grenzen und das Fail-closed-Verhalten von Envoy ändern sich nicht. Eine Antwort über der Grenze wird weiterhin nicht vollständig ausgeliefert.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder beansprucht.

## Bekannte Einschränkungen

- Der Client sieht eine Antwort über der Grenze als abgebrochene Übertragung nach Status 200, weil Envoy die Header bereits gesendet hat.
- Der Regressionstest gehört ins Framework und folgt dort, weil er den neuen Fehler verwendet.

## Verbleibende Risiken

Keine über die genannten Einschränkungen hinaus.

## Nicht ausgeführte Prüfungen mit Begründung

- Host-Kampagnen des Frameworks für Envoy: Sie laufen auf Abruf.
- Lokaler Sonar-Secrets-Scan: `gitleaks` hat die Änderung stattdessen geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
