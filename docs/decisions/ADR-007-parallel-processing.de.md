# ADR-007: Geordnete Transaktionen und begrenzte Parallelverarbeitung

**Sprache:** [English](ADR-007-parallel-processing.md) | Deutsch

## ID

ADR-007

## Status

accepted

## Date

2026-12-22

## Context

Dies akzeptiert die Zielarchitektur; die projektweite Mehrkern-Implementierung
bleibt unvollständig.

Unabhängige Transaktionen sollen mehrere CPU-Kerne nutzen, während P1–P5 je
Transaktion strikt geordnet bleiben. Native Host-Event-Loops und Worker-Modelle
bleiben maßgeblich. Externe Dienste benötigen begrenzte Zulassung, Warteschlangen,
Worker, Speicher und Lebenszeiten.

Der frühere Text vermischte ein SharedEngine-Zielmodell mit implementierten
Send/Sync-Garantien und beschrieb den RwLock als Serialisierung aller Aufrufe.
Er behauptete einen noch nicht implementierten konfigurierbaren Worker-Pool und
verwarf Rayon anhand einer unbelegten Aussage zur CPU-Last der Regelauswertung.

## Aktuelle Implementierung

- Engine, RuleSet und Transaction in `modsecurity-rs` sind `!Send`/`!Sync`.
  Anlegen, Ändern und Cleanup von Engine/Regeln nehmen die prozessweite Schreibsperre;
  Transaktionsaufrufe nehmen die Lesesperre. Diese serialisiert unabhängige
  Transaktionsaufrufe nicht grundsätzlich.
- Externe Dienste halten standardmäßig native Handles auf einem Besitzerthread.
  Tokio übernimmt asynchrone Netzwerkverarbeitung; das liefert allein keine
  parallele native Engine-Auswertung auf mehreren CPU-Kernen.
- Die native Anbindung hält eine Prozessbesitz-Reservierung bis zum Ende des
  nativen Engine-Cleanup. Dies ist von der Transaktionssynchronisierung getrennt
  und zertifiziert keine fremde direkte Nutzung der unteren FFI.
- `LoadedEngine` besitzt keine ungeprüften Send/Sync-Zusicherungen mehr.
  Compile-fail-Doctests erhalten die Thread-Bindung. NativeOps teilt ein Rc-
  besessenes Exemplar nur auf dem Besitzerthread und hält die Prozessreservierung
  bis zum letzten Engine-Cleanup; Regelsätze bleiben getrennt besessen.
- Natives NGINX nutzt geforkte Host-Worker und deren Event-Loop. Rc/self_cell
  binden Requests an ihre Runtime; Weak-Referenzen unterstützen Reload-Generationen.
  Zwei echte Worker, parallele H1-Requests und Wechsel/Drain werden in der
  begrenzten Host-Lane geprüft; breite Last-/MPM-/All-Profil-Abnahme bleibt offen.
- Core-Runtime-Methoden verlangen exklusiven veränderlichen Transaktionszugriff
  und prüfen Phasenübergänge. Companion-Sitzungen besitzen lebende Transaktionen.
  Registry-Sperren schützen Zulassungs-/Besitzmetadaten; native Callbacks und
  Cleanup laufen außerhalb. Pending und aktive Reservierungen teilen ein
  begrenztes Gesamtbudget.

## Direkter Envoy-Prozess-Pool als Pilot, 2026-12-24

Direktes `engvoyext_proc` hat jetzt einen ausdrücklich gewählten Prozess-Pool.
Jedes Kind führt dasselbe Programm aus, initialisiert seine ursprüngliche native
Runtime über modsecurity-rs und hält sämtliche Phasen eines Streams bei diesem
Besitzer. Das Frontend enthält Kanäle und Zulassungsmetadaten und initialisiert
keine native Runtime. Eine SDK-Abbildung im Frontend allein belegt keine
Ausführung im Kind. Vorhandener RwLock, Prozessbesitz-Reservierung und native
`!Send`-/`!Sync`-Verträge bleiben erhalten. Host-Worker von NGINX/Apache bleiben
maßgeblich.

| Betreiberoption | Implementiertes Verhalten |
| --- | --- |
| `ENGVOYEXT_PROC_ENGINE_WORKERS` | Ohne Angabe bleibt der bisherige einzelne Besitzer. Ausdrückliches `auto` erkennt verfügbare CPUs mit Rückfall auf einen Worker; eine genaue Anzahl liegt innerhalb 1..=128 und des Budgets aktiver Streams. |
| `ENGVOYEXT_PROC_ENGINE_SOCKET_DIR` | Erforderliches unbenutztes absolutes Verzeichnis, mit Modus0700 unter geschützten kanonischen Vorfahren angelegt. Bestehende Pfade werden abgewiesen. Jeder Kind-Socket mit Modus0600 prüft auf beiden Seiten exakte Kernel-PID/UID/GID. |
| `ENGVOYEXT_PROC_WORKER_BUFFER_BYTES` | Gesamtbudget ausdrücklicher Relay-Drahtrahmen-Reservierungen; standardmäßig acht maximale Nachrichten je aktivem Stream. Jeder zugelassene Stream reserviert acht maximale Nachrichten. Worker-Anteile runden die Summe niemals auf. Der Zähler misst weder native Heaps noch gRPC-Transportpuffer oder Protokoll-Allokationsaufwand. |
| `ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS` | Schonfrist je Frontend-/Relay-/Kind-Drain-Stufe, standardmäßig 10000, Bereich 1..=300000. Fristverletzung führt zu begrenzter abnormaler Beendigung/Reap und fehlgeschlagenem Dienstende. |
| `ENGVOYEXT_PROC_WORKER_STALL_MS` | Gesundheitsfrist des nativen Besitzers, standardmäßig 30000, Bereich 1..=300000. Ein payloadfreies begrenztes Besitzer-Postfach liefert die Bestätigung. Ein hängender isolierter Besitzer endet abnormal; natives P5 wird nicht erfunden. |

Der Supervisor lässt vor geprüfter Kind-Bereitschaft keinen Stream zu, weist
eine feste Generation zu, erhält geordnete Protobuf-Nachrichten, begrenzt aktive
Streams und verweigert erschöpfte Kapazität vor der Weiterleitung. Frontend-
Metadaten können die private Gesundheitsoperation des Kinds nicht auswählen.
EOF an der vom Parent gehaltenen Kind-Standardeingabe fordert Drain an und
deckt auch das Ende des Parents ab. Startfehler schließen/reapen bereits
erzeugte Kinder. Ein unerwartet beendetes oder nicht antwortendes Kind stoppt die
Pool-Zulassung und beendet den Dienst; automatischer Neustart und Reload sind
in diesem Piloten nicht implementiert.

Relay-Tasks sind über tokio-util TaskTracker/CancellationToken besessen und
werden vor Kind-Shutdown abgebrochen/abgewartet, auch wenn ein Client keine
Antworten mehr liest. Eine kurze gemeinsame Registrierungssperre schließt
Zulassung und Task-Tracker atomar; unter ihr laufen kein Await, Payload-Decoding
oder nativer Callback. Die begrenzte Antwortqueue hält ihre Byte-Reservierung
bis zur Freigabe. Ein fehlendes ausdrückliches Ende wird als gRPC-Fehler
behandelt. Ein eigener Test prüft diesen Fehlerpfad und den Queue-Besitz.
Ein lebender P1-Stream nach Ablauf der Frontend-Schonfrist wird nun abgebrochen,
mit echtem nativen Cleanup und sauber beendeten gesunden Kindern; der abgelaufene
Frontend-Drain meldet weiterhin Fehler. Kinder behalten Dienst-UID/GID; diese
Lebenszeit-/Hängeisolation ist keine Privilegien-Sandbox.

Jedes Core-Ereignisziel wird zu
`<event_path>.worker-<slot>-<pid>`, damit unabhängige Besitzer unabhängige
Vorgängerketten behalten. Basis-Ereignisdatei und Betreiberkonfiguration werden
nicht umgeschrieben. Gewöhnliche Prüfungen privater Dateien/Pfade gelten weiter.
Worker-übergreifende Audit-Ziele, Collections und vollständige native
Speicherbilanz benötigen eigene Abnahme; Relay-Reservierungen zertifizieren sie
nicht.

Das gemeinsame Native-Engine-Modul liefert geprüfte Anzahlen, konservative
Transaktions-/Byte-Anteile, nicht klonbare feste Leases, getrennte besessene
Byte-Reservierungen und Generations-/Gesundheits-/Drain-Metadaten. Unter seinem
Metadaten-Mutex laufen weder native Handles noch Payloads, Callbacks oder
Prozessstarter. Ein abgegebener Lease belegt kein natives P5. Reservierte Bytes
können ihn überleben und verhindern vorzeitige Wiederverwendung einer Generation.

Sieben Dienst-/Prozess-Tests mit echtem SDK bestehen auf Stable 1.100.1 und
tatsächlichem Rust 1.90: zwei getrennte native Kind-PIDs über eine Frontend-
HTTP/2-Verbindung, feste lebende Transaktionen/P1-P4 und Cleanup, echte P1-/P2-
Sperren, aktive/Relay-Budgetverweigerung, Fremdprozess-/private-Health-Spoof-
Ablehnung, normaler Drain, Beendigung ausgefallener/angehaltener Kinder und
ungültige Starts/Pfade/Optionen. Acht gemeinsame Metadaten-Tests und ein
Ereignispartitionierungs-Konfigurationstest bestehen ebenfalls. Ein angehaltenes
inaktives Kind erzeugt keine erfundene Transaktion/Cleanup. Dies sind native
Diensttests, kein echter Envoy-Host-Benchmark oder Beweis gleichzeitiger nativer
CPU-Ausführung. Vollständige Workspace-Ergebnisse stehen im bestehenden Change
Record.

An diesem Pilotstand verweigerte Composite-/ext_authz-Pool den Start bis zur
Companion-/Token-Zuordnung. Die datierten Fortsetzungen unten aktualisieren diesen
Umfang. Andere externe Dienste, native Host-MPMs,
1/2/4/CPU-Anzahl-Leistung, p50/p95/p99, Langzeitspeicher, Reload, breite Fehler-/
Fuzz-/Mutationstests und vollständige ursprüngliche Profilabnahme bleiben offen.
Eine projektweite Mehrkern- oder Produktionsabnahme wird nicht behauptet.

## Isolierter Composite-Besitzer, 2026-12-28

Am Stand 2026-12-28 nahm ausdrückliches Composite-gRPC genau einen Prozess-Worker
an. Beide öffentlichen Einstiege nutzen den gemeinsamen Bootstrap und leiten Autorisierung
und den ausschließlich für Antworten zuständigen ext_proc-Beobachter an dasselbe
authentifizierte Kind weiter. Dessen vorhandene Runtime und CompanionRegistry
halten die ursprüngliche native Transaktion. Das Frontend enthält RPC-Zulassung
und Transportzustand; native Handles und Core-Zulassung bleiben über Übergabe,
Übernahme und Cleanup/Ablauf beim Besitzer im Kind.

Ein abgeschlossener Autorisierungs-RPC gibt keine ausstehende native Transaktion
frei. Getrennte globale RPC-/Drahtreservierungen liegen vor der Protobuf-
Decodierung und folgen öffentlichen/privaten Bodies, nachverfolgter Relay-Arbeit und dem
Besitz ausgehender Daten. Diese Zähler messen keine decodierten Protobuf-
Objektheaps, nativen Speicher oder Gesamt-RSS. Öffentliche gRPC-Verbindungen haben
ein endliches Alter aus konfigurierter maximaler Streamlebensdauer plus Worker-
Shutdown-Frist, auch wenn ein Peer keine Antworten mehr liest.

Composite reserviert acht Drahtplätze mit jeweils
`max_message + 5 + 32 KiB + 1 MiB`, einschließlich konservativer Framing-/Codec-
und bestehender HTTP/2-Sendepufferanteile. Dies unterscheidet sich von den acht
maximalen Nachrichtenplätzen des direkten Piloten. Ausgegebene Datenframes
halten ihre Reservierung auch über das Body-EOS hinaus.

An diesem Stand wurden Composite-Anzahlen über eins abgewiesen, auch `auto`,
wenn seine normale Auflösung über eins lag. Die datierte Fortsetzung unten ersetzt
diese Startbeschränkung. Es gibt keinen stillen Singleton-Rückfall. HTTP-
Autorisierung mit Pool bleibt vor Listener-/Native-Start abgewiesen; der bisherige
HTTP-Modus ohne Pool bleibt verfügbar. HTTP-Pool-Routing, automatischer Ersatz/
Reload und vollständige Host-/Profilabnahme bleiben erforderliche Arbeit.

### Finanzierte Composite-gRPC-Pools, 2026-12-29

Der aktuelle Code unterstützt finanzierte ausdrückliche Mehrworker-Pools und
erhält `ENGVOYEXT_PROC_ENGINE_WORKERS=1` sowie den bestehenden Besitzerpfad ohne
`ENGVOYEXT_PROC_ENGINE_WORKERS`. `auto` nutzt seine tatsächliche CPU-/Stream-
Auflösung und muss diese exakte Anzahl finanzieren; ein Ergebnis über eins ist
nicht pauschal verboten, hat in den ausdrücklichen N=2-Belegen aber keine
Runtimequalifikation. Die
[Connector-README](../../modsecurity-connectors/engvoyext_proc/README.de.md)
enthält das bestehende Konfigurations-/CLI-Beispiel und die Drahtbilanz.

P/T werden auf das globale Aktivbudget geklemmt; konservative Pi/Ti/Ai/Bi-Anteile
summieren sich zu den jeweiligen globalen Grenzen. Fehlende positive Companion-
Anteile oder ein Workerbyteanteil unter einem begrenzten RPC werden vor dem
Start abgewiesen. Das Frontend hält Kanäle und Routing-/IO-Zustand; ursprünglicher
nativer Besitzer, Einmalübernahme-Register, TTL und Cleanup bleiben je Kind.
Erfolgreiche Autorisierung ergänzt kanonische Dezimalstrings
`pool_slot`/`pool_generation` in `envoy.filters.http.ext_authz` neben unverändertem
`lease` und numerischem Protobuf-`version`-Wert `1`. Die Generation stammt von
`mark_ready` für den tatsächlichen Slot. Weder Token-Besitzersuche noch Retry oder
Broadcast findet statt.

Der erste Beobachterframe wird nach nachverfolgter Registrierung/globaler
IO-Reservierung innerhalb der ursprünglichen/Idle-Deadline gelesen und ohne
verlängerte Lebensdauer einmal an das gewählte Kind weitergereicht. Native TX-
Plätze bleiben von globalen/Worker-Drahtplätzen getrennt, die vorhandene Bodies/
Frames halten; keiner belegt native Heaps/RSS. Unter dem kurzen Registrierungsmutex
wird kein Await gehalten.

Der Source-v3-Snapshot
`ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`
hat drei bestandene Stable-1.100.1-/SDK-3.0.19-Pooltests: 8 ursprüngliche TX,
39 FNV-Events, 8 normale P5 und sechs Kindidentitäten. Mit 36 ausgewählten
Regressionen (18 Library/10 Singleton/8 Direct) bestehen 39 verschiedene
gewählte Stable-Tests; Clippy `-D warnings` besteht. Physisches Rust 1.90.0
besteht dieselben 39 gewählten Fälle auf Source-v3: Compile 108.490 s
(0 fresh/101 rebuilt), danach Clippy `-D warnings` in 80.626 s ohne Diagnose.
Stable39 plus MSRV39 bedeutet 78 Ausführungen von 39 Definitionen; drei SDK-
Poolfälle je Compiler bleiben von den 36 Regressionsdefinitionen getrennt.
Coverage ist **NOT_RUN**. Historische Envoy-1.40.2-Hostergebnisse behalten ihre
Quellen-/Artefaktidentität;
diese Tests ergänzen keine Proxyhost-/Vollprofil- oder gemessene Mehrkernabnahme.
Der bestehende Change Record erhält ursprüngliche RED-/FAILs und exakte Belege.
Es wird kein unveröffentlichter Featurecommit unterstellt.

## Entscheidung

RwLock und expliziten Besitz erhalten. Schutz nicht für höheren Durchsatz
entfernen. Vor dem Teilen von Engine-Zustand zwischen Worker-Threads ist eine
geprüfte FFI-Abstraktion mit eingefrorenen Regeln, eindeutigen Lebenszeit-/Teardown-
Garantien und ohne ungeprüfte Send/Sync-Zusicherungen erforderlich. Jede Transaktion
behält einen Besitzer und sequenzielle Phasen. Tokio nicht in native Host-Module
erzwingen.

Für externe Dienste einen konfigurierbaren begrenzten Engine-Worker-Pool,
begrenzte Warteschlangen, Backpressure, Überlastverweigerung und deterministischen
Abbruch, Drain und Shutdown implementieren. Standards aus CPU-/Speicherangebot
und Messungen ableiten; diese ADR bewirbt keine unimplementierte Umgebungsoption.

Tokio für geeignete asynchrone I/O verwenden. Rayon einsetzen, wenn ein konkreter
unabhängiger CPU-Schritt davon profitiert. crossbeam, parking_lot, dashmap,
arc-swap und weitere Synchronisationsbibliotheken benötigen einen konkreten
Bedarf und Messungen. Eine dominierende Sperre ist bisher nicht nachgewiesen.

## Alternativen

Unbegrenzte Task-/Thread-Erzeugung, parallele Phasen derselben Transaktion,
geleakte `'static`-Engines, entfernte Synchronisation und ungeprüfte Thread-Traits
werden verworfen. Eine neue Abhängigkeit oder Pool-Dokumentation implementiert
keinen Worker-Pool.

## Konsequenzen

Der aktuelle Code erfüllt die projektweite Mehrkernarchitektur noch nicht
vollständig. Native MPM-/Worker-Kompatibilität, Audit-Verhalten, Collections,
Body-Parser, Reload-Generationen und Teardown unter Last bleiben zu prüfen.

## Sicherheitsauswirkung

Eine verwaltete native Engine über alle abhängigen Regeln/Transaktionen erhalten.
Ablauf, Abbruch und Besitzfreigabe dürfen nicht mit aktiven Callbacks konkurrieren.
Unbekannte Capability oder erschöpfte Kapazität dürfen kein Allow werden.
Payloadfreie Diagnosen und beobachtete Host-Ergebnisse bleiben von Regelabsichten
getrennt.

## Test- und Evidence-Auswirkung

Aktuelle gezielte Tests prüfen Runtime-Phasen, einmalige Leases, Pending-/Gesamtgrenzen,
Ablauf vor/nach einer Operation, Abbruch und Shutdown. Native Tests prüfen echte
P1–P4-Entscheidungen und Companion-Wiederverwendung. Das belegt weder Mehrkern-
Durchsatz noch sämtliche Host-Integrationen. Loom, gemessene Sperrkonkurrenz,
Worker-Benchmarks, p50/p95/p99, Überlast- und Langzeit-Speichertests bleiben
offene Anforderungen, keine bestehenden PASS-Ergebnisse.

## Betroffene Dokumentation

Lokaler Migrationsplan, Fortschrittsprotokoll und zweisprachige Architektur-/
Connector-Dokumentation verfolgen Implementierung und ausstehende Validierung.

Apache-Nachtrag: Der native Kandidat verwendet Preforks getrennte Prozesse,
jeweils mit threadgebundenem Rc-/self_cell-Zustand. Zwei echte unprivilegierte
Worker, parallele H1-Anfragen, Austausch/Drain und Cleanup wurden beobachtet.
Worker/Event werden noch ausdrücklich beim Start abgewiesen. Dieses begrenzte
Paket ist keine Thread-MPM-, Last- oder projektweite Mehrkern-Abnahme.

Directory-/Location-Policies verwenden dieselbe Engine im Besitzerthread über
vorbereitete Fragmente. Jeder wirksame Request besitzt sein gemergtes Ruleset bis
zum APR-Cleanup; die Weak-Scope-Registry entfernt abgelaufene Einträge und hält
keinen dynamischen Ruleset-Cache. Nur Event-Deskriptoren/-Mutexe werden über Arc
geteilt. Native Engine-, Ruleset- und Transaktionshandles erhalten ihre bisherigen
Nicht-Send-/Nicht-Sync-Grenzen.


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

Frühere Apache-Worker-/Event-Startablehnungen in diesem ADR sind historische Aussagen; die separat dokumentierten Apache-Ergebnisse behalten ihre eigenen Quellpaare. Dieser Nachtrag qualifiziert keinen neuen Apache-Hostfall.
