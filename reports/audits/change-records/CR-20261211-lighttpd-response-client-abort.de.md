# Change Record: CR-20261211-lighttpd-response-client-abort

**Sprache:** [English](CR-20261211-lighttpd-response-client-abort.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-lighttpd-response-client-abort |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `970202851979f940746632f5fefb1ed41da26748` |

## Motivation und Problemstellung

Während einer stillstehenden Upstream-Response bemerkte ein Stock-Sidecar-
Worker einen Client-Reset erst zum Ablauf seiner Austauschfrist. Der
Upstream-Socket blieb offen, obwohl der Client weg war.

## Akzeptanzkriterien

- Den Upstream nach einem Client-Reset beim Warten auf Response-Header oder
  -Body zeitnah schließen.
- Den Abbruch für dieselbe Transaktion ohne erfundenes P4-EOS oder eine
  Regelentscheidung erfassen und einen gesunden Folgeaustausch erhalten.
- Bei einem Client, der nur seine Senderichtung schließt, eine vollständige
  Response bewahren.

## Implementierungsentscheidung und Begründung

Beim Warten auf Upstream-Connect-, Read- oder Write-Bereitschaft während der
Response-Verarbeitung werden auch Client-Socketfehler beobachtet. Ein sauberer
einseitiger Client-Schluss ist kein Abbruch; nach einem harmlosen Hangup prüfen
kurze Upstream-Warteintervalle auf einen späteren Reset. Ein bestätigter Reset
wird festgehalten, damit eine spätere Fristüberschreitung die Klassifikation
als Client-Cancel nicht ersetzt. Das normale Exchange-Cleanup schließt den
Upstream, ohne nach dem Abbruch den Response-Body oder einen finalen Chunk
abzuschließen. Ein Poll-Durchlauf, die Deskriptorvorbereitung und die
Behandlung des Client-Ereignisses sind getrennte Hilfsfunktionen, damit
Frist- und Vorranglogik überprüfbar bleiben.

## Geänderte Dateien

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md` und `README.de.md`
- Dieses englisch/deutsche Change-Record-Paar.

## Ausgeführte Befehle

- Der Stock-Sidecar wurde mit C17, `-Wall -Wextra -Werror` und dem gepinnten
  ModSecurity-SDK gebaut. Sein Quelltext war zwischen der ersten Testbasis
  `d77b6d3a` und der Basis dieses PRs unverändert.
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
- Nach der Aufteilung der Poll-Hilfsfunktionen wurde der Sidecar erneut mit
  denselben strengen C-Flags gebaut. Die gezielten Reset-/Halbschlussmethoden
  bestanden 2/2, der breite Modullauf 77/77 in 69,281 Sekunden ohne Skips und
  die getrennte Service-UID-Methode 1/1. Ihr kurzlebiges Runtime-Fixture wurde
  entfernt.
- SonarCloud meldete am PR-Head `4d7df3d6` vor der Korrektur einen möglichen
  Nullzugriff und einen fehlenden Pointer-to-const-Qualifikator. Die Socket-
  Fehlerfunktion behandelt jetzt einen Null-Monitor, und die nur lesende Poll-
  Vorbereitung erhält einen konstanten Monitor. Der erneute C17-Build bestand;
  die ausdrückliche Klassenauswahl führte 77/77 Methoden in 69,100 Sekunden
  ohne Skip aus, danach bestand die Service-UID-Methode 1/1. Ihr root-eigenes
  `/run`-Fixture wurde entfernt.
- SonarCloud fand am mit Master abgeglichenen PR-Head `da013144` einen weiteren
  möglichen Nullzugriff in der Client-Poll-Vorbereitung. Poll-Vorbereitung und
  Abbruchprüfung behandeln einen fehlenden optionalen Monitor nun ausdrücklich;
  die letzte Wartebedingung prüft ihn ebenfalls. Der strenge C17-Neubau und
  die beiden gezielten Reset-/Halbschlusstests bestanden (2/2). Das private
  Stock-Modul bestand erneut 77/77 in 66,643 Sekunden ohne Skip; die getrennte
  Service-UID-Methode bestand 1/1 in 6,361 Sekunden. Das kurzlebige `/run`-
  Fixture wurde entfernt, Port 8080 war danach frei.
- Die korrigierte Quelle auf PR-Head `1e4f08c2` bestand das SonarCloud-
  Haupt-Quality-Gate mit null neuen Issues und null offenen Hotspots. Nach
  dem Abgleich mit Parent-Master und dessen Framework-Pin `b24dbe79`
  bestanden der strenge C17-Sidecar-Build und das Stock-Modul erneut:
  77 Methoden bestanden, eine Service-UID-Methode wurde in dieser privaten
  Testumgebung übersprungen. Diese Methode hatte auf der früheren exakten
  Quellrevision wie oben dokumentiert getrennt bestanden.

## Security-Auswirkung

Die Korrektur gibt Upstream und Worker nach einem beobachteten Client-Reset
frei, statt sie bis zum Exchange-Timeout zu halten. Request-Framing,
Response-Limits, Regelentscheidungen und das Modell eines Austauschs pro
Verbindung werden nicht gelockert.

## Runtime-Evidence

Die Loopback-Tests beobachteten echtes Backend-EOF und korrelierte Sidecar-
Ereignisse mit dem geänderten Binary. Das sind Sidecar-Komponentennachweise,
kein qualifizierter Stock-Lighttpd-Hostlauf.

## Bekannte Einschränkungen

Der offizielle Stock-Hostlauf benötigt eine unabhängige Betreiberattestierung
der genauen Host- und Sidecar-Artefakte. Die gepatchte Host-Abnahme hat eine
eigene Voraussetzung für eine geschützte Runtime. Dieser Record beansprucht
keinen dieser Hostnachweise.

## Verbleibende Risiken

Der Test deckt einen Reset beim Warten auf Header oder Body sowie einen
sauberen einseitigen Request-Schluss ab. Ein späterer Reset nach einem
harmlosen Hangup wird im Code behandelt, hat aber noch keine eigene
Regressionsmethode.

## Nicht ausgeführte Prüfungen mit Begründung

Die kanonischen Stock- und patched-Hostabnahmen brauchen die oben genannten
unabhängigen Voraussetzungen. PR-CI und SonarQube Cloud werden vor dem Merge
am aktuellen Head bewertet.

## Finaler Diff- und Review-Status

Unabhängige lesende Reviews des begrenzten C-Patches und der anschließenden
Poll-Hilfsfunktionsaufteilung fanden keinen blockierenden Befund. Der
Test-Review verbesserte die EOF-Zeitmessung und
Transaktionszuordnung. PR-Checks für den aktuellen Head, SonarQube Cloud und
Merge-Status werden vor der Integration geprüft.
