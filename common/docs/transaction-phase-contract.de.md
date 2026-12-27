# Gemeinsamer Transaktions- und Phasenvertrag

**Sprache:** [English](transaction-phase-contract.md) | Deutsch

Status: aktueller Common-Vertrag; quellengestützte Adaptergrenze

Architekturbegründung: [ADR-003](../../docs/decisions/ADR-003-shared-p1-p4-lifecycle-semantics.de.md)

## Autorität und abgeleitete P1–P4-Bedeutung

Die Produktauswahl umfasst Apache, NGINX, HAProxy HTX und gepatchtes lighttpd.

Dieser Vertrag konsolidiert die bestehenden neutralen Phasen in
<code>common/include/msconnector/phase.h</code>, dem Common-Engine-Wrapper,
der Common Runtime, nativen Adapter-Hooks, Tests und dem Architekturleitfaden.
Er führt keine neue Rule-Engine-Phase ein.

| Fachphase | Bestehende Bedeutung | Abschlusszeitpunkt |
| --- | --- | --- |
| P1 | Request-Header nach den Voraussetzungen Connection und URI sowie vor dem Request-Commit. | Genau eine Request-Header-Entscheidung. |
| P2 | Aufnahme des Request-Body. | Genau eine Request-End-of-Stream-Entscheidung. |
| P3 | Response-Header vor dem Response-Commit, während der ursprüngliche Status veränderbar bleibt. | Genau eine Response-Header-Entscheidung. |
| P4 | Begrenzte Aufnahme des Response-Body. | Genau eine Response-End-of-Stream-Entscheidung. |

Connection, URI und Logging bleiben native Voraussetzungen oder Epilogoperationen
des Lebenszyklus und keine fünfte Fachphase. P2/P4 empfangen null oder viele
Chunks, besitzen jedoch jeweils genau eine EOS-Finalisierung.

Eine disruptive URI-Voraussetzung kann die Transaktion terminieren, bevor P1
begonnen hat. Der Adapter zeichnet die begrenzte regelkorrelierte terminale
Entscheidung auf, ohne einen P1-Beginn/-Abschluss zu erfinden; sein
Adapter-Event muss diese Pre-P1-Herkunft explizit kennzeichnen. Eine folgende
Request-Header-Entscheidung ist nur dann P1, wenn P1 tatsächlich begonnen und
abgeschlossen wurde.

## Kanonischer begrenzter Zustand und FSM

<code>msconnector_transaction_contract</code> ist der kanonische Metadaten-only-
Datensatz. Er enthält eine begrenzte Transaktions-ID, Connector-ID,
Host-/Hostinstanz-ID, aktuelle/letzte Phase, Request- und Response-Metadaten,
Bodyzähler, Engineentscheidung, Regel-ID, Hostaktion, Safe-/Strict-
Modus, Fehlerklasse, Zeitstempel, Response-Commit-Status und Cleanupstatus. Er
enthält weder Bodyzeiger noch Payload; Chunks werden nur für ihren Callback
geborgt.

Der Common-Vertrag behält keinen Zeitstempel null als Lifecycle-Wert. Wenn ein
Adapter für einen Übergang keinen Uhrwert besitzt, setzt der Vertrag einen
nichtnull lokalen Wert und begrenzt ihn auf mindestens den zuletzt
gespeicherten Lifecycle-Zeitstempel. Damit bleiben Receipt-Zeitstempel
nichtfallend, ohne einen expliziten Adapterzeitstempel umzudeuten oder eine
Uhrensynchronisierung zwischen verschiedenen Hosts zu behaupten.

Der Vertrag hält zwei bewusst getrennte begrenzte Identitäten. Seine
<code>transaction_id</code> ist der byte-identische, validierte
Host-/Request-Schlüssel. Seine
<code>canonical_transaction_id</code> wird einmal je Common-Prozess als
<code>txc-&lt;monotonic-time&gt;-&lt;atomic-sequence&gt;</code> erzeugt und ist für die
Vertrags-Ownership eindeutig, auch wenn ein Host dieselbe externe Request-ID
wiederverwendet. Ein Überlauf der atomaren Sequenz lässt die
Transaktionserzeugung fehlschlagen, statt auf eine verlustbehaftete oder
gemeinsam genutzte ID zurückzufallen.

Die Admission schlägt fail-closed fehl. Eine übergebene Transaktions-ID, die
sich nicht als begrenzte kanonische ID kopieren lässt (beispielsweise leere,
Control-Byte-, umgebende-Whitespace- oder zu lange Eingabe), allokiert keine
native Engine-Transaktion und hinterlässt keinen nutzbaren Legacy-Phasenzustand.
Der Legacy-Kompatibilitätseingabewert `NULL` ist absichtlich davon getrennt: Er
erzeugt die interne begrenzte Vertrags-ID `common-transaction`, ohne eine
ungültig übergebene ID zu normalisieren. Nach fehlgeschlagener Admission lehnen
Legacy-Phasen-, Buchhaltungs-, Metadaten-, Entscheidungs- und Cleanup-Aufrufe
ab, statt einen Null-Datensatz als Transaktion zu behandeln.

Die Routen-ID eines Adapterprofils (zum Beispiel <code>haproxy-htx</code>) wählt
die Implementierung; sie ist nicht die Host-ID der Transaktion. Die Common
Runtime leitet Letztere aus dem vertrauenswürdigen gemappten Serverendpunkt als
<code>&lt;route&gt;@&lt;server-address&gt;:&lt;port&gt;</code> ab und fällt nur dann auf die
stabile Routen-ID zurück, wenn der Host keinen Endpunkt liefert. Transaktions-
und Host-ID bleiben interne Metadaten.

Die explizite FSM erlaubt nur P1 -> P2 -> P3 -> P4. P2/P4 bleiben vom ersten
Chunk bis EOS aktiv. Sie verwirft doppelte, übersprungene, verspätete,
konfligierende, terminale und bereinigte Phasen. Cancel, Timeout,
Body-/Header-/Eventlimit und Connector-/Protokollfehler werden zu terminalen
Entscheidungen. Frühes Cleanup zeichnet zuerst einen terminalen
<code>connector_error</code> mit <code>cleanup_incomplete</code> auf und
markiert die Transaktion anschließend als bereinigt; es wird niemals still
akzeptiert.

Für P2/P4 ist ein erfolgreicher Body-Append die Aufnahme in die bereits aktive
Phase, kein neuer Phasenstart: spätere begrenzte Chunks setzen diese Phase fort,
und nur die zugehörige Finish-Operation erzeugt EOS. Ein Adapter borgt einen
Chunk nur für den Common-Aufruf. Wo sein Host Body-Daten weiterleiten kann,
leitet er den begrenzten Chunk nach erfolgreichem Append sofort weiter; weder
Common noch Adapter halten einen callbackübergreifenden vollständigen Body.
Der erste erfolgreiche Next-Stage-Write oder Host-Commit ist die monotone
P4-Commit-Grenze. Ein EOS-only-Ergebnis nach dieser Grenze ist spät. Bei einer
gesunden, abgeschlossenen P4-Regelintervention zeichnet Safe
<code>log_only</code> auf; ein zugelassenes Strict-Profil verwendet seinen
tatsächlichen, hostbewiesenen Abort auch bei ausgefallenem Ereignissink.
Natives Reject und technische Fehler qualifizieren sich nicht für Safe-log-only;
kein Pfad darf einen Ersatz-HTTP-Status erfinden.

Runtime-gestützte Adapter verwenden vor der Bedienung von Traffic ein
explizites Strict-Zulassungsgate. Eine Runtime mit
<code>phase4_mode=strict</code> lehnt ein ausgewähltes Profil ab, dessen
unveränderliche Capability <code>strict_post_commit_action</code> null ist.
Dies ist ein Konfigurationsfehler beim Start und kein später
<code>log_only</code>-Fallback. Die Capability wird nur für eine
quellenbelegte Hostaktion gesetzt; ein direkter Adapter ohne Common Runtime
muss dieselbe Bedingung an seiner eigenen Startgrenze erzwingen.

Headeraggregate sind auf 256 Felder und 65536 Bytes begrenzt. Native
Enginekonfiguration besitzt Body-Inspektionslimits und deren Aktionen;
unabhängige Ressourcenkontrollen bleiben geprüft. Event-JSONL enthält nur
Metadaten und hat ein separates 16384-Byte-Limit.

Eine exakte native P2-Bodylimit-Ablehnung ist ein kanonisches Deny ohne
Regel-ID: Sie erhält den tatsächlichen nativen Status, etwa 403 oder 413,
erzeugt die begrenzte <code>MSCONN_EVENT_BODY_LIMIT</code>-Eventidentität,
trägt keinen Redirect und terminalisiert die Transaktion. Vor dem Commit
behält das Host-Deny diesen Status; eine Regelkorrelation aus einer früheren
Phase darf nicht geerbt werden.

Unabhängige Transaktionen werten gleichzeitig gegen die unveränderliche
geladene Engine und ihre Regeln aus. Ein blockierender Mutex schützt nur die
gemeinsame JSONL-Senke und die Integrity-Hash-Chain;
Fallback-Transaktions-IDs verwenden einen atomaren Zähler. Jeder Adapter
serialisiert Aufrufe derselben Transaktion und wartet vor dem Zerstören der
Runtime auf deren Abschluss. Eine Transaktion behält ihren Speicher bis zum
terminalen Cleanup.

## Begrenzte Request-Autorisierung

Ein ausdrücklich auf Requests begrenzter Adapter darf vor dem Anlegen der
nativen Transaktion nur die Phasen P1/P2 (Maske `3`) deklarieren. Seine eigene Operation
`msconnector_transaction_contract_finish_request_authorization` akzeptiert
genau abgeschlossene P1/P2 ohne aktive Phase oder Response-Commit.
Sie erzeugt keine P3/P4. Abgebrochene, abgelehnte und technisch fehlgeschlagene
terminale Transaktionen behalten ihre Ursache und dieselbe Cleanup-Ownership.
Das allgemeine `finish` verlangt weiterhin alle vier Phasen (Maske `15`).
Dieser begrenzte Autorisierungsvertrag qualifiziert keinen unbegrenzten
Requeststream. Nutzer müssen mit
passenden [Common-/Runtime-Headern](../README.de.md#response-beobachtungen-und-regelmetadaten)
neu bauen.

## Einheitliche Entscheidungen

| Entscheidung | Hostaktion | Eventtyp | Regel-ID | Fehlerrichtlinie | Cleanup |
| --- | --- | --- | --- | --- | --- |
| Allow | allow | <code>allow</code> | keine | keine | normaler Abschluss |
| Block | deny | <code>rule_block</code> | erforderlich | fail closed | terminal, dann Cleanup |
| Redirect | redirect | <code>rule_redirect</code> | erforderlich | fail closed | terminal, dann Cleanup |
| Rate limit | rate-limit | <code>rule_rate_limit</code> | erforderlich | fail closed | terminal, dann Cleanup |
| Explizites Log-only / validierte späte Safe-P4-Regel | log-only mit unverändertem sichtbarem Status | <code>log_only</code> | für die späte Safe-Regel erforderlich | optionaler Ereignisfehler bleibt Warnung; echte Fehler bleiben terminal | natives Audit und Cleanup bleiben erforderlich |
| Enforce / Strict | Runtime-gestützter Adapter: Start ohne bewiesene Post-Commit-Hostaktion ablehnen; andernfalls vor Commit deny und nur die bewiesene Post-Commit-Aktion verwenden | <code>enforce</code>; die Startablehnung hat kein Transaktions-Event | erforderlich | fail closed | terminal, dann Cleanup |
| Engine timeout oder unavailable | deny vor Commit; I/O nach Commit stoppen | <code>engine_timeout</code> / <code>engine_unavailable</code> | keine | fail closed / I/O-Stopp in jedem Modus | terminal, dann Cleanup |
| Invalid engine response | deny vor Commit; I/O nach Commit stoppen | <code>invalid_engine_response</code> | keine | fail closed / I/O-Stopp in jedem Modus | terminal, dann Cleanup |
| Natives Body-Limit-Reject | nativen Status vor Commit erhalten; I/O nach Commit stoppen | <code>body_limit</code> | keine | fail closed in jedem Modus | terminal, dann Cleanup |
| Hostressourcen-/Connector-/Protokoll-/Frühcleanupfehler | deny vor Commit; I/O nach Commit stoppen | <code>connector_error</code> / <code>protocol_error</code> | keine | fail closed / I/O-Stopp in jedem Modus | terminal, dann Cleanup |
| Client cancel / upstream disconnect | betroffene Verbindung oder Stream abbrechen | <code>client_cancel</code> / <code>upstream_disconnect</code> | keine | stop I/O | terminal, dann Cleanup |

Eine disruptive Regelentscheidung ohne begrenzte Regel-ID wird zu
<code>invalid_engine_response</code>, niemals zu Allow. Ein Host nach Commit
darf keinen neuen Status erfinden oder Safe still zu Enforcement hochstufen.

## Optionale späte Safe-Regelereignisse

Nur eine gesunde, erfolgreich abgeschlossene P4 mit committeter Response und
einer validierten, ursächlich zugeordneten disruptiven Regelentscheidung
qualifiziert sich. Natives Reject, Engine-/API-/Verarbeitungsfehler, frühere
verpflichtende Ereignisfehler und native Auditfehler qualifizieren sich nie.
Fehler am Sink, kurze Schreibvorgänge, Serialisierung oder ausschließlich für
dieses optionale Ereignis nötige Allokationen werden als Warnung diagnostiziert;
sie brechen die Response nicht ab und erzeugen keinen dauerhaften
Verarbeitungsfehler. Nativer Audit-Abschluss und Cleanup laufen weiterhin.
Der unterstützte Strict-Abbruch nach Commit bleibt auch bei ausgefallenem
Ereignissink erforderlich. Ein fehlendes Ereignis belegt weder erfolgreiches
Logging noch natives Audit.

## Normalisierung nativer Interventionen

Wenn ein nativer Adapter eine disruptive <code>msc_intervention</code> erhält,
normalisiert er den Status vor dem Aufzeichnen der Common-Entscheidung und vor
dem Aufruf des Host-Sinks. Dies kanonisiert eine native Regelentscheidung; es
ist vom <code>invalid_engine_response</code>-Fehlerpfad für einen Engine-,
Connector- oder Protokollfehler getrennt.

| Form der nativen Intervention | Kanonischer Status |
| --- | --- |
| Nichtleere Redirect-URL und ein 3xx-Status | Diesen 3xx-Status beibehalten. |
| Nichtleere Redirect-URL und jeder Nicht-3xx-Status | HTTP 302. |
| Keine Redirect-URL und ein erlaubter Blockstatus | Diesen Blockstatus beibehalten. |
| Keine Redirect-URL und jeder andere Status | Der konfigurierte erlaubte <code>default_block_status</code>, andernfalls HTTP 403. |

Adapter validieren weiterhin jede Engine-bereitgestellte Redirect-URL und
kopieren sie in Request-Ownership vor dem nativen Cleanup. Sie dürfen eine
leere URL nicht als Redirect ausgeben, für eine reine Statusintervention keinen
erfolgreichen oder beliebigen 3xx-Status zurückgeben und nach dieser
Kanonisierung die normale Safe-/Strict- und Response-Commit-Policy nicht
umgehen.

## Ausgewählte native Produktrouten

| Connector | Weg für P1/P2 | Weg für P3/P4 | Profil |
| --- | --- | --- | --- |
| Apache | Natives Modul | Native Ausgabefilter | `native-httpd-module` |
| NGINX | Native Access- und Body-Callbacks | Native Header- und Body-Filter | `native-nginx-http-module` |
| HAProxy | HTX-Filter | HTX-Filter | `haproxy-htx` / `htx-filter` |
| lighttpd | Hook für Request-Bereiche im gepatchten Core | Hook für die Antwort im gepatchten Core | `lighttpd-patched` / `patched-native-lighttpd` |

## Phase 4 am Host

Alle vier Adapter gehen gleich vor:

1. Jeder Body-Block geht genau einmal an die Engine, bevor er weitergeleitet
   wird.
2. Der Adapter hält eine Antwort bis 64 KiB zurück, bis Phase 4 entschieden
   ist. Die Grenze ist `MSCONNECTOR_RESPONSE_HOLD_LIMIT` in
   `msconnector/response_hold.h`. Streaming-Medientypen werden nie
   zurückgehalten.
3. Das echte Ende der Antwort schließt Phase 4 genau einmal ab. Eine
   Längengrenze, ein Timeout oder ein Verbindungsabbruch des Clients ist kein
   Ende der Antwort.
4. Vor dem Commit der Antwort ersetzt der Status oder die Weiterleitung der
   Regel die Antwort. Danach wählt der Modus zwischen Protokollieren und
   Abbrechen.

NGINX liest Puffer, die nur in einer Datei liegen, in einen wiederverwendeten
Bereich von 32 KiB. Schlägt das Lesen fehl oder ist es zu kurz, wird nichts aus
diesem Puffer weitergeleitet (fail-closed).

Das Ergebnis für den Client, die Ausnahmen und die Host-Einstellungen stehen in
[Was der Client sieht, wenn eine Phase-4-Regel anschlägt](../../docs/phase4-response-result.de.md).

## Sicherheits- und Validierungsgrenze

- Native Inspektionspolicy und unabhängige Header-, Speicher- und Ereignis-Ressourcenkontrollen bleiben wirksam; die obige Ausnahme für optionale späte Safe-Ereignisse fügt keine Body-Größenpolicy hinzu.
- Event-JSONL enthält ausschließlich Zähler und begrenzte Metadaten, niemals Body-Payloads.
- Event-JSONL und der zugehörige Integrity-Hash ersetzen eine nichtleere
  wörtliche Query durch `?<redacted>`, während die rohe URI für die WAF-
  Verarbeitung erhalten bleibt. Historische Event- oder Audit-Logs können
  weiterhin Query-Geheimnisse enthalten; ihren Zugriff beschränken und sie
  gemäß der Aufbewahrungsrichtlinie rotieren.
- P3 endet vor dem Response-Commit; Commit ist monoton und nach finish unzulässig.
- Benannte Integrationsmodi werden auf ein exaktes Profil aufgelöst; unbekannte Modi fallen nicht zurück.
- Alle Fehler-, Cancel-, Timeout-, Ablauf- und Normalpfade verwenden kanonisches Cleanup.

Die Common-Unit-Tests (`make test-common-unit`) und die Vertragstests des
Frameworks prüfen die verbliebenen Profile, gültige und ungültige Sequenzen,
Limits, ungültige Entscheidungen, Cancel, Timeout und Cleanup. Native
Host-Builds und Live-Tests sind davon getrennt.

## Verwandte Referenzen

- [Gemeinsames Design](design.de.md)
- [Architektur](../../docs/architecture.de.md)
- [Apache-Connectorleitfaden](../../docs/connectors/apache.de.md)
- [NGINX-Connectorleitfaden](../../docs/connectors/nginx.de.md)
- [HAProxy-Connectorleitfaden](../../docs/connectors/haproxy.de.md)
- [lighttpd-Connectorleitfaden](../../docs/connectors/lighttpd.de.md)
