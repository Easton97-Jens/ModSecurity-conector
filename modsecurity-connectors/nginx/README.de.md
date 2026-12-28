# Natives Rust-NGINX-Modul

**Sprache:** [English](README.md) | Deutsch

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
| `modsecurity_phase4_log path` | Gemeinsame Core-JSONL-Ereignisse, vom Master privat geöffnet. |
| `modsecurity_event_run_id token` | Optionale vertrauenswürdige Launcher-/Konfigurations-ID, durch Core validiert; keine Übernahme aus Client-Headern. |
| `modsecurity_engine_call_budget_ms number` | 0 deaktiviert; maximal 600000. Messung nach synchroner Rückkehr einschließlich Core-Verwaltung. Keine harte Unterbrechung; genaue bisherige Timing-Parität bleibt offen. |
| `modsecurity_use_error_log on\|off` | Core-/Engine-Fehlerlog-Policy; Standard on. |

Aktive Scopes benötigen Regeln. Doppelte skalare Direktiven, leere/NUL-haltige
Werte, ungültige Modi und nicht unterstützte dynamische IDs lassen die
Konfiguration scheitern. Private Regeln/Ereignisse werden vor Fork und
Rechtewechsel geöffnet; Worker öffnen sie nicht erneut. Ein Konfigurationstest
bleibt von tatsächlicher Host-Ausführung getrennt.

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
bewahrt einen P3-Resetfehler. Vor einem PASS erfordert die Korrektur eine frische
quellengebundene Hostabnahme.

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
