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

### Originaler NGINX-H1-P1-Katalog (Quellenstand, 2026-12-29)

[Der Framework-H1-Katalog](../../modules/ModSecurity-test-Framework/connector_native_tests/nginx_catalog.py) wählt genau die bestehenden YAMLs `deny_header_marker_403` und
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
