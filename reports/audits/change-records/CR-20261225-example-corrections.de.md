# Change Record: CR-20261225-example-corrections

**Sprache:** [English](CR-20261225-example-corrections.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-example-corrections |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `5136ac3306efb88b144911b8e85c2a4ab993408b` |

## Motivation und Problemstellung

Mehrere mitgelieferte Beispiele funktionierten so nicht. NGINX lehnte sein Beispiel ab, weil der Abschnitt `events` fehlte. Traefik lud das Observer-Plugin des forwardAuth-Beispiels nicht und beantwortete jede Anfrage mit `404`. In den Beispielen für ext_authz und forwardAuth griffen Regeln auf die meisten Request-Header nie, weil der Proxy diese Header nicht weitergab. Bei etwa 120 parallelen Anfragen beantworteten die Beispiele für ext_authz und SPOE/SPOP einige davon mit `503`.

## Akzeptanzkriterien

- Jedes korrigierte Beispiel startet mit seinem echten Host. Die dokumentierte Ausnahme ist `strict` und `all` bei den beiden Autorisierungsvarianten, deren Dienst Strict ablehnt.
- Regeln in den Phasen 1 bis 3 blockieren mit dem Status oder Redirect, den die Regel setzt.
- 480 Anfragen, davon 120 gleichzeitig, gelingen alle.
- Eine fehlende Antwort des Agenten wird wie dokumentiert abgewiesen.
- README und Anleitungen bezeichnen ext_authz und forwardAuth als eingeschränkte Varianten.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| NGINX | Die Beispiele enthalten den nötigen Abschnitt `events`. |
| Traefik forwardAuth | Mit `useUnsafe: true` lädt Traefik das Observer-Plugin, das die Identität der Gegenstelle seines Sockets liest. Die Beispiele schränken die Request-Header nicht mehr ein und behalten die Request-Methode bei. |
| Envoy ext_authz | `allowed_headers` gibt jeden Request-Header weiter. |
| Response-Companion | Die Beispiele für ext_authz und forwardAuth erlauben 256 ausstehende Übergaben und 512 Einträge. Der Listen-Backlog beträgt 1024 statt 32, weil `connect()` bei vollem Backlog sofort scheitert. |
| HAProxy SPOE/SPOP | HAProxy öffnet höchstens 8 Verbindungen zum Agenten und reiht weitere Anfragen ein. Der Agent hat 16 Worker und 256 Transaktionen. Alle Profile setzen Status und Redirect einer Regel um und antworten mit `503`, wenn der Agent keine Entscheidung geschickt hat. |
| Dokumentation | Der Status der Connectoren, die Anleitungen für Envoy und Traefik und die Hinweise zu den Beispielen beschreiben das gemessene Verhalten. |

Eine höhere Zahl an Workern allein beseitigte die `503`-Antworten des SPOE/SPOP-Profils nicht. Die Warteschlange in HAProxy beseitigte sie. Die einkompilierten Vorgaben des Response-Companions bleiben unverändert, weil sie den Speicher jeder Installation begrenzen.

## Geänderte Dateien

- `common/runtime/response_companion_transport.c`
- `examples/nginx/`, `examples/traefik/forwardauth/`, `examples/envoy/ext-authz/`, `examples/haproxy/`
- `README.md`, `docs/connectors/envoy.md`, `docs/connectors/traefik.md`, `connectors/traefik/README.md` und ihre deutschen Fassungen
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1, außer den NGINX-Beispielen, die ihre eigene Listen-Adresse verwenden. Die Hosts waren Apache httpd 2.4.72, NGINX 1.31.11, HAProxy 3.2.29, Envoy 1.40.2 und Traefik 3.8.3 mit libModSecurity 3.0.19. Pfade, Ports und Benutzer-IDs der Beispiele wurden an die Testmaschine angepasst.

| Befehl | Ergebnis |
| --- | --- |
| Beispielprofile an den echten Hosts mit Anfragen für die Phasen 1 bis 4, `HEAD`, `204` und dauerhafte Verbindungen | Die Phasen 1 bis 3 liefern in jedem geprüften Profil den Status oder Redirect der Regel |
| 480 Anfragen, davon 120 gleichzeitig | Alle `200` bei Apache, NGINX, HAProxy HTX und SPOE/SPOP, Envoy ext_authz und ext_proc sowie Traefik forwardAuth |
| Dieselbe Last vor der Änderung | ext_authz: 130 von 480 mit `503`; SPOE/SPOP: 179 bis 195 von 480 mit `503` |
| SPOE/SPOP mit einem Backend, das 0,5 Sekunden braucht | 480 von 480 mit 256 Transaktionen, 322 von 480 mit 64 |
| Traefik forwardAuth mit `GET`, `POST`, `PUT` und `DELETE` | Die Methode erreicht die Regeln; Phase 2 blockiert `POST` und `PUT` |
| Traefik forwardAuth mit gefälschten URI-Headern | Der Dienst prüft die URI, die Traefik routet |
| `make test-common-unit`, `make test-common-runtime-concurrency` | Exit 0, kein Data Race gemeldet |
| Aktive Inventarprüfung und die Gruppen `inventory`, `common`, `protocol`, `nginx`, `haproxy`, `envoy` und `traefik` | Exit 0 |
| `make check-connector-config-reference`, `check-bilingual-docs`, `check-doc-links`, `check-variable-documentation`, `check-test-matrix` | Exit 0 |
| `gitleaks` für den Commit | keine Funde |

## Security-Auswirkung

Mehr Request-Header erreichen die lokalen Autorisierungsdienste, auch Cookies und Anmeldedaten. Die Dienste lauschen nur auf Loopback, und die Anleitungen weisen darauf hin. Dafür greifen Regeln auf diese Header jetzt. `useUnsafe` gilt nur für das Observer-Plugin dieses Repositorys. Die SPOE/SPOP-Beispiele weisen eine Anfrage ohne Entscheidung des Agenten ab.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Run-gebundene Runtime-Evidence wurde weder erhoben noch behauptet.

## Bekannte Einschränkungen

- ext_authz und forwardAuth unterstützen kein Strict und prüfen Request-Bodys nur bis zur konfigurierten Grenze.
- Die Regeldateien der Beispiele nutzen weiterhin `IncludeOptional`, das libModSecurity 3.0.19 ablehnt. Zuerst muss die Optionsreferenz im Framework einen Ersatz akzeptieren.
- Die Kompatibilitätsbeispiele für SPOE wurden nur auf ihre Syntax geprüft.

## Verbleibende Risiken

Eine Installation, die die alten Beispiele übernommen hat, behält deren Grenzen, bis ihr Betreiber die Änderungen übernimmt.

## Nicht ausgeführte Prüfungen mit Begründung

- Host- und Runtime-Kampagnen: Sie brauchen eine eigene Freigabe.
- RTK und der lokale Sonar-Secrets-Scan: Die Werkzeuge sind in dieser Umgebung nicht verfügbar.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
