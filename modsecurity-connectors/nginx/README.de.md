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
rtk bypass cargo build --locked -p modsecurity-connector-nginx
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
