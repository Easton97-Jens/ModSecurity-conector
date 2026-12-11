# Change Record: CR-20261211-lighttpd-response-client-abort

**Sprache:** [English](CR-20261211-lighttpd-response-client-abort.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-lighttpd-response-client-abort |
| Datum (UTC) | 2026-12-11 |
| Basisrevision | `97020285` (der getestete Lighttpd-Quelltext war seit `d77b6d3a` unverändert) |

## Motivation und Akzeptanzkriterien

Während einer stillstehenden Upstream-Response bemerkte ein Stock-Sidecar-
Worker einen Client-Reset erst zum Ablauf seiner Austauschfrist. Der
Upstream-Socket blieb offen, obwohl der Client weg war. Die Korrektur muss den
Upstream zeitnah schließen, den Abbruch für dieselbe Transaktion ohne
erfundenes P4-EOS erfassen und bei einem Client, der nur seine Senderichtung
schließt, eine vollständige Response erhalten. Ein Folgeaustausch muss gesund
bleiben.

## Implementierungsentscheidung

Beim Warten auf Upstream-Connect-, Read- oder Write-Bereitschaft während der
Response-Verarbeitung werden auch Client-Socketfehler beobachtet. Ein sauberer
einseitiger Client-Schluss ist kein Abbruch; nach einem harmlosen Hangup prüfen
kurze Upstream-Warteintervalle auf einen späteren Reset. Ein bestätigter Reset
wird festgehalten, damit eine spätere Fristüberschreitung die Klassifikation
als Client-Cancel nicht ersetzt. Das normale Exchange-Cleanup schließt den
Upstream, ohne nach dem Abbruch den Response-Body oder einen finalen Chunk
abzuschließen.

## Geänderte Dateien

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` und `README.de.md`
- Dieses englisch/deutsche Change-Record-Paar.

## Validierung und Nachweise

- Der Stock-Sidecar wurde mit C17, `-Wall -Wextra -Werror` und dem gepinnten
  ModSecurity-SDK gebaut.
- Der neue Framework-Loopback-Test scheiterte mit dem alten Sidecar-Binary in
  beiden Fällen der stillstehenden Response: Das Backend sah innerhalb von
  zwei Sekunden nach dem Client-Reset kein EOF. Mit dem geänderten Binary
  bestand derselbe Test sowohl beim Warten auf Header als auch nach einem
  bereits gesendeten Präfix.
- Das geänderte Binary bestand die gezielten Tests für Reset und einseitigen
  Request-Schluss (2/2). Der Reset-Test verknüpft die Backend-Request-ID mit
  genau einem terminalen Client-Cancel-Ereignis, prüft `eos_seen=false`,
  schließt Timeout und P4-Regelentscheidung für diese Transaktion aus und
  bestätigt eine gesunde Folgeanfrage.
- Die getrennte Service-UID-Komponentenmethode bestand (1/1) in einem
  kurzlebigen, root-eigenen, nicht-sticky Runtime-Fixture. Dieses wurde
  anschließend entfernt.
- Ein erster breiter Stock-Modullauf bestand 76 von 77 Methoden. Eine
  C-Harness-Initialisierung scheiterte nach Erweiterung der Deadline-Struktur
  beim Kompilieren. Die beiden betroffenen C-Harness-Methoden bestanden nach
  Korrektur der Initialisierung. Der wiederholte breite Modullauf bestand
  77/77 ohne Skip in 83,815 Sekunden. Zusammen mit der getrennten
  Service-UID-Methode bestanden alle 78 Methoden.

## Sicherheitsauswirkung und Grenzen

Die Korrektur gibt Upstream und Worker nach einem beobachteten Client-Reset
frei, statt sie bis zum Exchange-Timeout zu halten. Request-Framing,
Response-Limits, Regelentscheidungen und das Modell eines Austauschs pro
Verbindung werden nicht gelockert. Die Tests oben sind Sidecar-
Komponentennachweise. Ein qualifizierter Stock-Lighttpd-Hostlauf benötigt
weiterhin eine unabhängige Betreiberattestierung der genauen Host- und
Sidecar-Artefakte. Die gepatchte Host-Abnahme hat eine eigene Voraussetzung
für eine geschützte Runtime. Dieser Record beansprucht keinen dieser
Hostnachweise.

## Finaler Review-Status

Ein unabhängiger lesender Review des begrenzten C-Patches fand keinen
blockierenden Befund. Der Test-Review verbesserte die EOF-Zeitmessung und
Transaktionszuordnung. PR-Checks für den aktuellen Head, SonarQube Cloud und
Merge-Status werden vor der Integration geprüft.
