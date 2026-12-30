# Traefik-Rust-Komponenten

**Sprache:** Deutsch | [English](README.md)

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

Die Crate enthält MSE1-Engine-Dienst und Rust-Protokollclients, privates
MTP1-Binding und echten asynchronen ForwardAuth-Controller/CLI mit einem nativen
Besitzer. Der erhaltene C-/Go-
Connector bleibt Paritätsreferenz. Middleware-Ersatz, Mehrkern-Prozess-Worker
und vollständige Host-/Paritätsabnahme bleiben Pflicht.

Mit `native-engine` implementiert `provenance::Provenance` Cores `TrustedBinding`.
Reale Runtime und CompanionRegistry erzeugen, einen eigenen unbenutzten privaten
Socket binden und das Binding an `http_authorization_service::Service::new`
übergeben. Der äußere Besitzer muss `poll()` regelmäßig neben Autorisierung und
MRC1-Arbeit aufrufen, die Registry ablaufen lassen, Annahme stoppen und vor dem
Engine-Abbau drainieren. Native Handles behalten ihre Nicht-Send-/Nicht-Sync-
Grenze. Das Binding erzeugt keinen Hintergrundthread und garantiert kein Scheduling.

Jeder Poll führt höchstens eine nicht blockierende Operation je 128 Sitzungen
aus und nimmt höchstens einen neuen Peer an. Unvollständige Eingaben blockieren
keine andere Sitzung. Reservierungen leben fünf Sekunden; jeder Frame-Transfer
hat eine absolute Frist von einer Sekunde. Die Annahme prüft Linux-SO_PEERCRED-
UID/GID vor der Eingabe. Der Socket benötigt ein kanonisches eigenes 0700-
Elternverzeichnis, geschützte Vorfahren und einen unbenutzten Pfad unter 108 Byte;
sein Modus ist 0600. Stop/Drop entfernt nur den ursprünglichen Socket-Inode und
schließt die Sitzungen des Bindings.

MTP1 v1 nutzt zwölf Header-Byte und höchstens 391 Byte Reservierungs-Payload:
drei validierte Kennungen mit je 1..128 Byte und eine falsche Reuse-Aussage. Eine
Reservierung liefert eine zufällige Capability mit 64 Zeichen. HTTP wählt sie
über genau einen `X-Msconnector-Trusted-Reservation`-Header aus. Claim und Reply-
Abschluss benötigen eine lebende inaktive private Sitzung und erfolgen einmal.
Core entfernt den Selektor vor P1; maßgebliche Metadaten stammen aus der privaten
Reservierung. Tokens, Eingabepuffer und Ausgabeframes werden bei Freigabe gelöscht;
Frame-Debug ist redigiert. Der standardmäßige zeitkonstante Vergleich verwendet
das bereits ausgewählte subtle 2.6.1.

Nach Abschluss liefert eine private Abfrage den bestätigten Autorisierungsstatus.
Ein erfolgreicher Response-Handle wird vor Ausgabe durch die reale Registry auf
ihrem Besitzerthread bestätigt; terminale Ergebnisse tragen 64 Null-Byte. Diese
Bestätigung verlängert einen ausstehenden Preclaim einmal. Sie ändert keine
bestehende MRC1-Authentifizierung und belegt keine physische HTTP-Zustellung.
Verfrühte/zweite Abfragen, EOF und Ablauf schließen die Reservierung. Der Besitzer
steuert weiterhin die zugehörige native Lease-Lebenszeit.

Mit ausdrücklich gewähltem libModSecurity-SDK `cargo test -p
modsecurity-connector-traefik --locked` und All-Target-Clippy mit abgewiesenen
Warnungen ausführen. Echte Socket-Tests prüfen Einmalnutzung, unabhängige
unvollständige Eingaben, Abfrage-/Lesefristen, Kapazität, Ablauf und Shutdown.
Ein realer Runtime-Test prüft private Header-Entfernung, P1-/P2-Ablehnungen,
Bestätigung des ursprünglichen Handles/P3/P4 und Widerruf ungeschriebener Replies.
Dies sind Komponententests. Framework814fd954 ergänzt die ausdrückliche Lane
`traefik-rust-mtp1-peer` mit unverändertem tatsächlichem Go-Observer gegen dieses
Binding, Loopback-HTTP-Autorisierung, privates MRC1 und ursprüngliche native
Runtime. Veröffentlichte Paar-Läufe389/390 gegen Parent6014ebb4 bestanden auf
Stable und Rust1.90: vier Autorisierungen, zwei MRC1-Sitzungen, sechzehn Common-
Event-Prüfungen und vier normale Cleanups. P1-/P2-Ablehnungen und committed
Safe-P4 stimmen mit echten Regeln und dreizehn inspizierten Byte überein.
Quellen-/Projektions-/Artefaktidentität und expliziter SDK-Loader werden bis zum
Abbau geprüft; aufgelöste Pakete entsprechen dem Parent-Lock. Siehe die
[versionierte Framework-Anleitung](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/213fa8bfc3e8c04bd0bdb286f85e6fb63a13a453/connector_native_tests/README.de.md).

Der äußere Go-Writer nutzt den httptest-Recorder. Echter Traefik-Host/physische
späte Client-Aktion, direkte erhaltene C-Interoperabilität, vollständige
Controller-Parität, Mehrkern-Worker-Scheduling und All-Profil-Abnahme
bleiben offen. Die kleine Go-Kompatibilitätstestbrücke ist erhaltene Referenz und
muss bei voller Rust-Abnahme entfernt werden. Parent-Gitlink/Pins bleiben gleich;
Framework-Integration erfolgt über den eigenen Submodul-Update-Workflow.

## Asynchroner Produktdienst

Mit ausdrücklich gewähltem SDK `cargo build -p modsecurity-connector-traefik
--bin traefik_forwardauth_service --locked` bauen. Das Programm erhält die
vorhandenen Operatorbefehle:

```sh
"$CARGO_TARGET_DIR/debug/traefik_forwardauth_service" --check-config --config "$CONFIG"
"$CARGO_TARGET_DIR/debug/traefik_forwardauth_service" --serve --config "$CONFIG" \
  --listen 127.0.0.1:9192 --max-connections 8 --connection-timeout-ms 5000
```

`MSCONNECTOR_TRAEFIK_FORWARDAUTH_COMPANION_SOCKET` wählt den privaten MRC1-Pfad;
Standard ist `/run/modsecurity/traefik-forwardauth-companion.sock`. Optionales
`MSCONNECTOR_TRAEFIK_PROVENANCE_SOCKET` aktiviert das bestehende private MTP1-
Binding. Beide Endpunkte verlangen getrennte unbenutzte Pfade, eigene 0700-
Elternverzeichnisse und geschützte Vorfahren. Elternverzeichnisse müssen bereits
bestehen. Der Controller prüft/bindet MRC1 vor Bereitschaft; der erhaltene Handoff
startet es verzögert. Diese Startup-Vertragsabweichung bleibt Paritätsarbeit.
Kein C-/Referenz-Build-Einstieg wird ersetzt.

`--max-connections` akzeptiert1..64 (Standard8); HTTP-Lesefrist beginnt bei
Annahme einschließlich Wartezeit. `--connection-timeout-ms` akzeptiert1..600000
(Standard5000), mit neuem begrenztem Reply-Schreibbudget. `--max-requests` zählt
angenommene Sockets; null/Standard ist unbegrenzt. Bei endlichem Kontingent
stoppt Annahme; begrenztes Draining umfasst zwei HTTP-Budgets plus konfigurierte
Companion-TTL. SIGTERM/SIGINT nutzt stattdessen die kürzere Verbindungsfrist als
Grace, auch während Kontingentdrain. Verbleibende lokale Futures droppen vor
Registry-/Engine-Abbau. Observer-Result-Writes und private Reservierungen
drainieren vor normalem Ende.

HTTP, MRC1v3, MTP1 und Registry-Ablauf laufen mit begrenzten lokalen Future-Pools
auf einem nativen Besitzer. Echtes Tokio-Warten gibt ab; HTTP gibt auch bei
sofort verfügbaren Daten zwischen Stücken ab. Native Handles werden nie Send/
Sync. Native Callbacks behalten nicht präemptive Budgets; Signale können sie
nicht unterbrechen. Dies ist I/O-Nebenläufigkeit ohne CPU-/Mehrkern-Worker-Zusage.
Die klassische erhaltene Observer-Route bestätigt späte Regeln als log-only und
weist nicht unterstütztes Strict zurück. Eigenes MSE1-Programm bleibt verfügbar.

Frameworks ausdrücklicher Modus `traefik-rust-forwardauth-service-peer`
(`--service`) führt dieses echte Programm mit unverändertem Go-Peer aus. Verlangt
werden Live-Programm-/SDK-Mappings, vier Autorisierungen, zwei MRC1-Sitzungen,
dreizehn Frame/Results, sechzehn Common-Events und vier normale native Cleanups.
Getrennte echte Prozesse prüfen Ein-Slot-/Ein-Request-Annahme mit408-Timeout und
SIGTERM nach echtem MTP1/MRC1-Claim: Originaltransaktion dokumentiert lokalen
Connectorfehler und genau ein Cleanup ohne erfundene Client-/Upstream-Trennung.
Stable/MSRV, feste Artefakt-/Quellen-/Lock-Bindung und vollständiger Endpunkt-/
Prozessabbau bleiben eigene Prüfungen. Äußere Go-Ausgabe bleibt httptest; echte
Traefik-/WASM-/physische späte Aktion, volle Protokoll-/Fehler-/Fuzz-/Mutations-/
Last- und Mehrkernabnahme bleiben offen.

## MSE1-Dienst mit gemeinsamer Runtime

Der eigene `traefik_engine_service` verwendet jetzt Cores echte `Runtime` und
`RuntimeTransaction` für Konfiguration, Body-Policies, P1-P5, Commit/Outcome,
Events und natives Cleanup. Sein Adapter erhält MSE1-v1-Befehls-/RESULT-Framing
und das kanonische Profil `traefik-native-uds` mit dem Integrationsmodus
`native-traefik-middleware`.

```sh
"$CARGO_TARGET_DIR/debug/traefik_engine_service" --check-config --config "$CONFIG"
"$CARGO_TARGET_DIR/debug/traefik_engine_service" --serve --config "$CONFIG" \
  --socket "$PRIVATE/engine.sock" --max-workers 64 --max-connections 5 \
  --run-id operator-run
```

Die [Operatorkonfiguration](../../connectors/traefik/config/traefik-engine-service.conf)
benötigt einen echten absoluten `rules_file`. Der Socket verlangt ein vorhandenes
kanonisches eigenes 0700-Elternverzeichnis und geschützte Vorfahren; er entsteht
mit 0600 und akzeptiert Peers derselben UID. `--max-workers` begrenzt aktive lokale
I/O-Sitzungen, Standard 64, höchstens 256. Bei Sättigung werden Peers vor dem
Transaktionsstart geschlossen und zählen nicht gegen `--max-connections`.
Diese Option zählt das Gesamtkontingent angenommener Sitzungen, nicht gleichzeitig
aktive Sitzungen. Ohne Option gilt unbegrenzt; ausdrückliche Werte müssen positiv
sein. Am Kontingent schließt der Listener und aktive Sitzungen laufen aus;
SIGTERM/SIGINT bleibt dabei aktiv und bricht lokale Futures vor dem Runtime-Abbau
ab. Entfernt wird ausschließlich der ursprüngliche Socket-Inode.

Der Dienst erhält ein absolutes 30-Sekunden-Budget für Frame-Lesen/native
Verarbeitung/Schreiben und 300 Sekunden Sitzungslaufzeit. Native Aufrufe laufen
synchron auf einem Besitzerthread; diese Grenzen und Signalbehandlung
unterbrechen keinen nativen Callback. CPU-/Prozess-Worker und harte native
Isolation bleiben erforderliche Migrationsarbeit. MSE1-Payloads sind auf 64 KiB
und Body-Chunks auf 32 KiB begrenzt. Vollständige und teilweise gelesene Payload-
Puffer sowie die kopierte Transaktions-ID der Sitzung werden bei Freigabe mit
bereits gelocktem zeroize 1.9.2 gelöscht; nur eine direkte Abhängigkeitskante kam hinzu.

`--run-id` ist eine optionale validierte Operatorkennung. Sie erreicht Core über
die Trusted-Run-ID-API, niemals über BEGIN-Metadaten oder einen HTTP-Header. Sie
gibt außerdem `traefik_engine_runtime_config=` mit tatsächlich beobachteten
Runtime-Skalarwerten aus. Vollständige Konfiguration, Regelladung und Include-
Closure-Attestierung bleiben im Receipt ausdrücklich false. Ohne Argumente
bleibt der Legacy-Einstieg mit `TRAEFIK_ENGINE_SOCKET`,
`TRAEFIK_ENGINE_RULES_FILE` und optional `TRAEFIK_ENGINE_PHASE4_MODE` erhalten,
mit Streaming-Body-Modi und Phase4-Standard `safe`.

Die ursprünglichen zehn Programm-/SDK-Tests prüfen Allow, P1-P4-Regeln, Safe-/Strict-Bestätigungen,
Body-none-EOS, ein konfiguriertes Core-Headerbudget und committed nativen Body-
Reject. Ein eigener echter Runtime-Test prüft die Einstufung lokaler Besitzer-
Aufgabe und genau ein Cleanup ohne erfundene Client-/Upstream-Trennung. Das
unveränderte Framework-Protokollskript prüft außerdem terminale Fehler, Peer-
Reset, Freigabe von 64 nicht lesenden Peers an der Frist und Erhalt eines
ausgetauschten Socket-Pfads. Der vorhandene Go-Client besteht 18 native Reject-/
ProcessPartial-Fälle. Ein begrenzter Vergleich mit unverändertem C-Dienst und
SDK 3.0.19 stimmt für 25 ursprüngliche native Transaktionen, 119 Events, Wire-
Results und beobachtete Runtime-Skalarwerte überein. Normalisiert werden nur
erzeugte Transaktions-IDs, Zeitstempel und unabhängig geprüfte Event-Hashes.

Wire-OUTCOME bestätigt die vom Test/Client gemeldete Aktion; diese Prüfungen
belegen keinen echten Traefik-HTTP-Writer oder physischen späten Verbindungsabbruch.
Vollständige Host-/CLI-/Konfigurations-/Fehler-/Lastparität und der Ersatz der Go-
Middleware bleiben offen. Ein committed nativer Body-Limit-Reject liefert einen
terminalen Runtime-Fehler, weil MSE1v1 kein Body-Limit-Bit hat; er kann keine Safe-
Log-only-Fortsetzung werden. Kein erhaltener C-/Go-Code oder Build-Einstieg entfällt.

## MSE1-Rust-Clients

`engine_request::RequestClient<T>` übernimmt einen vorhandenen `Read + Write`-
Transport. Dessen Besitzer stellt Peer-Identität und Lese-/Schreibfristen her.
Der Client sendet geprüfte `RequestHead`-Metadaten, Chunks mit höchstens 32768
Bytes und explizites Request-EOS. Allow, LogOnly, Deny und Redirect bleiben
getrennte Entscheidungen. Nach erlaubtem EOS oder einer Intervention, die eine
Aktion des Aufrufers benötigt, überträgt `handoff()` die ursprüngliche Verbindung
und Transaktion an `engine_response::ResponseClient::new`. Dabei entstehen
weder eine zweite Verbindung noch ein neuer nativer Kontext.

Der Responseclient sendet `ResponseHead` über `begin_response`, danach begrenzte
`append_chunk`-Aufrufe und `end_response`. `ResponseDecision` verwendet denselben
Entscheidungstyp wie der Requestclient. `commit(headers_sent, body_started)`
meldet tatsächliche Schreibvorgänge der Ursprungsantwort monoton: Body setzt
Header voraus, und kein Flag kann zurückgenommen werden. Eine Intervention
pausiert die Responseverarbeitung, bis der Aufrufer sein tatsächliches
`HostOutcome` mit `acknowledge_outcome` meldet. Denied und Redirected enthalten
den angewandten Status. Spätes LogOnly und Http1ConnectionAborted erhalten den
ursprünglichen sichtbaren Antwortstatus; die Annahme hängt weiterhin von der
Safe-/Strict-Konfiguration des Dienstes ab. MSE1 v1 besitzt keine Bestätigung
für einen HTTP/2-Stream-Reset.

`finish(self)` verbraucht den Besitzer und prüft FINISH gefolgt von DESTROY.
Erforderlich sind eine abgeschlossene Antwort oder eine bestätigte Intervention;
die ursprüngliche Transaktions-ID gilt bis FINISH, nach DESTROY muss sie leer
sein. Fehler bei Transport, Protokoll oder Remote-Verarbeitung sperren weitere
Kommandos. Drop eines unvollständigen Clients gibt nur dessen Transport frei;
Commit, Outcome oder erfolgreicher Abschluss werden nicht automatisch gesendet.

Beim erkannten Request-Body-Modus None sendet auch ein erlaubter Request
explizites EOS. Eine bereits durch BEGIN zurückgegebene Phase-2-Intervention
kann stattdessen `acknowledge_request_eos()` am Responsebesitzer verwenden,
wobei die Entscheidung ausstehend bleibt. Response-Body None besitzt in MSE1 v1
kein Capability-Bit: Aufrufer mit dieser Konfiguration senden Response-EOS ohne
Chunks. Bei deaktivierter Engine wird ausschließlich ein erfolgreiches
Request-EOS in der Verbindungsphase akzeptiert, und nur nach dem passenden
BEGIN in der Verbindungsphase.

Diese synchronen Clients stellen die Protokollschicht für die Rust-Migration
bereit. Transport und HTTP-Writer bleiben beim Aufrufer; die Clients wählen
keine Wasm-API und belegen keinen physischen Client-Verbindungsabbruch. Der
gepufferte Guest unten besitzt separat gebundene Hostbelege für Allow und
gepufferte Aktionen. Er führt Precommit-Interventionen aus;
Go-Middleware-Ersatz, Streaming-/Late-Action-Gleichwertigkeit und vollständige
Profilabnahme bleiben offen.

## Gepufferter WASI-Handoff-Gast

Das eigenständige Paket [`wasm-mse1-handoff`](wasm-mse1-handoff/Cargo.toml)
verbindet die Rust-Clients mit Callbacks von http-wasm-guest 1.2.0. Es verwendet
diese Crate mit `default-features = false`; native Runtime und SDK-Verarbeitung
bleiben im getrennten MSE1-Dienst. Das explizite `package.workspace` dieser Crate
benennt den bestehenden Root-Workspace beim Import durch den separaten
Guest-Workspace.

Mit installierter Standardbibliothek für `wasm32-wasip1` und externem
Targetverzeichnis bauen:

```sh
cargo build --manifest-path modsecurity-connectors/traefik/wasm-mse1-handoff/Cargo.toml \
  --target wasm32-wasip1 --bin modsecurity-traefik-wasm-mse1 --locked
```

Das Modul liegt als
`wasm32-wasip1/debug/modsecurity-traefik-wasm-mse1.wasm` unter dem gewählten
Targetverzeichnis. Die geschlossene Konfiguration verlangt nativen Socket und
tatsächlichen vertrauenswürdigen Listener-Endpunkt:

```json
{"unixPath":"/run/modsecurity/traefik-engine.sock","listenerAddress":"127.0.0.1","listenerPort":8080}
```

Das SDK liefert Methode, URI, Protokoll und Clientadresse. Die Listener-Identität
stammt aus dieser Konfiguration. Request- und Response-Pufferung sind Pflicht.
Der Requestcallback speichert die ursprüngliche Sitzung in seinem Kontext;
der Responsecallback verbraucht sie über Response-EOS und FINISH/DESTROY.
Jeder Austausch erneuert nach Origin-Wartezeit ein endliches I/O-Budget von
500 ms, während die ursprüngliche native Lebensdauer erhalten bleibt.

Der Adapter erhält Allow-/LogOnly-Bytes und führt natives P1/P2-Deny oder
Redirect vor dem Backendaufruf aus. P3/P4-Interventionen ersetzen die gepufferte
Origin-Antwort vor der Hostfreigabe. Er entfernt Origin-Header, setzt exakten
nativen Status und Redirect-Location und ersetzt den Body durch `request rejected\n`.
Erst nach Rückkehr dieser tatsächlichen SDK-Aufrufe sendet der ursprüngliche
MSE1-Owner OUTCOME und prüft FINISH/DESTROY. Request-Body-None behält sein explizites
Wire-EOS, wenn bereits BEGIN eine P2-Entscheidung liefert. Ein COMMIT der
ursprünglichen Antwort wird nicht gesendet. SDK-Abschluss beweist keine spätere
HTTP-Zustellung an den Client.

Betriebsfehler vor abgeschlossenem Hostaufruf liefern eine feste 502 und geben
den ursprünglichen Owner frei. Scheitert ein späterer MSE1-Bestätigungs- oder
Finalisierungsaustausch nach abgeschlossener SDK-Mutation, bleibt die vorbereitete
Interventionsantwort erhalten; native Normalbereinigung und Clientzustellung
werden nicht erfunden. Ein zweiter SDK-Body-Write würde anhängen und kann die erste
Mutation nicht zurücknehmen. Aufrufer ohne Hostwriter lehnen Interventionen
weiterhin ohne OUTCOME oder Finalisierung ab. Der Guest behält höchstens
64 KiB je Body und 48 KiB/128 kopierte Header; temporäre SDK-Allokationen und
die gepufferte Origin-Antwort des Hosts benötigen zusätzlichen Speicher.
Das sind keine Gesamtgrenzen für Guest- oder Host-Heap.

Tatsächliche Rust-Versionen 1.100.1 und 1.90.0 bestehen jeweils 26 portable
Adapter-/Sessiontests und frische WASI-Builds. Die Tests prüfen alle acht
P1-P4-Deny-/Redirect-Kombinationen, Hostcallback vor OUTCOME, Fehler ohne falsche
Finalisierung, NoBody-P2-EOS und LogOnly-Fortsetzung. Dies bleiben
Komponentenergebnisse; echte SDK-Callbacks und HTTP-Clientergebnisse benötigen
die separat gebundene Host-Lane. Die bestehende Stable/MSRV-CI-Matrix prüft auch dieses
eigenständige Paket nach den nativen Prüfungen.

### Historischer Hoststand nur für Allow

Getrennte tatsächliche Traefik-3.8.3-Läufe mit Guest-SDK 1.2.0 und nativem SDK
3.0.19 bestehen je drei HTTP-Ausführungen pro Compiler: insgesamt sechs
ursprüngliche native Transaktionen, 30 Originalevents und sechs normale
Cleanups. Der unveränderte Originalfall
`v3_request_headers_names_pass_no_match.yaml` läuft viermal, normal und mit
gemessenen Origin-Pausen von 750.285129 ms / 750.217218 ms. Zwei zusätzliche
Läufe mit nur in P1 gesetztem TX-Marker prüfen dessen Existenz und Wert 47 in
P3/P4. Alle sechs Antworten bestehen die Prüfungen auf erwarteten Status 200
und den exakten 24-Byte-Body.

Native Marker und geordnete Events stützen die Fortsetzung der ursprünglichen
Transaktion und ihres Zustands über die Callbacks. Ein FD, eine Verbindung und
ein BEGIN bleiben eine Folgerung aus eingefrorener Quelle plus diesen Läufen;
eine direkte Syscall-, Peer-PID- oder VM-Identitätsmessung fand nicht statt.
Dies ist der historische Hoststand für den gepufferten Allow-Pfad, ohne
Qualifikation von COMMIT/HostOutcome oder physischen Deny-/Redirect-/Late-Aktionen
des neuen Codes. Streaming und First-Byte-Semantik bleiben offen. Das SDK verlangt
weiter BufferRequest und BufferResponse; dieser begrenzte Guest ersetzt die
streamende Go-Middleware nicht vollständig.

Die Läufe binden Parent d11f3a92 / Framework 0c3e6f07 als Entwicklungskombination;
die aufgezeichnete Framework-Revision bleibt unverändert. Sie qualifizieren
weder ein sauberes Standardpaar noch einen verifizierten PR. Die System-PCRE-
Abhängigkeit des SDK bleibt außerhalb der Produktionsqualifikation mit einem
gemeinsamen Prefix. Die obigen Grenzen eigener Kopien sind keine gesamten
Heapgrenzen. Go-Middleware-Ersatz und vollständige Profilabnahme bleiben offen;
die Gesamtabnahme der Migration bleibt bei 0/10.

### Qualifizierte gepufferte Aktions-Hostläufe, 2026-12-28

Echte Läufe mit Traefik 3.8.3 / http-wasm-guest 1.2.0 / nativem SDK 3.0.19
bestehen an Parent `90690b9b2b40c1e8f1623506081e7c8ecf4af65a` / Framework
`d8fcacc189195f6019a91b274e0b33f9c64038b1`. Jeder physische Compiler, Rust
1.100.1 und 1.90.0, schließt 11 HTTP-Ausführungen, 11 ursprüngliche native
Transaktionen, 51 originale Common-Events und 11 normale Cleanups ab: gesamt
22/22/102/22. Dies sind elf zweimal ausgeführte Szenarien mit acht Aktionen je
Compiler. Sechs eindeutige Original-YAML-Definitionen ergeben vierzehn
Ausführungen; acht Ausführungen verwenden separate Zustands-/Redirect-Marker.
Originalregeln, IDs, Anfragen, Auditvorgaben und Erwartungen bleiben gleich.

Die tatsächlichen Clients erhalten Deny-Status 403 in P1-P4, ursprüngliches
P1-Redirect mit Status 302 und `https://no-crs.invalid/redirect` sowie
synthetisches P2/P3/P4-Redirect mit Status 307 und exakten Locations
`https://example.test/mse1/p2?q=%2f#fragment`,
`https://example.test/mse1/p3?q=%2f#fragment` und
`https://example.test/mse1/p4?q=%2f#fragment`. Jede Aktion liefert exakt
17 Bytes, `request rejected\n`; Allow erhält den erwarteten 24-Byte-Body.
P1/P2-Aktionen lösen null Origin-Anfragen aus; P3/P4 lösen eine aus und
bewahren die ursprünglichen Anfrageassertionen.

Natives `engine_decision` und die getrennten Hostberichte
`phase1_intervention` bis `phase4_intervention` bestehen unabhängig voneinander.
OUTCOME meldet die abgeschlossene SDK-Änderung der Antwort; tatsächlicher
Clientstatus, Location, Bodybytes und Origin-Aufrufe werden separat beobachtet.
Ein COMMIT der ursprünglichen Antwort wird nicht gesendet. In den P2-Aktionsbelegen
ist `body_bytes_inspected` trotz positivem `body_bytes_seen` null; Regelmatches
und tatsächliche Antworten bestehen, aber die Zähler belegen keine exakte
Anzahl inspizierter Bytes.

Vier Cargo-Artefaktbelege enthalten `fresh=false`: je ein neu kompilierter
nativer Dienst und WASM-Gast pro Compiler aus unabhängigen neuen Targets.
Alle 44 Engine-/Hostprozessgruppen enden ungezwungen mit Exitcode null;
Fixturethreads und eigene Sockets sind entfernt. Die unabhängige rein lesende
Ergebnisprüfung besteht. Der
[bestehende Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md)
erhält Produzentenidentitäten und die getrennten früheren Schema-/Parser-FAILs.

Verbindungs-/BEGIN-Kardinalität und Owner über beide Callbacks bleiben
Quell-plus-Lauf-Folgerungen ohne direkte FD-/Syscall-, Peer-PID- oder
VM-Identitätsbeobachtung. Die Runtime-Bindung hält die gewählte
Framework-Entwicklungskombination fest; spätere Readerheads erhalten keine neue
Hostqualifikation. BufferRequest und BufferResponse bleiben Pflicht. Grenzen
eigener Kopien sind keine gesamten Heapgrenzen; Streaming, First-Byte-Verhalten,
späte Aktionen, vollständiger Go-Ersatz und vollständige Profilabnahme bleiben
offen. Die Gesamtabnahme der Migration bleibt 0/10.
