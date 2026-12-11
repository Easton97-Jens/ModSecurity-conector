# Change Record: CR-20261211-envoy-nonempty-body-chunks

**Sprache:** [English](CR-20261211-envoy-nonempty-body-chunks.md) | Deutsch


## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-envoy-nonempty-body-chunks |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation und Problemstellung

Der Abschlussbeleg zählt alle Request-Body-Callbacks einschließlich leerer EOS-Callbacks. Die Envoy-P2-Split-Fixture braucht einen separaten Zähler für nichtleere native Eingaben.

## Akzeptanzkriterien

Jeden erfolgreich verarbeiteten nichtleeren Body-Abschnitt einmal zählen und null explizit ausgeben. Bestehende Chunk- und Bytezähler beibehalten.

## Implementierungsentscheidung und Begründung

Den neuen Wert direkt neben dem bestehenden Request-Body-Zähler nach der Prüfung des Body-Fortschritts inkrementieren.

## Geänderte Dateien

Envoy-Stream-Summary, JSONL-Abschlussbeleg, paariges ext_proc-README und dieser Änderungsnachweis.

## Ausgeführte Befehle

Der fokussierte Go-Test bestätigte zwei nichtleere und einen leeren Callback, die vorhandenen Byte- und Gesamtzähler sowie die explizite Ausgabe von 0. Der SDK-gebundene ext_proc-Build bestand.

## Security-Auswirkung

Der Abschlussbeleg erhält eine Anzahl und enthält keine Request-Body-Daten.

## Runtime-Evidence

Ein nativer TLS-Lauf mit Envoy 1.40.2 beobachtete 26 Request-Bytes in zwei nichtleeren Callbacks, Regel 1100101, HTTP 403 am Client und erfolgreiches Cleanup. Das vorhandene SDK stammte von derselben gepinnten ModSecurity-Quellrevision.

## Bekannte Einschränkungen

Der Zähler beschreibt verarbeitete Callbacks, einschließlich Eingaben vor einem späteren Transportfehler.

## Verbleibende Risiken

Verbraucher müssen den Zähler mit derselben Transaktion, Bodylänge und Clientantwort korrelieren.

## Nicht ausgeführte Prüfungen mit Begründung

Hosted Checks und Freigabe hängen von der getrennten Framework- und Parent-Auslieferung ab.

## Finaler Diff- und Review-Status

Im isolierten Parent-Branch für die gemeinsame Prüfung mit der Framework-Fixture vorbereitet.
