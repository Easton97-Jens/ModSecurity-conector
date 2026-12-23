# Envoy-Rust-gRPC-Dienst

**Sprache:** Deutsch | [English](README.md)

`engvoyext_proc` verwendet das tatsächliche libModSecurity-Backend über Core
`Runtime`/`RuntimeTransaction`. Ein eigener nativer Besitzer verarbeitet
zugelassene gRPC-Streams mit begrenzten Kanälen und lokalen Futures. Native
Handles bleiben auf diesem Thread. Dies ist I/O-Nebenläufigkeit; CPU-/Prozess-
Worker und harte native Unterbrechung bleiben erforderliche Migrationsarbeit.

Der Operator wählt genau einen nicht leeren Eingang:

- `ENGVOYEXT_PROC_RUNTIME_CONFIG`: gemeinsame Runtime-Konfigurationsdatei;
- `ENGVOYEXT_PROC_RULES_FILE`: erhaltener reiner Regeleinstieg mit Streaming-
  Request-/Response-Bodies, `phase4_mode=off` und `x-request-id`-Auswahl.

Mit ausdrücklich gewähltem SDK `cargo build -p
modsecurity-connector-envoy-ext-proc --locked` bauen. Beispiel:

```sh
ENGVOYEXT_PROC_RUNTIME_CONFIG=/private/envoy/runtime.conf \
MSCONNECTOR_ENVOY_NATIVE_RUN_ID=operator-run \
ENGVOYEXT_PROC_LISTEN=127.0.0.1:9903 \
  "$CARGO_TARGET_DIR/debug/engvoyext_proc"
```

Beim Wechsel den anderen Eingang aus der Umgebung entfernen. Konfigurationsbeispiel:

```ini
enabled=on
rules_file=/private/envoy/rules.conf
request_body_mode=streaming
response_body_mode=streaming
phase4_mode=off
transaction_id_header=x-request-id
event_path=/private/envoy/events.jsonl
```

Vertrauenswürdige Operatordateien und bestehende Core-Pfad-/Berechtigungsregeln
verwenden. Das Eventziel benötigt ein eigenes privates Elternverzeichnis.
Request-Modus darf `streaming` oder `buffered` sein; Response-Modus muss
`streaming` bleiben. Damit bleibt die Buffered-Request-Unterstützung des
Integrationsziels erhalten. Envoys Verarbeitungsmodus passend konfigurieren;
der Dienst konfiguriert den externen Host nicht um. Die
[Streaming-Vorlage](../../connectors/envoy/config/envoy-ext-proc-streaming.yaml.in)
liefert außerdem die nötigen Request-Transportattribute.

`MSCONNECTOR_ENVOY_NATIVE_RUN_ID` ist optionale Operator-Provenienz mit höchstens
80 ASCII-Buchstaben/Ziffern/`._-`-Byte; leer/nicht gesetzt bedeutet keine Run-ID.
Der Wert erreicht Cores Trusted-Run-ID-API. Request-Header und Processing-
Attribute können ihn nicht auswählen. Eventidentität ist Connector `envoy`,
Integration `ext_proc`, kanonisches Profil `envoy-ext-proc`. Transaktions-IDs
stammen aus der tatsächlichen Runtime-Konfiguration und werden als dynamische
Metadaten `msconnector/transaction.id` zurückgegeben. Envoy muss den untypisierten
Namensraum `msconnector` empfangen.

Der Dienst bleibt unverschlüsselt und ohne Authentifizierung, Standard
`127.0.0.1:9903`. Die RPC-Vertrauensgrenze der Installation schützen. Bestehende
Einstellungen bleiben verfügbar:

| Einstellung | Standard / Verhalten |
| --- | --- |
| `ENGVOYEXT_PROC_LISTEN` | `127.0.0.1:9903`; Composite-Modus verlangt Loopback |
| `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES` | 4194304; je decodierter Nachricht, kein natives Gesamtinspektionslimit |
| `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS` | 64, begrenzt auf 128 |
| `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS` | 30000 |
| `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS` | 300000 ab Zulassung |
| `ENGVOYEXT_PROC_COMPOSITE` | `1` aktiviert bestehende gRPC-Autorisierungs-/Response-Zuordnung; Standard `0` |

Core-Konfiguration steuert zusätzlich normale Header- und Eventbudgets.
Bestehende Transportobergrenzen bleiben wirksam. Native Inspektionsgrenzen und
Reject-/ProcessPartial-Policy gehören libModSecurity. Ein Chunk-Append erfindet
kein Body-EOS; die native Entscheidung endet erst am erklärten EOS oder Trailer.
P1-/P2- und Pre-Commit-P3-Eingriffe erzeugen die geprüfte ImmediateResponse.

Nach der Response-Header-Protokollstufe markieren Body-Callbacks die Antwort
wie die erhaltene Bridge konservativ als committed. Eine abgeschlossene späte
Regel im Off-/Safe-Modus erlaubt RPC-Continue; native P4/Audit laufen weiter.
Strict liefert gRPC `ABORTED`. Nativer Response-Body-Reject liefert auch unter
Safe einen terminalen gRPC-Fehler und kann keine reine Regel-Continue-Antwort
werden. Dies sind RPC-Ausgänge. Der Adapter erfindet keinen beobachteten
Downstream-HTTP-Status, physischen Verbindungsabbruch oder Host-Action-Event.

Bekannte Lesefristen erreichen die ursprüngliche native Transaktion als
Engine-Timeout. Ungültige Reihenfolge/EOF dokumentiert einen Protokollfehler;
sonst dokumentiert Drop eines unfertigen Besitzers lokalen Connectorfehler und
erhält bereits bekannte Ursachen. P5 und natives Cleanup nutzen Core-Besitz.
SIGTERM/SIGINT stoppt die Annahme und drainiert Streams vor dem Join des
Besitzers. Native Callbacks bleiben synchron; Fristen werden um Aufrufe geprüft
und unterbrechen keinen Callback. Kopierte Transaktions-/Run-IDs verwenden
bereits ausgewähltes zeroize 1.9.2. Startup-/Eingangsfehlerlogs klassifizieren
Fehler ohne Regeltext, Operatorpfade oder Peer-Statusmeldungen auszugeben.

Der gRPC-Composite-Pfad überträgt die ursprüngliche Sitzung weiterhin durch
seine bestehende einmalige Zuordnung. Ein echter SDK-Test beobachtet erst
Autorisierung, dann Response-Verarbeitung mit einer Transaktions-ID und einem
Cleanup. Damit sind kanonischer ext_authz-Registry-/Lease-Besitz und der eigene
HTTP-/MRC1-Dienst noch nicht abgeschlossen; sie bleiben Migrationsarbeit.

Dreizehn echte Programm-/SDK-Tests prüfen vorhandenes P1-P4-/Auditverhalten,
gepuffertes P2, konfigurierte Budgets und Annahmeerholung, Operator-Run-ID,
normales/Timeout-Cleanup, nativen Reject an EOS, Safe-/Strict-RPC-Ausgänge,
Observability, Composite-Kontinuität, Startup-Ablehnung und geordneten Shutdown.
JSON-Prüfungen prüfen Eventidentität, Verkettung und Cleanup-Anzahl. Unabhängige
Hash-Neuberechnung und voller C-/Eventvergleich bleiben eigene Nachweise.
Der standardmäßige serde_json-Testleser ergänzt nur geprüfte Pakete im Dev-
Graph; vorhandene gelockte Paketversionen bleiben gleich.

Vollständige Envoy-Host-/physische späte Aktionsabnahme, weitere HTTP-/ext_authz-
Übernahme, umfassende Konfigurations-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastparität
und Mehrkernqualifikation bleiben offen. Erhaltene C-/Go-Referenzen bleiben bis
zur passenden Abnahme verfügbar. Parent-Gitlink/Pins und MRTS bleiben unverändert.
