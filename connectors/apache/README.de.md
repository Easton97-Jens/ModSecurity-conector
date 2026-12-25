# Apache-Connector

Request- und Response-Body-Inspection-Limits und Aktionen gehören ausschließlich libModSecurity: `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`, `SecResponseBodyLimit` und `SecResponseBodyLimitAction` werden in den Engine-Regeln konfiguriert. Der Connector besitzt keine Body-Größenoption, keinen Default oder Fallback, keine kumulative Ablehnung und keine Kürzung des Inspection-Präfixes. Geprüfte Zähler, Pointer-/Dateiprüfungen und begrenzte Arbeitsbuffer oder Transportframes bleiben technische Sicherheitskontrollen.

**Sprache:** [English](README.md) | Deutsch


Status: Migration der Adapter-eigenen Quelle abgeschlossen

Dieses Verzeichnis ist für einen Apache-Adapter für libmodsecurity v3 reserviert.

Jetzt implementiert:

- Dokumentation beobachteter lokaler Apache-Connector-Konzepte.
- Adaptereigenes Apache-Connector-Layout unter `connectors/apache/`, mit
  Produktivquelle unter `connectors/apache/src/`.
- Gemeinsam genutzte Direktivennamen-Metadaten von `common/include/msconnector/directives.h`.
- Ein PoC-Build-Vorbereitungshelfer in `modules/ModSecurity-test-Framework/ci/provisioning/prepare-apache-build.sh`.
- Ein lokaler Runtime-Smoke-Harness unter `connectors/apache/harness/`.
- Verwendung aller gemeinsam genutzten Minimalfälle unter `modules/ModSecurity-test-Framework/tests/cases/`.
- Verwendung von aus der Quelle abgeleiteten, gemeinsam importierten Fällen, einschließlich rohem JSON-Text,
  einfachem mehrteiligem Textfeld und Response-Body-Allow-Control-Smokes.
- Bei einem historischen, von der lokalen Quelle erstellten httpd-Lauf wurde das von YAML erwartete HTTP beobachtet
  Status für alle aktuellen gemeinsamen Minimalfälle am 15.05.2026. Es ist nicht aktuell
  kanonische Phase-4-Facettenbeweise.

Nicht implementiert:

- Keine gepflegte Neufassung des Apache-Moduls über Pfadbesitz und Herkunft hinaus
  Migration.
- Kein Anspruch darauf, dass der Apache-Connector über die dokumentierte Freigabe hinaus vollständig ist
  minimaler/importierter Smoke-Test.
- Keine vollständige RESPONSE_BODY-Aktion. Phase-4- und Strict-Mode-Verkabelung auf Quellebene
  sind keine kanonischen Laufzeitbeweise.

## Unterstützte Anweisungen

Der adaptereigene Apache-Connector registriert derzeit Folgendes:

- `modsecurity on|off`
- `modsecurity_rules`
- `modsecurity_rules_file`
- `modsecurity_rules_remote` (abgelehnt: Remote-Regelladen ist durch die gemeinsame Sicherheitsrichtlinie deaktiviert)
- `modsecurity_use_error_log on|off`
- `modsecurity_transaction_id <string>`
- `modsecurity_transaction_id_expr <apache-expression>`
- `modsecurity_phase4_mode off|safe|strict`
- `modsecurity_phase4_log <path>`

`modsecurity_transaction_id` akzeptiert eine statische Zeichenfolge und behält die vorhandene bei
statische Semantik. `modsecurity_transaction_id_expr` akzeptiert eine Apache-Zeichenfolge
Ausdruck, zum Beispiel `%{REQUEST_URI}`, und wertet ihn pro Anfrage aus. Die beiden
Direktiven schließen sich im selben Apache-Kontext gegenseitig aus; normal
Untergeordnete Kontextüberschreibungen gelten während der Konfigurationszusammenführung. Wenn keine der Anweisungen festgelegt ist
oder der Ausdruck einen leeren Wert ergibt, verwendet der Connector weiter den
vorhandenen `UNIQUE_ID`-Fallback und erstellt dann eine Transaktion ohne
explizite ID, wenn `UNIQUE_ID` nicht vorhanden oder leer ist. Ein Laufzeitfehler
bei der Auswertung des Ausdrucks oder eine ungültige aufgelöste ID ist dagegen
ein Aufbaufehler für eine aktivierte primäre Anfrage: Der Connector liefert HTTP
500, schließt Keepalive und fällt nicht auf eine nicht untersuchte Anfrage
zurück.

`modsecurity_use_error_log` steuert das Apache-Fehlerlog als allgemeines Log.
Mit `on` (Standard) erhält das Fehlerlog die Meldungen des
libmodsecurity-Log-Callbacks und die Meldung jeder Regelentscheidung (ablehnen
oder umleiten). `off` unterdrückt beides. Es ändert nichts an der
Audit-Protokollierung, am Interventionsverhalten, an der Anfrage- oder
Antwortbehandlung, an Hooks, Filtern, Buckets oder am Transaktionseigentum;
`modsecurity_phase4_log` erhält seine Ereignisse weiterhin.

Der Phase-4-Modus steuert nur die zusätzliche Interventionsbehandlung. Kein
Modus fügt ein Connector-eigenes kumuliertes Response-Inspection-Budget hinzu;
die konfigurierte Engine-Inspection bleibt aktiv. Es gibt keine Connector-eigene
MIME-Allowlist; `SecResponseBodyMimeType` und `SecResponseBodyMimeTypesClear`
wählen die Inspection in libModSecurity. Phase 4 / RESPONSE_BODY bleibt
nicht hochgestuft; Strict-Mode-Verkabelung auf Quellebene beweist keinen
späten Abbruch.

Primäre lokale Referenz: `<external-source-root>/ModSecurity-apache`.
Upstream-Quelle: https://github.com/owasp-modsecurity/ModSecurity-apache.

Das Build-Layout im Besitz des Apache-Adapters befindet sich unter `connectors/apache/`.
Der Framework-eigene Regressionspfad materialisiert es zu
`$BUILD_ROOT/apache-build/connector-src`, bevor dieser getrennte Pfad seinen
Autotools/APXS-Build ausführt. Der frühere `connectors/apache/upstream/`-Baum
wurde nach dem materialisierten Build und Apache-Smoke-Test von Phase 11
entfernt. Phase 13 hält `connectors/apache/src/` auf produktive C-Quellen
beschränkt; Build-Dateien liegen im Connector-Stammverzeichnis, aufbewahrte
Autotools-Testvorlagen unter
`modules/ModSecurity-test-Framework/tests/upstream/connector-specific/apache/`,
und dauerhafte Attribution unter `licenses/apache/`,
`connectors/apache/ORIGIN.md` und `connectors/apache/SOURCE_MAP.json`.

Build- und Laufzeitartefakte müssen unter `BUILD_ROOT` bleiben, lokal standardmäßig auf
`/src/ModSecurity-conector-build`.

## Reproduzierbarer Parent-Autotools-Bootstrap

Der Framework-Materializer ist ein separater Regressionsintegrationspfad. Ein
frischer Parent-Source-Checkout kann das Apache-Modul bootstrappen und bauen,
ohne Framework-Vorlagen zu materialisieren. Autoconf, Automake, einen
C-Compiler, `make`, Apache-Entwicklungsdateien einschließlich APXS,
libmodsecurity-Entwicklungsdateien und `curl` installieren; bei einem nicht
systemweiten libmodsecurity-Prefix `MODSECURITY_PREFIX` darauf setzen.

In einem sauberen Checkout unter `connectors/apache/` das Apache-Binary aus dem
gewählten APXS ableiten und die getrackten Autotools-Quellen verwenden:

```sh
APXS="${APXS:-$(command -v apxs || command -v apxs2)}"
test -x "$APXS"
HTTPD_BIN="${HTTPD_BIN:-$("$APXS" -q SBINDIR)/$("$APXS" -q PROGNAME)}"
MODSECURITY_PREFIX="${MODSECURITY_PREFIX:-/usr}"
autoreconf --install
test -f configure
test -x configure
./configure --with-libmodsecurity="$MODSECURITY_PREFIX" --with-apxs="$APXS" --with-apache="$HTTPD_BIN"
make
test -f src/.libs/mod_security3.so
```

Der erwartete Modulausgabepfad lautet `src/.libs/mod_security3.so`. Zur
Validierung des vollständigen Frischquellpfads die fokussierte Prüfung vom
Parent-Root ausführen:

```sh
make check-apache-autotools-bootstrap
```

Sie erzeugt ein Source-Archiv, das nur getrackte Dateien enthält, führt die
obigen Befehle aus, validiert eine isolierte Loopback-Apache-Konfiguration,
lädt das mit Autotools gebaute Modul und prüft eine erlaubte Anfrage mit `200`
sowie eine ModSecurity-Regel mit `403`. In einem sauberen Checkout,
einschließlich CI, entspricht dieses Archiv exakt `HEAD`. Bei einem lokalen
Pre-Commit-Lauf wendet die Prüfung nur `git diff HEAD` an, um getrackte
Änderungen zu prüfen; ungetrackte Dateien werden nie importiert. Der temporäre
ServerRoot und der nicht privilegierte Loopback-Port werden am Ende entfernt.
Ein direkter Befehl `apxs -c` ist kein Ersatz: das von Autotools erzeugte
`configure` und der anschließende `make`-Pfad sind erforderlich.

## Eigentums- und Laufzeitansprüche testen

Der separate Framework-Adapter `apache_h2_acceptance.py` registriert acht
Opt-in-TLS/H2-Szenarien außerhalb der 100 Standardfälle. Er verknüpft tatsächliche
Clientstreams, native H2-Sessiontags, Regel-/Transaktionszeugen und Requestpool-
Cleanup bei weiter aktivem Peer. Der H2-Terminalpfad sendet eine native Error-/
Flush-Brigade an mod_http2, bevor er dessen sekundären `conn_rec` versiegelt;
dieses Flag bezeichnet den betroffenen Stream statt der physischen TLS-Session.
Strict-/Resetqualifizierung verlangt den tatsächlichen Target-RST und gesunden
Peer/Folgezugriff. Der entsprechende H1-Verbindungsschließpfad bleibt erhalten.

Ausführbare Apache-Connector-Tests werden nicht im Framework-Modul verwaltet
unter `connectors/apache/tests`. Der lokale Connector-Testordner wurde entfernt
und darf nicht wieder eingeführt werden.

Relevante Framework-Pfade:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/cases/connector-specific/apache/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`

Historisch generierte Beweise bewahren Apache `partial` auf:

- Standard-Laufzeitrauch: `54/54 PASS`.
- Alle Laufzeitbeweise erzwingen: `133 Versuche / 100 PASS / 27 FAIL /
  0 BLOCKIERT / 6 NOT_EXECUTABLE`.

## Abdeckungs-/Laufzeit-Entscheidungsmatrix

Siehe den [kanonischen Apache-Guide](../../docs/connectors/apache.de.md) für
die Evidence-Grenze und die aktuelle Konfigurationsreferenz.

Apache bleibt derzeit `partial`: Standardrauch ist sauber, erzwingt alle Beweise
Zeichnet weiterhin FAIL- und NOT_EXECUTABLE-Zeilen auf, generierte Abdeckungsberichte jedoch nicht
automatische Laufzeithochstufung und RESPONSE_BODY bleibt nicht hochgestuft.

Siehe [Konfiguration](../../docs/configuration.de.md) und
`connectors/apache/harness/README.md`.

## Gemeinsame SDK-Einführungsgrenze

Der Apache-Connector bettet jetzt `msconnector_config` für Connector-Neutral ein
Konfigurationswerte, verwendet allgemeine Direktivennamen/Parser-Helfer für die
übernommene Richtlinien und enthält Apache-eigene Request/Response-Mapper-Fassaden
die von `request_rec` abgeleitete Metadaten anhand des Common Mappers validieren
Verträge. Phase-4-Metadatenereignisse werden nur über die allgemeinen Metadaten geschrieben
`msconnector_event` JSONL-Pfad; Nutzlasten für Anforderungs- und Antworttexte sind nicht vorhanden
in diese Ereignisaufzeichnungen geschrieben.

Apache-spezifischer Code verbleibt im Apache-Connector: `command_rec`
Registrierung, `request_rec` Zugang, Haken, Filter, APR-Pools, Eimerbrigaden,
APLOG-Protokollierung, Rückkehrcode-Zuordnung und APXS/Autotools-Build-Eingaben.

Diese Common SDK-Einführung erhebt keinen Anspruch auf Produktionsbereitschaft, CRS-Abdeckung,
vollständige Matrixabdeckung oder neues Laufzeitüberprüfungsverhalten.

## Request-Body zurückhalten

Das Modul liest den vollständigen Request-Body, bevor ein Handler läuft. Phase 2
wird am Ende des Bodys entschieden. Erlaubt sie die Anfrage, liest der Handler
dieselben Bytes. Sperrt sie die Anfrage, läuft kein Handler; ein Backend oder
ein Skript sieht die Anfrage also nie. Das gilt in jedem Modus und braucht keine
Einstellung.

- Bis 64 KiB warten im Speicher. Ein größerer Body geht in eine temporäre Datei
  in dem Verzeichnis, das die Umgebungsvariable `TMPDIR` nennt, sonst in `/tmp`.
  Die Datei ist nur für den Benutzer des Servers lesbar und verschwindet mit der
  Anfrage. Lässt sie sich nicht schreiben, bekommt der Client einen `500`.
- `SecRequestBodyLimit` mit `SecRequestBodyLimitAction Reject` lehnt einen Body
  ab, der für die Engine zu groß ist. Über diese Grenze hinaus wird nichts
  gespeichert.
- `LimitRequestBody` begrenzt die Größe des Bodys wie gewohnt. Auf
  Proxy-Anfragen wendet Apache es nicht an. Weil das Modul deren Body speichert,
  lehnt es einen Proxy-Body über 1 GiB mit `413` ab. Ein `LimitRequestBody` über
  1 GiB hebt diese Grenze an, `0` entfernt sie, und ein kleinerer Wert wirkt auf
  Proxy-Anfragen nicht.
- Beendet der Client seinen Body nicht rechtzeitig, bekommt er einen `408`, und
  das Backend sieht nichts.
- Ein Client, der `Expect: 100-continue` sendet, bekommt die `100` von Apache.
- Eine Anwendung, die antworten muss, während der Client noch sendet, etwa
  bidirektionales gRPC, funktioniert hinter diesem Modul nicht. Dafür in ihrer
  Location `modsecurity off` setzen. WebSocket ist nicht betroffen, weil dessen
  Anfrage keinen Body hat.

Der Code steht in `src/msc_request_hold.c`. Der Filter `MODSECURITY_HOLD` liegt
direkt über `MODSECURITY_IN`, das den Body prüft.

## Kanonische Phase-4-Grenze

Der Apache-Ausgabefilter wertet Phase-4-Regeln einmal aus, am Ende der Antwort.
Er hängt jeden Daten-Bucket genau einmal an libModSecurity an. Eine Antwort bis
64 KiB hält er zurück, bis Phase 4 entschieden ist. Eine größere Antwort gibt
er frei, sobald sie diese Größe überschreitet; ihre weiteren Buckets gehen
sofort an den nächsten Filter, und nur die Daten, die zusammen mit EOS
eintreffen, warten auf `msc_process_response_body`. Der Filter kopiert die
zurückgehaltenen Bytes. Viele kleine Buckets einer langsamen Quelle brauchen
deshalb höchstens 64 KiB. Die Reihenfolge der Apache-Metadaten bleibt erhalten.
Ein FLUSH entfällt, solange eine Antwort zurückgehalten wird, weil noch nichts
gesendet werden darf.

Der Connector übergibt Response-Buckets unabhängig vom MIME-Typ an
libModSecurity; die eigene `SecResponseBodyMimeType`-Konfiguration der Engine
wählt die Inspection. Es gibt weder eine zweite Connector-MIME-Liste noch
eine MIME-basierte Herabstufung von Interventionen.

`modsecurity_phase4_body_limit` ist entfernt; bestehende Konfigurationen müssen
die Direktive entfernen, auch mit früher gültigen Werten. Kein Phase-4-Modus
erzwingt ein konfigurierbares kumuliertes WAF-Inspection-Limit des Connectors.
libModSecurity besitzt die Inspection-Limits
über `SecResponseBodyLimit` und `SecResponseBodyLimitAction`. Geprüfte
Zähler, Lifecycle-/Fehlerbehandlung und die feste Apache-Sicherheitsgrenze für
die Bucket-Anzahl bleiben aktiv. Das Zurückhalten bis 64 KiB entscheidet nur
über die Auslieferung und begrenzt die Inspection nicht.

An der normalen Entscheidungsgrenze sind Apaches `r->sent_bodyct` und
`eos_sent` kein Commit-Nachweis: Upstream-Module können sie setzen, bevor
dieser Filter sein erstes Präfix weitergibt. Der Aufruf des nächsten Filters
ist die monotone Source-Commit-Grenze; ein separater Terminal-EOS-Guard und
Apaches `r->bytes_sent` bleiben als Metadaten erhalten. Ein Downstream-Fehler
nach progressivem Forwarding versiegelt das Phase-4-Gate, weil ein Body-Präfix
bereits sichtbar sein kann. P4 wird genau einmal bei EOS abgeschlossen;
doppelte terminale Ausgabe wird abgewiesen.

Off bewahrt die native Interventionsbehandlung. Bei einer echten
Regelintervention nach gesundem P4-Abschluss erhält `log_only` im Safe-Modus
ein bereits weitergereichtes Präfix auch bei Fehlern ausschließlich im
optionalen Ereignislogging; natives Audit und Cleanup laufen weiter.
Strict verwendet `abort_connection` nach einem disruptiven Regel-EOS-Ergebnis
auch bei ausgefallenem Ereignissink, statt emittierte Bytes zu ersetzen.
Natives Response-Limit-Reject nach Commit versiegelt dagegen die Ausgabe und
bricht in jedem Modus ab; nativer Status und erste Ursache bleiben erhalten.
Es ist niemals ein Safe-Regelereignis. Siehe den
[gemeinsamen Transaktionsvertrag](../../common/docs/transaction-phase-contract.de.md#optionale-späte-safe-regelereignisse). Ein P4-Deny oder
Redirect ist für den Client nur sichtbar, solange die Antwort noch nicht
freigegeben wurde. Für größere Antworten eignet sich P3; diese Phase
entscheidet, bevor die Header gesendet werden.

Ein normaler `r->prev`-interner Redirect, einschließlich eines ErrorDocument
vor Output, schlägt fail-closed fehl, weil eine Transaktion, die Quell-URI,
Header und Body verarbeitet hat, über die öffentliche libModSecurity-C-API
nicht sicher an ein anderes Target/Ruleset gebunden werden kann. Die einzige
Ausnahme ist genau ein synchroner, von Apache Core markierter lokaler
ErrorDocument-Hop, während der Terminal-Guard `EMITTING` ist; er erfordert den
Apache-Marker `no_local_copy` und einen zu `REDIRECT_STATUS` passenden Status
des unmittelbaren Vorgängers, und der Guard lässt keinen zweiten Hop zu. So
kann genau ein legitimer terminaler Error-Body
ausgegeben werden, ohne einen gewöhnlichen Redirect-Bypass zu öffnen.

Das eingecheckte Manifest deklariert die quellenverkabelten Phase-4- und
Late-Intervention-Facetten bis zu aktueller Real-Host-Evidence als
`implemented_not_asserted`. Der fokussierte H1/H2-Evidence-Platzhalter ist
`ci/runtime/lifecycle/run-apache-phase4-response-regression.sh`; erst nach der
Ausführung werden dessen laufbezogene Artefakte erfasst. Dieser Source-Contract
bezeichnet weder H1 noch H2 als bestanden.

## Phase-4-Ergebnis je Antworttyp

Eine Antwort bis 64 KiB wartet, bis Phase 4 entschieden ist. Der Client erhält
dann in jedem Modus den Status oder die Weiterleitung der Regel. Eine größere
Antwort wird weitergeleitet, während sie geprüft wird; für einen späten Treffer
gilt der gewählte Modus. Alle vier Connectoren folgen dieser Regel. Tabelle,
Ausnahmen und Fehlerstatus stehen in
[Was der Client sieht, wenn eine Phase-4-Regel anschlägt](../../docs/phase4-response-result.de.md).

Bei Apache gilt:

- Auch eine große statische Datei erhält den Status der Regel, weil die ganze
  Datei den Filter erreicht, bevor ihr erstes Byte weitergeleitet wird.
- `strict` und `off` halten auch bei einer größeren Backend-Antwort mit
  `Content-Length` die letzten Bytes zurück. Der Client hat deshalb nie die
  vollständige Antwort.
- Apache httpd bietet HTTP/1.1 und mit `mod_http2` auch HTTP/2. HTTP/3 gibt es
  dort nicht.

## Phase-3-Regeln und `mod_headers`

Phase 3 läuft, bevor `mod_headers` seine `Header`-Direktiven anwendet. Das
Modul registriert seinen Ausgabefilter bei `AP_FTYPE_CONTENT_SET - 3`;
`mod_headers` und `mod_deflate` laufen später bei `AP_FTYPE_CONTENT_SET`. Eine
`phase:3`-Regel sieht deshalb die Header des Handlers oder Backends. Einen
Header, den `Header set` hinzufügt, sieht sie nicht. Einen Header, den
`Header unset` entfernt, sieht sie dagegen noch. Diese Reihenfolge ist Absicht:
Hinter `mod_deflate` würde Phase 4 komprimierte Response-Bodys prüfen.

## Compiler-Optionen des Moduls

`build/apxs-wrapper` kompiliert mit `-O2`, nach den Flags, die APXS für den
installierten httpd meldet. Das frühere `-O0` schaltete `_FORTIFY_SOURCE` ab,
weil diese Option Optimierung braucht. Der Wrapper ergänzt keine weiteren
Härtungsoptionen. Stack-Protector, `_FORTIFY_SOURCE` und RELRO kommen aus den
Compiler-Standardwerten und den httpd-Flags. Prüfe das gebaute Modul mit
`readelf`, wenn ein Deployment sie verlangt.

## Phase-4-Modus und Eigentümerschaft von Response-Body-Limits

Response-Body-Inspection-Limit und Limit-Aktion werden ausschließlich durch
`SecResponseBodyLimit` und `SecResponseBodyLimitAction` festgelegt. Der Connector
besitzt dafür keine eigene Option, keinen Default, keinen Fallback und keine
zweite Durchsetzungslogik.

Der Standardmodus ist `off`; erlaubt sind `off`, `safe` und `strict`. Kein
gültiger Phase-4-Modus fügt ein Connector-eigenes kumuliertes
Response-Inspection-Budget hinzu. libModSecurity besitzt die WAF-Auswahl und
-Limits über `SecResponseBodyAccess`, `SecResponseBodyMimeType`,
`SecResponseBodyMimeTypesClear`, `SecResponseBodyLimit` und
`SecResponseBodyLimitAction`.

Diese Regel gilt für jede native Integration und für Response-Pfade über die
Common Runtime.

Es gibt keine Ersatz-Einstellung für Connector-Inspection-Bytes.
Common-Runtime-Speicherlimits sind keine WAF-Inspection-Policy. Unabhängige
Allokations-, Pufferspeicher-,
Chunk-/Message-/Frame-, Timeout-, Überlauf- und Transportlimits bleiben in
jedem Modus aktiv. Ein Host darf deshalb weiterhin eine Response
ablehnen, die nicht in seinen begrenzten Host-Speicher passt; das ist
Host-Kapazität und keine WAF-Inspection-Policy.

Der [connectorübergreifende Vertrag zur Eigentümerschaft von Response-Limits](../../docs/phase4-mode-budget.de.md)
beschreibt den genauen Geltungsbereich, die Kompatibilitätsgrenze und die
Grenzen der Validierung.
