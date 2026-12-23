# Rust-Sidecar für stock-lighttpd

**Sprache:** Deutsch | [English](README.md)

`lighttpd_stock_sidecar` besitzt den HTTP/1.1-Austausch und verwendet Core
`Runtime`/`RuntimeTransaction` mit libModSecurity über modsecurity-rs.
Requests fließen vor der Wiedergabe an einen festen Origin in einen privaten
Dateispool; Responses fließen fortlaufend in 2-KiB-Blöcken. Das native Plugin
für gepatchtes lighttpd ist ein eigenes, noch unvollständiges Profil.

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
