# HAProxy-Connector

Request- und Response-Body-Inspection-Limits und Aktionen gehören ausschließlich libModSecurity: `SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit`, `SecRequestBodyLimitAction`, `SecResponseBodyLimit` und `SecResponseBodyLimitAction` werden in den Engine-Regeln konfiguriert. Der Connector besitzt keine Body-Größenoption, keinen Default oder Fallback, keine kumulative Ablehnung und keine Kürzung des Inspection-Präfixes. Geprüfte Zähler, Pointer-/Dateiprüfungen und begrenzte Arbeitsbuffer oder Transportframes bleiben technische Sicherheitskontrollen.

**Sprache:** [English](README.md) | Deutsch


Status: teilweise; Historische SPOA-Laufzeitdatensätze fördern keine kanonische Version
Phase-4-Fähigkeiten.
Laufzeitstatus: Das Repository enthält eine Live-YAML-Ausführungsverkabelung
HAProxy, SPOA/SPOP und ein Repo-erstellter `haproxy-modsecurity-spoa`-Agent.
Beweise auf Anfrageseite sind von Beweisen auf Antwortbasis und verspäteter Intervention getrennt
Beweise. `RESPONSE_BODY` bleibt nicht hochgestuft.
Vorlagenausrichtung: Gerüstausgerichtet plus lokaler SPOA-Agent-Starter/Laufzeit.

Dieser Connector enthält Repository-eigene Metadaten, einen lokalen HAProxy SPOA-Agenten
Starter, eine Produktions-SPOP-Laufzeitumgebung und eine lokale libmodsecurity-Bindung. Die
Der Produktionsagent lädt ModSecurity-Regeln einmal und erstellt Transaktionen mit dem
HAProxy `unique-id` behält den begrenzten Transaktionsstatus für seine Anfrage bei und
optionale Antwort-Header-Phasen, gibt aus
Entscheidungs-JSONL und gibt typisierte SPOE-ACK-Variablen für die HAProxy-Durchsetzung zurück.
Der SPOP-Listener besitzt keinen authentifizierten Transport und ist absichtlich
auf `127.0.0.1` beschränkt; Remote- oder Wildcard-Binds werden nicht unterstützt
und fail-closed abgewiesen.
`ON_DEMAND_TESTS=1 make smoke-haproxy` listet gemeinsam genutzte Framework-YAML-Fälle mit `case_cli.py` auf.
In jedem Fall werden HAProxy und der Produktions-SPOA-Agent gestartet
Backend, sendet die Fallanfrage mit Curl, bestätigt den beobachteten Status und
schreibt die standardmäßigen HAProxy-Zusammenfassungsartefakte.

`ON_DEMAND_TESTS=1 make runtime-matrix-haproxy` nutzt Live-Zusammenfassungsbeweise aus der Aufteilung
No-CRS- und With-CRS-HAProxy-Läufe. PASS/FAIL-Zeilen müssen vom Live-HAProxy stammen
Ausführung; Strukturell nicht zuordbare Zeilen verwenden `NOT_EXECUTABLE` und real
Umgebungs-/Build-/Laufzeitblocker verwenden `BLOCKED`.

Die bewährten anforderungsseitigen Variablen sind `REQUEST_URI`, `REQUEST_HEADERS`,
`REQUEST_HEADERS_NAMES`, `ARGS`, `ARGS_NAMES`, `REQUEST_COOKIES`,
`REQUEST_COOKIES_NAMES`, `REQUEST_BODY`, `FILES` und `XML`. URL-kodiert,
Die Abdeckung von JSON-, XML-, Multipart- und CRS-SQLi-Anomalie-Anfragetexten ist live
Beweise, begrenzt durch HAProxy-Anforderungspufferung, SPOE-Framegröße und konfiguriert
Grenzwerte für Anforderungstexte. Antwort-Header- und Audit-Log-Pfade verwenden SPOE-Antwort
Nachrichten. Für den gesamten Lebenszyklus wird ein separates HTX-Beobachter-Overlay ausgewählt
Profil über `full-lifecycle-haproxy-htx` und verfügt über einen dedizierten Real-Host
Transportrauch für inkrementelle Anfrage- und Antwortblöcke. Es bleibt
unterscheidet sich vom aktiven SPOP-Kompatibilitätspfad und ist kein kanonischer Beweis
für Durchsetzung, strikten Abbruch oder vollständige `RESPONSE_BODY`-Unterstützung.

## Globaler Vertrag

Siehe den kanonischen [Connector-Vertrag](../../docs/connectors/README.de.md)
und den [Test-/Evidence-Guide](../../docs/testing-and-evidence.de.md).

Gemeinsam genutzte konnektorneutrale Datenformen, die vom Starter verwendet werden:

- `common/include/msconnector/origin.h`
- `common/include/msconnector/request.h`
- `common/include/msconnector/intervention.h`
- `common/include/msconnector/status.h`
- `common/src/intervention.c`

## HAProxy-spezifischer Zustand

- Herkunft/Lizenz: nur für Starter dokumentiert, die von Repo-Autoren erstellt wurden; Upstream-HAProxy
  Die Anschlussquelle ist nicht ausgewählt.
- Metadaten: `metadata.c` und `metadata.h` vorhanden.
- Build: Metadatenobjekt und lokaler SPOA-Agent-Starter-Build sind vorhanden.
- Selbsttest: lokaler Starter-Selbsttest vorhanden; Es startet HAProxy nicht.
- SPOP-Laufzeit: erstellbar und selbsttestbar unter
  `/src/ModSecurity-conector-build/haproxy-spoa-runtime/` as
  `haproxy-modsecurity-spoa`; Der Harness und normale Bereitstellungen nutzen dies ebenfalls
  binärer Pfad.
- ModSecurity-Bindungsselbsttest: erstellbar und selbsttestbar unter
  `/src/ModSecurity-conector-build/haproxy-modsecurity-binding/`; verifiziert
  Phase-1-Header-Blockierung und Anhängen/Verarbeiten des Anforderungstexts in Bearbeitung.
- Harness: `ON_DEMAND_TESTS=1 make smoke-haproxy` überprüft Live-HAProxy auf SPOA/SPOP
  Durchsetzung von libmodsecurity für Shared-Framework-YAML-Fälle.
- Entscheidungsnachweise: Einzelfall `decision.jsonl`, HAProxy-Protokolle, SPOA-Protokolle, Audit
  Protokolle, beobachteter Status und normalisiertes `result.json`.
- RESPONSE_BODY-Blockierung: nicht im aktiven SPOP-Harness implementiert; die
  Das frühere `wait-for-body`-Beispiel ist deaktiviert. Die native HTX-Precommit-Route lautet
  Wird nur vom Full-Lifecycle-Profil ausgewählt, prüft P1/P3-Hostantworten und
  fördert nicht die Fähigkeit des Antwortkörpers.

### SPOP-Korrelationsgrenze der Request-ID

`request_id` ist ein Korrelationsschlüssel, kein Display-String. Die
Produktions-SPOP-Runtime validiert die ursprünglichen längenbegrenzten Bytes
vor ihrer C-String-Kopie: leere, eingebettete-NUL-, Control-Byte-, Nicht-ASCII-
und zu lange Werte werden abgewiesen. Damit kann `A\0X` an der
Transaktions-Cache-Grenze nicht zu `A` kollabieren, während eine nichtleere
druckbare ASCII-ID einschließlich der normalen UUID-Form zulässig bleibt. Eine
fehlerhafte `request_id` lässt die Notification-Extraktion fehlschlagen und
kann keine Transaktion erzeugen, ersetzen oder claimen.

### SPOP-Grenze für Request-Targets

Die SPOP-Felder `path` und `uri` verwenden eine kanonische Grenze von 4096
Bytes. Ein Wert mit mehr als 4096 Bytes oder einem eingebetteten NUL wird vor
der Erstellung der WAF-Transaktion abgewiesen; er wird niemals still
abgeschnitten.

## Build-Starter

Für die vollständige Repository-gestützte HAProxy-Kompilierung und lokale Verifizierung
Flow finden Sie im Root-Leitfaden: [`docs/build/compilers/haproxy.de.md`](../../docs/build/compilers/haproxy.de.md).
Die folgenden Connector-lokalen Hinweise beschreiben nur den Status und den Zielbereich.

Unterstützte lokale Build-Ziele:

```sh
make -C connectors/haproxy build-metadata
make -C connectors/haproxy build-spoa-starter
make -C connectors/haproxy build-starter
ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test-spoa
ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test
make -C connectors/haproxy build-spoa-runtime
ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test-spoa-runtime
make -C connectors/haproxy build-modsecurity-binding
ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test-modsecurity-binding
ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test-modsecurity-binding-crs
```

`build-spoa-starter` kompiliert eine lokale Binärdatei, die ihre Einschränkungen beschreiben kann
und führen Sie einen synthetischen Selbsttest zur Entscheidung „Zulassen/Blockieren“ durch. Es kompiliert HAProxy nicht,
kompiliert kein HAProxy-Modul, analysiert keine SPOP-Frames und wird nicht als ausgeführt
verifizierter SPOA-Server und verknüpft libmodsecurity nicht.

`build-spoa-runtime` kompiliert `haproxy-modsecurity-spoa`. Sein Selbsttest ist
Nachweis der Protokollkompatibilität; `ON_DEMAND_TESTS=1 make smoke-haproxy` ist das Live-Gate, das
startet HAProxy gegen diesen Produktionsagenten und führt Framework-YAML-Fälle aus.

`build-modsecurity-binding` prüft die ausgewählte libmodsecurity-C-API durch
Compile-/Link-Proben und erzeugt das statische Produktarchiv
`libhaproxy-modsecurity-binding.a`. Das getrennte Target
`self-test-modsecurity-binding` delegiert an den Framework-eigenen
Spezialtreiber. Dieser beweist die In-Process-Phase-1-Header-Blockierung und
Request-Body-Rule-Verarbeitung sowie Request-/Response-Body-Wrapper-Lifecycle-
Guards für einen Nichtnull-Längen-Nullpointer, Append nach EOS und doppelte
Finalisierung. Diese Wrapper-Kontrollen sind nur Selbsttest-Evidenz: Sie
beweisen weder Live-HAProxy-Enforcement noch eine positive
`RESPONSE_BODY`-Intervention. `ON_DEMAND_TESTS=1 make smoke-haproxy` erhält den breiteren
Live-SPOP-Katalog-Nachweispfad; aktive Inventarfälle belegen nur ihren engeren
Scope.

## libModSecurity-Kompatibilitätsvertrag

Das gemeinsame HAProxy-Binding unterstützt `libModSecurity >= 3.0.14`; `3.0.14`
bleibt die unterstützte Mindestversion. Das ausgewählte Include-Verzeichnis und
das Library-Verzeichnis müssen eine bewusst ausgewählte Installation
beschreiben. Das Binding kompiliert und **linkt** zuerst seine erforderliche
öffentliche Baseline-C-API gegen dieses Paar. Ein Baseline-Fehler beendet den
Build mit dieser Diagnose:

```text
The HAProxy connector requires the public libModSecurity API available in version 3.0.14 or newer. The detected headers and library do not provide the required baseline API or do not match.
```

`msc_get_rules_messages_rule_ids` gehört nicht zur Baseline. Seine exakte
Deklaration wird in einem separaten Probe gegen dasselbe ausgewählte Paar
kompiliert und sein Symbol gelinkt. Nur ein erfolgreicher Compile-und-Link-
Probe setzt `HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS=1`; es werden weder
eine Entscheidung allein anhand einer Versionsnummer noch eine manuelle
Deklaration oder eine Runtime-Symbolauflösung verwendet. Der Build zeichnet
`HAPROXY_MODSECURITY_RULE_IDS_API=available|unavailable` und die zugehörigen
kontrollierten Compiler-Flags in
`haproxy-modsecurity-binding/paths.env` auf und propagiert das Ergebnis sowohl
in die SPOP-Laufzeit als auch in den separaten HTX-Overlay-Build.

Wenn die optionale API nicht verfügbar ist, wird eine Rule-ID nur dann als
begrenzte diagnostische Metadaten aus einem Interventionslog gewonnen, wenn
dies möglich ist. Eine nicht intervenierende Transaktion kann deshalb
`rule_id=0` melden. `msc_intervention` bleibt die alleinige Quelle für
Disruptive-State, Status, Redirect-/Deny-Aktion und Cleanup; fehlende
Rule-ID-Metadaten ändern niemals eine HTX- oder SPOP-Sicherheitsentscheidung
und erzeugen kein Allow-by-default-Verhalten.

Verwenden Sie für einen lokalen Build explizite, passende Pfade:

```sh
BUILD_ROOT=/external/task-root \
MODSECURITY_INCLUDE_DIR=/selected/include \
MODSECURITY_LIB_DIR=/selected/lib \
MODSECURITY_INCLUDE_CANDIDATES=/selected/include \
MODSECURITY_LIB_CANDIDATES=/selected/lib \
make -C connectors/haproxy build-modsecurity-binding build-spoa-runtime
```

Führen Sie `ON_DEMAND_TESTS=1 make -C connectors/haproxy self-test-modsecurity-binding` für die
In-Process-Binding-Kontrollen aus. `ON_DEMAND_TESTS=1 make smoke-haproxy` bleibt das getrennte
Live-SPOP-Gate, während `ON_DEMAND_TESTS=1 make -C connectors/haproxy runtime-smoke-haproxy-htx`
das getrennte native HTX-Build- und Host-Smoke-Gate bleibt; keiner der beiden
Pfade ersetzt den anderen.

## Tests

Parent-Connectorregressionen liegen unter `connectors/haproxy/tests` und laufen
über `make test-common-unit` mit den ausgewählten libModSecurity-Include- und
Bibliothekspfaden sowie einem externen `OUTPUT_ROOT`. Native P4-Snapshot- und
SPOP-EOS-Kontrollen laufen mit und ohne optionale Liste geloggter Regel-IDs in
den Plain- und Sanitizer-Modi des Runners. Sie prüfen Eventerzeugung und Cleanup
mit kontrollierten nativen API-Seams; vollständige Hostausführung und
H2-Streamwirkung benötigen getrennte Laufzeitbelege. Das Framework besitzt
wiederverwendbare Katalogdefinitionen und die automatische Auswahl über
[config/testing/active-cases.json](../../modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json).

Normale <code>make test-no-crs</code>- und <code>make test-with-crs</code>-Aliase
wählen nur zugelassene Runtime-Teilmengen, keine vollständigen Framework-Suiten
oder vollständigen Profile. Die HAProxy-Gruppe enthält ihre benannten
Komponentenregressionen. Ergebnisse des SPOE/SPOP-Pfads qualifizieren keinen
nativen HTX-Hostlauf und umgekehrt. Alle Auswahlen teilen die globale Grenze
von höchstens 100 expandierten Verhaltensfällen.

Die unten erhaltenen breiteren Matrix-, Smoke- und Selbsttestbefehle benötigen
explizit <code>ON_DEMAND_TESTS=1</code>, einen aktuellen Zusatzauftrag und ihre
tatsächlichen Host-/SDK-Voraussetzungen. Das Flag ist kein normaler CI-Default
und eröffnet keine geschlossene I12-Kampagne. Auswahl und verlorene automatische
Abdeckung stehen unter [Tests und Nachweise](../../docs/testing-and-evidence.de.md).

Wiederverwendbare Framework-Pfade und ausdrücklich angeforderte breitere Befehle:

- `modules/ModSecurity-test-Framework/tests/cases/`
- `modules/ModSecurity-test-Framework/tests/runners/case_cli.py`
- `ON_DEMAND_TESTS=1 make runtime-matrix-haproxy`
- `ON_DEMAND_TESTS=1 make test-haproxy-no-crs`
- `ON_DEMAND_TESTS=1 make test-haproxy-with-crs`
- `ON_DEMAND_TESTS=1 make test-no-crs`
- `ON_DEMAND_TESTS=1 make test-with-crs`
- `ON_DEMAND_TESTS=1 make smoke-common`

Nicht unterstützte oder derzeit nicht materialisierbare Zeilen werden als dokumentiert
`NOT_EXECUTABLE`. Dies gilt für Harness-, Abhängigkeits-, Build- und Laufzeitfehler
dokumentiert als `BLOCKED`. `RESPONSE_BODY`-Zeilen bleiben nicht ausgewählt/nicht implementiert
bis ein zukünftiger nativer Host-Response-Chunk-Pfad das Individuum beweist
Response-Body- und Late-Intervention-Facetten ohne `wait-for-body`.

## Gemeinsame SDK-Einführungsgrenze

Die HAProxy-Einführungsschicht bettet `msconnector_config` ein bzw. ordnet sie zu und verwendet allgemeine Richtlinienspezifikationen/Adapter, Parser-Grundelemente, Mapper-Verträge, Header-Helfer, Ereignis-JSONL-Helfer, Regel-ID-/Protokollbereinigungs-Grundelemente und globale Schutzstrukturen, sofern implementiert. HAProxy-spezifische SPOE/SPOP-Protokollverarbeitung, CFG-Glue, Prozesslebenszyklus, Socket-/Laufzeitverarbeitung, Frame-Parsing, Rückgabe-/Aktionskodierung, Protokollierungstransport und Build-Glue bleiben lokal.

C17-Kompilierungsnachweise sind über `make check-haproxy-c17` verfügbar; Optionale C23/Future-C-Prüfungen hängen von der Compiler-Unterstützung ab. Fehlende HAProxy/libmodsecurity-Header werden als `BLOCKED` mit Exit 77 gemeldet. Dies ist kein Produktions-, CRS-, Vollmatrix- oder Laufzeitverifizierungsanspruch.

## Kanonische Phase-4-Grenze

HAProxy verwendet den Repository-SPOE/SPOP-Agentenpfad für Anfragen und optional
Antwort-Header-Behandlung.  Seine alte begrenzte Antwortkörperprobe hing davon ab
`http-response wait-for-body`; Es ist absichtlich deaktiviert, da es sich um ein Beispiel handelt
wait ist keine echte Response-Chunk-API und würde gegen die niedrige Latenz verstoßen
Vertrag.  `response_body_buffered`, `phase4` und
`phase4_rule_evaluation` sind daher `not_implemented` in der Auswahl
SPOE/SPOP-Pfad, bis dieser Pfad einen nativen HTX/Filter-Adapter mit geborgtem verwendet
Antwortblöcke und ein explizites Ende des Streams. `phase4_pre_commit_deny`,
`late_intervention`, `late_intervention_log_only`,
`late_intervention_abort` und `late_intervention_status_metadata` sind ebenfalls vorhanden
`not_implemented`.

Der Agent serialisiert derzeit von der Richtlinie abgeleitete Pre-Commit-Felder, der Host jedoch
Der Läufer beobachtet keine für den Kunden sichtbare Phase-4-Verweigerung, den tatsächlichen Verpflichtungszeitpunkt,
oder ein Post-Commit-Antwortpunkt.  Es ist daher weder sicher noch implementiert
`log_only` ist noch strikt `abort_connection` und kann keine Semantik beanspruchen
Original-/Angefordert-/Sichtbarstatus-Metadaten.  Ein Agent-Timeout, ein Agent-Fehler,
oder eine generische HAProxy-Trennung ist kein Beweis für einen Abbruch durch eine späte Intervention.

### Verbindliche native-HTX-Response-Begleitkomponente

Die logische Lösung `haproxy-spoe-spop` benötigt für P3/P4 eine native
HTX-Response-Begleitkomponente. Sie muss dieselbe HAProxy-Unique-ID nutzen,
genau eine lebende Transaktion übernehmen, begrenzte Response-Header und
geliehene DATA-Slices weiterleiten und genau einmal am nativen `http_end`
abschließen. Fehlende oder doppelte Korrelation, Cancel, Timeout und Cleanup
müssen die Transaktion abbrechen; eine SPOP-Notification oder ein
`wait-for-body`-Sample ist niemals ein EOS-Signal.

Der produktive SPOP-Agent akzeptiert `response-companion=native-htx` nur mit
einem expliziten privaten Companion-Socket und passenden UID/GID-Werten.
Die entfernte Option `response-body-limit` wird abgewiesen; ausschließlich
Engine-Direktiven konfigurieren das Response-Inspection-Limit.
Das implementierte kombinierte Profil
registriert den HTX-Request-Data-Filter nach P1, bindet das vom SPOP-Agenten
veröffentlichte opake Handle an `stream->uniq_id` und ruft die gemeinsamen
Response-Header-/DATA-/EOS-Callbacks aus den HAProxy-Filter-Hooks
`http_payload`/`http_end` auf. Fehlende, ungültige, abgelaufene oder doppelte
Handles bleiben Fail-Closed; der Standardpfad `response-companion=none` weist
Response-Body-Aktivierung weiterhin zurück, weil dort kein Response-EOS-
Transport vorhanden ist. Der repository-native Harness baut die aktuellen MRC1-v3-Peers für den
kombinierten P1/P2-zu-P3/P4-Pfad. Frühere lokale Harness-Evidenz gehört zu
ihrem aufgezeichneten Quellen-/Protokollpaar und qualifiziert die neuen
v3-Terminalpfade nicht. Externe v1/v2-Artefakte ersetzen die aktuellen Peers nicht. Interne Connector-, Protokoll-,
Timeout-, Unavailable- und Invalid-Engine-Response-Cleanups müssen die
entsprechende typisierte MRC1-Terminalursache verwenden und dürfen nicht als
geratener Client- oder Upstream-Disconnect erscheinen.

Der gemeinsame Fallsatz der Phase 4 bleibt evidenzgeschützt. Regelbeobachtung
ist getrennt von einem für den Client sichtbaren 403; die semantischen Fälle
für Pre-Commit, Late-Action und Statusmetadaten bleiben `NOT_EXECUTED`, bis
das fehlende Hostverhalten implementiert ist. Response-Body-Payloads dürfen
niemals in Ereignisse oder Berichte geschrieben werden.

Der native P2-Snapshot zeichnet `status`, `eos_seen`, `body_bytes_seen`,
`body_bytes_inspected` und `body_truncated` aus dem Transaktionsbesitzer auf.
`body_bytes_inspected` stammt aus der nach erfolgreichem P2 gemessenen nativen
Request-Body-Länge. Bei `ProcessPartial` bleibt die Entscheidung Allow; der
kürzere inspizierte Präfix und `body_truncated=true` bewahren die Teilinspektion.
Der SPOP-Agent schreibt diese Beobachtungen in seine Decision-Log-Zeile, bevor er
das Response-Handle an den Companion übergibt. Eine gesunde Anfrage hat damit
auch ohne Regelintervention ausdrückliche native P2-Evidenz. Diese Zähler
beschreiben die Engine-Verarbeitung; sie belegen weder die Reihenfolge der
Upstream-Weiterleitung noch die Host-Pufferung. Zur Qualifizierung des
ausgewählten Falls bleiben ein frischer quellengebundener Hostlauf und die
kanonische Zulassung erforderlich.

Der Companion verlangt MRC1 v3 auf beiden Seiten mit exakter Versionsgleichheit
und ohne v2-Fallback. Der typisierte Reject-Marker wird nur aus einer
validierten nativen Phase-4-Deny-Entscheidung mit Status 403 und
`BODY_LIMIT`-Ursache übernommen; widersprüchliche Metadaten bleiben Fail-Closed.
Typisiertes natives Response-Body-Reject stoppt die Ausgabe auch bei Safe oder Off. Eine gesunde Strict-Regelintervention fordert den nativen
Stream-Abbruch ohne erfundenen Connectorfehler an. Beide sauberen Pfade setzen
ein erfolgreiches terminales RELEASE/Close voraus; Fehler, Timeout oder
Verbindungsabbruch bei der Freigabe bleiben technische Fehler. Das Aktionslog
belegt die angeforderte native Aktion; tatsächlich unvollständiges Response-
Framing, Clientabbruch und eine gesunde Folgeanfrage brauchen einen frischen
quellengebundenen Hostlauf. Frühere Harness-Ergebnisse qualifizieren die neuen
v3-Strict-/Reject-Pfade nicht.

## Natives HTX-Precommit-Overlay für das vollständige Lebenszyklusprofil

`htx-overlay/` enthält einen quellengebundenen, Framework-synchronisierten,
nativen HAProxy-HTX-Filter für die HTX-Rückrufe `http_payload` und `http_end`.
Er wird in einen entbehrlichen Upstream-Arbeitsbaum gebaut.
`full-lifecycle-haproxy-htx` wählt ihn aus, während die SPOE/SPOP-Laufzeit ein
getrennter Kompatibilitätspfad bleibt:

```sh
make -C connectors/haproxy check-htx-overlay
HAPROXY_HTX_SOURCE_DIR=/path/to/framework-synchronized-haproxy-source \
MODSECURITY_INCLUDE_DIR=/path/to/include \
MODSECURITY_LIB_DIR=/path/to/lib \
BUILD_ROOT=/srv/modsecurity-work/haproxy-htx-smoke \
ON_DEMAND_TESTS=1 make -C connectors/haproxy runtime-smoke-haproxy-htx
```

Der dedizierte Smoke-Test baut einen gepatchten, entbehrlichen,
Framework-synchronisierten HAProxy-Arbeitsbaum, lädt die kanonischen
No-CRS-Regeln des Frameworks, validiert die erzeugte
`filter modsecurity-htx`-Konfiguration und sendet echten lokalen Socket-
Verkehr. Er deckt eine normale Upstream-200, kanonische P1-Deny-Antworten für
Regel `1100001` (403) und `1100002` (429) sowie eine kanonische P3-Deny-
Antwort für Regel `1100201` (403) ab. Der P3-Fall beweist außerdem, dass eine
Upstream-Antwort einging, bevor die lokale Antwort sie ersetzte. Das Overlay
leitet nur die aktuell geliehenen `HTX_BLK_DATA`-Slices an die Bindung weiter
und beendet Phase 4 einmal bei Response-EOS. Es verwendet weder
`wait-for-body`/`res.body` noch behält es einen connector-eigenen
Response-Puffer. Die Evidenz bewahrt nur begrenzten Client-Status/
Byte-Anzahl, Upstream-Anzahl, Transaktions-ID, Phase, Regel-ID und
Aktionsmetadaten auf.

Für die Ein-Block-P2-Sonde (`1100101`) gibt `http_payload` geliehene Daten vor
der späteren `http_end`-Entscheidung zurück. Der Host-Runner zeichnet auf, ob
der Test-Upstream null oder eine Anfrage sah; keiner dieser Werte belegt ihre
Reihenfolge gegenüber dem für den Client sichtbaren 403. Der Filter verwendet
HAProxys normalen Reply-and-Close-Pfad ohne connector-eigenen Body-Puffer.
Dies ist kein Nachweis für inkrementelle Request-Weiterleitung oder eine
allgemeine Host-Puffergarantie. P4 (`1100301`) verwendet geliehene
Response-DATA und ein Response-EOS. Off bewahrt die native Behandlung ohne zusätzliche Late-Policy. Safe bewahrt Upstream-200/Body und
zeichnet `host_action=log_only` auf; Strict behält
`host_action=not_attempted`, weil kein client-sichtbares HAProxy-
Abbruchprimitiv belegt ist. Der Smoke-Test behauptet weder Umleitung noch
Post-Commit-Abbruch, First-Byte-Nachweis, Client-No-Full-Buffer-Nachweis,
Common-Runtime-Bridge oder andere Fähigkeitsförderung. Seine Zusammenfassung
behält bewusst `capability_promotion=not_permitted`; lokaler Hostnachweis darf
daher nicht als synthetische kanonische Förderung umklassifiziert werden.

Dieses Overlay wird nicht vom eingecheckten SPOP-Harness konfiguriert und ist
nur nicht hochgestufter kanonischer Hostnachweis. Es fördert daher **nicht**
die SPOE/SPOP-Fähigkeiten für Phase 4, Late-Intervention, No-Buffer oder
First-Byte.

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

Alte Connector-/Runtime-Budget-Einstellungen dürfen aus
Kompatibilitätsgründen weiter parsebar bleiben, dürfen eine Response aber nicht
allein deshalb abweisen oder abbrechen, weil eine alte Inspection-Bytezahl
überschritten wurde. Unabhängige Allokations-, Pufferspeicher-,
Chunk-/Message-/Frame-, Timeout-, Überlauf- und Transportlimits bleiben in
jedem Modus aktiv. Ein puffernder Sidecar darf deshalb weiterhin eine Response
ablehnen, die nicht in seinen begrenzten Host-Speicher passt; das ist
Host-Kapazität und keine WAF-Inspection-Policy.

Der [connectorübergreifende Vertrag zur Eigentümerschaft von Response-Limits](../../docs/phase4-mode-budget.de.md)
beschreibt den genauen Geltungsbereich, die Kompatibilitätsgrenze und die
Grenzen der Validierung.

Das SPOE/SPOP-Profil transportiert ein Request-Body-Sample in einem Frame mit höchstens 65536 Bytes einschließlich Metadaten. Es implementiert keinen inkrementellen Request-Transport. Weicht die angekündigte Body-Länge vom übertragenen Sample ab, lehnt der Agent die unvollständige Darstellung als nicht unterstützte Transportzulassung ab; dies ist kein BODY_LIMIT-Ergebnis. Native HTX übergibt vollständige geliehene DATA-Abschnitte inkrementell. Der Test-Upstream des Smoke-Helpers behält seine 64-KiB-Kapazität für Request-/Response-Fixtures; diese Harness-Tests beweisen keine größeren Host-Bodys.

## Physische Common-Entscheidungssinks

Der native HTX-Filter akzeptiert das optionale Argument
`events-file /task/common-events.jsonl`. Verwende eine private reguläre
Append-Datei im Eigentum der Runtime-UID mit Modus `0600`; jede übergeordnete
Pfadkomponente muss die bestehende Trusted-Parent-Policy erfüllen. Der gemeinsame
Opener weist Symlinks in jeder Komponente zurück. Konfigurierte SPOP-Decisionlogs
verwenden denselben Opener. Ein unsicherer Pfad lässt die Initialisierung
scheitern; es gibt kein Ausweichen auf ein anderes Eventziel.

Der native Filter schreibt begrenzte Common-JSONL-Metadaten für disruptive native
Entscheidungen, technische Ursachen und abgeschlossene native P4-Beobachtungen.
Bodybytes, Header, URI und nativer Logtext sind ausgeschlossen. Ein begrenzter
Vorher-/Nachher-Snapshot der nativ geloggten Regel-IDs erzeugt `rule_match`-Zeilen
für neue P4-Einträge und eine `phase_complete`-Zeile mit dem Grund
`native_phase4_matches_complete`, auch bei vollständig beobachteten null Matches.
Fehlende oder inkonsistente optionale API-Daten erzeugen
`observation_incomplete`; sie können keine leere Matchliste bestätigen. Diese
Beobachtungen benennen keine ursächlich disruptive Regel und belegen keine
Host-Transportwirkung. Ein Mutex schützt den konfigurierten Stream; Serialisierung,
`fputs`, `ferror`, `fflush` und `fclose` werden geprüft. Der erste verpflichtende
Sinkfehler bleibt erhalten; nachfolgende Requests schlagen bei diesem Fehler
fail-closed fehl. Nur ein gesundes, abgeschlossenes und bereits committetes
spätes Safe-P4-Regelereignis besitzt die
[Ausnahme für optionale Ereignisse](../../common/docs/transaction-phase-contract.de.md#optionale-späte-safe-regelereignisse):
Sink-, Serialisierungs- oder reine Ereignisallokationsfehler bleiben Warnungen,
brechen die Response nicht ab und erzeugen keinen dauerhaften Verarbeitungsfehler.
Natives Reject, Engine-/API-/Auditfehler und frühere verpflichtende Sinkfehler
bleiben terminal; der unterstützte Strict-Abbruch bleibt auch bei
fehlgeschlagenem Ereignisschreiben erforderlich. Ein fehlgeschlagener
verpflichtender nativer Entscheidungsschreibvorgang erhält seine beobachtete
Phase und eine frühere technische Ursache. Close verbraucht den
eigenen Stream einmal. Erfolgreiches Flush belegt die Streamannahme, keine
dauerhafte Speicherung oder Clientzustellung. Die native Filter-Deinitialisierung
kann einen Close-Fehler melden, aber über ihren void-Callback keinen
Prozessexitstatus setzen.

Beim Response-Companion erzeugt erfolgreiches natives Allow-EOS die P4-Match-
und Abschlussbeobachtungen vor RELEASE. Die normale EOS-zu-RELEASE-Sequenz
verlangt kein OUTCOME: Ohne OUTCOME bleibt `actual_action` leer, der sichtbare
Status ist `0` und der Transport `not_observable`. Ein später validiertes
OUTCOME erzeugt eine getrennte `host_outcome`-Zeile und wiederholt keine nativen
Matches. Disruptive Entscheidungsevents bleiben nach validiertem OUTCOME und
vor RELEASE. Phase, Entscheidungsart, nativer Status und Regelidentität werden
mit der gehaltenen nativen Transaktion verglichen; Queue-Metadaten werden in
eigenen begrenzten Speicher kopiert. Der Owner kann die HTX-Einstellung
phase4-mode aus dem aktuellen Wire-Vertrag nicht beobachten; sein Event lässt deshalb das optionale Feld
`late_intervention_mode` aus. Hostmodus ist separat aus effektiver
Filterkonfiguration und wirklichem Transport zu belegen. Native Direct-Events kennzeichnen den wirksamen Filtermodus
`phase4-mode` als `off`, `safe` oder `strict`; dieses Feld belegt allein keine
für den Client sichtbare Aktion.

Für Strict nach Commit bei H1 löscht der native Filter wartende Responsebytes und
ruft die Hard-Shutdown-API des bereiten Frontendtransports auf, bevor der H1-Mux
ein sauberes TLS close_notify senden kann. H2 behält seinen Shutdown pro Stream.

Native Redirects vor Commit in P1/P2/P3 verwenden HAProxys Reply-API für einen
literalen `Location`-Wert mit dem ursprünglichen unterstützten Status. Der
Connector besitzt die URL vor dem nativen Cleanup und lehnt abgeschnittene
Werte oder Steuerzeichen ab. Der Companion zeichnet den tatsächlichen Redirect-
OUTCOME vor RELEASE auf.

SDK-, Sinkfehler-, Parallelitäts-, Sanitizer-, API- und Mutationskontrollen liefern
Komponentenbelege. I12 benötigt weiterhin frische integrierte Host-/Clientläufe
und unabhängige Qualifikation; siehe den
[konsolidierten Change Record zu PR #410 (historisch)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/CR-20261024-pr410-sonar-remediation.de.md).
