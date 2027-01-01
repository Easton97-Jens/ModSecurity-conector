# Rust-Adapter für lighttpd

**Sprache:** Deutsch | [English](README.md)

Aktueller Umfang, 2026-12-29: HAProxy SPOP/SPOA entfällt auf Nutzerwunsch.
Neun Profile bleiben; vollständige Migrationsabnahme bleibt 0/9. Zehn-Profil-
Zähler in den datierten Ständen unten beschreiben deren historischen Umfang.

`lighttpd_stock_sidecar` besitzt den HTTP/1.1-Austausch und verwendet Core
`Runtime`/`RuntimeTransaction` mit libModSecurity über modsecurity-rs.
Requests fließen vor der Wiedergabe an einen festen Origin in einen privaten
Dateispool; Responses fließen fortlaufend in 2-KiB-Blöcken. Das native Plugin
für gepatchtes lighttpd ist ein eigener, unten beschriebener optionaler Adapter.

Mit expliziten SDK-Include-/Bibliotheksverzeichnissen und externem
`CARGO_TARGET_DIR` über `cargo build --locked -p modsecurity-connector-lighttpd`
bauen. Operator-Konfiguration und Regeln sind vertrauenswürdige Eingaben.
Für den kanonischen CLI-Start ein privates Verzeichnis mit Modus 0700 im
Besitz der effektiven Benutzer-ID verwenden:

```sh
MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID=operator-run \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar" \
  --config /private/lighttpd/runtime.conf \
  --listen 127.0.0.1:8081 --upstream 127.0.0.1:8082 \
  --spool-directory /private/lighttpd/spool \
  --spool-capacity-bytes 268435456 \
  --spool-free-reserve-bytes 67108864 --timeout-ms 10000
```

CLI-Endpunkte müssen verschiedene wörtliche `127.0.0.1`-Adressen mit Ports
ungleich null sein. Die ersten drei Optionen sind erforderlich; der Spool nutzt
standardmäßig das Konfigurations-Elternverzeichnis. Ein expliziter CLI-Start
ignoriert die Legacy-Auswahlvariablen. Ohne Argumente genau einen nicht leeren
Eingang `LIGHTTPD_STOCK_RUNTIME_CONFIG` oder `LIGHTTPD_STOCK_RULES_FILE` wählen.
Letzterer erhält native Streaming-Body-APIs, `phase4_mode=off` und `x-request-id`.
Die bisherigen Listener-/Upstream-Variablen bleiben verfügbar:

| Umgebungsvariable | Verhalten |
| --- | --- |
| `LIGHTTPD_STOCK_LISTEN` | Standard `127.0.0.1:8081`; nur Loopback; kurzlebiger Port null erlaubt |
| `LIGHTTPD_STOCK_UPSTREAM` | Erforderliche andere Loopback-Socketadresse mit Port ungleich null |
| `LIGHTTPD_STOCK_SPOOL_DIRECTORY` | Privates 0700-Verzeichnis; standardmäßig Elternverzeichnis des gewählten Eingangs |
| `LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES` | Gesamtbudget reservierter Request-Dateibytes; Standard 256 MiB |
| `LIGHTTPD_STOCK_SPOOL_FREE_RESERVE_BYTES` | Reserve freien Dateisystemplatzes; Standard 64 MiB |
| `LIGHTTPD_STOCK_TIMEOUT_MS` | Gesamte Frist ab Austausch-Aufnahme; Standard 10000 ms |
| `MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID` | Optionale vertrauenswürdige Operator-Provenienz; höchstens 80 ASCII-alphanumerische/`._-`-Bytes; leer/nicht gesetzt lässt sie weg |

Alle Zahlenoptionen sind geprüfte positive Dezimalwerte. Eine echte
Runtime-Konfiguration kann enthalten:

```ini
enabled=on
rules_file=/private/lighttpd/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/lighttpd/events.jsonl
```

Beide Body-Modi müssen `streaming` sein. Core besitzt Konfiguration, geordnete
P1-P5, native Finalisierung und Cleanup. Header-/Ereignisbudgets und die
konfigurierte 128-Byte-Transaktions-ID-Regel gelten. Transport-Header sind
zusätzlich auf 256 Felder und 65536 Bytes begrenzt. Ereignisidentität:
Connector `lighttpd`, Integration `stock-lighttpd-sidecar`, Profil
`lighttpd-stock`. Request-Header wählen keine Operator-Run-Provenienz.

Der Spool hält ein geprüftes privates Verzeichnis ohne Symlink-Verfolgung
über dessen Deskriptor fest, sperrt es exklusiv über die Prozesslebensdauer
und erstellt sofort entlinkte private 0600-Dateien. Er reserviert Gesamtbudget
und echte Dateiextents vor der nativen Übernahme, prüft freie Blöcke/Reserve und
gibt Reservierungen auf jedem eigenen Beendigungspfad frei. Nach akzeptierter
P2 folgt vollständige Wiedergabe, auch bei nativem `ProcessPartial`;
Prüfgrenzen kürzen den Origin-Request nicht stillschweigend. Natives Reject
kann 403 liefern, Ressourcenaufnahme 503. Diese Regeln sind verschieden.
Die frühere 1-MiB-Puffergrenze des Transports entfällt.

Der HTTP-Parser erhält Header-Bytes/Großschreibung, prüft Host/Origin-Form-Ziele
und verweigert CONNECT/Upgrades, unzulässige Hop-Header, mehrdeutiges Framing,
Expect (417) und Trailer. Chunked-Requests werden für Spool/Wiedergabe dekodiert;
Responses behalten Chunked-, Längen- oder Close-Framing. Zwischenantworten
kommen vor der finalen P3. HEAD und 304 erhalten Repräsentationsmetadaten;
204 hat keinen Body.

Response-Commit folgt positiven Socket-Schreibvorgängen, einschließlich
Teilschreibvorgängen vor späterem Fehler. P4 endet am echten EOS nach
fortlaufender Ausgabe. Gewöhnliche späte Regeln laufen unter Off/Safe weiter;
Strict führt ein beobachtetes eigenes Shutdown aus. Natives Response-Reject
bleibt auch in Safe terminal. Der letzte Chunk-Abschluss folgt erst nach
akzeptierter P4. Alle Fixture-Nutzbytes können bereits vor einem späten Stopp
angekommen sein; unvollständiges Chunk-Framing beweist weder zurückgehaltene
Nutzdaten noch TCP-RST. Ein Host-Ergebnis steht im ursprünglichen Ereignistyp
mit nicht leerem `actual_action`, nicht in einem eigenen `host_action`-Ereignis.
Upstream-/Client-Fehler, Fristen und eigenes Shutdown behalten getrennte Ursachen.

SIGTERM/SIGINT stoppt die Aufnahme und bricht ausstehende lokale Austausche ab.
Ein Current-Thread-LocalSet/`Rc`-Besitzer hält native Handles non-Send, mit
16 lokalen I/O-Futures und Backlog 64. Fristen gelten für erwartete Operationen
und Prüfungen um native/Dateiaufrufe; synchrone Aufrufe sind nicht hart
unterbrechbar. CPU-Worker, Isolation nativer Hänger und Reload bleiben
erforderliche Migrationsarbeit.

Optional veröffentlichen `STOCK_SIDECAR_RECEIPT_PATH` und eine Operator-Bindung
`STOCK_SIDECAR_RECEIPT_BINDING` aus 64 kleinen Hexzeichen einmalig ein privates
atomares JSON-Receipt ohne Überschreiben aus dem finalisierten Live-Snapshot.
Beide Hashes nutzen Standard-SHA-256. Allow erfordert abgeschlossene P1-P4,
Cleanup und abgeschlossene Socket-Ausgabe; Non-Allow erhält den echten Vertragszustand
ohne erfundenes Host-Ergebnis. Receipts speichern weder Bodies noch opaque
Handles und sind kein Authentifizierungsmechanismus.

23 Komponententests und 17 echte Programm-/SDK-Tests decken private Spool-/
Pfad-/Quoteneigenschaften, HTTP-Framing, echte erste Bytes vor EOS,
Off/Safe/Strict/natives Reject, große Wiedergabe/ProcessPartial, Receipts,
Half-Close/Reset, Fristen, Signal-Cleanup und Startkontrollen ab. Ereignistests
prüfen originale Identitäten, globale Kettenverknüpfungen und ein Cleanup je
Transaktion; sie berechnen den Common-Ereignishash nicht unabhängig neu.
Qualifiziert wurde mit libModSecurity 3.0.19. Vollständige lighttpd-Host-/
Versions-/Protokoll-/Konfigurations-, C-Differenz-, Fehler-/Fuzz-/Mutations-/
Last- und Mehrkernabnahme bleiben offen. Referenzcode wird dadurch nicht entfernt.

## Natives gepatchtes Plugin

Feature `native-patched` baut den echten Loader-Einstieg
`mod_msconnector_plugin_init` mit generierten Bindings des ausgewählten externen
lighttpd-1.4.85-ABI-2-SDKs. Stock-Header und inkompatible Hook-ABIs werden
abgelehnt. Dieses Artefakt enthält keinen alten Null-Loader-Einstieg und verwendet
weder das C-Plugin des Projekts noch einen C-Shim. Der externe Server und sein
vorhandener freigegebener Hook-Patch bleiben Voraussetzungen.

Das externe SDK mit dem vorhandenen
`connectors/lighttpd/build/build_patched_core.sh` gemäß versioniertem Versions-/
Archivvertrag bauen. Danach geschützte libModSecurity-Include-/Bibliothekspfade,
externes Cargo-Target und Build-Root auswählen und aufrufen:

```sh
"$PYTHON" modsecurity-connectors/lighttpd/tools/build-native.py \
  --sdk-build-info "$SDK_BUILD_INFO" \
  --sdk-build-info-sha256 "$SDK_BUILD_INFO_SHA256" \
  --archive "$LIGHTTPD_ARCHIVE" --build-root "$BUILD_ROOT/native-review" \
  --jobs 4
```

Der Helfer prüft offizielles Archiv, unveränderten freigegebenen Patch und
gepatchte Release-Bytes, generierte Konfiguration, exakten Host/Hooks, ausgewählte
native Bibliothek, Compiler, Rust-Quelle und Lockfile. Eine abgeschlossene Liste
von SDK-Bootstrap-Ausgaben wird separat gehasht; ihre unabhängige Reproduktion
wird nicht behauptet. Optionales `--cargo-target` verwendet einen geschützten,
exklusiv gesperrten Task-Cache erneut. Das Review behält ein unveränderliches
kompiliertes Modul und ein externes Modulverzeichnis mit `mod_msconnector.so`.
Ein erfolgreiches Build-Review allein belegt kein HTTP-Verhalten.

Das geprüfte Modulverzeichnis mit der echten Host-Option `-m` laden. Die native
Konfiguration verwendet diese globalen Direktiven:

```lighttpd
server.modules += ( "mod_msconnector" )
msconnector.enabled = "enable"
msconnector.config-file = "/private/lighttpd/runtime.conf"
msconnector.request-body-gate = "pre-upstream"
msconnector.expose-host-transaction-id = "disable"
```

Die vorhandene Core-Konfiguration wählt `lighttpd`, Regeln, Events und Body-/
Phase4-Policy. Request- und Response-Modi unterstützen `none` oder `streaming`;
gepufferte Modi werden abgelehnt. Streaming-Requests verlangen explizit das Gate
`pre-upstream`; ein nichtleeres Gate mit Request-Modus `none` wird abgelehnt.
Strict verlangt Streaming-Response-Prüfung. Deaktivierte Module laden keine
fehlende Runtime-Datei.

Thread-eigene gemeinsame `HostRuntime`/`HostSession` behalten die ursprüngliche
Core-Runtime bis zum nativen Transaktions-Cleanup. Bindings verwenden echte
SDK-Strukturen und typisierte Callbacks. Speicher-/Datei-Bodybereiche werden
synchron verarbeitet, mit begrenztem Scratch für Dateiausschnitte und ohne
Änderung des Host-Dateicursors. Reentrante Host-Aufrufe erfolgen nach Freigabe
der Rust-Borrow-Guards. P1/P2 greifen vor Upstream-Dispatch; P3 sieht geparste
finale Header vor geliehenen Entity-Bytes. Vollständige HEAD-/204-/304-Metadaten
belegen eine leere logische Entity. Informational- und vorherige Response-Writes
zählen nicht zum Commitment der finalen Response.

P4 verwendet beobachtetes Host-Commitment: Fortsetzung unter Safe folgt der
Core-Policy, Strict ruft den ausgewählten nativen Abort-Hook und natives Reject
bleibt unter Safe terminal. Gewöhnliches vorzeitiges Upstream-EOF behält seine
typisierte Ursache ohne erfundenes EOS. Reset entfernt genau einen nativen Slot
vor Freigabe seines Owners; unbekannte unvollständige Resets bleiben Connector-
Fehler. Event-Identität: Connector `lighttpd`, Integration
`patched-native-lighttpd`, Profil `lighttpd-patched`. Optionales vertrauenswürdiges
`MSCONNECTOR_LIGHTTPD_NATIVE_RUN_ID` bezeichnet Operator-Provenienz; Requests
können sie nicht liefern. Sichtbare Host-IDs sind eine optionale Diagnose.

Die separate Framework-Lane `lighttpd_patched_native` prüft echte Host-/Modul-/
Bibliotheks-Mappings, zwölf Startkontrollen, 22 HTTP-Fälle/22 ursprüngliche
Transaktionen/108 Originalevents, Regelergebnisse, native Limits, Safe-/Strict-
Entscheidungen nach echtem Client-Präfix vor EOS, Upstream-Verkürzung, Erholung
und Cleanup ohne Zwangsmaßnahmen. Stable und echtes Rust 1.90 verwenden
libModSecurity 3.0.19. Das qualifiziert begrenztes H1 in einem Prozess mit
Identity-Encoding. Vollständige Versions-/Protokoll-/Konfigurations-, Reload-/
Worker-/Mehrkern-, Encoding-, C-Differenz-, Fehler-/Fuzz-/Mutations-/Last- und
Hard-Native-Hang-Abnahme bleiben erforderlich.


## Rust-Host-ABI-2-Owner und nativer Testlink: Stand (2027-01-01)

Das opt-in Entwicklungsfeature `native-rust-host-abi2` aktiviert `native-patched`
und wählt die Parent-Ownerregistry sowie die Slothelper mit `Box`. Es bindet das
echte externe SDK über `LIGHTTPD_HOST_SOURCE`, `LIGHTTPD_HOST_BUILD` und
`LIGHTTPD_HOST_CLANG_ARGS`; Letzteres benennt eine Datei mit NUL-getrennten
Clang-Argumenten in ihrer zugelassenen Reihenfolge. Ohne dieses Feature bleiben
der bisherige Build-/Resetpfad und die drei vorhandenen nativen Testdefinitionen
bytegleich. Dieser Checkpoint ändert keine Abhängigkeitsdeklarationen oder Locks.

Das zusätzliche opt-in Feature `native-rust-host-test-link` aktiviert
`native-rust-host-abi2` und liest `LIGHTTPD_HOST_TEST_LINK_ARGS`: einen absoluten
Dateinamen mit NUL-terminierten UTF-8-Linkargumenten. Der Helper prüft die
Reihenfolge der 56 echten Hostobjekte, das gewöhnliche Rust-Host-ABI-Archiv,
zulässige Retentionsnamen und den vorhandenen Bibliothekssuffix. Objektbasenames
dürfen ihre ursprüngliche Form behalten oder genau zwei ASCII-Ziffern und einen
Bindestrich als Präfix tragen. Der ausgewählte Produzent bindet die tatsächlichen
Objekt-/Archivhashes, SDK und Compiler; allein die Dateinamenprüfung authentifiziert
diese Eingaben nicht. Das Server-main wird ausschließlich in einer getrennten
Testlink-Kopie des echten Objekts umbenannt.

Mit diesen echten Eingaben und konfiguriertem ausgewähltem SDK verwendet die
Parent-Library-Suite den normalen Cargo-Einstieg:

```sh
cargo test --locked --offline --lib -p modsecurity-connector-lighttpd \
  --no-default-features --features native-rust-host-test-link
```

Die qualifizierte Quellprojektion besteht alle 15 Librarytests auf physischem
Rust `1.100.1`: neun unveränderte Zieltests, vier bestehende Viewtests und
zwei Stock-/Patched-Tests, ohne failed, ignored oder filtered. Ein begrenzter
unabhängiger Readback bestätigt die tatsächlichen Testnamen und echten
Linkeingaben. Getrenntes All-Target-Clippy besteht mit `-D warnings`, lighttpd
`1.4.85`, libclang `21` und libModSecurity `3.0.19`. Diese Ergebnisse behalten
ihre aufgezeichnete Quellidentität; die Veröffentlichung der Dateien ist kein
weiterer nativer Lauf.

`tests/host_test_link.rs` erhält alle elf reinen std-Parserfälle als automatischen
Cargo-Integrationstest mit demselben Buildhelper über einen relativen Pfad und
einer Referenz auf `emit`. Die unveränderten Fälle bestanden zuvor auf physischem
Rust `1.100.1` und `1.90.0`. Der integrierte öffentliche Harness besteht jetzt
auch tatsächlich alle elf Fälle mit `rustc --test -D warnings` auf beiden
Compilern; der entsprechende Cargo-Aufruf bleibt eine getrennte Prüfung. Vier Owner-Slotmethoden behalten ebenfalls ihre
früheren erfolgreichen Läufe auf beiden Compilern. Der
[Migrations-Change-Record](../../reports/audits/change-records/CR-20261230-rust-profile-completion.de.md)
hält tatsächliche Befehle, den früheren Zählfehler und Evidenzgrenzen fest.

Ein getrennter echter Linkschritt erzeugte Host und beide externen Modul-DSOs
und prüfte 33 Rust-Exporte, 20 echte C-Aliasse und `main`. Ein normaler Parent-
`cargo build --lib` mit `native-rust-host-abi2`, ohne das Testlink-Feature,
erzeugte außerdem das native Rust-Modul (`619c4a1d`, 1687440 Bytes). Der
unabhängige Review bestätigt Host-/DSO-Ausgaben und unveränderte Originalinputs.
Eine getrennte dynamische Symbolprüfung bestätigt alle 33 Rust-Exporte und
20 C-Aliasse im Host sowie den Loader-Einstieg des Moduls ohne eingebundene
Hostimplementierung. Kein Host wurde ausgeführt.

Dies bleibt eine Entwicklungsroute. Vollständige native MSRV-Qualifikation,
Integration von Rust-Host-Builder/Framework-Consumer und HTTP-/Profilabnahme
bleiben offen. Der bisherige Buildeinstieg oben behält seinen ursprünglichen
Umfang. Die vollständige Migrationsabnahme bleibt **0/9**; das öffentliche
Profil `lighttpd-patched` bleibt eines von neun.

## lighttpd: Quellintegration des ursprünglichen P1-Katalogs (2026-12-29)

Der kombinierte Main-Quellbaum enthält jetzt `connector_native_tests/lighttpd_catalog.py` und dessen geprüfte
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

### Quellkandidat für ursprüngliche P1-Katalogfälle (2026-12-29)

Das Framework bietet jetzt einen ausdrücklichen Aufrufer
`connector_native_tests.lighttpd_catalog` für getrennte Originalfallläufe mit
`--route stock` und `--route patched`. Beide ursprünglichen No-CRS-P1-YAML-
Definitionen, Regeln/Präambel, Eingabebytes, HTTP-403/429-Erwartungen sowie
Audit-IDs 1100001/1100002/Meldungen bleiben erhalten. Kein Korrelationsheader
wird zum Request ergänzt. Stock verwendet je Fall einen frischen One-Shot-
Service und bindet Core-Fallback `lighttpd-1` über eigenen Prozess/Eventdatei/
Snapshot; Patched verknüpft native Antwort-ID und Host-PID. Vorhandene Stock-
Hostaktion `rate_limit` bei429 und Patched-Hostaktion `deny` bleiben getrennt.

Die minimalen bestehenden Hostvorbereitungs-Extracts erhalten alle bisherigen
Anweisungsfolgen und Prüfungen, einschließlich 12 Patched-Konfigurationskontrollen.
Beide Routen behalten Streaming-Bodymodi und verweigern gepufferte P2-Fälle vor
nativer Arbeit. Die [Framework-Dokumentation nativer Aufrufer](../../modules/ModSecurity-test-Framework/connector_native_tests/README.de.md)
beschreibt ausdrückliche Profile, Originalpfade, Buildreview-/SDK-/Quellen-
voraussetzungen und Befehl. Default75 Selektoren/98 Fälle bleiben unverändert.

Dieses Inkrement ändert Framework-Aufrufer und gepaarte Leserdokumentation;
Parent-Rust, SDK, Abhängigkeiten sowie Versions-/Pointerverträge bleiben erhalten.
Die 43 gezielten Methoden (16 neu/27 vorhanden) bestehen einschließlich
Originalrequest-Serialisierung, Auditfehler, Eventbesitz/normalem Cleanup und
One-Shot-Prozessfolge. Native/Compiler-Builds, tatsächliche Originalfall-
Hostausführung, kanonische Abnahme, unabhängiger Review und Veröffentlichung
wurden für diesen Kandidaten nicht ausgeführt. Frühere Hostbelege behalten ihr
ursprüngliches Quellpaar. Coverage ist NOT_RUN, da `coverage.py` in den bereits
eigenen Umgebungen fehlt; kein Werkzeug wird installiert. Vollständige
Profilabnahme bleibt 0/10; geschützte Stock-Attestierung, gepufferte P2-, Strict-/
Spätaktions-, Thread-, Reload- und Whole-Heap-Aussagen bleiben offen.

Die zwei betroffenen echten Metadatenguards bestehen ebenfalls: insgesamt
45 gezielte Methoden. Offizielle Rust-/Defaultbindings und Archiverzeugung/-
prüfung bestehen mit 125 Frameworkquellen, 311 Parentquellen und allen 14 Zeilen
im exakten Graph aus 436 Quellen. Das Archiv verzeichnet 10181 verfügbare
Definitionen/767 Quellen, keine ausgeführten WAF-Fälle.




### Nachtrag zur Stock-Snapshot-Erwartung (2026-12-29)

Historische native Belege bleiben bei Parent `a25c0906` / Framework `0ef8a501`.
Der Patched-Originalfalllauf mit Stable Rust 1.100.1 bestand mit zwei HTTP-
Requests, zwei nativen Transaktionen, sechs Events, zwei normalen P5-Cleanups
und null Originanfragen. Der erste Stable-Stocklauf bestand alle sieben
Vorbereitungsstufen, beide ursprünglichen HTTP-403/429- und Audit-1100001/1100002-
Assertions, sechs Events und zwei normale P5-Cleanups in getrennten Sidecar-
Prozessen. Sein Gesamtergebnis bleibt FAIL: Der abschließende 429-Snapshot meldet
`engine_decision=rate_limit`, während der neue Aufrufer `block` verlangte. Beide
ursprünglichen Fehlerpakete einschließlich des früheren privaten Fehlers der
Annahme `nlink == 1` bleiben ohne Umdeklaration erhalten.

Diese reine Quellkorrektur ändert das eine Aufruferargument beim ursprünglichen
Status 429 auf `rate_limit`, sonst auf `block`. Gemeinsamer strikter Snapshot-
Verifier, ursprüngliche YAML/Regeln/Requests/Audits/Statuserwartungen, Stocks
`contract_action=rate_limit` und Patched-Hostaktion `deny` bleiben unverändert.
Zwei echte RED-Regressionen durchlaufen tatsächliche Stock-Steuerung und
Snapshotreader mit unverändertem striktem Verifier; identische Testbytes
bestehen danach GREEN. Ein falscher 429-Block-Snapshot bleibt verweigert.
Diese zwei Quellprüfungen ergänzen die unveränderten 45 Methoden. Der Quellgraph
bleibt bei 125 Framework- plus 311 Parenteingaben über alle 14 Zeilen, mit
75 Defaultselektoren/98 Fällen und 13 Core- plus einer Offlinezeile. Kein
nativer/Cargo-/Retry- oder kanonischer Lauf gehört zu dieser Quellkorrektur;
historisches Patched-PASS qualifiziert ihre neue Quellrevision nicht.
Unabhängiger Root-Review, Checkpoint/kanonische Prüfung und ein separat
freigegebener Stock-Retry bleiben ausstehend. Vollständige Profilabnahme bleibt
0/10.




### Ergebnisse der ursprünglichen Lighttpd-P1-YAMLs mit beiden physischen Compilern (2026-12-29)

Dieser datierte Ergebnisnachtrag schließt den oben beschriebenen nativen
Meilenstein mit zwei Fällen ab. Wiederverwendet werden unverändert
`deny_header_marker_403.yaml` und `deny_with_alternative_status.yaml`, mit
ursprünglichen Regeln, Requests, Headern, Erwartungen, Normalizern und Audit-
Regel-IDs `1100001` / `1100002`. Vier bestandene HTTP/1.1-Tupel führen diese
**2 Definitionen 8-mal** aus: **8 HTTP, 8 ursprüngliche native Transaktionen,
24 ursprüngliche Events, 8 normale P5-Cleanups und 0 Originanfragen**. Es kommt
kein Korrelationsrequestheader und kein HTTP-Readinessrequest hinzu.

Alle Zeilen verwenden externes lighttpd **1.4.85** und libModSecurity **3.0.19**.
Die physischen Compiler sind Rust **1.100.1 (20ddd0171 2026-11-25)** und
**1.90.0 (1159e78c4 2025-09-14)**. Zähler und PIDs gehören zum jeweiligen
gespeicherten Runtimebeleg; frühere fehlgeschlagene Versuche zählen nicht mit.

| ID | Route | Physisches Rust | Runtime Parent / Framework | HTTP / TX / Events / normales P5 / Origin | Bodybytes 403 / 429 | Native PID 403 / 429 |
| --- | --- | --- | --- | --- | --- | --- |
| P-S | patched | 1.100.1 | a25c0906 / 0ef8a501 | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 3763738 / 3764007 |
| S-S | stock | 1.100.1 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 4122931 / 4123046 |
| P-M | patched | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 435859 / 436113 |
| S-M | stock | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 684098 / 684190 |

`P-S` behält den historischen Parent
`a25c0906c2a6f3364c68b92a06cfd589e794a68e` / Framework
`0ef8a50196ae4429f529649d1ca7ee84160f97ec`. Die übrigen drei Runtimezeilen
binden Parent `aa461499b14e5b8c7e8fd3271985f55b9f864637` / Framework
`d5027f5b50d5215bb7958563667c3584e37ea74c`. Ihre gemeinsame Parent-Rustquelle
ist `8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`;
`P-S` hat den nativen Framework-Quelldigest
`94c602513205a940d6938d186020a75f8b3f49dc309a1f9df31b8be928618096`, die
drei späteren Runtimeaufrufer binden dagegen
`9ecdb75afe8e872f88ef6c36f4e0f819c88dd210dd9ee502fb579555396b0d8d`.
Das Stable-Stock-ELF wurde physisch vor der Aufruferkorrektur am historischen
Paar mit denselben Rustbytes produziert; sein späterer Runtimebeleg behält die
eigene Aufrufer-/Quellidentität. Daraus entsteht keine neue Viererqualifikation
des aktuellen Main oder eines späteren Dokumentationscommits.

| ID | Gewähltes ELF SHA256 | Build-/Produktionsbeleg SHA256 | Unabhängiger Artefaktreview SHA256 |
| --- | --- | --- | --- |
| P-S | `1b155d7c6dd623bfc6cc84926f011b9c0bab0bfd21b3af0259b9a4aae50b4757` | `f726030c40177a0309924c31b4c8f18859fbf01196acba47f6f551177f54d4c7` | `81b5f69006c1f18af0b6f56531d1ffe8e9fcad784f75e3fa266f3cf1bb31db0c` |
| S-S | `5585359729bce8b8016452feac5032ae88fc20ef7f916d88cb7390d69a038b44` | `9bbe05930b040757f0bc6fa3e1a99c83eb03225dbcc70501922afc638cac2804` | `ee9a6df538782acf756863d81a1c232c6977ac6c76385902f6ed672a23577641` |
| P-M | `7e23b49ca180059d1bc51fd5e1dca58e771e5c22a16e61294c83923804c09011` | `68c13346aca8252c667b19c6c975fd0bd77070f0d0dc41bc70086dba405d9ff5` | `f351a36b6105668162ff225c16d66ed11541e862805c0212d9c0d9b70a59802d` |
| S-M | `fb7f834aba7b27bd65b48a417c1d080410d8f891f277109e755b805c84742e1a` | `eea0e4ac1a3604e236a675ca9ff13564640a9e2c4efba17ac356dfd4e140b515` | `0a1aa4abb2b0410bafef9d131e3de974075ae69c53ba8f84cfbe71dd7d6f3ed9` |

Die Patched-Buildbelege sind die tatsächlichen ABI-2-Buildreviews. `S-S`
bezeichnet den rein lesenden Metadatennachtrag zur ursprünglichen
Cargoproduktion; `S-M` bezeichnet das eine neue Stock-Produktionsergebnis. Ihre
unabhängigen Artefaktreviews sind getrennt vom unveränderten Stock-C-Hostreview
`4311a9dd704881736d671f39935db836c676fba28a96503746d4034e336cafbb`.
Alle gewählten SDK-Bibliotheken binden
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.

| ID | Rawsummary SHA256 | Unabhängiger Rawreview SHA256 |
| --- | --- | --- |
| P-S | `4f6823842174b7f10ef2bf5af959c52ba18217fb1270a3c56df569ee53c3bb77` | `4a1a6b6eea0eafcdeb09a7b9dfd67972c3d4d404a53f9473599b76b38433a7cb` |
| S-S | `e4c94a82f3e127fcc643eaada3da7eef2a4406eb88a9fc024d47df921e547851` | `dd8feb74dc32220c09e3b95f053e77748fa9bf9448639266bebfe3456d618980` |
| P-M | `b33e46e2caab6dd0b9d81dea684626415310a936cde8373accf042b5966f10b5` | `7c7d62bef2a0a2f57ffb262bf3834975ea7147c5d21f4e666d308e8fc904bebd` |
| S-M | `b505e146d3e4f3714110db53eb3be540706e144868f273723c40836b8e6fecbf` | `46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2` |

Patched-Belege behalten die vollständigen **158 / 174 Byte** langen Bodys;
Stock behält beide vollständigen **0-Byte**-Bodys. Ursprüngliche Body-/Framing-/
Statusassertions, Auditmeldungen/Regel-IDs, exakt materialisierte Regeln und
native FNV-Ketten bestehen. Bei Stock gilt `lighttpd-1` nur innerhalb des
jeweils getrennten einmaligen Sidecarprozesses: ursprüngliche Methode/URI und
Fall über tatsächliche PID, Eventdatei, Receiptbindung und einzelnen
Schema-2-Snapshot zuordnen. Wiederholte IDs niemals über diese PIDs verbinden.

| ID | Ursprünglicher Status | Native Owner PID | Native TX | Einzelner Snapshot SHA256 |
| --- | --- | --- | --- | --- |
| S-S | 403 | 4122931 | `lighttpd-1` | `79b8583eb23a981ad24b0b36104bfb6ac13423bb18b77360509b5fb0f8f70098` |
| S-S | 429 | 4123046 | `lighttpd-1` | `269fc069eb253375f5a55f04d7a45f5601741050ddd98c2fbfddf83f6d4b5f3f` |
| S-M | 403 | 684098 | `lighttpd-1` | `9101fb5e0dca9e87b8e91530189402ae75662c41e67f920c90310a76d859a067` |
| S-M | 429 | 684190 | `lighttpd-1` | `7143b02c0df2e41c61ba7124e06253b8432301908f98b61602f7085a9c8485c5` |

Der Stock-403-Snapshot hat `engine_decision=block`, `contract_action=deny`; der
429-Snapshot hat `engine_decision=rate_limit`, `contract_action=rate_limit`.
Die nativen Patched-Hostaktionen bleiben für beide Originalstatus `deny`.

Das unabhängige Viereraggregat
`3cc61e107fa132a220827bb0278532db6fcaf292824e74583957696867ffc343`
verzeichnet **404 physische Vergleiche / 337 Dateien**, einschließlich aller
vier Rawmanifeste und vorhandenen Originalassertions-/FNV-/Audit-/Rules-/
Snapshotreader. Der primäre Stock-MSRV-Review
`46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2`
behält den Quellleseschluss **2026-12-29T11:45:54.904735Z**. Das Aggregat ist
ein rein lesender Review gespeicherter Austausche, kein weiterer nativer Lauf.

Die Stock-MSRV-Produktion dauerte **17.517s** mit **4** tatsächlichen Compile-
Zeilen. Die folgende öffentliche CLI führte beide unveränderten Cargo-
Pflichtaktionen aus: Service-`build --locked` und den exakten
`engine_lifecycle`-SDK-Identitätstest. Beide meldeten tatsächlich **0** neue
Compile-Zeilen. Die Patched-MSRV-Produktion behält **54** Compile-Zeilen /
**30.44s** Cargozeit; ihr späterer SDK-Pflichtguard kompilierte **1** Einheit und
bestand **1** Test bei **17** herausgefilterten Tests. Wiederverwendungszähler
sind beobachtete Logfakten, kein vorausgesetztes Cacheergebnis.

Die erhaltene Quellkorrektur bestand **47** gezielte Methoden und den
unabhängigen Quellreview
`83e8a76db784dadd821ea20091cbbf0ae2c1d4fb1e19cacdfd06edf73082f640`.
Ihr echter kanonischer PASS-Log ist
`e23d64d468c3936303d3c092bd1d4452b4ba1c6d2b48650d8a5b1e53ed924aee`
(**74.957s**); normale Komponentenveröffentlichung ist in
`a846edceaf8dfb774faaa5c2d9615287a2e2caf6cc13d27ed6a3824dbb64dfcd`
belegt. Diese Quell-/kanonischen/Veröffentlichungsprüfungen sind historisch
und werden durch diesen reinen Readernachtrag nicht wiederholt. Coverage bleibt
NOT_RUN ohne installiertes `coverage.py`; es gibt keine Prozentbehauptung.

Der ursprüngliche Snapshot-Erwartungs-FAIL, der private `nlink == 1`-STOP, der
erste MSRV-`PRIVATE_MONITOR_ABORT` durch das Readerrennen an der kurzlebigen
`.global-cache-journal` und private Readerpfad-/Schemafehler bleiben erhalten.
Die **684** partiellen Dateien liegen weiter im unveränderten Archiv
`f97feab5fca108bb7d80040a57fdd25b23f0faa7d953c3a5b5b9e30fc9652cd3`.
Kein Fehlerbeleg wird als PASS umbenannt; aus diesen Aufrufer-/Beobachterfehlern
wird kein C-/Rust-/SDK-Defekt abgeleitet.

Root schloss das native Fenster mit
`69e6d9ea0f5416564a3ece97301d77e6450e736f1e3f7c7c5f6793760df90697`: eigene
native/Host-/Cargo-/CLI-Prozesse und Sitzungen sind **0**, tatsächliche eigene
Ports sind weg und kein weiterer Lighttpd-Start ist eingeplant. Root übergab
die serielle Cargo-Home-Schreibberechtigung an Envoy. Nur einzelne Rawdateien
und gewählte Artefaktrecords sind eingefroren; **das vollständige Home und die
Targets bleiben unversiegelt**. Gespeicherte Live-Mappings qualifizieren nur
den belegten Ausführungskontext **UID0** und die jeweiligen PIDs, ohne Nonroot-
oder allgemeine Prozessisolationsbehauptung.

Alle **38** gespeicherten SDK-Bootstrapeingaben behalten ihre Hashes, unabhängige
Bootstrapreproduktion bleibt aber unbelegt. Das SDK mappt weiterhin System-
PCRE außerhalb seines vollständigen Präfixes; eine vollständige SDK-
Abhängigkeitshülle ist damit nicht belegt. Zu diesem Ergebnisnachtrag gehören
keine Code-, Guard-, Originalfall-, Defaultauswahl-, Inventar-/Archiv- oder
Revisionspinänderungen. Daraus folgen keine neue Whole-Main-, P2-, Thread-,
Reload-, Last- oder vollständige Profilqualifikation. **Vollständige
Profilabnahme bleibt 0/10**; die gesamte Migration bleibt unvollständig.

## Vorhandenen Rust-Host-ABI-2-Buildnachweis importieren

`tools/build-rust-host-abi2.py` prüft einen ausdrücklich ausgewählten vorhandenen
Rust-Hostnachweis mit dem Framework-Rust-Hostreader und kopiert dessen exakte
Bytes in ein neues externes Buildverzeichnis. Das Werkzeug kompiliert und
linkt nicht, startet keinen Host, ändert keine historischen Produzentenkennungen
und erteilt keine Laufzeitabnahme. Der aktuelle Parent-/Framework-Ausführungskontext
und die Quellenbindung müssen bereits gültig sein; das interne Profil lautet
`lighttpd-rust-patched-native`. Für die Ausführung über die Framework-Lane gelten
weiterhin die normalen Compiler-, SDK-, Preflight-, Konfigurations- und späteren
Laufzeitanforderungen.

Ein privates physisches Manifest und dessen SHA-256 ausdrücklich auswählen:

```json
{
  "schema": "lighttpd-rust-host-import/v1",
  "review": {"path": "/private/builds/rust-host-review.json", "sha256": "<64 lowercase hex characters>"}
}
```

```sh
"$PYTHON" modsecurity-connectors/lighttpd/tools/build-rust-host-abi2.py \
  --import-manifest "$RUST_HOST_IMPORT_MANIFEST" \
  --import-manifest-sha256 "$RUST_HOST_IMPORT_MANIFEST_SHA256" \
  --build-root "$BUILD_ROOT/rust-host-import"
```

Der importierte Nachweis behält alle neun typisierten Stufenbelege und deren
ursprüngliche Quellen-/Kontext-/Rohbelegreferenzen. Der aktuelle Importadapter
hat eine getrennte Kennung. Der Reader prüft die 340 Quelldateien, ursprünglichen
und transformierten Tupel aus 58 Objekten, Herkunft der generierten Quellen,
tatsächliches SDK/Modul/Archiv, die ausgewählte Bindung von 23 Symbolen und
sechs C-Delegaten sowie drei gemessene Linkbelege. Der normale Archivlink
erfordert alle 33 expliziten Rust-Wurzeln und den zugehörigen tatsächlichen
Nachweis eindeutiger Textsymbole. Vollständige Quellenaufruf- und
Laufzeit-Callbackauflösung außerhalb des ausgewählten Bereichs bleiben unbelegt.

Ein erfolgreicher Import liefert den ausgewählten Nachweispfad und Digest mit
`imported=true`, `fresh_build_performed=false` und `http_executed=false`. Das
belegt ausschließlich die Buildauswahl. Originale HTTP-Fälle, Phasen- und
Bytebereichsverhalten, Owner/P5/Cleanup und unabhängige Live-No-CRS-Herkunft
bleiben getrennte Host-/Profilanforderungen. Vollständige Migrationsabnahme
weiterhin **0/9**.
