# Envoy-Connector

**Sprache:** [English](README.md) | Deutsch

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

Die migrierenden Rust-Anwendungen, ihr nativer P1–P4-Besitz und die ausdrückliche
private HTTP-/gRPC-Autorisierungsauswahl stehen im
[Rust-Envoy-Leitfaden](../../modsecurity-connectors/engvoyext_proc/README.de.md) und
[Leitfaden des eigenständigen Einstiegs](../../modsecurity-connectors/ext_authz/README.de.md).
Die nachfolgend dokumentierte Referenzintegration behält ihren eigenen
Common-/MRC1-Transportvertrag, bis passende vollständige Profilabnahme ihre
Ablösung erlaubt.

Der Linux-Response-Observer benötigt ein kanonisches Socket-Verzeichnis mit
Service-UID als Eigentümer und Modus `0700`, procfs-Descriptor-Pfade sowie
`Renameat2(RENAME_NOREPLACE)`. Er bindet einen privaten temporären Namen und
veröffentlicht den konfigurierten Socket atomar; ein vorhandenes Ziel wird beim
Start niemals entfernt. Socket- und Elternverzeichnis-Descriptoren halten die
Identität bis zum einmaligen Cleanup, auch bei Verzeichnisersatz. Peer-Credential-
Prüfungen bleiben verpflichtend. Prozesse derselben Service-UID sind vertraute
Verzeichnisschreiber: Linux besitzt kein bedingtes Inode-Unlink; diese Prozesse
dürfen den Eintrag während des Cleanups nicht adversarial ersetzen. Fehlendes
procfs oder fehlende atomare Veröffentlichung führen zu einem geschlossenen
Fehlerpfad. Konfigurierte Adressen und unterstützte Socket-Pfadlängen bleiben
erhalten.


Status: `minimal_runtime_smoke` / `connector-gap`

Das implementierte Hostmodell ist ein externer HTTP-Autorisierungsdienst für
Envoys `ext_authz`-Filter. Der Connector besitzt das Envoy-Profil und schlanke
Common-SDK-Mapper-Callbacks; die connector-neutrale Engine und der Lebenszyklus
des HTTP-Dienstes bleiben in `common/runtime/`.

Das direkte `ext_authz`-Protokoll ist eine Integration in der Request-Phase.
Es kann begrenzte Request-Header und einen gepufferten Request-Body empfangen
und eine Common-Entscheidung in eine Autorisierungsantwort übersetzen. Allein
stellt `ext_authz` keine Upstream-Response-Header oder Response-Bodies bereit;
das direkte Protokoll ist daher kein P3/P4-fähiger Hostadapter.

Die benannte logische Connectorlösung `envoy-ext-authz` benötigt deshalb den im
kanonischen Envoy-Guide beschriebenen
privaten MRC1-Response-Companion. Er behält dieselbe lebende Common-/native
Transaktion von abgeschlossenem P2 bis P3/P4, statt einen Request-Snapshot zu
rekonstruieren. Der Observer ist verpflichtend: Sein Weglassen ist ein
Konfigurationsfehler; Observer- oder Korrelationsfehler sind fail-closed. Dies
ist Source-/Component-Wiring mit Status `implemented_not_asserted`, kein
Nachweis, dass eine beliebige Envoy-Deployment die benötigten Templates geladen
hat.

## Separater, nicht hochgestufter `ext_proc`-Hostpfad für den gesamten Lebenszyklus

`ext_proc/` fügt einen separaten Go-Dienst hinzu, der vom Full-Lifecycle-Profil
ausgewählt wird und auf Envoys offiziell generierter Go-Protobuf-/gRPC-API
basiert. Die eingecheckte Envoy-Vorlage verwendet für Request- und
Response-Bodies `STREAMED`-Modi mit begrenzten Zählern pro Stream und
inkrementeller Callback-Auslieferung; sie wählt niemals `BUFFERED`-Verarbeitung.
Der angeheftete Modul- und Envoy-Release-Datensatz steht in `ext_proc/go.mod`,
`ext_proc/go.sum` und `config/envoy-ext-proc-versions.env`.

Der normale `ext_proc`-Build erzeugt eine CGo-Datei, die ein Connector-lokales
ABI mit Common Runtime und libmodsecurity verbindet. Jeder echte Envoy-
`Process`-Stream eröffnet eine Common-Transaktion aus Envoys Request-Headern,
leitet begrenzte inkrementelle Request- und Response-Daten weiter und schließt
sie bei EOS, Cancel oder Prozessorfehler. Commons run-lokales Rohentscheidungs-
JSONL ist die kanonische Ereignisquelle; das payload-freie Stream-Completion-
JSONL ist nur ergänzend.

`runtime-smoke-envoy-ext-proc` validiert das materialisierte YAML, startet
Envoy, den CGo/Common-gRPC-Dienst und einen Upstream und übt anschließend P1,
P2, P3-Deny, P3-Redirect und sicheres P4-Post-Commit-Log-only-Verhalten aus.
Es validiert die rohen Common-Ereignisse und die vom Host bestätigten Aktionen
nach erfolgreichen gRPC-Sends. Dies ist echter lokaler Hostnachweis, bleibt
aber nicht hochgestuft und verändert weder die kanonischen `ext_authz`-
Fähigkeiten noch den Laufzeitstatus. Eine späte P4-Entscheidung in
`safe` wird als hostbestätigtes `log_only` aufgezeichnet; `off` bewahrt die
native Interventionsbehandlung ohne zusätzliche Late-Policy. Der Dienst
unterstützt `late_action_policy: strict` mit passendem `phase4_mode=strict`.
Nach dem Response-Commit sendet Strict eine späte `ImmediateResponse`. Der
Filter-Manager des angehefteten Envoy setzt nach bereits kodierten Headern
den betroffenen Downstream-Stream zurück. Der Dienst protokolliert den
erfolgreichen gRPC-Send als `strict_immediate_response_sent`; erst unabhängige
Client-Framebeobachtungen belegen den Downstream-Reset. Ein bereits sichtbarer
Status wird nicht ersetzt. Die Runtimekonfigurationsmaterialisierung akzeptiert
`ENVOY_EXT_PROC_PHASE4_MODE` als `off`, `safe` (Vorgabe) oder `strict`;
der Wert muss zur Late-Policy des Dienstes passen.

Die genaue ext_proc-API-Grenze, die Opt-in-Beobachtung von Client-Cancel und
die Nichtförderungsbedingungen stehen im
kanonischen Envoy-Guide.

## Downstream-H1/H2-Profile

`prepare_envoy_ext_proc_config.sh` akzeptiert über
`EXT_PROC_DOWNSTREAM_PROTOCOL` ausschließlich `http1` (Vorgabe) und `h2`. Die
Materialisierung `http1` enthält ausschließlich ALPN `http/1.1` und den
HTTP/1-HCM-Codec. Die Materialisierung `h2` enthält ausschließlich ALPN `h2`,
den HTTP/2-HCM-Codec und `http2_protocol_options`; ein unbekanntes Profil
schlägt fehl, statt auf H1 zurückzufallen.

Für ein bereitgestelltes privates Loopback-Zertifikat/-Schlüsselpaar lässt sich
das H2-Profil außerhalb des Checkouts materialisieren mit:

```sh
make -C connectors/envoy prepare-envoy-ext-proc-config \
  EXT_PROC_DOWNSTREAM_PROTOCOL=h2 \
  EXT_PROC_TLS_CERTIFICATE=/absolute/path/loopback.crt \
  EXT_PROC_TLS_PRIVATE_KEY=/absolute/path/loopback.key
```

Diese Konfiguration benennt weder den vorhandenen Python-Helper um, startet
Envoy noch begründet sie H2-Runtime-Evidence. Eine echte H2-Aussage erfordert
weiterhin einen H2-fähigen Client, einen Envoy-Config-Load/Host-Lauf,
ausgehandelte-ALPN-Beobachtung und passende kanonische Lifecycle-Evidence. H3
ist hier kein wählbares Profil.

Der separate Framework-Adapter
`connector_suite/adapters/envoy/harness/envoy_h2_acceptance.py` bietet
acht echte Opt-in-H2-Hostfälle. Er prüft TLS 1.3/ALPN h2, P1–P4-Entscheidungen,
Target-Reset/Cancel, einen gleichzeitig aktiven Peer und Folgezugriff auf
derselben Verbindung, native Regel-/Transaktionskorrelation sowie Cleanup vor
Peer-Freigabe. Strict wird mit
`--late-action-policy strict --case phase4_strict` ausgewählt; die
Safe-Vorgabe führt die übrigen sieben Fälle aus. Diese profilbezogenen
Beobachtungen stufen weder ext_authz noch beliebige Deployments hoch.

## Quelllayout

- `src/envoy_ext_authz_service_main.c` definiert das Envoy-Hostprofil,
  Original-URI-Header-Präferenzen und den Service-Einstiegspunkt.
- `src/envoy_modsecurity_mapper.c` enthält schlanke C17-Aufrufe an die
  generischen Common-Request- und Response-Mapper.
- `config/envoy-ext-authz.conf` ist die eingecheckte Konfigurationsvorlage.
- `config/prepare_envoy_config.sh` erzeugt außerhalb des Checkouts eine
  konkrete Laufzeitkopie und ersetzt Regel-/Ereignispfade.
- `build/build_connector.sh` führt einen C17-Build nur zum Kompilieren und
  Linken aus.
- `harness/start_envoy_connector.sh` validiert die Envoy-Konfiguration,
  startet und beobachtet Envoy und den Dienst und stoppt beide ohne Request.
- `ext_proc/` enthält den separat baubaren CGo/Common-ext_proc-Streamdienst
  und seine fokussierten Unit-/CGo-Lebenszyklustests;
  `config/envoy-ext-proc-streaming.yaml.in` ist die nicht hochgestufte
  Streaming-Modus-Vorlage.

Die ext_proc-Bridge serialisiert Phasen derselben Transaktion, während
unabhängige Streams gleichzeitig ausgewertet werden können. Ihr Engine-Mutex
schützt nur kurze Registrierungs- und Lebensdauerprüfungen. Auch der
ext_authz-Dienst erlaubt parallele Request-Auswertung; eine kurze Callback-
Sperre schützt das verzögerte Response-Companion-Setup und den Trusted-
Handoff. Die Common Runtime serialisiert ihre gemeinsame Event-Chain. Diese
Quellcode-Eigenschaften belegen Durchsatz oder Timeout-Verhalten auf einem
Envoy-Host erst mit einem passenden Runtime-Lauf.

Die ältere `envoy_bridge`-CLI bleibt ein lokaler Entscheidungs-Selbsttest. Sie
wird nicht vom `ext_authz`-Dienst verwendet und ist kein Laufzeitnachweis.

## Request-Body-Hold für ext_proc

Gemäß der
[Request-Body-Hold-Richtlinie](../../docs/connectors/request-body-hold-policy.de.md)
halten Blocking-Profile den vollständigen Request-Body bis zum
Phase-2-Urteil: Die eingebaute Vorlage defaultet auf
`EXT_PROC_REQUEST_BODY_MODE=BUFFERED` und erzeugt ohne eigenes
`OUTPUT_CONFIG` eine separate `envoy-ext-proc.request-buffered.yaml`. Für
den nicht-blockierenden Streaming-Lauf wird
`EXT_PROC_REQUEST_BODY_MODE=STREAMED` gesetzt. Der gepufferte Modus wählt
Envoys vollständige Request-Body-Pufferung, nicht nur einen Teil. Header- und Trailer-Callbacks bleiben
aktiv, der Router bleibt hinter ext_proc, und Fehler des Prozessors öffnen
die Route nicht. Antwort-Header warten weiterhin auf P3. Der Antwort-Body
bleibt `STREAMED` und wartet nicht bis zum Stream-Ende auf P4.

Für ein Blocking-Profil mit vollständiger Prüfung `SecRuleEngine On`,
`SecRequestBodyAccess On` und `SecRequestBodyLimitAction Reject` setzen.
Keine Transaktionsausnahmen zulassen, die die Prüfung abschalten oder nur
Teile des Bodys prüfen. Der Renderer prüft und erzwingt die Engine-Regeln
nicht: `ProcessPartial`, abgeschaltete Body-Prüfung oder DetectionOnly
liefern diese Garantie nicht allein durch Envoys Pufferung.
Envoy-Puffer, gRPC-/Body-Kapazität des Prozessors und Engine-Limits
aufeinander abstimmen. Envoy kann einen zu
großen gepufferten Request bereits vor der Engine ablehnen. Die ext_authz-Route
bleibt unverändert. Die gerenderte Konfiguration ist keine Produktivfreigabe:
Im Host-Test sowohl den Eingang am Backend als auch den Zeitpunkt des ersten
Antwortbytes erfassen.

## Erstellen, konfigurieren und Trennung starten

Stellen Sie lokale libmodsecurity-Pfade direkt oder über das vom Framework verwaltete bereit
Umgebung:

```sh
make -C connectors/envoy build-envoy-connector \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
```

Das Build-Ziel kompiliert und verknüpft nur. Der Dienst wird nicht ausgeführt oder a
Selbsttest.

Validieren Sie eine konkrete Konfiguration und überschreiben Sie optional die Regeldatei aus der
Befehlszeile:

```sh
make -C connectors/envoy check-envoy-config \
  RULES_FILE=/absolute/path/to/rules.conf
```

Führen Sie den anforderungsfreien Envoy-plus-Service Start Smoke aus:

```sh
make -C connectors/envoy start-smoke-envoy \
  ENVOY_BIN=/absolute/path/to/envoy \
  RULES_FILE=/absolute/path/to/rules.conf
```

Führen Sie den echten Envoy-Hostpfad-Smoke mit einer vorbereiteten Envoy-Binärdatei aus:

```sh
make -C connectors/envoy runtime-smoke-envoy \
  ENVOY_BIN=/absolute/path/to/envoy \
  RULES_FILE=/absolute/path/to/rules.conf
```

Dieses Ziel validiert eine generierte temporäre Envoy-Konfiguration, startet den Upstream,
den Connector-Dienst und Envoy und verlangt anschließend ein zulässiges HTTPS 200
sowie ein regelgestütztes `X-Modsec-Smoke: block` HTTPS 403 über einen flüchtigen,
privaten Loopback-TLS-Listener. Der lokale `ext_authz`-Sidecar bleibt ein interner
Loopback-HTTP-Dienst. Fehlende Binärdateien sind GESPERRT; Konfigurations-, Prozess-,
Zuordnungs- und Statusfehler lassen den Smoke fehlschlagen. Alle Prozesse werden bei
Erfolg oder Misserfolg gestoppt.

Für einen vom Bediener gesteuerten Vordergrunddienst:

```sh
make -C connectors/envoy serve-envoy-connector \
  RULES_FILE=/absolute/path/to/rules.conf \
  LISTEN_ADDRESS=127.0.0.1 LISTEN_PORT=18082
```

Die Vorlagenkonfiguration ermöglicht die Anforderungsverarbeitung und verwendet `x-request-id` als Host
Transaktions-ID-Header, begrenzt den Anforderungstext auf 4096 Bytes und deaktiviert den Antworttext
Verarbeitung, verwendet 403/500-Block-/Fehler-Standardwerte, wendet explizite Header/Ereignisse an
begrenzt und schreibt JSONL, das nur Metadaten enthält, außerhalb des Checkouts.

Der unabhängige ext_proc-Volllebenszyklusdienst verfügt über eigene Befehle. Es ist
Eine normale ausführbare Datei erfordert explizite libmodsecurity-Header und Bibliothekspfade:

```sh
make -C connectors/envoy build-envoy-ext-proc \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
make -C connectors/envoy test-envoy-ext-proc \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
make -C connectors/envoy check-envoy-ext-proc-config
make -C connectors/envoy prepare-envoy-ext-proc-config
make -C connectors/envoy prepare-envoy-ext-proc-runtime-config
make -C connectors/envoy runtime-smoke-envoy-ext-proc \
  ENVOY_BIN=/absolute/path/to/envoy \
  MODSECURITY_INCLUDE_DIR=/absolute/prefix/include \
  MODSECURITY_LIB_DIR=/absolute/prefix/lib
```

Die reinen Quellen-Go-Tests bleiben für Protobuf- und Transportverhalten nützlich; wann
Die expliziten Pfade werden angegeben, das Build-/Testziel kompiliert die zusätzlich
Gemeinsames Archiv, verknüpft libmodsecurity und führt die getaggten CGo-Lebenszyklustests aus.
Das Laufzeitziel schreibt seine effektive Common-Konfiguration und rohe Common-Ereignisse
unter einem Run-Local-Root. Es liefert aber Connector-lokale Regel-/Aktionsnachweise
fördert keine Fähigkeit und ersetzt keine kanonische Sammlung.

## Aktuelle Beweisgrenze

- Der Dienst ist C17-kompiliert/verifiziert und die gezielte echte Envoy-Anfrage
  Der Pfad hat `minimal_runtime_smoke`-Beweise. Die Überprüfung bleibt bestehen
  `connector-gap` außerhalb dieses engen Bereichs.
- Ein Service-Build oder ein anforderungsfreier Start beweist nicht, dass es sich um eine Envoy-Laufzeitanforderung handelt.
  `runtime-smoke-envoy` übt dabei den ausgewählten `ext_authz`-Hostpfad aus
  `runtime-smoke-envoy-ext-proc` übt das nicht geförderte gesondert aus
  Common/libmodsecurity `ext_proc`-Hostpfad.
- Der ältere Python-Entscheidungsdienst `ext_authz` des Frameworks ist getrennt von
  Dieser Connector ist binär und darf nicht als Beweis für diese Implementierung verwendet werden.
- Keine Produktion, Sicherheit, CRS-vollständig, Vollmatrix, Antwort-Header oder
  Es wird ein Anspruch auf Überprüfung des Antwortkörpers geltend gemacht.
- Der ext_proc-Dienst verfügt über einen isolierten Real-Envoy Common/libmodsecurity-Host
  Beweise für seine begrenzten HTTP/1.1 P1/P2/P3/P4-Probes, einschließlich Raw Common
  Regelentscheidungen und vom Host bestätigte Deny-/Redirect-/Log-Only-Aktionen. Es hat keine
  Timeout, Zurücksetzen, erstes Byte, HTTP/2, Client-Byte-Beobachtung, kanonisch
  Sammler oder Beweismittel zur Fähigkeitsförderung.

## Direkte `ext_authz`-Grenze und logischer Phase-4-Vertrag

Das direkte Envoy-HTTP-`ext_authz`-Protokoll fragt den Autorisierungsdienst vor
der Upstream-Verarbeitung und stellt ihm die spätere Upstream-Response nie zur
Verfügung. In der Legacy-Capability-Tabelle des direkten Protokolls sind
`response_body_buffered`, `phase4`, `phase4_rule_evaluation`,
`phase4_pre_commit_deny`, `late_intervention`, `late_intervention_log_only`,
`late_intervention_abort` und `late_intervention_status_metadata` daher
`unsupported_by_host_model`, nicht nur ungeprüft. Ein Request-Phase-Allow oder
-Deny, auch ein realer requestseitiger 200 oder 403, ist für dieses direkte
Protokoll kein Response-Phase-Nachweis.

Diese Grenze macht P3/P4 für die vollständige logische Connectorlösung
`envoy-ext-authz` nicht not-applicable. Ihre verpflichtende Kette übergibt die
lebende Common-Transaktion nach P2 von `ext_authz` über einen servererzeugten
opaken Handle an den privaten UDS-`ext_proc`-Response-Observer. Der Observer
claimed den Handle genau einmal, entfernt ihn vor dem Upstream-Request, sendet
P3 vor dem Response-Commit, sendet begrenzte P4-Chunks mit genau einem EOS und
gibt anschließend deterministisch frei oder cancelt. Fehlende, fehlerhafte,
abgelaufene, wiederverwendete oder nicht erreichbare Korrelation ist ein
Konfigurations- oder Protokollfehler und fail-closed vor dem Response-Commit.

Ein gemeinsamer P4-Fall ist damit nur für ein ungepaartes direktes `ext_authz`
`UNSUPPORTED`. Die logische Connectorlösung muss den verpflichtenden Observer
für P3/P4 verwenden oder als fehlkonfiguriert fehlschlagen; sie darf diese
Phasen nie stillschweigend als unsupported bezeichnen. Event-JSONL und Berichte
enthalten keine Response-Body-Nutzlast.

## Phase-4-Modus und Eigentümerschaft von Response-Body-Limits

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

Kumulierte Connector-/Runtime-Response-Größeneinstellungen wurden entfernt;
unbekannte alte Schlüssel werden beim Konfigurationsladen abgewiesen.
Unabhängige Allokations-, Pufferspeicher-,
Chunk-/Message-/Frame-, Timeout-, Überlauf- und Transportlimits bleiben in
jedem Modus aktiv. Ein puffernder Sidecar darf deshalb weiterhin eine Response
ablehnen, die nicht in seinen begrenzten Host-Speicher passt; das ist
Host-Kapazität und keine WAF-Inspection-Policy.

Der connectorübergreifende Vertrag zur Eigentümerschaft von Response-Limits
beschreibt den genauen Geltungsbereich, die Kompatibilitätsgrenze und die
Grenzen der Validierung.

## Native Body-Policy und verbleibende Hostgrenzen

Request-Limit/-Aktion gehören ausschließlich zu `SecRequestBodyLimit` und
`SecRequestBodyLimitAction`, Response-Limit/-Aktion ausschließlich zu
`SecResponseBodyLimit` und `SecResponseBodyLimitAction`. Der Connector ergänzt
keine Body-Größenoption, keinen Default und keine kumulierte Durchsetzung.
Begrenzte IO-Blöcke und geprüfte Zähler wählen kein Engine-Limit und keine Aktion.

Der ext_authz-Host puffert weiterhin einen Authorization-Request: Smoke-Konfiguration
`max_request_bytes=4096`, Composite-Konfiguration `max_request_bytes=33`. Diese
Gesamtrequest-Hostgrenzen bleiben; native ext_proc ist ein getrenntes Profil.
Beide Templates verlangen vollständige Samples mit `allow_partial_message: false`.
Der Adapter lehnt einen ausdrücklich partiellen oder mehrdeutigen
`x-envoy-auth-partial-body`-Marker vor dem Öffnen einer Common-Transaktion ab.
Er wandelt ein erfasstes Präfix nicht in natives EOS um und wählt kein
ProcessPartial. Für ein vom Transport akzeptiertes vollständiges Sample gilt
keine zusätzliche Connector-Größenschwelle.

Der Composite-Response-Companion erhält Envoys Buffer-Ablehnung vor der
Autorisierung mit Status 413 nur, wenn interne Hostattribute
`response.code=413` und `response.code_details=request_payload_too_large`
belegen, keine ext_authz-Metadaten vorliegen und der Response-Status eindeutig
ist. Dieser Pfad öffnet keine Common-Transaktion und zeichnet keine native
P2-/P4-Entscheidung auf. Client-/Upstream-Header können ihn nicht auswählen;
andere Antworten ohne Lease behalten den bestehenden Fehlerpfad.

Ein beobachteter Composite-Lease-Timeout zeichnet Commons vorhandenen typisierten
Timeout auf; ein kontrollierter Coordinator-Neustart zeichnet seinen typisierten
Connector-Fehler vor geprüftem Abschluss und Freigabe auf. Beide erfinden keine
Response-Phasen und kein EOS. Ein gewöhnlicher unvollständiger Stream-Abschluss,
Ausgabefehler des Timeout-Events und gespeicherte Adapterfehler bleiben
Cleanup-Fehler.


## Begrenzte Envoy-Composite-gRPC/H1-Hostbelege (2026-12-29)

Das tatsächliche Runtime-Quellpaar ist Parent `028f61494071637d7862c1df55f1aebba7a83b51`
und Framework `dceec0249dc9c973864efd9d230f79a6c1435eea`, mit SDK 3.0.19,
Envoy 1.40.2 sowie physischem Rust 1.100.1 und 1.90.0. Je Compiler liefen die
beiden bestehenden öffentlichen CLIs mit ausdrücklich `engvoyext_proc` /
`ext_authz` / gRPC / `--engine-workers 2`, mit HTTP/1.1 TLS für Downstream
und Upstream.

| Auswahl je Compiler | HTTP | Pools | Native TX | Common-Ereignisse | P5-Cleanup |
| --- | ---: | ---: | ---: | ---: | --- |
| Native kontrollierte Szenarien | 17 | 6 | 16 | 69 | 15 normal + 1 erwartetes `transaction_error` / `error` |
| Zehn unveränderte Original-YAMLs | 10 | 10 | 10 | 32 | 10 normal |

Über beide Compiler: 54 HTTP-Prüfungen, 52 Native TX, 202 Common-Ereignisse,
50 normale P5-Cleanups und zwei erwartete Native-Limit-Fehlercleanups.
Die Host-Body-Aufnahmekohorte hat zwei HTTP-Beobachtungen, aber nur eine
Native TX. EOS-Flags behalten ihre tatsächlich beobachteten Werte je Transaktion.

Je Compiler wurden 32 konkrete Kinder beobachtet/konfiguriert; 20 führten
Transaktionen in Originaljournalen aus. Beide Kinder führten tatsächlich in
vier normalen Mehrrequest-Kohorten aus: `streaming-off` (8 HTTP),
`streaming-safe` (2), `streaming-strict` (2) und `buffered-off` (2).
Jedes Original-YAML startet einen neuen Pool; seine einzelne Transaktion
belegt nicht die Ausführung beider Kinder. Originaljournale bleiben getrennt,
jede TX gehört genau einem Kind mit ihrer originalen FNV-Kette. Quellen und
die gebundenen Artefaktmanifeste mit 32 Belegen blieben unverändert; der
Shutdown war ungezwungen und ließ keinen eigenen Prozess oder Port zurück.

Beide Compiler-Producer und beide öffentlichen CLI-Auswahlen bestanden.
Die unabhängigen Stable- und MSRV-Reviews ihrer jeweils 273 Rawdateien
bestanden ohne Findings. Native17 erhält tatsächliche Originalvalidator-/
Clientbeobachtungen ohne gespeicherte Raw-HTTP-Bodybytes. Die zehn Katalog-
Bodies und Audits wurden aus ihren Originaldateien erneut geprüft. Prüfungen
eigener Prozesse/Ports gelten für die aufgezeichneten Identitäten; sie sind
kein vollständiger OS-Census.

Die getrennte Quell-/SDK-Evidenz bleibt bei 39 Fällen je Compiler und beiden
Clippy-Prüfungen; der Caller bei Framework `dceec024` hat 23 Unitmethoden.
Apaches Komponentencheckpoint `3342d1bb8293c433705aaa6ebb01c840e0cebf7b`
enthält 49 Quellunit-Definitionen: V1 führte die vollständige Auswahl mit
48 Methoden aus; V2 führte danach 27 Apache-Methoden aus, während Shared22
bytegleich blieb und nicht erneut lief. Produktaufnahme, 17 Infrastruktur-
Methoden und echter Canonical dieses Checkpoints bestanden. Dessen früherer
Exit2 vor dem Checkpoint bleibt historisch. Der originale Apache-P3-Hostfall
bleibt `NOT_RUN` / `NO_GO`; erforderlicher Origin-Request und separate Readiness
wurden nicht neu ausgeführt.

Dies qualifiziert nur die aufgezeichnete ausdrückliche Auswahl mit zwei
Kindern über gRPC/H1. Die früheren reinen Quellenaussagen mit `NOT_RUN` und
offenem Checkpoint behalten ihren historischen Cutoff. Integrierte Main-
Quellen/Reader sind kein neuer Main-Hostlauf. Auto größer eins, HTTP-Pools,
H2/H3, Reload- und Lastabnahme bleiben offen; Main-/Vollprofilabnahme bleibt 0/10.
