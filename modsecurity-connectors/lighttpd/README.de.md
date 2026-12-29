# Rust-Adapter für lighttpd

**Sprache:** Deutsch | [English](README.md)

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
