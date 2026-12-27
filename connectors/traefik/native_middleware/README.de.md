# Native Traefik-Streaming-Middleware-Quelle

**Sprache:** [English](README.md) | Deutsch

Dies ist ein repository-eigenes Go-Paket für die Go-Middleware-Einstiegspunkte
von Traefik: `CreateConfig`, `New` und `ServeHTTP`. `New` hat die erforderliche
Signatur `(http.Handler, error)`, und `.traefik.yml` enthält Plugin-Metadaten
und Testdaten. Es verwendet ausschließlich die Go-Standardbibliothek; Traefik
stellt beim Laden eines Plugins den nächsten `http.Handler` bereit. Der
Full-Lifecycle-Runner staged dieses Paket unter einem gepinnten lokalen
Traefik-Plugin-Arbeitsbereich. Es ersetzt weder den bestehenden C-
`forwardAuth`-Kompatibilitätsdienst noch ändert es dessen
Capability-Erklärung.

## Was die Quelle tut

- Sie umschließt den Request-Body, begrenzt Lesevorgänge auf
  `maxRequestChunkBytes` und sendet sie synchron an eine
  `Transaction`-Nahtstelle pro Request.
- Sie reicht alle Request-Chunks ohne eigene kumulative Body-Grenze weiter.
  Die frühere Option `maxRequestBodyBytes` wird abgelehnt; Limit und Aktion
  werden ausschließlich in den nativen Engine-Regeln konfiguriert.
- Vor dem Response-Commit wird ein ungelesener Body bis zum Request-EOS
  verarbeitet; `requestBodyIdleTimeoutMillis` ist dabei unabhängig von
  Engine-Timeout. Bei Inaktivität oder Cancel wird
  fail-closed beendet und die eigene Quelle geschlossen.
- Sie umschließt den ResponseWriter, wertet Response-Header vor dem Commit aus
  und teilt jedes `Write` vor der Weiterleitung in
  `maxResponseChunkBytes`-Callbacks auf.
- Sie implementiert `http.Flusher`, `http.Hijacker`, `http.Pusher`,
  `io.ReaderFrom` und `Unwrap`; `ReadFrom` behält nach einem begrenzten ersten
  Chunk den schnellen Pfad des umschlossenen Writers bei.
- In `Summary` verbleiben nur Metadaten sowie Byte-/Chunk-Zähler, niemals ein
  vollständiger Request- oder Response-Body.
- Im Standardmodus Safe wird ein disruptives Ergebnis nach dem Response-Commit als `log_only`
  behandelt; es wird kein geänderter Status, Reset oder Client-Abbruch
  behauptet.

Die Engine ist standardmäßig fail-closed: Ein ausgelassenes `engineMode`
wählt `uds`, und `New` verlangt einen gültigen privaten Unix-Domain-Socket-Pfad,
bevor es den persistenten Common-/libmodsecurity-Engine-Dienst erreichen kann.
Der ausgewählte Host-Runner stellt einen privaten Socket und einen
laufzeitlokalen Event-Pfad bereit. Das eingecheckte dynamische Beispiel benennt
einen erwarteten privaten Laufzeitpfad, materialisiert oder verwendet jedoch
kein Socket-Objekt wieder. Der produktive Plugin-Konstruktor akzeptiert nur
`engineMode: uds`; eine Always-Allow-Passthrough-Auswahl wird vor der
Handler-Erzeugung abgelehnt. Die injizierbare Engine-Naht ist paketprivater
Testcode und kein Operator-Konfigurationspfad. Das Paket belegt gezieltes
P1--P4-Hostverhalten, ohne Capability-, CRS-, Safe/Strict- oder
Produktionsreife zu behaupten.

Der Go-Client validiert den Socket-Pfad lexikalisch und begrenzt jeden Frame,
beansprucht aber keine portable Peer-Credential-Authentifizierung. Wenn die
Hostumgebung eine getrennte Dienstidentität verlangt, muss die Laufzeit diese
über den privaten Socket-Elternpfad und die Bereitstellungsberechtigungen
erzwingen. Eine plattformspezifische `SO_PEERCRED`-Prüfung benötigt einen
ausdrücklich unterstützten Plattformvertrag und wird von diesem Paket nicht
impliziert.

Das UDS-Protokoll lehnt unbekannte Engine-Aktionen ab, statt sie als
HTTP-Ablehnung umzudeuten. Es meldet ein disruptives Ergebnis erst nach einem
erfolgreichen tatsächlichen `ResponseWriter`-Schreibvorgang. Nach dem
Response-Commit ist eine echte Regelintervention nach gesundem Phase-4-Abschluss
im Safe-Modus `log_only`; sie erzeugt keinen geänderten Status, Reset oder Client-Abbruch-
Anspruch. Natives Reject, technische Fehler sowie API-/Auditfehler sind ausgeschlossen.
Ausschließlich optionales spätes Safe-Ereignislogging betreffende Fehler
brechen die Response nicht ab und ersetzen natives Audit/Cleanup nicht;
siehe den [gemeinsamen Transaktionsvertrag](../../../common/docs/transaction-phase-contract.de.md#optionale-späte-safe-regelereignisse).

## UDS-Cancellation-, Timeout- und Cleanup-Grenze

Jede `ServeHTTP`-Transaktion besitzt genau eine private UDS-Verbindung; sie
wird nie von einer Folgeanfrage wiederverwendet. Jeder Austausch verwendet das
kleinere von konfiguriertem Engine-Timeout und Request-Context-Deadline. Eine
Context-Cancellation verkürzt die Verbindungs-Deadline sofort, löst einen
wartenden Read oder Write und verbindet ihren Watcher vor Rückkehr des Aufrufs.
Ein Timeout, Cancel, Peer-Reset, ungültiges oder unvollständiges Resultat
verwirft die Verbindung, schließt ihren FD und beendet nur diese Transaktion;
kein Teilframe darf wiederverwendet werden. `Close` bleibt idempotent, auch
wenn ein früherer Austausch die Verbindung bereits verworfen hat.

Vor dem Response-Commit führt ein Engine-Austauschfehler zum dokumentierten
geschlossenen HTTP-500-Pfad. Ein abgebrochener Host-Request kann seinen
Response-Kanal bereits verloren haben; der Connector erfindet daher weder
einen client-sichtbaren Status noch ein Upstream-Reset-Event. Nach dem Commit brechen Engine-Austauschfehler den unvollständigen Host-Stream
ab; disruptive Entscheidungen folgen der unten beschriebenen Safe- oder
Strict-Richtlinie. Eine frische Anfrage öffnet
eine neue UDS-Sitzung und behält die normalen Allow/Block-Semantiken bei.

## Lokale Quellenprüfungen

```sh
make -C connectors/traefik test-native-middleware
make -C connectors/traefik build-native-middleware
```

Das Build-Skript führt `go test ./...`, `go vet ./...` und (für `build`) `go
build ./...` aus. Es schreibt nur einen Kompilierungsbericht außerhalb des
Checkouts, standardmäßig nach
`$BUILD_ROOT/traefik-native-middleware/build.txt`. Es installiert kein
Traefik-Plugin, startet keinen persistenten Engine-Dienst, ruft
Common/libmodsecurity nicht auf und schreibt keine Laufzeitnachweise.

## Begrenztes Fuzzing des UDS-Parsers

`FuzzUDSFrameAndResult` prüft den eigenen UDS-Frame-Reader und Result-Parser
mit abgeschnittenen, fehlerhaften, Allow-, Deny- und Redirect-Seeds sowie
beliebigen begrenzten Frames. Es verwendet nur einen In-Memory-Reader: Es
öffnet keinen Socket, startet keine Engine und ruft weder CGo noch Common auf.
Ein fehlerhafter Frame muss ohne Panic einen Fehler liefern. Jeder erfolgreich
geparste Frame muss zu seinen konsumierten Bytes unverändert round-trippen
können (weitere Stream-Frames können folgen), und ein erfolgreich geparstes
Result muss eine erkannte Aktion enthalten.

Führen Sie dieselbe begrenzte Prüfung aus diesem Modulverzeichnis aus:

```sh
GOTOOLCHAIN=local go test -mod=readonly -run='^$' -fuzz='^FuzzUDSFrameAndResult$' -fuzztime=15s -parallel=1 .
```

Der `traefik-go`-CodeQL-Job führt diese Kontrolle mit derselben 15-Sekunden-
und Single-Worker-Grenze aus. Sie ist Parser-Evidenz auf Source-Level, keine
Traefik-Host-Runtime- oder Capability-Promotion-Evidenz.

## Konfigurationsgrenze

`../config/traefik-native-middleware-static.yaml` und
`../config/traefik-native-middleware-dynamic.yaml` sind passende Formen für
ein lokales Plugin und einen File Provider mit einer vom Operator angelegten
Registrierung namens `modsecurityNative`. Sie sind bewusst von
`../config/traefik-forwardauth-dynamic.yaml` getrennt. Das
`full-lifecycle-traefik-native`-Hostziel staged unabhängig einen äquivalenten
wegwerfbaren Arbeitsbereich, baut und startet den lokalen Engine-Dienst und
prüft das Laden des Plugins im gepinnten Host. Es verwendet weder diese
eingecheckten Referenzdateien noch einen gemeinsam genutzten Engine-Socket.
Eine Operator-Bereitstellung muss das Modul weiterhin im lokalen
Plugin-Arbeitsbereich der installierten Traefik-Version bereitstellen. Der
Probe-Lauf ist kein Einsatz- oder Capability-Promotion-Nachweis.

## Explizite Strict-Richtlinie für späte Antwortentscheidungen

`phase4Mode` akzeptiert `off` (Standard), `safe` oder `strict`; unbekannte Werte
verhindern die Konfiguration. Off behält die native Phase-4-Prüfung sowie die
vor Commit wirksame Intervention und den späten `log_only`-Pfad bei. Safe
behält die `log_only`-Bestätigung für eine gesunde Regelintervention nach der
Antwortübergabe bei. Bei einer disruptiven Phase-4-Entscheidung nach
der Übergabe markiert Strict die Antwort als unvollständig, schließt die
UDS-Transaktion und verlässt den Handler über `http.ErrAbortHandler`. Der
native `net/http`-Host führt den Transportabbruch aus. Die Abschlussmetadaten
enthalten `strict_abort_requested`; Common erhält keine erfundene Bestätigung
eines abgeschlossenen Abbruchs. Eine Host-Qualifikation muss Protokoll-Reset,
Regel-/Transaktionszuordnung, native Freigabe und parallele Stream-Isolation
unabhängig beobachten. Der explizite native H2-Abnahmeläufer des Frameworks
prüft das echte Yaegi-Plugin über verifiziertes TLS mit gehaltenem Peer und
Folgeanfrage auf derselben Verbindung.
Der aktuelle Traefik-ReverseProxy legt die Responseheader nach P3 und vor
der P4-Bodyprüfung fest. libmodsecurity wertet die P4-Regel erst beim
Response-EOS aus; auf dieser getesteten Streaming-Proxy-Route ist daher
kein echter P4-Body-Deny vor Commit erreichbar. Ein synthetischer Writer-Test
prüft nur diesen Zweig. Ein P4-Precommit-Hostclaim braucht einen eigenen
Hostpfad mit verzögertem Commit und passende Host-/Wire-Belege.

## Zurückhalten bis Phase 2 (experimentell)

Gemäß der
[Request-Body-Hold-Richtlinie](../../../docs/connectors/request-body-hold-policy.de.md)
wählen die Blocking-Beispielbündel den Hold, indem sie `requestHoldDirectory`
auf ein absolutes, ausschließlich dafür vorgesehenes privates Verzeichnis
(0700) mit Speicherquote setzen. Ohne Einstellung bleibt das bisherige
Request-Streaming aktiv, und der Einsatz muss nicht-blockierend sein (off
oder DetectionOnly). Mit Einstellung wird der Body bis zum
Ende geprüft, bevor der Anwendungshandler aufgerufen wird. Freigegebene Bytes
werden aus einer temporären Datei erneut gelesen. Pro Middleware-Instanz sind
bis zu acht parallele Body-Anfragen möglich; bei Erschöpfung, Speicher- oder
Prüffehler wird abgebrochen, nicht ungeprüft weitergeleitet. Nur in einer
isolierten Testumgebung verwenden, keine echten Body-Daten in Diagnoselogs
aufnehmen und das dedizierte Volume gegen Platzmangel und Altdateien absichern.

Vorausgesetzt wird eine blockierende Engine mit `SecRuleEngine On`,
`SecRequestBodyAccess On` und `SecRequestBodyLimitAction Reject`.
Teilprüfung, DetectionOnly oder Regeln, die diese Einstellungen überschreiben,
sind dafür ungeeignet. Das UDS-Protokoll bestätigt weder die effektiven Regeln
noch unterscheidet es eine Freigabe nach Teilprüfung. Der Modus wartet auf das
erhaltene Urteil, er belegt nicht unabhängig den tatsächlichen Prüfumfang.

P3 bleibt vor der finalen Weitergabe der Antwort. P4 bleibt inkrementell;
ein später Treffer kann bereits gesendete Bytes nicht zurückholen.
Ein Host-Nachweis für diesen experimentellen Modus steht aus.

Protokoll-Upgrades und CONNECT sind im Haltemodus nicht verfügbar.
