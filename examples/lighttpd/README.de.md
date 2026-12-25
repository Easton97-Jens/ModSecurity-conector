# lighttpd-Beispiele

**Sprache:** [English](README.md) | Deutsch

## Integration und Grenze

Stock verwendet den Repository-Sidecar für den vollständigen Austausch zwischen
Client und privatem Backend. Patched verwendet `mod_msconnector` mit dem
passenden Framework-synchronisierten gepatchten lighttpd-Host. Beide liefern
P1--P4-Eingaben über ihre jeweilige Integration.

## Profile

### Logische Lösungsbündel

| Lösung | Off | Safe | Strict | All | Hostvoraussetzungen |
| --- | --- | --- | --- | --- | --- |
| Stock | [Bündel](stock/off/) | [Bündel](stock/safe/) | [Bündel](stock/strict/) | [Bündel](stock/all/) | Nativer Sidecar, privates Backend, Runtime-Datei und `stock-sidecar.args`. |
| Patched | [Bündel](patched/off/) | [Bündel](patched/safe/) | [Bündel](patched/strict/) | [Bündel](patched/all/) | Passendes gepatchtes Host-/Modulpaar, Hostkonfiguration und Runtime-Datei. |

Die Stock-Beispiele lauschen an `127.0.0.1:8080` und leiten zum privaten Backend
an `127.0.0.1:8081` weiter. Patched-Beispiele wählen
`msconnector.request-body-gate = "pre-upstream"` und prüfen Identity-HTTP/1.1-
Entities über `mod_proxy`. Ihr Umfang schließt komprimierte, HTTP/2-, HTTP/3-,
File- und Zero-Copy-Responses aus.

### P1-P4-Vertrag

P1/P2 sind Request-Header/-Body und P3/P4 Response-Header/-Body. Common Runtime
wählt die Entscheidung, und der Adapter führt die unterstützte Hostaktion aus.

### DetectionOnly-Profil

Die ältere [DetectionOnly-Runtime-Datei](detection-only/msconnector-runtime.conf)
ist ein natives Kompatibilitätsbeispiel. Ihre [DetectionOnly-Regeln](rules/detection-only.conf)
bewerten und protokollieren Treffer bei deaktivierten disruptiven Engine-Aktionen.
Für die vollständige Topologie die Stock- oder Patched-Bündel oben verwenden.

### Deaktiviertes Profil

[disabled/lighttpd.conf](disabled/lighttpd.conf) setzt
`msconnector.enabled = "disable"` und benötigt keine Runtime-Datei. Die
[Engine-Off-Regeln](rules/engine-off.conf) lassen den Connector bei deaktivierter
Engine-Regelauswertung aktiv.

## Anzupassende Werte

Modul-ABI und Installationspfade, Document Root, Logs, PID-/Upload-Pfade,
Listener, Upstreams, Runtime-Dateien und geprüfte Regelpfade anpassen.
Runtime- und Ereignisverzeichnisse mit passenden Service-Berechtigungen anlegen.
Eine Regelquelle aktivieren und transaktionsspezifische IDs verwenden.
Event-JSONL auf Metadaten begrenzen.

## Konfigurationsreferenz

Die generierte [Konfigurationsreferenz](configuration-reference.de.md) beschreibt
Host-Direktiven, Common-Runtime-Felder und Kompatibilitätskonfiguration.
Vom gewählten Host unterstützte Body-Modi wählen. Body-Inspektionslimits und
Aktionen mit [Konfiguration](../../docs/configuration.de.md) in Engine-Regeln festlegen.

## P1--P4-Safe-Absicht

Safe wählt Streaming-Eingaben mit `phase4_mode=safe`. Eine Antwort bis 64 KiB
wartet auf Phase 4, eine Regel bestimmt also ihren Status. Eine längere Antwort
hat bereits begonnen, ihr Treffer wird nur protokolliert. Siehe
[Rückhalt der Antwort](../../docs/phase4-mode-budget.de.md#rückhalt-der-antwort).
`off` deaktiviert die zusätzliche Late-Policy und bewahrt native
Interventions-/Fehlerbehandlung.
`all` verwendet die bestehende Policy `strict`. Clientbeobachtbares Verhalten
in einem passenden Hostlauf validieren.

## No-CRS-Regeln

Eine geprüfte Regeldatei installieren und in der Runtime-Konfiguration wählen.
Die [No-CRS-Baseline](../../modules/ModSecurity-test-Framework/tests/rules/no-crs-baseline.conf)
ist die Quelle des Repository-Testprofils. Phasen-IDs und Engine-Modi erläutern
die [Beispielübersicht](../README.de.md) und [Regelbeispiele](../common/rule-examples.de.md).

## Sidecar-Kompatibilität

Das ältere [Host-only-Proxybeispiel](compatibility-sidecar/lighttpd-sidecar-proxy.conf)
zeigt Routing zu einem betreiberseitigen Sidecar. Listener, Backend, Modul- und
Logpfade anpassen. Für Connector-Lifecycle-Konfiguration ein vollständiges
Stock- oder Patched-Bündel oben wählen.

## Stock-Service-Einrichtung

Der Launcher liest feste `stock-sidecar.args`-Dateien und startet die installierte
native Komponente unter `/usr/libexec/msconnector/lighttpd-stock-sidecar`.
Die Dateien liefern `--config`, `--listen`, `--upstream` und `--timeout-ms`.
Beide Endpunkte müssen literale Loopback-Adressen sein. Ein zusätzlicher Eintrag
`--max-connections` setzt die Zahl gleichzeitiger Verbindungen von 1 bis 1024,
der Standard ist 128. Nach Installation der
Komponente und Anpassung der Regel-/Ereignispfade als Service-UID aus dem
Repository-Root starten.

~~~sh
python3 connectors/lighttpd/launch_stock_sidecar.py --profile safe
~~~

Akzeptierte Profile sind `all`, `off`, `safe` und `strict`. `--install-root`
verlagert die festen Komponenten-, absoluten Konfigurations- und Spoolpfade für
gestufte Installationen. Externe Builds am festen Komponentenpfad bereitstellen.
Der Launcher prüft Eigentümer, Berechtigungen und nativen Artefakttyp und führt
das Programm über einen festgehaltenen Deskriptor aus.

Spoolverzeichnisse unter `/var/lib/msconnector/lighttpd-stock/{all,off,safe,strict}`
müssen der effektiven UID gehören und Modus 0700 haben. Der Launcher erstellt
fehlende Kinder bei vorhandenen Schreibrechten seiner UID und weist unsichere
bestehende Pfade ab. Ein Administrator kann Vorfahren und ausgewähltes
Profilverzeichnis mit tatsächlicher Service-UID/-GID bereitstellen.
Die Befehle beschreiben die Erstbereitstellung.

~~~sh
install -d -o root -g root -m 0755 /var/lib/msconnector /var/lib/msconnector/lighttpd-stock
install -d -o SERVICE_UID -g SERVICE_GID -m 0700 /var/lib/msconnector/lighttpd-stock/safe
~~~

Konfigurationsvorfahren wie `/etc/lighttpd` dürfen Modus 0755 behalten.
Spool-Zulassung verwendet standardmäßig `--spool-capacity-bytes` 268435456
(256 MiB) für die Summe offener Reservierungen und `--spool-free-reserve-bytes`
67108864 (64 MiB) für verfügbaren freien Speicher. Nach P1-Allow allokiert der
Service die deklarierte Request-Länge mit `posix_fallocate` und prüft freien
Speicher vor der Body-Inspektion erneut. Allokationsfehler liefern 503 mit einem
Connector-Ressourcenfehler. Reservierungen bestehen bis zum Deskriptorschluss,
und eine Verzeichnissperre verhindert parallele Sidecars mit demselben Spool.
Synchrone Allokation kann Deadline-Prüfungen überdauern.

## Validierung

Für Patched das passende Host-/Modulpaar installieren, die Konfiguration
anpassen und die installierte Hostdatei prüfen. Für Stock private
Backend-Konfiguration und die Sidecar-Einrichtung oben prüfen.
Der folgende Pfad ist ein Installationsbeispiel.

~~~sh
lighttpd -tt -f /etc/lighttpd/lighttpd.conf
~~~

Dies prüft Syntax und lesbare Eingaben. Die [Testanleitung](../../docs/testing-and-evidence.de.md)
beschreibt Runtime-Validierung.

## Strict-Profilgrenze <a id="strict-profilgrenze"></a>

Patched HTTP/1.1 verlangt `response_body_mode=streaming` für
`phase4_mode=strict`. Host und Modul müssen zusammenpassen und der Host muss
`http_chunk_msconnector_abort_response()` exportieren.

Stock akzeptiert `phase4_mode=strict` und kann die Clientverbindung schließen.
Der Sidecar hält die letzten Daten bis zur Entscheidung zurück. Ein Treffer lässt
eine Antwort mit `Content-Length` oder Chunk-Framing deshalb unvollständig. Für
einen Strict-Nachweis Regel, Hostaktion, übertragene Bytezahl und Clientabschluss
korrelieren.

## Framing des Stock-Sidecars <a id="framing-des-stock-sidecars"></a>

Der Stock-Sidecar akzeptiert einen HTTP/1.1-Austausch pro Clientverbindung.
Ein Request-Body nutzt ein gültiges `Content-Length` oder
`Transfer-Encoding: chunked`; einen Chunked-Body dekodiert der Sidecar in seine
private Dateipufferung und spielt ihn mit `Content-Length` zum Upstream ab. Ein
Response-Body nutzt sein `Content-Length`, `Transfer-Encoding: chunked` oder
endet, wenn beides fehlt, mit einem sauberen Upstream-EOF. Eine
Chunked-Response erreicht den Client als Chunks; ihr letzter Chunk folgt dem
P4-Ergebnis. Ein Client-Request mit einer anderen Codierung, einem
`Content-Length` neben der Codierung oder einem Upgrade wird mit `400`
beantwortet. Eine Backend-Antwort mit solchem Framing, Upgrade oder `101` wird
nicht weitergeleitet; der Client erhält `502`. Die
[Sidecar-Hinweise](../../connectors/lighttpd/stock_sidecar/README.de.md#chunked-transfer-coding)
nennen alle akzeptierten und abgelehnten Felder und die Chunked-Limits.

## Verwandtes Material

- [lighttpd-Connector-Anleitung](../../connectors/lighttpd/README.de.md)
- [Repository-Beispielübersicht](../README.de.md)
