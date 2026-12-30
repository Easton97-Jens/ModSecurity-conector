# Envoy-Rust-gRPC-Dienst

**Sprache:** Deutsch | [English](README.md)

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

`engvoyext_proc` verwendet das tatsächliche libModSecurity-Backend über Core
`Runtime`/`RuntimeTransaction`. Jeder native Prozess verarbeitet zugelassene
gRPC-Streams auf einem eigenen Besitzer mit begrenzten Kanälen und lokalen
Futures; native Handles bleiben auf diesem Thread. Ein ausdrücklicher Prozess-
Pool isoliert direkte ext_proc-Besitzer und unterstützt finanzierte Composite-
gRPC-Besitzer in mehreren Kindern wie unten beschrieben. Vollständige Mehrkern-,
Native-Hang- und Profilabnahme bleiben erforderliche Arbeit.

Der Operator wählt genau einen nicht leeren Eingang:

- `ENGVOYEXT_PROC_RUNTIME_CONFIG`: gemeinsame Runtime-Konfigurationsdatei;
- `ENGVOYEXT_PROC_RULES_FILE`: erhaltener reiner Regeleinstieg mit Streaming-
  Request-/Response-Bodies, `phase4_mode=off` und `x-request-id`-Auswahl.

Mit ausdrücklich gewähltem SDK `cargo build -p
modsecurity-connector-envoy-ext-proc --locked` bauen. Beispiel:

```sh
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
MSCONNECTOR_ENVOY_NATIVE_RUN_ID=operator-run \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

Beim Wechsel den anderen Eingang aus der Umgebung entfernen. Konfigurationsbeispiel:

```ini
enabled=on
rules_file=/private/envoy/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/envoy/events.jsonl
```

Vertrauenswürdige Operatordateien und bestehende Core-Pfad-/Berechtigungsregeln
verwenden. Das Eventziel benötigt ein eigenes privates Elternverzeichnis.
Request-Modus darf `streaming` oder `buffered` sein; Response-Modus muss
`streaming` bleiben. Damit bleibt die Buffered-Request-Unterstützung des
Integrationsziels erhalten. Envoys Verarbeitungsmodus passend konfigurieren;
der Dienst konfiguriert den externen Host nicht um. Die
[Streaming-Vorlage](../../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
liefert außerdem die nötigen Request-Transportattribute.

`MSCONNECTOR_ENVOY_NATIVE_RUN_ID` ist optionale Operator-Provenienz mit höchstens
80 ASCII-Buchstaben/Ziffern/`._-`-Byte; leer/nicht gesetzt bedeutet keine Run-ID.
Der Wert erreicht Cores Trusted-Run-ID-API. Request-Header und Processing-
Attribute können ihn nicht auswählen. Direkte Eventidentität ist Connector `envoy`,
Integration `ext_proc`, kanonisches Profil `envoy-ext-proc`. Transaktions-IDs
stammen aus der tatsächlichen Runtime-Konfiguration und werden als dynamische
Metadaten `msconnector/transaction.id` zurückgegeben. Envoy muss den untypisierten
Namensraum `msconnector` empfangen.

Der Dienst bleibt unverschlüsselt und ohne Authentifizierung, Standard
`127.0.0.1:9903`. Die RPC-Vertrauensgrenze der Installation schützen. Bestehende
Einstellungen bleiben verfügbar:

| Einstellung | Standard / Verhalten |
| --- | --- |
| `ENGVOYEXT_PROC_LISTEN` | `127.0.0.1:9903`; Composite-Modus verlangt Loopback |
| `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` | 4194304; je decodierter Nachricht, kein natives Gesamtinspektionslimit |
| `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` | 64, begrenzt auf 128 |
| `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` | 30000 |
| `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` | 300000 ab Zulassung |
| `ENGVOYEXT_PROC_COMPOSITE` | `1` wählt kanonisches ext_authz mit Response-Companion; Standard `0` |
| `ENGVOYEXT_PROC_AUTHZ_TRANSPORT` | Standard `grpc`; ausdrückliches `http` verlangt Composite-Modus |
| `ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET` | Verpflichtender freier absoluter Unix-Socket-Pfad für HTTP; unter gRPC zurückgewiesen |

Core-Konfiguration steuert zusätzlich normale Header- und Eventbudgets.
Bestehende Transportobergrenzen bleiben wirksam. Native Inspektionsgrenzen und
Reject-/ProcessPartial-Policy gehören libModSecurity. Ein Chunk-Append erfindet
kein Body-EOS; die native Entscheidung endet erst am erklärten EOS oder Trailer.
P1-/P2- und Pre-Commit-P3-Eingriffe erzeugen die geprüfte ImmediateResponse.

Nach der Response-Header-Protokollstufe markieren Body-Callbacks die Antwort
wie die erhaltene Bridge konservativ als committed. Eine abgeschlossene späte
Regel im Off-/Safe-Modus erlaubt RPC-Continue; native P4/Audit laufen weiter.
Strict liefert gRPC `ABORTED`. Nativer Response-Body-Reject liefert auch unter
Safe einen terminalen gRPC-Fehler und kann keine reine Regel-Continue-Antwort
werden. Dies sind RPC-Ausgänge. Der Adapter erfindet keinen beobachteten
Downstream-HTTP-Status, physischen Verbindungsabbruch oder Host-Action-Event.

Bekannte Lesefristen erreichen die ursprüngliche native Transaktion als
Engine-Timeout. Ungültige Reihenfolge/EOF dokumentiert einen Protokollfehler;
sonst dokumentiert Drop eines unfertigen Besitzers lokalen Connectorfehler und
erhält bereits bekannte Ursachen. P5 und natives Cleanup nutzen Core-Besitz.
SIGTERM/SIGINT stoppt die Annahme und drainiert Streams vor dem Join des
Besitzers. Native Callbacks bleiben synchron; Fristen werden um Aufrufe geprüft
und unterbrechen keinen Callback. Kopierte Transaktions-/Run-IDs verwenden
bereits ausgewähltes zeroize 1.9.2. Startup-/Eingangsfehlerlogs klassifizieren
Fehler ohne Regeltext, Operatorpfade oder Peer-Statusmeldungen auszugeben.

Composite wählt das kanonische Profil `envoy-ext-authz`, Connector `envoy`
und Integration `ext_authz`. Nach ursprünglichem P1/P2 hält Cores
`CompanionRegistry` die ursprüngliche native Transaktion, bis der ausschließlich
für Antworten zuständige ext_proc-Beobachter sie einmal übernimmt und P3/P4
liefert. Die geprüfte
[Composite-Vorlage](../../connectors/envoy/config/envoy-ext-authz-composite.yaml.in)
überträgt die opake Zuordnung in untypisierten dynamischen Metadaten unter
`envoy.filters.http.ext_authz` und entfernt den reservierten HTTP-Header vor
der Autorisierung. Interne kanonische Transaktions-ID und konfigurierte
öffentliche Request-ID bleiben getrennt; beide Hälften behalten ursprüngliche
öffentliche ID und genau ein Cleanup.

Core-Konfiguration `response_companion_pending_limit`,
`response_companion_total_limit` und `response_companion_ttl` steuert das
Register; TTL ist eine ganzzahlige Millisekundenangabe. Das geklemmte Gesamtlimit
begrenzt die native Zulassung des Besitzers. Der native Transaktionsplatz bleibt
ausstehend und nach Übernahme bis zum nativen Cleanup gehalten. Öffentliche RPC-/
Drahtzulassung ist davon getrennt. Ablauf
räumt auch eine untätige übernommene Transaktion ohne weitere Beobachternachricht
auf. Übernahme erneuert die ursprüngliche maximale Lebensdauer nicht. Interne
Übergabebestätigung belegt weder Zustellung einer gRPC-Antwort noch eine
HTTP-Host-Aktion.

Die Composite-Vorlage puffert vor dem gRPC-Check einen vollständigen Request
bis33 Byte und lehnt größere Bodies bei Envoy ab. Das ist eine Fixture-
Zulassungsgrenze, getrennt von libModSecurity-Inspektionspolicy. Beide Runtime-
Request-Modi erhalten diese vollständige Probe; der Beobachter bleibt für
Requests SKIP/NONE. Der separate HTTP-Transport unten nutzt denselben nativen
Besitz. Beide öffentlichen Programme teilen inzwischen die Anwendung; die
übrige Transport-/Profilabnahme wird gesondert verfolgt.

Neunzehn echte Programm-/SDK-Tests prüfen vorhandenes P1-P4-/Auditverhalten,
gepuffertes P2, konfigurierte Budgets und Annahmeerholung, Operator-Run-ID,
normales/Timeout-Cleanup, nativen Reject an EOS, Safe-/Strict-RPC-Ausgänge,
Observability, Composite-Kontinuität, einmalige Übernahme/Kapazitätsbesitz,
ausstehenden und übernommenen Ablauf/Erholung, ungültige Metadaten,
Beobachter-EOF/lokale Timeout-Ursachen, Startup-Ablehnung und geordneten Shutdown.
JSON-Prüfungen prüfen Eventidentität, Verkettung und Cleanup-Anzahl. Unabhängige
Hash-Neuberechnung und voller C-/Eventvergleich bleiben eigene Nachweise.
Der standardmäßige serde_json-Testleser ergänzt nur geprüfte Pakete im Dev-
Graph; vorhandene gelockte Paketversionen bleiben gleich.

Vollständige Envoy-Host-/physische späte Aktionsabnahme, umfassende HTTP-/ext_authz-
Konfigurations-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastparität
und Mehrkernqualifikation bleiben offen. Erhaltene C-/Go-Referenzen bleiben bis
zur passenden Abnahme verfügbar. Parent-Gitlink/Pins und MRTS bleiben unverändert.

## Gemeinsame eigenständige Anwendung

Produktives Programm und [eigenständiger ext_authz-Einstieg](../ext_authz/README.de.md)
verwenden dieselbe per Feature aktivierte Anwendungs-/Bootstrap-Implementierung.
Der direkte Einstieg behält bisherige Standardadresse, verpflichtende Operator-
Eingaben und ausdrückliche Composite-Auswahl. Der eigenständige Einstieg wählt
kanonische Composite-Ownership, Loopback-Port50051 und vorhandene Demoregeln nur
bei vollständig fehlenden Eingaben. Leere/mehrdeutige Eingaben und direkte
Moduswahl werden zurückgewiesen. Beide Einstiege teilen Grenzen, ursprüngliche
native Transaktionen/Registry und geordnetes Herunterfahren. Aufgelöste SDK-
Laufzeitpfade werden als Metadaten durch die Anwendungsbibliothek an das dünne
finale Programm gereicht. Es entsteht keine weitere SDK-Prüfstrecke.

## Isolierter Composite-gRPC-Besitzer

`ENGVOYEXT_PROC_COMPOSITE=1`, `ENGVOYEXT_PROC_AUTHZ_TRANSPORT=grpc` und ein
ausdrückliches `ENGVOYEXT_PROC_ENGINE_WORKERS` mit einem unbenutzten privaten
`ENGVOYEXT_PROC_ENGINE_SOCKET_DIR` wählen. Beide öffentlichen Einstiege teilen
diesen Modus. `ENGVOYEXT_PROC_ENGINE_WORKERS=1` erhält den isolierten Singleton;
ohne `ENGVOYEXT_PROC_ENGINE_WORKERS` bleibt die bisherige Anwendung mit einem
Besitzer ohne Prozess-Pool erhalten. Jedes gewählte Kind besitzt seine
ursprüngliche Runtime, Transaktion und CompanionRegistry; das Frontend hält
Routing-/Transportzustand.

Exakte Anzahlen in `1..=128` und `auto` verwenden die tatsächliche CPU-/Stream-
Auflösung. Die aufgelöste Anzahl muss danach die unten beschriebene Companion-
und Drahtfinanzierung erfüllen; es gibt keinen stillen Singleton-Rückfall. Ein
finanziertes `auto`-Ergebnis über eins ist implementiert, durch die ausdrücklichen
Zwei-Worker-Tests aber nicht runtimequalifiziert. HTTP-Autorisierung mit Prozess-
Pool bleibt vor Listener-/Native-Start abgewiesen. HTTP ohne Pool behält sein
bisheriges Verhalten. Die
[Parallelverarbeitungsentscheidung](../../docs/decisions/ADR-007-parallel-processing.de.md)
beschreibt die gemeinsamen Einstellungen für private Pfade, Health,
Eventpartitionierung und Shutdown.

Beide öffentlichen RPC-Dienste teilen die Zulassung vor der Protobuf-Decodierung.
Innerhalb von `ENGVOYEXT_PROC_WORKER_BUFFER_BYTES` und des globalen Streamlimits
reserviert jeder RPC `8 * (max_message + 5 + 32 KiB + 1 MiB)` Byte. Dabei ist
`max_message` der Wert von `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES`; die zusätzlichen
Byteanteile berücksichtigen konservativ Framing, Codec und bestehende HTTP/2-
Sendepuffer. Diese Drahtreservierungen messen keine decodierten Protobuf-
Objektheaps, nativen Speicher oder Gesamt-RSS. Sie umfassen öffentliche und
private RPC-Request-/Response-Bodies sowie nachverfolgte Relay-Arbeit;
ausgegebene Datenframes halten sie auch über Body-EOS oder Caller-Abbruch hinaus.
Sie sind vom nativen Platz im Kind getrennt,
der über ausstehende Übergabe, Übernahme und tatsächliches Cleanup
oder Ablauf erhalten bleibt. Das Ende eines Autorisierungs-RPCs gibt diese
native Transaktion nicht frei und belegt keine Zustellung an einen HTTP-Client.

Dieser Modus konfiguriert außerdem das Höchstalter der öffentlichen gRPC-
Verbindung aus `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS`, gefolgt von der
konfigurierten Worker-Shutdown-Frist. Clients müssen Neuverbindungen behandeln.
Diese Grenzen und der bestehende Watchdog begrenzen Transport-/Prozessbesitz;
sie unterbrechen keinen synchronen nativen Aufruf auf dessen Besitzerthread.
Finanziertes Composite-gRPC-Routing ist implementiert; HTTP-Pool-Routing,
Reload/Ersatz und vollständige Envoy-Host-/Profilabnahme bleiben offen. Der unten
datierte Zwei-Worker-Umfang belegt keinen Mehrkerndurchsatz.

### Finanziertes Mehrworker-Routing, 2026-12-29

A bezeichnet das gekappte Streamlimit, B das Drahtbytebudget und N die tatsächlich
aufgelöste Workeranzahl. Core-Companion-Grenzen werden auf T=min(konfiguriertes
Total,A) und P=min(konfiguriertes Pending,T) geklemmt. Pi/Ti/Ai/Bi verwenden dieselbe
Quotient-/Restaufteilung; ihre Summen überschreiten die globalen Budgets nicht,
und Pi<=Ti<=Ai. Vor Verzeichnisanlage, Listenerbindung oder Native-Start benötigt
jedes Kind einen positiven Pendinganteil und Bytes für einen begrenzten RPC.
Die exakte aufgelöste Anzahl N wird bei fehlender Finanzierung abgewiesen;
`auto` wird nicht auf P geklemmt.

Erfolgreiche Autorisierung ergänzt `pool_slot` und `pool_generation` als kanonische
vorzeichenlose dezimale **Strings** in `envoy.filters.http.ext_authz`, neben dem
unveränderten opaken `lease` und dem numerischen Protobuf-`version`-Wert `1`.
Die Generation ist der von `mark_ready` für diesen tatsächlich bereiten Slot
zurückgegebene Wert. Kein natives Handle überschreitet die Prozessgrenze.
Nur das ursprüngliche Kind übernimmt seine native Transaktion einmal; TTL,
ursprüngliche maximale Lebensdauer und Cleanup bleiben maßgeblich.

Nach Registrierung des nachverfolgten Tasks und globaler IO-Reservierung wird
genau der erste Beobachterframe innerhalb der früheren Grenze aus ursprünglicher
Deadline und Opening-Idle-Limit gelesen. Slot/Generation wählen ein vorhandenes
Kind und binden dessen Drahtanteil an die bestehende Reservierung. Derselbe Frame
wird einmal ohne neue Deadline weitergeleitet. Autorisierung und ihr erfolgreicher
Antwortbeobachter behalten denselben Besitzer; es gibt weder Token-Besitzersuche
noch Retry oder Broadcast. Unter dem kurzen Registrierungsmutex läuft kein Await.
Native TX-Zulassung bleibt von globalen/Worker-Drahtplätzen getrennt, die dem
letzten verbliebenen Body-/Framebesitzer folgen. Keiner dieser Zähler misst
native Heaps oder RSS.

#### Finanzierungsbeispiel für zwei Worker

Diese bestehenden Schlüssel zur vorherigen Runtime-Konfiguration ergänzen und
einen unbenutzten privaten Poolpfad verwenden. Mit max_message=4096 reserviert
jeder RPC 8.683.560 Byte. N=2, P=T=2, A=4 und B=40 MiB ergeben Pi=Ti=1, Ai=2 und
Bi=20 MiB: Ein gehaltener Beobachter und ein Autorisierungs-RPC passen je Kind,
während die native Zulassung bei eins bleibt.

```ini
response_companion_pending_limit=2
response_companion_total_limit=2
response_companion_ttl=10000
```

```sh
env -u ENGVOYEXT_PROC_RULES_FILE \
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
ENGVOYEXT_PROC_COMPOSITE=1 \
ENGVOYEXT_PROC_AUTHZ_TRANSPORT=grpc \
ENGVOYEXT_PROC_ENGINE_WORKERS=2 \
ENGVOYEXT_PROC_ENGINE_SOCKET_DIR=/private/envoy/pool \
ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS=4 \
ENGVOYEXT_PROC_MAX_MESSAGE_BYTES=4096 \
ENGVOYEXT_PROC_WORKER_BUFFER_BYTES=41943040 \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

#### Beobachteter Quellenumfang und Testvoraussetzungen

Stable 1.100.1 mit SDK 3.0.19 besteht drei exakte SDK-/gRPC-Pooltests: 8 ursprüngliche
TX, 39 unabhängig nachgerechnete FNV-Events, 8 normale P5-Cleanups und sechs
konkrete native Kind-PIDs. Die zusätzlichen 36 verschiedenen Stable-Regressionen
bestehen aus 18 Library-, 10 Singleton- und 8 Direct-Tests; mit den drei Pooltests
sind das 39 ausgewählte Tests, nicht der gesamte Workspace. Ausgewähltes Clippy
besteht mit `-D warnings` in 73.970 s. Der Change Record bindet die Belege an
Source-v3 `ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`.

Physisches Rust 1.90.0 besteht dieselben 39 ausgewählten Tests auf Source-v3:
18 Library, 3 SDK-Pool, 10 Singleton und 8 Direct. Der Compile besteht in
108.490 s (0 fresh/101 rebuilt); Clippy `-D warnings` besteht in 80.626 s ohne
Diagnose. Stable und MSRV ergeben 78 Ausführungen derselben 39 Definitionen.
Coverage ist **NOT_RUN**, ohne Prozentbehauptung. Frühere Envoy-1.40.2-
Hostergebnisse behalten ihre historischen Quellen-/Artefaktidentitäten.
Die SDK-Tests erteilen keine neue Envoy-Proxyhost-, Vollprofil-, Last- oder
Qualifikation gleichzeitiger nativer CPU-Ausführung.

Die neue Testfixture verlangt ein bestehendes absolutes `TMPDIR`, das für ihre
Unix-Socketpfade kurz genug ist. `ci/tools/run-rust-tests.sh` exportiert den
bereits validierten Ausgaberoot nur dann als `TMPDIR`, wenn `${TMPDIR+x}` leer
ist; ein vom Caller gesetzter Wert bleibt erhalten. Ein beliebig langer
Ausgabepfad eignet sich weiterhin nicht für diese nativen Unix-Sockets.
Rust-Assertions und bestehende Runnerprüfungen bleiben wirksam.

## Private HTTP-Autorisierung

Im Composite-Modus `ENGVOYEXT_PROC_AUTHZ_TRANSPORT=http` und einen ausdrücklichen
`ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET` wählen. Das separate
[HTTP-Composite-Template](../../connectors/envoy/config/envoy-http-ext-authz-composite.yaml.in)
verwenden und seinen gRPC-Response-Observer aktiv lassen. Beide öffentlichen
Programme akzeptieren diese Auswahl; der direkte Request-Owner-Modus weist sie
vor nativem Start zurück. HTTP registriert keinen gRPC-Authorization.Check-Dienst.

Der HTTP-Socket verlangt Linux-Kernel-Peer-Credentials, einen freien absoluten
UTF-8-Pfad unter 108 Byte, einen kanonischen eigenen 0700-Elternordner und sichere
Vorfahren. Der Start erstellt einen 0600-Socket, prüft echte Kernel-UID/GID durch
einen Selbsttest und kontrolliert dieselbe Dienst-UID/GID je angenommener
Verbindung. Es gibt keinen TCP-Fallback. Envoy und Dienst laufen mit dieser
Identität in der geschützten Installation. Der gRPC-Observer bleibt unverschlüsselt
auf Loopback und braucht eine eigene geschützte Platzierung; der HTTP-Check
authentifiziert diese Verbindung nicht. Andere Prozesse derselben UID/GID teilen
die HTTP-Vertrauensgrenze.

Das Template entfernt acht reservierte x-msconnector-envoy-*-Kontextheader und
den reservierten Lease-Header vor der Autorisierung. Feste Operator-Formatter
liefern tatsächliche Endpunkte, Ports, Protokoll, TLS-Schema und ursprüngliches
Vorhandensein von Content-Length. Rohe Headerwerte und vollständiger Request-Body
erreichen denselben nativen P1/P2-Pfad; fehlendes Content-Length bleibt fehlend.
Hilfs- und Zuordnungsdaten dürfen weder Origin noch Client erreichen. HTTP prüft
exakt Stringversion `1`, gRPC behält exakt numerische Version `1`. Die Fixture lässt
weiter höchstens 33 vollständige Request-Byte zu; der private Parser begrenzt
Bodies gesondert auf 1 MiB und nutzt Core-Headergrenzen. Das sind Transportgrenzen,
keine native WAF-Policy.

Eine ausstehende native Übergabe bleibt bis zum vollständigen begrenzten
HTTP-Schreiben bewacht. Teilschreiben, Abbruch oder Ablauf räumt einen noch nicht
übernommenen ursprünglichen Kontext auf; ein bereits übernehmender Observer
behält seinen Besitz. Vollständiges lokales Schreiben belegt keine physische
Envoy-/Client-Zustellung. SIGTERM/SIGINT stoppt beide Listener, drainiert begrenzte
HTTP-Arbeit und entfernt nur die eigene Socket-Identität vor dem nativen Join.

Protokoll-/Zuordnungsfehler vor nativer Zulassung nutzen eine 503-Dienstfehlerhülle
und Envoys interne Ursache ext_authz_error. Native Request-Blockierungen bleiben
getrennt. Für natives 500–504 überträgt HTTP eine blockierende 403-Hülle mit privaten
terminalen Metadaten: Der verpflichtende Observer prüft exakte Version, fehlende
Lease, erlaubten ursprünglichen Status und tatsächliche 403/ext_authz_denied-
Hostattribute und stellt :status vor den Downstream-Headern wieder her.
Ursprüngliche Blockierungs-Body-/Headerbytes bleiben erhalten. Request-/Upstream-
Header können diese Metadaten nicht wählen. Andere terminale HTTP-Status behalten
das native Blockierungs-/Redirect-Ergebnis.

Pakettests trennen Start, Parserursachen, ausbleibende native Zulassung bei
unvollständiger Eingabe, tatsächliches Herunterfahren, bewachte Übergabe und
Statushülle. Echte Host-/Client-/Origin- und unveränderte Katalognachweise bleiben
eine gesonderte Ebene im gepflegten
[Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).
Dynamische Module, vollständige Protokoll-/Versions-/Fehlermatrizen,
vollständige Worker-/Mehrkernqualifikation, harte native Hänger und die
Gesamtmigration bleiben offen.

### Parallele Worker-Fixture-Identität, 2026-12-24

Parent864afcb6 Stable-CI51537650413/Job159278686466 scheiterte beim exklusiven
Anlegen eines Fixture-Verzeichnisses (`AlreadyExists`) vor dem nativen Start.
Rust1.90 und beide Framework043b67fe-CI-Jobs bestanden. Das ursprüngliche CI-Log
bleibt erhalten. PID plus Wallclock-Nanosekunden garantierten bei parallelen
Tests keine Eindeutigkeit. Die kontrollierte Vorher-Gegenprobe1566 erzeugt acht
Fixtures zum selben Uhrzeit-Tick und reproduziert sieben Exklusivanlage-Kollisionen.
Alle Threads werden gejoint; ursprüngliche Quellen, ELF und Fehlprotokoll bleiben
verfügbar.

Der Testhelfer ergänzt einen geprüften prozesslokalen atomaren Zähler im privaten
Verzeichnisnamen. Eine Compare-Exchange-Schleife unterstützt beide Compiler ohne
Zählerüberlauf. Exklusivanlage und0700 bleiben strikt; kein Retry, keine Wieder-
verwendung und kein Entfernen vorbestehender Pfade. Die Acht-Thread-Gegenprobe
prüft acht unterschiedliche private Verzeichnisse und entfernt nur ihre eigenen
Fixtures. Alle sieben bestehenden nativen Worker-Assertions/-Fristen bleiben
unverändert.

Korrigierte1568 besteht alle acht Worker-Tests auf tatsächlichem Stable1.100.1.
Vollständige Root1571/1573 auf tatsächlichem Stable1.100.1/Rust1.90.0 bestehen
je806 Tests, null ignoriert, All-Target-Builds, sieben echte SDK-/ELF-Loader,
strikte Format-/Rustdoc-/Clippy-Prüfungen und erwartete Backend-Ablehnungen.
SDK3.0.19 und alle160 gewählten Paketidentitäten bleiben unverändert. Verwendet
werden vorhandene installierte Formatter/Compiler; für diese Reparatur wird
weder eine Toolchain noch ein Paket installiert.

Der erste vollständige lokale1569 bleibt FAIL:545/547 Core-Tests bestanden;
zwei unveränderte Fremdeigentümer-Kontrollen konnten im eingeschränkten Kontext
nicht auf eine ungemappte UID chownen (`EINVAL`). Frische tatsächliche Root-/
chown-Preflights1570/1572 bestehen vor denselben vollständigen Läufen; keine
Eigentümer-Assertion wird übersprungen oder gelockert. Der alte Fehllauf bleibt
von den Ergebnissen im korrekten Kontext getrennt.

Im209-Datei-Rust-/Cargo-Snapshot unterscheidet sich nur die bestehende worker_pool.rs-Fixture;
alle208 übrigen Dateien sowie Produkt-/Abhängigkeitseingaben entsprechen dem
vorherigenbc36454f-Snapshot. Der vollständige Rust-Quellhash ändert sich dadurch
für die Testdatei. Frühere NGINX-H1-/H2-, Envoy- und SDK-Artefakte/-Belege behalten
ihre ursprüngliche Quellenidentität; sie werden weder überschrieben noch als
neues exaktes Head-Runtime-Paar umetikettiert. Framework043b67fe/runtimeef51d8a8,
Gitlink-/MRTS-Pins und lokale C-Befunde bleiben unverändert. Neue Head-CI und beide
gepflegten PR-Rücklesungen werden gesondert erfasst. Ursprüngliche Gesamtmigration,
sauberer Rust-Kombinationsvertrag und Profilabnahme bleiben unvollständig;0/10.
