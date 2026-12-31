# Natives Rust-NGINX-Modul

**Sprache:** [English](README.md) | Deutsch

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

Die Crate implementiert ein natives HTTP-Modul mit offiziellen `ngx`-Bindings,
gemeinsamer Core-Runtime und `modsecurity-rs`. Die begrenzte H1-Lane hat das echte
Modul geladen sowie Regelentscheidungen, Worker-Wechsel und Cleanup geprüft.
Vollständige Host-/Profilabnahme und Produktionsreife bleiben offen. Der erhaltene
C-Connector bleibt Differentialreferenz.

## Gegen den ausgewählten Host bauen

Der Workspace verwendet `ngx` 0.5.1 und bindet `nginx-sys` an den offiziellen
ngx-rust-Commit `1070e741708843c0b1c8fa740df7abf4e0c89e3f`. Dessen Generator
bindgen 0.73.2 bildet die geprüften NGINX-Request-Bitfelder korrekt ab,
einschließlich der Stock-Konfigurationen unten und der früheren kanonischen
1.31.8-Konfiguration. Das Modul-ABI muss tatsächlichen Host-Quellen, generierten Headern,
Konfigurationsflags und Patches entsprechen. Versionsstring und `--with-compat`
allein belegen dies nicht.

Vorhandenes externes SDK über `MODSECURITY_INCLUDE_DIR` und `MODSECURITY_LIB_DIR`
auswählen; aktuell wird das unveränderte offizielle GitHub-Release libModSecurity
v3.0.19 geprüft. Das API-Minimum des Wrappers bleibt 3.0.18. Externe
`CARGO_TARGET_DIR`, `NGINX_SOURCE_DIR` und `NGINX_BUILD_DIR` setzen:

```sh
cargo build --locked -p modsecurity-connector-nginx
```

Das Build-Verzeichnis muss `Makefile` und generierte Header des gewählten Hosts
enthalten. Ergebnis ist `debug/libmodsecurity_connector_nginx.so` unterhalb des
Cargo-Targets. Unterschiedliche ABI-Konfigurationen erhalten getrennte Targets.
Cargo, C-Toolchain, make, pkg-config, clang/libclang und Host-Buildvoraussetzungen
über den genehmigten Umgebungsworkflow bereitstellen. `LIBCLANG_PATH` wählt bei
Bedarf ein vorhandenes libclang aus.

Ohne ausdrückliche Quell-/Build-Verzeichnisse stellt der Vendored-Build NGINX
1.30.4 für Tests/CI bereit. Das ist ein eigener Host-Build ohne Deployment-ABI-
Garantie. Die Crate exportiert den echten Deskriptor `ngx_http_modsecurity_module`
und NGINX-Modulnamen/-Reihenfolgetabellen. Ein C-Implementierungsshim entfällt.

## Konfiguration

Erzeugte Bibliothek mit NGINX `load_module` laden. Diese Direktiven gelten in
`http`, `server` oder `location`:

| Direktive | Aktuelles Verhalten |
| --- | --- |
| `modsecurity on\|off` | Ausdrückliches Kind-`off` bleibt trotz Parent-`on` erhalten; Standard off. |
| `modsecurity_rules 'inline rules'` | Wiederholbare geordnete Inline-Quelle. |
| `modsecurity_rules_file path` | Wiederholbare lokale Datei relativ zum NGINX-Konfigurationspräfix. Geerbte Quellen stehen vor Kind-Quellen. |
| `modsecurity_rules_remote key url` | Abgewiesen; kein implizites Netzwerk-Regelladen. |
| `modsecurity_transaction_id value` | Durch Core validierte literale ID; dynamische `$variable`-Ausdrücke werden in diesem Stand ausdrücklich abgewiesen. Standard-IDs enthalten Worker-PID und Worker-lokalen Zähler. |
| `modsecurity_phase4_mode off\|safe\|strict` | Standard off wählt bisherigen Late-Handling-Pfad und erhält konfigurierte Engine-Body-Inspektion. Safe darf eine geeignete committed P4-Regelantwort fortsetzen; Strict stoppt diese Ausgabe. |
| `modsecurity_request_body_mode none\|buffered\|streaming` | Engine-Requestbody-Modus; Standard streaming. |
| `modsecurity_response_body_mode none\|buffered\|streaming` | Engine-Responsebody-Modus; buffered hält Header bis EOS zurück. |
| `modsecurity_response_spool_dir path` | Für buffered erforderliches Worker-eigenes privates0700-Verzeichnis. |
| `modsecurity_response_capture_limit bytes` | Für buffered erforderliches dezimales Bytelimit1–8388608; zusätzlich64MiB Workerreserve. |
| `modsecurity_phase4_log path` | Gemeinsame Core-JSONL-Ereignisse, vom Master privat geöffnet. |
| `modsecurity_event_run_id token` | Optionale vertrauenswürdige Launcher-/Konfigurations-ID, durch Core validiert; keine Übernahme aus Client-Headern. |
| `modsecurity_engine_call_budget_ms number` | 0 deaktiviert; maximal 600000. Messung nach synchroner Rückkehr einschließlich Core-Verwaltung. Keine harte Unterbrechung; genaue bisherige Timing-Parität bleibt offen. |
| `modsecurity_use_error_log on\|off` | Core-/Engine-Fehlerlog-Policy; Standard on. |

Aktive Scopes benötigen Regeln. Doppelte skalare Direktiven, leere/NUL-haltige
Werte, ungültige Modi und nicht unterstützte dynamische IDs lassen die
Konfiguration scheitern. Private Regeln/Ereignisse werden vor Fork und
Rechtewechsel geöffnet; Worker öffnen sie nicht erneut. Ein Konfigurationstest
bleibt von tatsächlicher Host-Ausführung getrennt.

## Gepufferte Antworten: integrierter Qualifikationsstand

Die gepufferte Antwortverarbeitung ist für die Qualifikation integriert.
`modsecurity_response_body_mode buffered` benötigt ein ausdrückliches,
Worker-eigenes0700-Verzeichnis `modsecurity_response_spool_dir` und das dezimale
Bytelimit `modsecurity_response_capture_limit` zwischen1 und8388608. Standard
bleibt Streaming. Die Erfassung besitzt eine anonyme begrenzte Spooldatei bis
zum Request-Cleanup; Header bleiben bis zum Engine-EOS zurückgehalten. Erlaubte
Originalantworten werden genau einmal wiedergegeben, abgelehnte vor Commit
ersetzt. P4 ohne Body verwendet reine Headerausgabe. Close im Bodyfilter nutzt
den Fehler-Kontrollwert seines Aufrufers; im Headerfilter bleibt444 erhalten.
Ausstehende erzeugte Ausgabe lässt nur leere Drains zu.

Die privaten Regressionen der Ausgaberouten bestehen nach echtem Verhaltens-RED
27 identische Tests auf physischem Rust1.90.0 und1.100.1. Die integrierten Dateien
bestehen außerdem die Formatprüfung mit1.90.

Der qualifizierte Stable-Checkpoint verwendet Parent
`1064c09d57a9bff3aadb779c19247e619bf56c72` und Framework
`9e7ff47907235a625252c8d49d4c35175318943f`, unveränderten Stock-NGINX
`1.31.11`/H3, SDK `3.0.19` und physisches Rust `1.100.1`. Der vollständige normale
Paket-/FFI-Build besteht; alle 36 Libtests bestehen mit 0 failed/ignored/filtered,
und Clippy aller Targets besteht mit `-D warnings`. Modul
`682bcb6965ba43f28388ef3edd100dd24656fa3b3b9745354e6c0b042415b4ab`
bleibt nach der Qualifikation unverändert.

Ergebnis `nginx-buffered-stable-resume-v1/result.json` (`4ceff5c9`) und unabhängiges
`independent-qualified-review-v1.json` (`be2a21ac`, 53 checks/0 findings) halten diesen
Checkpoint fest. Das neue
`productions/nginx-1.31.11-rust-1.100.1-BUILD-REVIEW.json` (`fbae259d`) besteht den
gewöhnlichen Framework-Consumer `select_artifacts` mit 26 Inputs ohne Neubuild.
Der historische DRAFT, initiale STOP und 58 Produktkeeper bleiben unverändert.

Die spätere Framework-Startkorrektur erhält alle 35 bestehenden Katalogtests,
15 Originalphasentests und 5 neuen Startregressionen; der integrierte 55-Test-Lauf
und Ruff bestehen. Das ändert die aufgezeichnete Quellidentität des Builds nicht.
Das MSRV-Ergebnis `c1f82228` besteht den vollständigen normalen Paket-/FFI-Build
mit physischem Rust `1.90.0`, alle 36 ungefilterten Libtests mit
0 failed/ignored/filtered und Clippy aller Targets mit `-D warnings`. Sein Modul ist
`ab99bb9c3a4ccbc3077926126f3477d4a2a21da89c744f68a7a4ed4ce4314d21`.
Der unabhängige Datenreview `d54902f5` umfasst 15 Gruppen und bleibt ein Teilreview.
Root schloss seine sieben Restgruppen in
`root-completed-qualified-review-v1.json` ab; ein unabhängiger Gesamt-PASS wird
nicht behauptet. Der MSRV-PASS-BuildReview `16defc2c` besteht den tatsächlichen
gewöhnlichen Consumer.

Der tatsächliche H1-Originalfalllauf verwendet Parent
`e6f4249c3bd1b8cad53c5eeaccbfe56ac922e0e5` und Framework
`95b29e1945740bf0d96f0948dba54f9ae12d1da8`. Jeder Compiler führt vier normale
CLI-Lanes mit fünf unveränderten Deny-Originalen aus: P1-Paar und P2/P3/P4.
Zusammen sind das acht CLI-Läufe, 10 Transaktionen, 42 Events, 10 normale
P5-Cleanups und vier Origin-Requests; HTTP- und native Readiness-Transaktionen
sind jeweils 0. Jede Cleanupgruppe endet mit 0 PIDs. Ergebnis `f810d043` und
unabhängiger gespeicherter Hostreview `f0c430fe` bestehen; die Compilerergebnisse
behalten getrennt Stable `0382161d` und MSRV `d60d1fe9` als Identität.

Der neue H3-Lauf mit Parent `2b82f642` / Framework `a24fa31a` besteht auf
beiden physischen Compilern mit den unveränderten qualifizierten Modulen:
zwei normale CLI-Läufe,42 HTTP-Fälle,40 native Transaktionen,192 Events und
40 normale P5-Cleanups. Buffered-Allow liefert jeweils exakt18 Bodybytes mit
Digest `c09c17ba`; ursprünglicher Worker-/Transaktionsowner bleibt über Precommit-
P4/EOS und P5 erhalten. Ergebnis `53551cd9` und unabhängiger gespeicherter
Datenreview `920d67dc` bestehen. Initiale und neu geladene Worker nutzen65534;
Cleanup ist ungezwungen mit0 verbliebenen Host-PIDs. Der erste Preflight-BLOCKED77
`26a3602e` bleibt erhalten. Genau ein öffentliches www chmod0755 korrigiert
Umask0077 nach echtem RED/GREEN und101 bestandenen Lanetests.
Die neuen H2-Läufe mit Parent `dd3f2899` / Framework `6a373347` bestehen auf
beiden Compilern: zwei normale CLI-Läufe,36 HTTP-Fälle,34 native Transaktionen,
162 Events und34 normale P5-Cleanups. Initial-/Reload-TLS1.3/h2-Wiredaten, echte
Strict-/Default-Off-Resets, HEAD, parallele/Folgeanfragen und Originalowner bestehen.
Ergebnis `03f8e073` und unabhängiger gespeicherter Datenreview `c95b5d01` bestehen.
Artefakte, Worker-UID/GID65534, Mappings und vollständiges ungezwungenes Cleanup
sind geprüft; alle früheren H3-Belege bleiben unverändert. Diese H2-Lane liefert
keinen zusätzlichen Buffered-Allow-Nachweis. Weitere Profil- und Altcodeablöse-
kriterien bleiben offen; vollständige Abnahme bleibt `IN_PROGRESS`, `0/9`.
Quellabschluss bleibt `321+127/full448`. Rohdaten, STOPs,58 Keeper und Teilreviews
bleiben erhalten. Das stillgelegte Stable-Target darf nie wieder Compilerziel
werden. Frühere Hostresultate behalten ihre eigene Quell-/Artefaktidentität.

## Besitz und Phasen

Die Host-Event-Loop bleibt maßgeblich; das Modul erzeugt weder Tokio-Runtime noch
zusätzliche Engine-Threads. Der Master bereitet getrennte Policies mit gemeinsamem
threadgebundenem Native-Exemplar vor. Jeder geforkte Worker besitzt seine Runtime-
Referenzen; Reload-Generationen nutzen schwachen Besitz ohne Lebenszeitverlängerung
einer freigegebenen Engine. `LoadedEngine` besitzt keine ungeprüften Send/Sync-
Implementierungen. Core und Native-Bridge verbieten eigenen Unsafe-Code.

NGINX-Pools besitzen Konfigurationswerte und genau einen Cleanup je Request-
Kontext. `self_cell` bindet eine besessene Runtime-Referenz an die geliehene
Transaktion. Interne Redirects finden den Kontext über die Request-Identität;
ein Subrequest übernimmt trotz gemeinsamem Pool keinen Parent-Kontext.

P1 läuft in Preaccess; P2 folgt dem asynchronen Body-Reader. Speicherpuffer werden
geliehen, vorhandene Dateideskriptoren dupliziert und in begrenzten gelöschten
Chunks gelesen; Host-Offsets bleiben unverändert. Header-/Body-Filter führen
P3/P4 aus und beobachten EOS/Commitment. P5/Finalisierung laufen einmal über
die gemeinsame Runtime, danach folgt nativer Cleanup.

Safe-Fortsetzung verlangt die exakte Core-Prüfung von Regel, Phasen und Commitment.
Die beobachtete Host-Aktion erfasst akzeptierte Ausgabe und `log_only`; sie
behauptet keine Client-Bestätigung. Stricts Engine-Entscheidung und verkürzte
Client-Antwort bleiben getrennte Nachweise; ein unbeobachtetes Reset-/Abort-
Ereignis wird nicht erfunden. Ein Fehler nach P3 gibt den abgewiesenen Body
nicht bei einem späteren Filteraufruf erneut frei.

Vor dem Commit von HTTP/3-Response-Headern bereinigt eine terminale P3-Entscheidung
die bisherigen Header, wendet danach Status und gegebenenfalls Redirect-Location
an und gibt den positiven Status an den Stock-Content-/Upstream-Aufrufer zurück.
Diese Aufrufer stoppen den ursprünglichen Body; die normale Finalisierung der
Spezialantwort kann die lokale Antwort abschließen. HTTP/1 und HTTP/2 behalten
die Filter-Finalize-API; spätes Strict bleibt unverändert. Der erste echte H3-Lauf
behält seinen P3-Resetfehler; die vier korrigierten quellengebundenen
Hostergebnisse sind unten festgehalten.

## Prüfung und ausstehende Abnahme

Im separaten Framework prüft `connector_native_tests/nginx_native.py` Preflight
im tatsächlichen Kontext, echtes DSO-Laden, H1-Requests, Worker-Identitäten vor/nach
Reload, erneute Quellen-/Artefakt-/Eingabebindungen und begrenzten Prozess-Cleanup.
Common-Ereignishashes/-Vorgänger, geordnete Phasen, EOS und genau ein erfolgreicher
Logging-/Cleanup-Abschluss je Transaktion werden validiert. Der [aktuelle Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md)
nennt den genauen geprüften Quell-/Host-Stand. Das Framework-Gitlink in Parent wird
nur über den eigenen Update-Workflow aktualisiert.

Vollständige C-Differentialparität, alle unterstützten Versionen/Konfigurationen,
Subrequests, HTTP/1.0 ohne Host, Unix-Listener, Kompression, H2/H3, Trailer,
große Bodies/Limit-Parität, Fehler-/Cancel-/Timeout-Pfade, vollständige Strict-
Transportmetadaten, Sanitizer, Fuzzing, Langzeitlast und Ressourcenmessungen
bleiben erforderlich. Dieses Paket entfernt keine C-Referenz.

## Aktuelle Stock-Host-Matrix, 2026-12-24

Die [offizielle Downloadseite](https://nginx.org/en/download.html) nennt an diesem
Datum1.31.11 als Mainline und1.30.9 als Stable. Exakte offizielle Release-Archive
wurden gegen GitHub-Assetgröße/SHA256 geprüft, sicher entpackt und ohne Änderung
ursprünglicher Quelldateien gebaut. Generierte Makefiles und externe Build-
Verzeichnisse bleiben vom aufbewahrten Release-Dateimanifest getrennt.

| Host | Offizieller Quellarchiv-SHA256 | Echte H1-Lanes |
| --- | --- | --- |
| Mainline 1.31.11 | `70a9423c0adb82c6092ce2aed7b724c0fb5a50ca15749b1be36f5d76eb19915e` | Rust1.90.0 und Stable1.100.1 PASS |
| Stable 1.30.9 | `ac9d2bdee6da1f98e12eedf25775048dab2ca2253a4979f54f0402eaaf414039` | Rust1.90.0 und Stable1.100.1 PASS |

Die Stock-Builds verwenden `--with-compat --with-http_ssl_module
--with-http_v2_module --with-threads`. Jede Compiler-/ABI-Kombination besteht
striktes Clippy und die drei vorhandenen Modul-Testdefinitionen. Vier echte
Host-Lanes bestehen je27 HTTP-Prüfungen/26 native Transaktionen/123 Original-
ereignisse, insgesamt108/104/492. Tatsächliche Compilerbelege und ELF-Producer
jedes Moduls stimmen überein. Das exakte veröffentlichte Paar Parent6272f71b/
Framework81c5dce5 bindet unveränderte Rust-Quellebc36454f/Framework-Runtimeb9e1cd70
und natives SDK3.0.19.

Alle16 anfänglichen/neu geladenen Worker-PIDs sind nicht Root und kommen in
ursprünglichen nativen Transaktions-IDs vor. Frischer Startkontext-/Identitäts-/
Lese-/Schreib-/Verweigerungs-Preflight, echte Modul-/SDK-Mappings, P1/P2/P3/P4/
Default/Off/Safe/Strict, Keepalive, asynchroner dateibasierter Requestbody,
interner Redirect,12 parallele Requests, Reload und normales Cleanup bestehen.
Unabhängige Prüfung kontrolliert ursprüngliche Belege, Hashes und gespeicherte
Client-Beobachtungen erneut. Client-Body-Bytes werden live verglichen; diese
Belege behalten Längen/Status/Verkürzung statt Rohbodies oder Body-Hashes.
Strict belegt Client-Verkürzung; sein eigener Transportevent bleibt unbeobachtet.
SSL-/H2-Buildflags liefern keine H2/H3-Runtime-Abnahme.

Dies sind ausdrückliche zusätzliche Stock-Host-Kompatibilitätsläufe. Das geprüfte
Framework-Release-Tupel, vendored1.30.4-Fallback und sämtliche Abhängigkeits-/
Gitlink-Pins behalten ihre bisherigen Identitäten. Vollständige Versions-/
Konfigurations-/Protokoll-/Fehler-/Last-/Profilabnahme samt obiger Restpunkte bleibt nötig.

### Nativer NGINX-TLS-HTTP/2-Stand, 2026-12-24

Die neue ausdrückliche Framework-Lane `nginx-rust-native-h2` verwendet die vier
geschützten Stock-Module Mainline1.31.11/Stable1.30.9 nur lesend, mit tatsächlichen
ELF-Erzeugern Rust1.90.0/Stable1.100.1 und nativem SDK3.0.19. Echte1548–1551 und
unabhängige1552 bestehen72 HTTP/68 native Transaktionen/324 Originalereignisse.
Je Lauf18/17/81, zwei anfängliche und zwei Ersatz-Worker mit UID/GID65534; acht
der16 beobachteten Worker führen native Transaktionen aus. Acht verifizierte
TLS1.3-/ALPNh2-Verbindungen liefern acht tatsächliche Strict-/Default-Off-
RST_STREAM-Code2-Frames. Unbeeinträchtigter gleichzeitiger Verkehr, Folgeanfrage
derselben Verbindung nach Strict-Reset, vollständige Safe-Antwort, P1/P2/P3-Deny,
HEAD, deaktivierter Bypass, vier offene Streams, Reload und ungezwungener Exit
samt Ressourcen-/Schlüssel-Cleanup bestehen.

Originale Wire-Belege enthalten Antwort-SHA256/-Länge/-Status und ursprüngliche
Stream-Abschlüsse. Vertrauenswürdige Host-URI-/Verbindungs-/Worker-Einträge ordnen
diese unveränderten Native-IDs, Common-Hashes/-Sequenzen/-Phasen und genau einem
normalen Cleanup zu. Frischer Preflight im tatsächlichen Root-Master-/Worker-/
Pfadkontext, echte DSO-/SDK-Maps, Host-/Compiler-/Artefakt-/Eingabe-Hashes und
Quellenbindung vor/nach Lauf bestehen. Der erste Native1546 führte18 Anfragen
physisch aus, scheiterte aber am abschließenden Query-Join, weil Native Query-
Strings korrekt schwärzt. Fehlbeleg und Kandidatenquellen bleiben erhalten.
Eindeutige synthetische Pfadkomponenten korrigieren die Fixture-Zuordnung;
native Schwärzung und strikte Prüfung bleiben erhalten. Aus dem physischen
Client-Reset wird kein natives Transport-Abbruchereignis abgeleitet.

Parent-Rust bleibtbc36454f mit209 eingefrorenen Quell-/Lock-Dateien und160
ausgewählten Paketen; Framework-Kandidat runtimeef51d8a8 plus ausdrücklich
gehashter gemeinsamer WireClient. Der Helfer ergänzt nur HEAD und ausdrücklichen
Request-Content-Type; Standard-Kodierung bleibt erhalten. Abschließende1553
besteht150 Schutztests in neun CI-Modulen, darunter20 neue H2- und25 bestehende
SDK-Kontrollen; bestehende H2-Helfer1545 bestehen27. Der benannte CI-Schutzschritt
setzt jetzt ON_DEMAND_TESTS=1, damit sein SDK-Loader läuft. Der erste gemeinsame
Legacy-Schutztestimport ohne Parent-Kontext scheiterte1543 und bleibt erhalten;
getrennte Läufe im korrekten Kontext bestehen. Generator1554 erfasst9444
verfügbare Definitionen/741 Quellen, keine9444 ausgeführten WAF-Fälle. Standard80
Selektoren/100 Fälle, alte YAML-Fälle/Regeln/Erwartungen, Release-Tupel, Fallback-
Host, Parent-Framework-Gitlink und MRTS-Pin bleiben erhalten.

Die begrenzte synthetische H2-Fixture belegt weder H3/QUIC, Client-Abbruch/
Upstream-Reset, große/langsame Bodies, allgemeines Streaming/Last/Speicher noch
vollständige Legacy-/C-Differenz-/Konfigurations-/Fehler-/Fuzz-/Mutations-/Versions-
oder Profilabnahme. Der quellenqualifizierte6d570be1/b61835bc-Kandidat bleibt von
späteren Veröffentlichungsständen und deren exakter CI getrennt. Normale
getrennte Framework-/Parent-Veröffentlichung, aktuelle CI und beide gepflegten
PR-Rücklesungen werden gesondert erfasst. Vollständige Abnahme0/10.

### Vier native NGINX-H3-Kohorten (2026-12-29)

Das begrenzte Ergebnis von `nginx-rust-native-h3` gehört zu Runtime-Produzent
Parent `be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`, mit unverändertem nativem SDK
3.0.19 über modsecurity-rs. Alle vier gewählten Kohorten aus Stockhost und
physischem Compiler bestehen die synthetische H3-Fixture einschließlich ihres
separaten P3-Redirectrequests.

| Stock-NGINX | Physisches Rust | HTTP-Requests | Ursprüngliche native Transaktionen | Common-Events | Normale Cleanups |
| --- | --- | ---: | ---: | ---: | ---: |
| 1.31.11 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.31.11 | 1.90.0 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.90.0 | 20 | 19 | 91 | 19 |
| Gesamt | Vier Kohorten | 80 | 76 | 364 | 76 |

Acht verifizierte TLS-1.3-/ALPN-h3-Verbindungen nutzen tatsächliches UDP und
erhalten acht originale `StreamReset`-Ereignisse mit Code `0x102` bei
Strict/Default-Off. Sechzehn anfängliche/neu geladene Worker haben erfasste
Kernel-UID/GID 65534; acht verschiedene Worker besitzen tatsächlich native
Transaktionen. Diese Zahlen trennen beobachtete Worker von ausführenden
Ownern. Jede ursprüngliche Transaktion hat genau einen normalen Cleanup.
Common-Hashvorgänger laufen je Worker weiter, während Transaktionssequenzen
getrennt bleiben; alle 364 ursprünglichen Eventhashes werden unabhängig
neu berechnet.

Alle vier Kohorten beobachten P3-Deny HTTP 403 mit vollständigem 17-Byte-Body
und FIN, HEAD HTTP 200 mit null Bodybytes und FIN sowie P3-Redirect HTTP 307
mit fester 164-Byte-Stockentity, FIN und exakter Location
`https://redirect.invalid/keep%2Fbytes`. Safe liefert den vollständigen
13-Byte-Body; Strict/Default-Off setzen ihre Requeststreams zurück, während
unbeeinträchtigter Stream, Folgeanfrage nach Reset und Verkehr nach Reload
bestehen. Vertrauenswürdige URI-/Stream-/Worker-Accessrecords erhalten die
Zuordnung zu ursprünglichen nativen Transaktions-IDs. Der Clientreset ist eine
getrennte Wire-Beobachtung, kein neues natives Resetereignis.

Die vier Rustmodul-Produktionen enthalten `fresh=false` in ihren tatsächlichen
Cargo-Records. Vier Root-Buildreviews binden physische Compiler-/ELF-Metadaten,
gewählte HTTP/3-ABI-Eingaben, Host-/Modul-/SDK-Artefakte und aufgezeichnete
Live-Mappings. Der vorhandene Mainline-Stockhost wird ausdrücklich nur lesend
wiederverwendet. Originale Stockquelldateien bleiben byteidentisch zu ihren
Archiven: 519 für 1.31.11 und 504 für 1.30.9. Dieses Ergebnis führt historische
H1-/H2-Receipts nicht erneut aus und qualifiziert sie nicht neu.

Die unabhängige rein lesende Prüfung besteht mit Cutoff
2026-12-29T05:49:12.488446Z und Beleg-SHA256
`8f6d068a9c28a1cdef2ce2a975202ecbd777b45835e8f47a508393fd30eb7978`.
Sie liest alle 128 Runtime-Dateien mit 774431 Bytes aus dem Belegmanifest mit
SHA256 `82c3b21e1a02608bbef9b4ca490c55b9d563caf14252a7b04b76e4c6c7514c71`.
An diesem Review-Cutoff stimmen alle 17 gebundenen Quelleingaben überein.
Der ältere Runtime-FAIL mit 28 Dateien und 6034 versiegelte Targetdateien
behalten ihre exakten Pfade, Hashes, Größen und Modi. Drei separate
Setupverweigerungen behalten Exits 2, 1 und 77, jeweils mit null nativen Hosts
und null HTTP-Requests. Alle 20 erfassten Host-PIDs, vier Prozessgruppen und
12 UDP-Ports sind abwesend; Master enden ohne erzwungene Terminierung mit Exit
null, private Schlüssel und Worker-Projektionen sind entfernt.

Gespeicherte Antwortlängen und SHA256 werden gegen feste Quellfixtures geprüft;
separate rohe Responsebody-Dateien und Pakettraces liegen nicht vor. Dies ist
ein begrenztes synthetisches H3-Ergebnis. Vollständige Protokoll-/Versions-/
Konfigurations-/Fehler-/Last-, Legacy-/C-Differenz- und Profilabnahme bleiben
erforderlich; die Gesamtabnahme der Migration bleibt 0/10. VM-Identität,
gesamte Heapgrenzen oder ein Coverage-Prozentsatz sind nicht belegt. Spätere
Readercommits sind keine neuen Hostqualifikationen.


## NGINX: Quellintegration des ursprünglichen P1-Katalogs (2026-12-29)

Der kombinierte Main-Quellbaum enthält jetzt `connector_native_tests/nginx_catalog.py` und dessen geprüfte
Produzententests. Die Integration erhält sämtlichen bisherigen Main-Code,
Readertext und offene Anforderungen für Apache/MPM, HAProxy, gepufferte
Traefik-Aktionen und NGINX H3. Die beiden lighttpd-Vorbereitungshooks erhalten
alle bisherigen Ausführungsanweisungen in Reihenfolge; Prüfungen und
Runtime-Guards bleiben unverändert. Main behält seine 126 bisherigen
Framework-Quellen und 316 Parentpfade, ergänzt die beiden tatsächlichen
Katalogaufrufer und deklariert damit 128 Framework- plus 316 Parenteingaben in
allen 14 unveränderten Rust-Zeilen: je 444 Referenzen, 13 Core und 1 Offline.
Standard 75 Selektoren/98 Fälle sowie aufgezeichnete Framework-/MRTS-/Versionspins
bleiben unverändert. Das offizielle Archiv erhält jetzt 10259 gespeicherte
Definitionen in 769 Quellen.

Die kombinierte Quellintegration besteht 97 gezielte Quellmethoden, Ruff für 7
betroffene Pythondateien, Syntax/Import, offizielle Rust-/Standard-
Bindungsprüfungen und den offiziellen Archivautor/-check. Das sind
Quellprüfungen. Native-/HTTP-/Cargo-Läufe gehören nicht zu dieser Integration;
Main-Canonical wartet auf Roots neuen Checkpoint, die gemeinsame
Rust-Kompilation bleibt separat geplant.

Die folgenden Kapseln erhalten ihre exakten ursprünglichen datierten Quell-,
Fehler- und Runtimeabschnitte aus den eingefrorenen Readerbytes der Komponenten.
Ihre kleineren historischen Quellgraphzahlen und Quellprüfungssummen gehören
zu diesen aufgezeichneten Ständen. Die qualifizierten Hostläufe behalten die
in den Kapseln genannten isolierten Produzentenpaare; spätere Readerköpfe und
dieser kombinierte Main erben keine neue Hostqualifikation. Die vollständige
Profilabnahme bleibt bei 0/10.

### Originaler NGINX-H1-P1-Katalog (Quellenstand, 2026-12-29)

[Der Framework-H1-Katalog](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/45026f1319eb6585a6207ce26cecb7d04bbba04c/connector_native_tests/nginx_catalog.py) wählt genau die bestehenden YAMLs `deny_header_marker_403` und
`deny_with_alternative_status`. Originale GET-Ziele, `X-Modsec-Smoke`-Werte,
kanonische No-CRS-Präambel, Regeln, Normalizer und Erwartungen bleiben
unverändert: HTTP403/Audit1100001 und HTTP429/Audit1100002. Es wird kein
Korrelationsheader ergänzt. Die vorgesehene originale native ID bleibt
`ngx-workerPID-sequence`; vertrauenswürdige Access-Methoden-/URI-/PID-Daten
ordnen sie dem tatsächlich beobachteten Nonroot-Worker zu. Bei429 fordert die
Engine `rate_limit`, während die tatsächliche NGINX-Hostaktion `deny` lautet.
Gepuffertes P2 und jede andere Auswahl werden vor Artefakt- oder Lanevorbereitung
abgelehnt.

Dieser ausdrückliche H1-Consumer liest unveränderte
`PASS_NGINX_H3_BUILD_REVIEW`-Provenienz für Stock1.31.11/1.30.9 und physisches
Rust1.100.1/1.90.0. Geschlossene Host-/Modul-/libModSecurity3.0.19-Hashes,
gewählte ABI-Eingaben, Compilerhash und tatsächliche Compiler-/ELF-/Loader-/
Produktionslogs müssen übereinstimmen. Originale Buildproduzenten bleiben
Parent `be9a4b144c297ddb9baaf6a9e0305df4d6934b61` und Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`. Deren H3-Profil und historischer
Framework-Fingerprint bleiben erhalten. Der aktuelle H1-Caller erfasst und
prüft seine eigene getrennte Framework-Quellenbindung. Der Root-Rust-Fingerprint
muss weiterhin
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`
sein; der abweichende Main-Fingerprint darf diese Buildreviews nicht übernehmen.

Der ausdrückliche Einstieg `python -m connector_native_tests.nginx_catalog`
verlangt `ON_DEMAND_TESTS=1`, Profil `nginx-rust-native-h1`, beide wiederholten
`--case`-Argumente, `--build-review`, dessen exakten `--build-review-sha256`,
ausdrückliches `--nginx-version`, `--rust-version` und ein externes
`--worker-parent`. Drei historische Reviews enthalten den SHA des originalen
Buildreceipts ohne dessen Pfad: `--original-build-receipt` muss diesen Pfad
liefern und zum authentischen SHA passen. Ein vorhandener eingebetteter Pfad
muss zusätzlich exakt übereinstimmen. Kein altes Review und kein fehlender Hash
wird erfunden. Dieser Consumer ruft nie Cargo auf und baut keinen Host neu.

Die Quelle erzwingt Root-Master-/Nonroot-Worker-/Pfad-Preflight, private
Originalaudit-Ausgabe, reine TCP-Readiness mit null HTTP-Requests, vollständige
Clientbody-/Framingprüfungen, null P1-Origin-Aufrufe, originale Common-Hashketten
und genau ein normales P5-Cleanup je Transaktion. Zusätzliche native
Transaktionen schlagen fehl; ein leerer Nicht-HTTP-TCP-Accessdatensatz wird
getrennt gezählt. Jeder Host-/Controller- oder Cleanupfehler liefert1;
erzwungener Abbau kann nicht bestehen.

- [x] Neuer Caller mit32 reinen Quellunittests;17 unveränderte Infrastrukturunits
  bestehen zusätzlich (insgesamt49). Erste RED-Assertions und GREEN mit
  unveränderten Testmethoden sind erhalten.
- [x] Vier authentische Buildtupel bestehen die rein lesende Zulassung. Eine
  tatsächliche neue Producer-Quellenbindung wird über den unveränderten offiziellen
  Autor registriert:126 Framework- plus311 Root-Eingaben,437 Verweise für jede
  von14 Ausführungen. Default75-Selektoren/98-Fälle, Identitäten/Gruppen und
  geschützte Pins bleiben unverändert. Das offizielle Archiv erhält jetzt10206
  Definitionen in767 Quellen.
- [ ] Neue H1-Hostläufe der Originalfälle und unabhängiger Runtimereview. Host-/
  HTTP-Evidenz dieses Callers ist `NOT_RUN`; bestehende H3-Runtimebelege
  qualifizieren ihn nicht.
- [ ] Vollständige H1-/Profil-/Migrationsabnahme mit restlichem Korpus,
  gepuffertem P2, Worker/Reload, Differenzial-, Fehler- und Lastanforderungen.
  Vollprofilabnahme bleibt insgesamt0/10; Coverage ist wegen des fehlenden
  eigenen Werkzeugs `NOT_RUN`.

Dieser Quellenstand führt keinen nativen Build, Host, H1-/H2-/H3-Wiederholungslauf
oder Vollprofilaufstieg aus. Sämtliche Historie und offenen Kriterien bleiben
erhalten; spätere Readercommits sind keine neue Runtimequalifikation.



### Erhaltener H1-Preflightblocker und Fixture-Pfadrechtefix (2026-12-29)

Der erste öffentliche Originalfall-CLI-Aufruf auf Parent
`bb9ad70d9ea4b1885654b0455a562bcedcbb738f` und Framework
`aa535c7c1458bb5b581a79aa49f313b9a70a1c45` mit NGINX1.31.11 und Rust1.100.1
liefert1, nachdem der frische Ausführungskontext-Preflight77 liefert:
`worker_read_denied` für die harmlose `allow`-Fixture. Root-Identität, gemappte
UID/GID65534, Identitätswechsel, Capabilities, chown, State-Schreiben, alle vier
Deny-Prüfungen privater Pfade und Portprobe bestehen. Hostversions-,
ELF-Producer- und SDK-Loader-Metadatenschritte bestehen ebenfalls. Kein
NGINX-Master/-Worker, originaler HTTP-Request oder native Transaktion startet.
Origin-Fixturethread und Workerprojektion werden entfernt, die CLI-Prozessgruppe
ist beendet und beide beobachteten Ports haben keinen Listener. Die restlichen
drei Kohorten sind `NOT_RUN`; es gibt keine Wiederholung. Der erhaltene
öffentliche Fehlerbeleg hat SHA256
`0d600b0de2fbbfbbd12018c4ef1b6f3b54aa4d8214babe5a0a65da0dd4702c33`.

Die Quelle behält `umask0077`, aber `mkdir0755` allein erzeugt darunter
`www0700`. Die entfernte Runtimeprojektion kann nach dem Cleanup nicht mehr
gemessen werden; diese Ursache folgt aus Quelle und tatsächlicher Launchermaske.
Ein neuer Quelltest führt die echte Dateisystemvorbereitung von `execute` unter
0077 und0022 aus und fängt den unveränderten Preflight vor jedem Hoststart ab.
Seine echte0077-Assertion vor dem Fix beobachtet0700 statt0755. Genau eine
Anweisung, `docroot.chmod(0o755)`, setzt jetzt nach mkdir den vereinbarten
öffentlichen statischen Verzeichnismodus. Es enthält nur `allow` mit den Bytes
`ordinary-response\n` und Modus0444. State bleibt0700 mit Eigentümer65534:65534;
Runtime-/Auditverzeichnisse bleiben0700, Regeln/Konfiguration/Audit/Events0600.
Globale Maske und jede Preflight-/Isolationsprüfung bleiben exakt erhalten.
Externe Befehlsmetadaten, Netzwerk, Originthread und Hoststart sind in diesem
reinen Quelltest abgefangen; die Projektionsvorbereitung ist echt.

Identische RED-/GREEN-Testbytes bestehen mit beiden Masken. Alle32 bisherigen
Katalog- und17 Infrastrukturmethoden bleiben byteidentisch; die vollständige
gezielte Suite besteht jetzt50 Methoden. Der offizielle Autor aktualisiert nur
den tatsächlichen Callerdigest:126 Framework- plus311 Root-Eingaben ergeben
weiter437 Verweise in allen14 unveränderten Ausführungen mit13 Core/1 Offline
und unveränderten Default75-Selektoren/98-Fällen. Das offizielle Archiv erhält
jetzt10207 Definitionen in767 Quellen.

Historische13-Dateien-Quellsnapshots, erster Preflightblocker, früherer privater
Modusvergleichsfehler,128 alte H3-Rawdateien,28 alte H3-Fehlerdateien,6034
versiegelte Targetdateien und519/504 originale Stockquellmitglieder bleiben
erhalten. Rust-Quellenfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`
und originale ELF-/Compiler-/SDK-Identitäten bleiben unverändert. Neuer Caller
und12-Dateien-Quellenstand erhalten frische Quellhashes; ältere Snapshots bleiben
historische Provenienz und ersetzen keine aktuellen Quellen.

- [x] Einzeiliger Fixture-Pfadrechtefix und reiner RED-/GREEN-Quellregressionstest.
- [ ] Unabhängiger Quellreview, Sourcecheckpoint/Canonical und getrennt
  freigegebener einzelner Wiederholungstest. Dieser Quellenfix führt keinen
  nativen oder HTTP-Lauf aus.
- [ ] Originalfallmatrix und vollständige H1-/Profilabnahme; die Gesamtmigration
  bleibt0/10. Daraus folgen kein Rust-/SDK- oder C-Fix, Produktionsnachweis oder
  Coverageprozentsatz; Coverage bleibt wegen des fehlenden eigenen Werkzeugs
  `NOT_RUN`.




### Originale NGINX-HTTP/1-Fälle: Korrektur der angeforderten Deny-Aktion (2026-12-29)

Die frühere Katalogaussage, die originale429-Regel müsse `rate_limit` anfordern,
wird durch diese Korrektur ersetzt. Der tatsächliche Rust-Emitter erhält
`DecisionKind::Deny`: Sowohl `engine_decision` als auch `phase1_intervention`
fordern `deny` an, auch bei HTTP429; das Hostereignis behält
`actual_action=deny`. Die getrennte Host-Dispatch-Klassifikation von Status429
ändert diese originale Engine-Aktion nicht. Die unveränderte originale
YAML-Intervention und Regel1100002 lauten deny. Ausschließlich die beiden
erwarteten `requested_action`-Felder dieses ausdrücklich auf zwei Fälle
begrenzten Callers werden korrigiert; generischer RateLimit-, Rust-, Core- und
SDK-Code bleibt unverändert. Originale403/429-Eingaben, Header, Regeln, Präambel,
Audit-IDs1100001/2, Phase, Status, PID/Owner-Zuordnung, FNV-Ketten, Ereigniszahlen
und normale P5-Prüfungen bleiben streng. Die vorherige explizite chmod-Korrektur
des öffentlichen Verzeichnisses bleibt erhalten.

Die erhaltene Ausführungshistorie enthält drei getrennte Ergebnisse:

- Der erste öffentliche Aufruf war bei der Worker-Lesevorprüfung `BLOCKED77`,
  mit null NGINX-Mastern, originalen HTTP-Anfragen und nativen Transaktionen.
- Der erste Root-Canonical-Aufruf scheiterte, weil die Kind-Umask0077 geklonte
  öffentliche Fixturedateien auf0600 setzte. Ein kleiner realer Clone belegte
 0077/0600 und0022/0644 bei identischen Bytes; der anschließende Canonical v2
  unter0022 bestand ohne Änderung an Produkt oder Testprüfung. Beide Ergebnisse
  bleiben erhalten.
- Der separat freigegebene Wiederholungslauf1.31.11/Rust1.100.1 bestand die
  Vorprüfung und sendete beide originalen Anfragen. Er erhielt vollständige
 403/154-Byte- und429/170-Byte-Bodys, beide originalen Body-/Auditprüfungen, sechs
  FNV-gültige Ereignisse und zwei normale P5-Bereinigungen. Er endete trotzdem
  wegen der falschen Caller-Erwartung mit `FAIL`. In dieser Fehlerzusammenfassung
  wurde kein Origin-Zähler erhalten; `Origin0` und ein Lane-`PASS` sind deshalb
  unbelegt. Die anderen drei Kohorten bleiben `NOT_RUN`.

Die tatsächlichen Produzenten dieses Wiederholungslaufs bleiben Parent
`38f93835b7ebf167b64beaf0a78b402f2693831b` / Framework
`c6cc483a7daaa454d7333c72d6df1535a070c643`; diese späteren reinen Quelländerungen
qualifizieren keinen neuen Hostlauf. Das Rohmanifest mit43 Dateien hat SHA256
`40db5cdbadde1889fd3ab1359b768d53c9d5a238cc692a2712984b6e8af190d0`;
die unabhängige Diagnose hat SHA256
`b70a91f7bfba84cf838b42e4bdd5d973f5f40f47da9e618f2922e29eb701a301`.
Master-Ende und Bereinigung eigener Prozesse, Projektionen und Ports bestanden
im erhaltenen fehlgeschlagenen Lauf. Daraus folgen weder ein nativer
Produktfehler noch eine erfolgreiche Lane.

Zwei neue Quelltests scheitern zuerst am unveränderten Caller: Echte originale
429-Deny-Ereignisse werden verworfen, während die Änderung beider Aktionsfelder
auf `rate_limit` mit gültig neu berechneter FNV-Kette fälschlich akzeptiert wird.
Identische neue Testmethoden-Bytes bestehen nach dem Zweifeldfix, einschließlich
Negativprüfungen jedes Ereignisses und beider Ereignisse zusammen. Der
synthetische Helfer nutzt jetzt die originale deny-Intervention; zwei bestehende
Assertions folgen dieser Korrektur, während48 andere alte Testmethoden
byteidentisch bleiben. Alle52 gezielten Quellmethoden, Ruff, Syntax/Import sowie
offizielle Inventar-/Archivprüfungen bestehen. Der offizielle Autor aktualisiert
ausschließlich den tatsächlichen Caller-Digest.126 Framework- plus311
Root-Eingaben ergeben weiterhin437 Referenzen je14 unveränderter Rust-Zeilen:
13 Core und1 Offline. Standard75 Selektoren/98 Fälle bleiben unverändert. Das
offizielle Archiv erhält jetzt10209 Definitionen in767 Quellen.

Alle acht Reader behalten ihre vorherigen Bytes als Historie. Historische
Quellsnapshots, beide öffentlichen Fehlerläufe, frühere private Fehler, beide
Canonical-Ergebnisse,128 alte H3-Rohdateien,28 alte H3-Fehlerdateien,6034
versiegelte Targets und519/504 originale Stock-Quellmitglieder bleiben erhalten.
Rust-Quellfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` und die
originalen ELF-/Compiler-/SDK-Identitäten bleiben unverändert. Dieser reine
Quellschritt führt keine Native-/öffentliche CLI-/HTTP-, Cargo-/Build- oder
Canonical-Ausführung durch.

- [x] Zweifeldkorrektur des Callers mit echtem RED/GREEN-Nachweis identischer
  neuer Tests und strengen Negativprüfungen neu gehashter Aktionen.
- [ ] Unabhängiger Quellreview, neuer Quellcheckpoint und echter Canonical-Lauf,
  danach ein separat freigegebener einzelner Wiederholungslauf.
- [ ] Originalfallmatrix und vollständige H1-/Profilabnahme; die vollständige
  Migration bleibt bei0/10. Daraus folgen keine Produktions-, Heap- oder
  Coverage-Qualifikation; Coverage bleibt wegen des fehlenden eigenen Werkzeugs
  `NOT_RUN`.




### Bestätigte originale P1-HTTP/1-Fälle: vier NGINX-/Compiler-Kohorten (2026-12-29)

Alle vier begrenzten H1-Kohorten bestehen unabhängig: NGINX 1.31.11 und 1.30.9,
jeweils mit physischem Rust 1.100.1 und 1.90.0. Zwei unveränderte originale
YAML-Definitionen ergeben acht originale Fallausführungen:8 HTTP-Anfragen,
8 native Transaktionen,24 Common-Ereignisse und8 normale P5-Bereinigungen. Jeder
Lauf speichert ausdrücklich `backend_requests=0`, `origin_observations=[]` und
`origin_errors=[]`. Über alle vier Läufe nutzt Readiness 4 TCP-Verbindungen und
0 HTTP-Anfragen/0 native Transaktionen. Damit ist die hier beschriebene begrenzte
originale P1-H1-Matrix abgeschlossen.

Das tatsächliche H1-Runtime-Produzentenpaar lautet Parent
`8d948212dbf70b5ef9314fb3c86cbba02948747f` / Framework
`32bca75a6332eced7afbf480b2e6c8e04f557b93`, mit Rust-Quellfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` und
Caller-Fingerprint
`47349ebeec6ec2b484448dadbca06e959acc008a5f6f31166394598d1a20e4c4`. Die vier
originalen H3-Builds bleiben bei Parent
`be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`; deren Framework-Fingerprint lautet
`fdfa3cabc43f392ff7fa183c9b0fd04a2109a8c761787f4e42d5b780dc4d8160`. Die
unveränderten originalen Buildbelege und unveränderlichen ELFs werden getrennt
von der aktuellen H1-Caller-Quellbindung zugelassen. Sie behalten das Profil
`nginx-rust-native-h3`; die H1-Hostqualifikation folgt aus den tatsächlichen
neuen Läufen. Originalreceipts erhalten Cargo `fresh=false`; diese H1-Läufe
führen weder einen Modulneubau noch Cargo aus.

Tatsächliche physische Identitäten und H1-Summaries aus dem Vierzeilenaggregat:

| NGINX / physisches Rust | Compiler-SHA256 | Host-SHA256 | Modul-SHA256 | H1-Summary-SHA256 | Originaler H3-Buildreview-SHA256 | Originaler Buildreceipt-SHA256 |
| --- | --- | --- | --- | --- | --- | --- |
| `1.31.11 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `f294fd5ee00f347ce4dd99bedcefedd4bba404620ec02aa7a469b7e8749bf997` | `5fef9ee1d72c2004ad584781b79996eff91be8922a5652524bf19376646d5843` | `d785665a791caff7efa9c14f3083302e875c1655f63b7c6a335d2e5a24cdc282` | `dbc34d0624901a1d2f7a307a9649fd97c885b8cf0ef3641fc9bb83eaf6fc2f91` |
| `1.31.11 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `76ea2917b1b7a3c5ad132c8cff4509ec25112578145509be0eb1db054090fca1` | `58a404be085c72d76b788e2e9ae6ff726f5d33eaa8592b599cfc3db6a282fa4a` | `9848c9bea93ed773618460fb97ec8d7b5f74eadf1490169285b654637bf7c2c0` | `8cc0634e534575b1b7f2ad029b67dab154d8d292ac10fab7bf2a23e8599a624d` |
| `1.30.9 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `55a2eda2249758f6c884deca4dbc4eb34944d085aaf4003f317d083e24e18783` | `fe6c5098c658534bc848b76274a7a357e245780f354d2b04362d39bdc63b2d79` | `d9bea36e2d2cd6d085232b06996e26f06645812f93e3ae62f67d1252ada8cc7e` | `dc88f68a8b7211e05fb3a8a0bf2a5c0a3616a90e99632a2034bb9093e382ed1c` |
| `1.30.9 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `5b14c35b81cf168e161677446b6dfef994aa0bf490a6d5702f68980783b581f7` | `74453262ab681e35e73e2edb988e15ef4994205d8a92c079e122ebd3baef2558` | `62d13ff841cd80e0049ae67aad8cd7b6507b092d1a2136a78aa61ad1489a5132` | `53ddbc0dba119e8fb57d31e5e1f0ea8fd26fb6b902e98b816727a5aefb0d0588` |

Alle vier Tupel nutzen libModSecurity3.0.19, SHA256
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`. Der erste
d785-Buildreview enthält `root_review.build_receipt` und dessen authentischen
Receipthash. Die anderen drei Originalreviews enthalten ausschließlich
`root_review.build_receipt_sha256`. Ihre Zulassung verlangt den expliziten Pfad
`--original-build-receipt` und prüft ihn gegen diesen Originalhash; ein
eingebetteter Pfad muss mit dem expliziten Pfad übereinstimmen. Historische
Reviews und Receipts werden weder umgeschrieben noch umetikettiert oder um
erfundene fehlende Eigenschaften ergänzt.

Sowohl `deny_header_marker_403` als auch `deny_with_alternative_status` behalten
originale Methode, URI, Header, Regeln, Präambel, Erwartungen und Normalisierer.
Es wird kein Korrelations-Anfrageheader ergänzt. Die Audit-Regel-IDs bleiben
1100001/2, die tatsächlichen Status 403/429. Beide originalen Body-/Auditprüfungen
und der unveränderte Common-FNV-/Originalereignisprüfer bestehen in jedem
Tupel, einschließlich `requested_action=deny`, `actual_action=deny`, echter
PID-/Native-Owner-Zuordnung und einer normalen P5 je Originaltransaktion.
Vollständige Clientbodys werden erhalten und getrennt nach Hostversion
aufgeführt; beide Compiler stimmen innerhalb jeder Version überein:

| NGINX | 403-Bodybytes | Vollständiger 403-Body-SHA256 | 429-Bodybytes | Vollständiger 429-Body-SHA256 |
| --- | --- | --- | --- | --- |
| `1.31.11` | `154` | `a2ca9c630b7725f33a632bf563da396cddbb1f8648721b238113eba2e4504769` | `170` | `b9c46004d604647f8b496fe6cd93c83e3e1d55fae9d62e7b601f98a2c8e558d2` |
| `1.30.9` | `153` | `206c2f0b4ecdda6c36ff9efabe0f84440f887763a7d8d52ad9554551a28a890a` | `169` | `5c82cd249b6095493c8dbdf5b8dcbf79c09f392f76ea086f62ca691129bf11e6` |

Jedes Tupel besteht 14 unveränderte Vorprüfungen im tatsächlichen Laufkontext.
Vier tatsächliche Root-Master und acht beobachtete, ausführende Worker mit
UID/GID65534 sind an die Läufe gebunden. Load-Maps wurden ausschließlich auf
Masterseite erhalten, zweimal je Tupel, passend zu ausgewähltem Modul und SDK;
separate Worker-Speichermaps wurden nicht erhoben. Alle vier Master enden
normal mit Code0 ohne erzwungenen Abbau. Die 12 nativen PIDs, eigenen
CLI-Prozessgruppen, Origin-Threads und Worker-Projektionen sind beendet bzw.
entfernt; alle 8 beobachteten Listenerports haben zum unabhängigen
Review-Stichtag keinen LISTEN-Eintrag.

SHA256 des unabhängigen Reviews des ersten Laufs:
`6e15bebf733b7b62ee0abb3e186265dc7d66ffeca00cddb239ecaf9badc70175`.
SHA256 des unabhängigen Reviews der verbleibenden drei Läufe:
`b55ae7bd61776cd3b65425a9d577e872500c2bd98edb659204f910de7477cd40`.
Das tatsächliche `aggregate-four.json` hat SHA256
`cb30d601d722069590f601aa6b3e7ce4a855d5417b3d97fbe74277bcbbef80ff`.
Das erste Paket erhält 40 Rohdateien; das getrennte Drei-Lauf-Paket erhält 94.

Der Quellcheckpoint erhält 52 bestandene gezielte Quellmethoden und echte
RED/GREEN-Belege. Der unabhängige Quellreview mit SHA256
`d589716bccc79fd2c0350bbd058b98926752501f504691a478163dec7c42b1c7` bestätigt
die Zweifeldkorrektur der Caller-Erwartung und erhaltene Prüfungen; Rust-,
Core- und SDK-Verhalten bleiben unverändert. Der tatsächliche Canonical für die
aktuellen Köpfe bestand, Log-SHA256
`e4634ceb4c0fcd5d2e98ccebece206a4e1ed94661c5086fb4ed4b6e9118b4a94`.
Die normale Fast-Forward-Quellpublikation beider exakter 8d/32b-Checkpoints ist
mit SHA256
`bb460a2074f9f660544b9052b5db1d29e8167d00d05b70ee852457c95ad6def7` erhalten.
Dies sind erhaltene Quell-/Canonical-/Publikationsergebnisse, keine für diesen
reinen Reader-Nachtrag wiederholten Tests.

Frühere Ergebnisse behalten ihren ursprünglichen Status: Die Vorprüfung
`BLOCKED77` mit37Dateien startete0Master/0originaleHTTP/0 nativeTX; die
angeforderte-Aktion-Lane mit 43 Dateien und `FAIL` erhält ihre partiellen
HTTP-/Body-/Audit-/FNV-/Normal-P5-Belege, enthält aber keinen Origin-Zähler und
wird weder zu einem `Origin0` noch einem Lane-`PASS`. Der frühere
Canonical-Clone-Fixturefehler unter 0077 bleibt `FAIL`, neben dem anschließenden
echten 0022-PASS. Historische 13/12/12-Quellsnapshots, 128 H3-Rohdateien,28 H3-
Fehlerdateien,6034 versiegelte Targetdateien und 519/504 Stock-Quellmitglieder
bleiben mit ihren ursprünglichen Produzentengrenzen erhalten. Alle bisherigen
Readerbytes und offenen Anforderungen bleiben als Historie erhalten; dieser
Abschnitt aktualisiert den aktuellen Stand ausschließlich für die beiden
originalen H1-P1-Fälle.

- [x] Vier Versions-/Compiler-Tupel unabhängig PASS für die beiden unveränderten
  originalen H1-P1-Definitionen und acht Ausführungen.
- [x] Originalprüfungen, Quell-/Artefakt-/Receiptidentitäten, native Ownership,
  FNV-Ketten, normale P5, Origin0, Readiness0HTTP und Bereinigung sind erhalten.
- [x] 52 Quellmethoden, tatsächlicher Canonical, unabhängiger Quellreview und normale
  Quellpublikation sind erhalten.
- [ ] Vollständige H1-/Profilabnahme, P2, vollständige effektive Konfigurations-/
  Abhängigkeitsclosure, Last/Reload und Heapanalyse bleiben offen. Dieser
  Meilenstein führt keine H2-/H3-Wiederholung aus. Die vollständige Profilabnahme bleibt bei 0/10; Coverage bleibt
  wegen des fehlenden eigenen Werkzeugs `NOT_RUN`. Dieser Meilenstein
  qualifiziert Combined Main nicht. Spätere Reader-/Integrationsköpfe brauchen
  ihre eigene zulässige Quellbindung und belegen keinen neuen Hostlauf. Dieser
  Dokumentationsschritt ändert ausschließlich acht Reader, führt keine
  Native-/Cargo-/Quelltests aus und lässt Prüfungen, Standardinventar/-archiv
  und Versionspins unverändert.
