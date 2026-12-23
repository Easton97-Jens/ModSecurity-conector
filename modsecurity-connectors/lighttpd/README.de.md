# Rust-Sidecar für stock-lighttpd

**Sprache:** [English](README.md) | Deutsch

`lighttpd_stock_sidecar` verwendet Core `Runtime`/`RuntimeTransaction` und das
libModSecurity-Backend über modsecurity-rs. Der aktuelle HTTP/1-Transport
puffert Request und Response jeweils bis 1 MiB und beendet P4 vor dem Senden
der Antwort. Kanonisches C-Streaming, privater Spool/Replay, CLI und Parität
physischer Schreibvorgänge/später Aktionen bleiben verbindliche Migrationsarbeit.
Das native Plugin für gepatchtes lighttpd ist ein eigenes, noch offenes Profil.

Genau einen nicht leeren Operator-Eingang wählen:

- `LIGHTTPD_STOCK_RUNTIME_CONFIG`: eine echte gemeinsame Runtime-Konfiguration;
- `LIGHTTPD_STOCK_RULES_FILE`: der erhaltene reine Regeleingang mit nativen
  Streaming-Body-APIs, `phase4_mode=off` und `x-request-id`.

Mit expliziten SDK-Include-/Bibliotheksverzeichnissen und externem
`CARGO_TARGET_DIR` über `cargo build --locked -p
modsecurity-connector-lighttpd` bauen. Beispiel:

```sh
LIGHTTPD_STOCK_RUNTIME_CONFIG=/private/lighttpd/runtime.conf \
LIGHTTPD_STOCK_LISTEN=127.0.0.1:8081 \
LIGHTTPD_STOCK_UPSTREAM=127.0.0.1:8082 \
MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID=operator-run \
  "$CARGO_TARGET_DIR/debug/lighttpd_stock_sidecar"
```

Beim Wechsel den anderen Eingang entfernen. Eine Konfiguration kann enthalten:

```ini
enabled=on
rules_file=/private/lighttpd/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/lighttpd/events.jsonl
```

Beide nativen Body-Modi müssen wie in der kanonischen Integration `streaming`
sein. Dies benennt den Core-/Native-API-Modus; der aktuelle HTTP-Transport
sammelt weiterhin den vollständigen Body. Vertrauenswürdige Konfigurationsdateien
und bestehende private Event-Eltern-/Pfadanforderungen des Core verwenden.
Core-Header-/Event-Budgets gelten zusätzlich zu Transportgrenzen. Native
Inspektionsgrenzen und Reject/ProcessPartial gehören zu libModSecurity.
Natives Body-Reject kann 403 liefern; die aktuelle HTTP-Puffergrenze von 1 MiB
liefert für Requests 413 und für Responses 502. Das sind getrennte Regeln.

| Einstellung oder Grenze | Aktuelles Verhalten |
| --- | --- |
| `LIGHTTPD_STOCK_LISTEN` | Standard `127.0.0.1:8081`; nur Loopback; Port null ist erlaubt |
| `LIGHTTPD_STOCK_UPSTREAM` | Erforderliche Loopback-Socketadresse mit Port ungleich null; darf nicht dem Listener entsprechen |
| `MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID` | Optionale Operator-Provenienz, höchstens 80 ASCII-alphanumerische/`._-`-Bytes; leer/nicht gesetzt lässt sie weg |
| Gleichzeitige Verbindungen | 16 lokale I/O-Futures auf einem Executor mit einem Thread |
| Austausch-/Verbindungsfrist | 10 Sekunden / 20 Sekunden; synchrone native Aufrufe sind nicht präemptiv unterbrechbar |
| HTTP-Header | 128 Felder, 128 KiB Parserpuffer, zusätzlich echte Core-Budgets |
| Body-Pufferung | Höchstens 1 MiB je Body; noch kein Dateispool und keine fortlaufende Response-Ausgabe |

Native Handles bleiben über `Rc` nicht-Send auf diesem Executor. Das ist
I/O-Nebenläufigkeit, keine geprüften Mehrkern-Worker oder harte native
Unterbrechung. Event-Identität: Connector `lighttpd`, Integration
`stock-lighttpd-sidecar`, kanonisches Profil `lighttpd-stock`. Die Operator-Run-ID
geht durch die vertrauenswürdige Core-API und ist nicht per Request wählbar.
Transaktions-IDs folgen nun der konfigurierten Core-Regel mit 128-Byte-Grenze
statt des alten fest eingebauten 64-Byte-`x-request-id`-Selektors. Kopierte
Operator-Identität verwendet das bereits ausgewählte zeroize 1.9.2.

Der Transport behält einen festen Origin, prüft Host/Origin-Form-Ziele,
verweigert CONNECT/Upgrades, entfernt Hop-by-Hop-Felder und lehnt Trailer ab.
HEAD-, 204- und 304-Antworten haben keinen Body. HEAD erhält eine angegebene
Länge; der vorhandene Hyper-Transport lässt die optionale 304-Länge weg.
Das ist nach [RFC 9110 Abschnitt 8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6)
gültig und beweist keine vollständige Referenz-Headerparität. Chunked-Bodys ohne
Trailer werden angenommen und vor Inspektion/Weiterleitung zusammengesetzt.

Core besitzt geordnete Verarbeitung, P5/Finalisierung und natives Cleanup.
Bekannte Framing-Fehler und Body-Grenzen behalten ihre Ursache; ein abgelaufener
Austausch erfasst Timeout. SIGTERM/SIGINT beendet die Zulassung und bricht
laufende lokale Verbindungen ab; unfertige Besitzer erfassen Connector-Fehler,
ohne einen Client-/Upstream-Disconnect zu erfinden. Durchsetzbare native Sperren
bleiben auch bei Logging-Fehler erhalten. Startup-/Native-Diagnosen geben weder
rohen Regeltext noch Operator-Dateipfade aus.

Zwölf echte Programm-/SDK-Tests prüfen P1-P4, Redirects, Legacy-Auswahl,
konfigurierte IDs/Header-Budgets und Erholung, natives Reject, Host-Body-Grenzen,
Chunked/Trailer/bodylose HTTP-Antworten, Protokollfehler, Timeout, SIGTERM und
Startup-Verweigerung. JSON-Prüfungen erfassen ursprüngliche Identitäten,
transaktionsübergreifende Event-Verknüpfungen und ein Cleanup je Transaktion.
Hashes werden dabei nicht unabhängig neu berechnet. Die reine Testkante zu
serde_json verwendet den bereits geprüften gepinnten Graphen.

Aktuell finalisiert die Transaktion, bevor Hyper die gepufferte Antwort schreibt.
Es gibt keine physische Schreibbestätigung oder Host-Aktionsevents. Diese Tests
belegen keinen echten lighttpd-Host, kanonischen Streaming-/Spooltransport,
vollständigen C-Differentialtest, Faults/Fuzz/Mutation/Last, Reload oder
Mehrkernabnahme. All dies bleibt erforderlich; dieser Stand ersetzt die
aufbewahrten Referenzen noch nicht.
