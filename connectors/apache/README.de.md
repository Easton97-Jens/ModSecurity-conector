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

`modsecurity_use_error_log off` unterdrückt die Weiterleitung von Apache-Fehlerprotokollen vom
Nur libmodsecurity-Protokollrückruf. Es ändert nichts an der Überwachungsprotokollierung.
Interventionsverhalten, Anfrage- oder Antwortbehandlung, Hooks, Filter, Buckets,
oder Transaktionseigentum.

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

## Kanonische Phase-4-Grenze

Der Apache-Ausgabefilter bleibt für die Phase-4-Regelauswertung EOS-only, ist
nun aber ein progressiver Response-Pfad. Er hängt jeden Daten-Bucket genau
einmal an libModSecurity an, erhält FLUSH und Apache-Metadaten vor EOS, trennt
am ersten EOS und reicht das Präfix vor EOS sofort an den nächsten Filter
weiter. Er speichert keine vollständige normalisierte Brigade über Callbacks
hinweg. Nur das terminale EOS-Fragment wartet auf `msc_process_response_body`
und die Late-Action-Auflösung; es handelt sich nicht um Regelauswertung pro
Chunk.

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
die Bucket-Anzahl bleiben aktiv. Es gibt keinen zusätzlichen Puffer für die
gesamte Response.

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
[gemeinsamen Transaktionsvertrag](../../common/docs/transaction-phase-contract.de.md#optionale-späte-safe-regelereignisse). Weil die P4-Regelauswertung bei EOS
erfolgt, behauptet dieser progressive Pfad keinen verlässlichen P4-HTTP-Deny
oder Redirect vor Commit; P3 ist der Entscheidungspunkt für Response-Header
vor dem Commit.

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

Eine Regel wie `phase:4,deny,status:403` kann den Status nur ändern, solange
noch kein Teil der Antwort weitergegeben wurde. Die Connectoren können
unterschiedlich lange warten. Dieselbe Regel kann deshalb je Host ein anderes
sichtbares Ergebnis haben. Vergleiche denselben Abschnitt in der README für
[NGINX](../nginx/README.de.md#phase-4-ergebnis-je-antworttyp),
[HAProxy](../haproxy/README.de.md#phase-4-ergebnis-je-antworttyp) und
[lighttpd](../lighttpd/README.de.md#phase-4-ergebnis-je-antworttyp).

| Antwort | `safe` | `off` und `strict` |
| --- | --- | --- |
| Das Ende der Antwort kommt zusammen mit den ersten Daten an, zum Beispiel bei einer statischen Datei beliebiger Größe | `403` | `403` |
| Es wurden bereits Daten weitergegeben, zum Beispiel bei einer großen oder gechunkten Backend-Antwort | Vollständige Antwort mit ursprünglichem Status; der Treffer wird protokolliert | Die Verbindung wird geschlossen, die Antwort ist unvollständig |

Eine kleine Backend-Antwort kann in beide Zeilen fallen. Das hängt davon ab,
ob `mod_proxy` Daten und Antwortende in einem Schritt weitergibt. Verlass dich
bei Backend-Antworten nicht auf `403`. Bereits gesendete Bytes lassen sich in
keinem Modus zurückholen.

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

Diese Regel gilt für native Integrationen und Response-Pfade über die Common
Runtime. Eine reine Request-Route benötigt für Phase 4 weiterhin den
unterstützten Response-Observer beziehungsweise Companion; die Wahl eines
Modus erzeugt keinen fehlenden Response-Pfad.

Es gibt keine Ersatz-Einstellung für Connector-Inspection-Bytes.
Common-Runtime-Speicherlimits sind keine WAF-Inspection-Policy. Unabhängige
Allokations-, Pufferspeicher-,
Chunk-/Message-/Frame-, Timeout-, Überlauf- und Transportlimits bleiben in
jedem Modus aktiv. Ein puffernder Sidecar darf deshalb weiterhin eine Response
ablehnen, die nicht in seinen begrenzten Host-Speicher passt; das ist
Host-Kapazität und keine WAF-Inspection-Policy.

Der [connectorübergreifende Vertrag zur Eigentümerschaft von Response-Limits](../../docs/phase4-mode-budget.de.md)
beschreibt den genauen Geltungsbereich, die Kompatibilitätsgrenze und die
Grenzen der Validierung.
