# Change Record: CR-20261225-crash-restart

**Sprache:** [English](CR-20261225-crash-restart.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-crash-restart |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `85306f89c9f9b9809574e3ad03139869da070ea6` |

## Motivation und Problemstellung

Ein abgestürzter Dienst ließ seinen privaten Unix-Socket zurück. Nach dem Neustart meldeten die Dienste für forwardAuth und ext_authz `status=ready` und beantworteten jede erlaubte Anfrage mit `503`, bis ein Betreiber die Datei entfernte. Die anderen Dienste starteten nicht. Die Betriebsanleitung beschrieb das als beabsichtigt und überließ das Aufräumen dem Dienstmanager.

## Akzeptanzkriterien

- Nach `SIGKILL` arbeitet jeder Dienst mit privatem Socket nach einem einfachen Neustart wieder.
- Eine zweite Instanz übernimmt nicht den Socket einer laufenden.
- Reguläre Dateien, Symlinks und Sockets anderer Benutzer werden nie entfernt.

## Implementierungsentscheidung und Begründung

Die neue Hilfsfunktion `msconnector_remove_stale_socket` und ihr Go-Gegenstück `privatesocket.RemoveStale` laufen vor `bind()` und nach der vorhandenen Prüfung des privaten Elternverzeichnisses. Sie entfernen den Pfad nur, wenn er ein Socket des effektiven Benutzers ist und `connect()` `ECONNREFUSED` meldet. Der Kernel meldet diesen Fehler bei einem Unix-Stream-Socket nur, wenn niemand lauscht. Geräte- und Inode-Nummer müssen vor dem Entfernen unverändert sein.

Das ersetzt die frühere Regel, dass ein Dienst nie einen Pfad entfernt, den er nicht selbst angelegt hat. Die Regel schützte fremde Dateien vor dem Entfernen. Die neuen Bedingungen erhalten diesen Schutz. Das Aufräumen weiter dem Dienstmanager zu überlassen wurde verworfen, weil eine vergessene Einstellung aus einem Absturz einen dauerhaften Ausfall macht.

## Geänderte Dateien

- `common/include/msconnector/stale_socket.h`, `common/runtime/response_companion_transport.c`, `common/tests/common_contract_test.c`
- `connectors/traefik/src/traefik_engine_service.c`
- `connectors/envoy/ext_proc/internal/privatesocket/`, `connectors/envoy/ext_proc/internal/compositetraefik/uds.go`, `connectors/envoy/ext_proc/cmd/msconnector-envoy-response-observer/main.go`
- `docs/operations-and-security.md` und `docs/operations-and-security.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Start, zweiter Start, `SIGKILL` und Neustart von Traefik-Engine, Envoy-Response-Observer und SPOE-Agent | Der zweite Start schlägt fehl, der erste Dienst bleibt erreichbar; der Neustart lauscht; ein normaler Stopp entfernt den Socket |
| Traefik mit forwardAuth: `SIGKILL` des Dienstes, dann Neustart | `200`; vor der Änderung `503` |
| `make test-common-unit` | Exit 0 |
| `go test ./internal/privatesocket` | Exit 0 |
| `make test-common-runtime-concurrency` | Exit 0, kein Data Race gemeldet |
| Testgruppen `inventory`, `common`, `protocol`, `envoy`, `traefik` und `haproxy` | Exit 0 |
| `make check-bilingual-docs check-doc-links` | Exit 0 |

## Security-Auswirkung

Die Dienste entfernen jetzt in einem weiteren Fall eine Datei. Das Elternverzeichnis muss privat sein, also kann nur derselbe Benutzer den Socket dort angelegt haben. Ein Verbindungsversuch zu einem laufenden Dienst wirkt sich nicht auf dessen Transaktionen aus.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Run-gebundene Runtime-Evidence wurde weder erhoben noch behauptet.

## Bekannte Einschränkungen

Zwei Instanzen, die im selben Moment mit demselben Socket-Pfad starten, werden nicht aufeinander abgestimmt. ext_authz nutzt denselben Code wie forwardAuth, wurde aber nicht hinter Envoy neu gestartet.

## Verbleibende Risiken

Über die genannte Einschränkung hinaus sind keine bekannt.

## Nicht ausgeführte Prüfungen mit Begründung

- Host- und Runtime-Kampagnen: Sie brauchen eine eigene Freigabe.
- RTK und der lokale Sonar-Secrets-Scan: Die Werkzeuge sind in dieser Umgebung nicht verfügbar.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als eigener Commit in einem Draft-Pull-Request geliefert.
