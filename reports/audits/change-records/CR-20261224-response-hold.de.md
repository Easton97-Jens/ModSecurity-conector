# Change Record: CR-20261224-response-hold

**Sprache:** [English](CR-20261224-response-hold.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261224-response-hold |
| Datum (UTC) | 2026-12-24 |
| Basis-Revision | `d7bfe0232c1d116ef54efcba58bf03cbb9b71688` |

## Motivation und Problemstellung

Die Connectoren beantworteten einen Treffer in Phase 4 unterschiedlich. Je nach Host und Sendeweise der Anwendung erhielt der Client den Status der Regel, die vollständige ursprüngliche Antwort oder eine scheinbar vollständige Antwort, obwohl `strict` die Verbindung geschlossen hatte. Auch die Zahl paralleler Verbindungen war verschieden: Der lighttpd-Stock-Sidecar bediente 16, die Traefik-Middleware hielt 8 Requests.

## Akzeptanzkriterien

- Mit `safe` und `strict` beantworten Apache, NGINX und beide lighttpd-Wege einen Phase-4-Treffer in einer Antwort bis 64 KiB mit dem Status der Regel.
- In `strict` erkennt ein Client den Abbruch einer längeren Antwort mit angekündigter Länge oder Chunk-Framing.
- `off`, Event-Streams und gRPC behalten ihr Verhalten.
- Der Rückhalt begrenzt nie, was die Engine prüft.
- Auf diesen vier Wegen gelingen mindestens 120 parallele Verbindungen.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| Common | `phase4_hold.h` legt die gemeinsame Grenze von 64 KiB und die Ausnahmen fest. Die Runtime meldet, wenn die Engine eine Antwort bei `SecResponseBodyLimit` abgelehnt hat, damit ein Host sie sofort beenden kann. |
| Apache, NGINX, lighttpd gepatcht, Stock-Sidecar | Sie halten die Header und bis zu 64 KiB des Bodys zurück, bis Phase 4 entschieden hat. In `strict` halten sie auch die letzten Daten einer längeren Antwort zurück. |
| Abgebrochener Upstream | Bricht ein Upstream eine zurückgehaltene Antwort ab, erhält der Client jetzt einen Fehlerstatus statt eines abgeschnittenen `200`. |
| Stock-Sidecar | 128 parallele Verbindungen statt 16. Die neue Option `--max-connections` nimmt 1 bis 1024 an, und der Launcher akzeptiert sie in den Profildateien. |
| Traefik-Middleware | 128 gehaltene Requests statt 8. Die neue Option `maxHeldRequests` nimmt 1 bis 4096 an. |
| Traefik-Engine-Dienst | 128 parallele Worker statt 64. `--max-workers` nimmt bis 1024 statt bis 256 an. |
| Autorisierungsdienst von ext_authz und forwardAuth | 128 parallele Verbindungen statt 8. `--max-connections` nimmt bis 1024 statt bis 64 an. |
| Envoy ext_proc | Werte von Request-Headern dürfen länger als 4096 Bytes sein; es gelten die konfigurierten Header-Grenzen. Die Request-Zeile darf 8192 Bytes haben. |
| Status | Request-Header über der Grenze ergeben `431` statt `413`. |
| `.gitleaksignore` | Einträge, die kein geprüfter Branch braucht, wurden entfernt. |
| Dokumentation | `docs/phase4-mode-budget.de.md` beschreibt den Rückhalt einmal für alle Connectoren. Die übrigen Dokumente verweisen darauf. |

Eine kleinere Grenze ließe viele gewöhnliche Seiten ungeschützt. Eine größere kostet Arbeitsspeicher je Verbindung und verzögert mehr Antworten. HAProxy, Envoy und Traefik folgen in eigenen Änderungen.

## Geänderte Dateien

- `common/include/msconnector/phase4_hold.h`, `common/runtime/`, `common/src/error.c`
- `connectors/apache/src/`, `connectors/nginx/src/`, `connectors/lighttpd/`
- `connectors/envoy/ext_proc/`, `connectors/traefik/native_middleware/`, `connectors/traefik/src/`
- `.gitleaksignore`, `.codex/context/phase4-target-semantics.md`
- `connectors/apache/capabilities.json`, `connectors/nginx/capabilities.json`, `connectors/lighttpd/capabilities.json`
- `README.md` und `README.de.md` (Connector-Status), `docs/`, `common/docs/`, die README-Dateien der geänderten Connectoren und ihrer Beispiele
- Generiert: Apache-Konfigurationsreferenz und `reports/connector-configuration-inventory.json`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1. Die Hosts waren Apache httpd 2.4.72, NGINX 1.31.11 und lighttpd mit libModSecurity 3.0.19.

| Befehl | Ergebnis |
| --- | --- |
| Vergleich der vier Wege mit je 52 Prüfungen, `safe` und `strict` | Phase 1 bis 4 liefern auf allen Wegen das gleiche Ergebnis; 120 von 120 parallelen Anfragen gelingen |
| Antworten mit 64 KiB und mit einem Byte mehr, mit angekündigter Länge und mit Chunk-Framing | exakte Grenze auf allen Wegen |
| NGINX mit HTTP/1.1, HTTP/2 und Server-Side-Includes | erwartete Ergebnisse |
| 120 parallele Requests über Traefik nativ und Envoy ext_authz | 120 von 120 gelingen; vorher 8 und 90 bis 120 |
| Builds mit `-Wall -Wextra -Werror` | Exit 0 |
| Aktive Testgruppen des Frameworks, 17 Gruppen | gleiches Ergebnis wie auf der Basisrevision: 14 bestehen, 3 scheitern wegen der lokalen Umgebung |
| Framework-Module für Apache, NGINX, lighttpd und die Optionsreferenz | Exit 0 |
| Prüfungen für Generator, Zweisprachigkeit, Links, Variablen, Pfade, Beispielmatrix und SPDX | Exit 0 |
| `gitleaks` für die Commits | keine Funde |

## Security-Auswirkung

Eine Phase-4-Regel schützt jetzt mehr Antworten, weil der Client vor der Entscheidung nichts erhält. Keine Regelprüfung, Grenze oder Schwärzung wird schwächer. Der Rückhalt braucht bis zu 64 KiB Arbeitsspeicher je wartender Antwort. Die höheren Verbindungsgrenzen erhöhen ebenfalls den maximalen Speicherbedarf.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Laufgebundene Runtime-Evidence wurde weder erhoben noch behauptet.

## Bekannte Einschränkungen

- Eine langsame Antwort bis 64 KiB erreicht den Client erst an ihrem Ende.
- Hinter dem Stock-Sidecar kann ein Client einen Abbruch in `strict` nicht erkennen, wenn die Antwort mit der Verbindung endet.
- Außerhalb von Phase 4 unterscheiden sich die Hosts weiterhin. Apache nimmt standardmäßig höchstens 100 Request-Header an, NGINX Request-Bodys bis 1 MiB.
- Ein abgebrochener Upstream ergibt im gepatchten lighttpd `500`, auf den anderen Wegen `502`.
- Die Optionsreferenzen nennen `--max-connections` und `maxHeldRequests` noch nicht. Ihr Generator gehört zum Framework.

## Verbleibende Risiken

Eine Anwendung, die ihre Teilausgabe früh braucht, muss `off` oder einen Event-Stream-Typ verwenden. Das ändert das Verhalten bestehender Installationen mit `safe` und `strict`.

## Nicht ausgeführte Prüfungen mit Begründung

- Host- und Runtime-Kampagnen: Sie benötigen eine gesonderte Freigabe.
- Lokaler Sonar-Secrets-Scan: Stattdessen hat `gitleaks` die Commits geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-PR für CI und SonarQube Cloud geliefert.
