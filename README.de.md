# ModSecurity Connector

**Sprache:** [English](README.md) | Deutsch

libModSecurity mit Apache, NGINX, HAProxy, Envoy, Traefik oder lighttpd verbinden:
Dieses Repository stellt die Hostintegrationen, gemeinsame Runtime,
Konfigurationsbeispiele, Build-Steuerung und Werkzeuge zur Verhaltensprüfung
bereit. Die ModSecurity Engine wertet Regeln aus; der jeweilige Connector
liefert die Hostdaten und übersetzt eine Engine-Entscheidung in eine vom Host
unterstützte Aktion.

**Neu im Projekt?** Mit [Einstieg](docs/getting-started.de.md) beginnen und danach
unter [Beispiele](examples/README.de.md) einen Host wählen. **Bestehende Einrichtung
aktualisieren?** Vor der Wiederverwendung alter Konfigurationen
[Migration und aktuelles Verhalten](docs/migration.de.md) lesen: Connector-eigene
Request-/Response-Body-Größenoptionen wurden entfernt, und die
Standard-Testauswahl wurde geändert.

## Connector-Status

Dieser Abschnitt zeigt, was jeder Connector heute kann, wo seine Grenzen liegen
und was noch fehlt. Gemessen wurde am 25. Dezember 2026 mit den
[Beispielen](examples/README.de.md) für Safe und Strict, den Testregeln des
Frameworks und libModSecurity 3.0.19. Das sind Messungen aus der Entwicklung und
keine aufgezeichnete Runtime-Evidence. Der
[Readiness-Bericht](reports/current/readiness.de.md) führt deshalb weiterhin
jeden Connector als `NOT EXECUTED`.

**Auf dieser Seite:** [Übersicht](#status-overview) ·
[Vergleich](#status-comparison) · [Apache](#status-apache) ·
[NGINX](#status-nginx) · [HAProxy](#status-haproxy) · [Envoy](#status-envoy) ·
[Traefik](#status-traefik) · [lighttpd](#status-lighttpd) ·
[Wie es weitergeht](#status-next)

### Übersicht <a id="status-overview"></a>

| Profil | Stand | Was es kann | Größte Lücke |
| --- | --- | --- | --- |
| `apache` | Funktioniert | Blockiert in allen vier Phasen | Regeldateien der Beispiele laden nicht |
| `nginx` | Funktioniert | Blockiert in allen vier Phasen | Regeldateien der Beispiele laden nicht |
| `haproxy-htx` | Funktioniert mit Grenzen | Blockiert in den Phasen 1 bis 3; Strict stoppt auch Antworten in Phase 4 | Request-Bodys nur bis 64 KiB |
| `haproxy-spoe-spop` | Wird entfernt | Nicht gemessen | Ersetzt durch `haproxy-htx` |
| `envoy-ext-proc` | Funktioniert mit Grenzen | Blockiert in den Phasen 1 bis 3; Strict antwortet auch in Phase 4 mit `403` | Request-Bodys nur bis 1 MiB |
| `envoy-ext-authz` | Eingeschränkte Variante | Blockiert in den Phasen 1 bis 3 | Kein Strict; Request-Bodys nur bis 4096 Byte |
| `traefik-native-uds` | Funktioniert mit Grenzen | Blockiert in den Phasen 1 bis 3 | Kein `403` in Phase 4 |
| `traefik-forwardauth` | Eingeschränkte Variante | Blockiert in den Phasen 1 bis 3 | Kein Strict; Request-Bodys nur bis 4096 Byte |
| `lighttpd-patched` | Funktioniert mit Grenzen | Blockiert in allen vier Phasen | Kein HTTP/2 |
| `lighttpd-stock` | Funktioniert mit Grenzen | Blockiert in allen vier Phasen | Kein HTTP/2; eine Anfrage je Verbindung |

### Vergleich <a id="status-comparison"></a>

In der Tabelle fehlen `haproxy-spoe-spop`, das entfernt wird, und
`traefik-forwardauth`, dessen Ergebnisse unter [Traefik](#status-traefik) stehen. „Protokolliert“ heißt: Der Client erhält die vollständige
Antwort, und der Connector hält den Treffer fest. „Abgebrochen“ heißt: Die
Übertragung endet vorzeitig. Eine kleine Antwort hat höchstens 64 KiB.

| Verhalten | Apache | NGINX | HAProxy HTX | Envoy ext_proc | Envoy ext_authz | Traefik nativ | lighttpd gepatcht | lighttpd Stock |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Phase 1: Regel auf einen Request-Header | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert |
| Phase 2: Regel auf den Request-Body | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert |
| Phase 3: Regel auf einen Response-Header | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert | Blockiert |
| Redirect durch eine Regel | Ja | Ja | Ja | Ja | Ja | Ja | Ja | Ja |
| Phase 4, kleine Antwort, Safe | `403` | `403` | Protokolliert | Protokolliert | Protokolliert | Protokolliert | `403` | `403` |
| Phase 4, kleine Antwort, Strict | `403` | `403` | Verbindung geschlossen | `403` | Nicht verfügbar | Ausgeliefert | `403` | `403` |
| Phase 4, kleine gestreamte Antwort, Strict | `403` | `403` | Abgebrochen | Abgebrochen | Nicht verfügbar | Abgebrochen | `403` | `403` |
| Phase 4, 300 KB mit `Content-Length`, Safe | Protokolliert | Protokolliert | Protokolliert | Protokolliert | Protokolliert | Protokolliert | Protokolliert | Protokolliert |
| Phase 4, 300 KB mit `Content-Length`, Strict | Abgebrochen | Abgebrochen | Abgebrochen | `403` | Nicht verfügbar | Ausgeliefert | Abgebrochen | Abgebrochen |
| Phase 4, 200 KB gestreamt, Strict | Abgebrochen | Abgebrochen | Abgebrochen | Abgebrochen oder `403` | Nicht verfügbar | Abgebrochen | Abgebrochen | Abgebrochen |
| Größter Request-Body, der durchging | 3 MiB | 1 MiB | Etwa 64 KiB | 1 MiB | 4096 Byte | 3 MiB | 3 MiB | 3 MiB |
| Antwort auf einen größeren Request-Body | Keine gemessen | `413` | `503` | `500` | `503` | Keine gemessen | Keine gemessen | Keine gemessen |
| 90 / 200 Request-Header | Ja / `400` | Ja / Ja | Ja / `400` | Ja / geschlossen | Ja / geschlossen | Ja / `431` | Ja / Ja | Ja / Ja |
| 120 Anfragen gleichzeitig | Alle gehen durch | Alle gehen durch | Alle gehen durch | Alle gehen durch | Alle gehen durch | Alle gehen durch | Alle gehen durch | Alle gehen durch |
| Mehrere Anfragen je Verbindung | Ja | Ja | Ja | Ja | Ja | Ja | Ja | Nein |
| HTTP/2 | Ja, wenn eingeschaltet | Ja, wenn eingeschaltet | Ja | Ja | Ja | Ja | Nein, `501` | Nein |
| Backend ist aus | `503` | `502` | `503` | `503` | `503` | `502` | `503` | `502` |
| ModSecurity-Dienst ist aus | Kein eigener Dienst | Kein eigener Dienst | Kein eigener Dienst | `500` | `503` | `500` | Kein eigener Dienst | Das Sidecar ist der Proxy |

In den Phasen 1 und 2 erreichte eine blockierte Anfrage bei keinem Profil das
Backend. HTTP/2 wurde ohne TLS geprüft. HTTP/3 wurde nicht geprüft.

### Apache <a id="status-apache"></a>

`apache` läuft als natives Modul im httpd und braucht keinen zusätzlichen Dienst.

- **Funktioniert:** Blockiert in allen vier Phasen mit dem Status oder Redirect,
  den die Regel setzt. Request-Bodys mit 3 MiB und 120 parallele Anfragen gehen
  durch.
- **Phase 4:** Das Modul hält eine Antwort bis 64 KiB zurück, bis die Regeln
  entschieden haben. Ein Treffer wird in Safe und Strict zu `403`. In einer
  größeren Antwort protokolliert Safe den Treffer, Strict bricht sie ab.
- **HTTP/2:** Funktioniert, sobald `mod_http2` aktiv ist. Die Phasen 1 bis 4
  blockieren wie über HTTP/1.1.
- **Grenzen:** Der httpd selbst lehnt mehr als 100 Request-Header mit `400` ab.
- **Lücken:** Die Regeldateien der Beispiele nutzen `IncludeOptional`, das
  libModSecurity 3.0.19 ablehnt.

[Guide](docs/connectors/apache.de.md) ·
[Beispiele](examples/apache/README.de.md) ·
[Offene Aufgaben](connectors/apache/TODO.de.md)

### NGINX <a id="status-nginx"></a>

`nginx` läuft als dynamisches Modul in NGINX und braucht keinen zusätzlichen
Dienst.

- **Funktioniert:** Blockiert in allen vier Phasen mit dem Status oder Redirect,
  den die Regel setzt. 200 Request-Header und 120 parallele Anfragen gehen durch.
- **Phase 4:** Das Modul hält eine Antwort bis 64 KiB zurück, bis die Regeln
  entschieden haben. Ein Treffer wird in Safe und Strict zu `403`. In einer
  größeren Antwort protokolliert Safe den Treffer, Strict bricht sie ab.
- **HTTP/2:** Funktioniert mit `http2 on`. Die Phasen 1 bis 4 blockieren wie über
  HTTP/1.1.
- **Grenzen:** NGINX lehnt Request-Bodys über 1 MiB mit `413` ab, solange
  `client_max_body_size` nicht erhöht ist. Diese Grenze gehört zu NGINX und nicht
  zum Connector.
- **Lücken:** Der Beispielkonfiguration fehlt der Abschnitt `events {}`, den
  NGINX verlangt. Die Regeldateien der Beispiele nutzen `IncludeOptional`, das
  libModSecurity 3.0.19 ablehnt.

[Guide](docs/connectors/nginx.de.md) ·
[Beispiele](examples/nginx/README.de.md) ·
[Offene Aufgaben](connectors/nginx/TODO.de.md)

### HAProxy <a id="status-haproxy"></a>

`haproxy-htx` läuft als nativer Filter in HAProxy. Er braucht den gepatchten
HAProxy-Build aus diesem Repository, aber keinen zusätzlichen Dienst.

- **Funktioniert:** Blockiert in den Phasen 1 bis 3 mit dem Status oder Redirect,
  den die Regel setzt. 120 parallele Anfragen gehen durch. HTTP/2 funktioniert,
  und die Phasen 1 bis 3 blockieren wie über HTTP/1.1.
- **Phase 4:** Safe protokolliert den Treffer und liefert die Antwort aus. Strict
  schließt bei einer kleinen Antwort die Verbindung und bricht eine größere ab.
- **Grenzen:** Der Filter hält eine Anfrage zurück, bis Phase 2 entschieden hat.
  Sie muss deshalb in den HAProxy-Puffer passen, in den Beispielen 64 KiB
  (`tune.bufsize`). Größere Request-Bodys erhalten `503`. HAProxy selbst lehnt
  mehr als etwa 100 Request-Header mit `400` ab.
- **Lücken:** Die Beispiele setzen keine Ereignisdatei, deshalb stehen Treffer nur
  im HAProxy-Log. Die Filteroption `events-file` ergänzt eine.

`haproxy-spoe-spop` nutzt einen externen Agenten und braucht für die
Response-Phasen zusätzlich den nativen Filter. Es wird entfernt, weil
`haproxy-htx` alle vier Phasen ohne Agenten abdeckt. Für neue Installationen
nicht verwenden.

[Guide](docs/connectors/haproxy.de.md) ·
[Beispiele](examples/haproxy/README.de.md) ·
[Offene Aufgaben](connectors/haproxy/TODO.de.md)

### Envoy <a id="status-envoy"></a>

`envoy-ext-proc` schickt Anfragen und Antworten an einen lokalen gRPC-Dienst, der
die Regeln auswertet. Es ist das empfohlene Profil für Envoy.

- **Funktioniert:** Blockiert in den Phasen 1 bis 3 mit dem Status oder Redirect,
  den die Regel setzt. 120 parallele Anfragen gehen durch. HTTP/2 funktioniert,
  und die Phasen 1 bis 3 blockieren wie über HTTP/1.1.
- **Phase 4:** Safe protokolliert den Treffer und liefert die Antwort aus. Strict
  antwortet mit `403`, auch bei einer Antwort von 300 KB. Eine Antwort, die der
  Client schon empfängt, bricht Strict ab.
- **Grenzen:** Request-Bodys über 1 MiB erhalten `500`. Ein Header-Wert mit 7000
  Byte geht durch, einer mit 12.000 Byte erhält `500`. Envoy selbst schließt bei
  mehr als 100 Request-Headern die Verbindung. Eine Antwort über
  `SecResponseBodyLimit` mit der Aktion `Reject` wird abgebrochen, andere Anfragen
  laufen weiter.
- **Bei Ausfall:** Ist der Dienst aus, erhalten Clients `500`.

`envoy-ext-authz` ist eine **eingeschränkte Variante**: Es kennt kein Strict und
prüft nur kleine Request-Bodys. Sollen sich alle Profile gleich verhalten,
`envoy-ext-proc` verwenden. Es fragt einen Autorisierungsdienst, bevor Envoy eine
Anfrage weiterleitet. Ein zweiter Dienst, der Response-Observer, prüft die Phasen
3 und 4.

- **Funktioniert:** Blockiert in den Phasen 1 bis 3 mit dem Status oder Redirect,
  den die Regel setzt. HTTP/2 funktioniert, und 120 parallele Anfragen gehen durch. Der Dienst nimmt 128 Verbindungen gleichzeitig
  an, `--max-connections` erlaubt bis zu 1024.
- **Phase 4:** Safe protokolliert den Treffer und liefert die Antwort aus. Strict
  unterstützt der Dienst nicht und startet damit auch nicht.
- **Grenzen:** Die Regeln sehen nur die Request-Header, die Envoy weitergibt. Die
  Beispiele geben mit `allowed_headers` alle weiter. Request-Bodys
  über 4096 Byte erhalten `503`, solange `max_request_bytes` nicht erhöht ist.
- **Bei Ausfall:** Ist der Dienst aus, erhalten Clients `503`.

[Guide](docs/connectors/envoy.de.md) ·
[Beispiele](examples/envoy/README.de.md) ·
[Offene Aufgaben](connectors/envoy/TODO.de.md)

### Traefik <a id="status-traefik"></a>

`traefik-native-uds` besteht aus einem Traefik-Plugin und einem lokalen Dienst,
der die Regeln auswertet. Beide sprechen über einen privaten Unix-Socket
miteinander. Es ist das empfohlene Profil für Traefik.

- **Funktioniert:** Blockiert in den Phasen 1 bis 3 mit dem Status oder Redirect,
  den die Regel setzt. Request-Bodys mit 3 MiB und 120 parallele Anfragen gehen
  durch. HTTP/2 funktioniert, und die Phasen 1 bis 3 blockieren wie über HTTP/1.1.
- **Phase 4:** Safe protokolliert den Treffer und liefert die Antwort aus. Strict
  bricht eine gestreamte Antwort ab, liefert eine Antwort mit `Content-Length`
  über HTTP/1.1 aber noch aus.
- **Grenzen:** Plugin und Dienst bearbeiten je 128 Anfragen gleichzeitig. Weitere
  erhalten `500` oder `503`. Beide Grenzen gemeinsam mit `maxHeldRequests` und
  `--max-workers` erhöhen. Mehr als 100 Request-Header führen zu `431`, ein
  Header-Wert mit 12.000 Byte zu `500`.
- **Bei Ausfall:** Ist der Dienst aus, erhalten Clients `500`.

`traefik-forwardauth` ist eine **eingeschränkte Variante**: Es kennt kein Strict
und prüft nur kleine Request-Bodys. Sollen sich alle Profile gleich verhalten,
`traefik-native-uds` verwenden. Es fragt einen Autorisierungsdienst, bevor Traefik
eine Anfrage weiterleitet. Das Plugin Response-Observer prüft die Phasen 3 und 4.

- **Funktioniert:** Blockiert in den Phasen 1 bis 3 mit dem Status oder Redirect,
  den die Regel setzt. 120 parallele Anfragen gehen durch.
- **Phase 4:** Safe protokolliert den Treffer und liefert die Antwort aus. Strict
  unterstützt der Dienst nicht und startet damit auch nicht.
- **Grenzen:** Request-Bodys über 4096 Byte erhalten `401`, solange `maxBodySize`
  nicht erhöht ist. 200 Request-Header führen zu `431`, ein Header-Wert mit 12.000
  Byte zu `413`.
- **Bei Ausfall:** Ist der Dienst aus, erhalten Clients `500`.

[Guide](docs/connectors/traefik.de.md) ·
[Beispiele](examples/traefik/README.de.md) ·
[Offene Aufgaben](connectors/traefik/TODO.de.md)

### lighttpd <a id="status-lighttpd"></a>

`lighttpd-patched` läuft als Modul in lighttpd. Es braucht den gepatchten
lighttpd-Build aus diesem Repository, aber keinen zusätzlichen Dienst.

- **Funktioniert:** Blockiert in allen vier Phasen mit dem Status oder Redirect,
  den die Regel setzt. Request-Bodys mit 3 MiB und 120 parallele Anfragen gehen
  durch.
- **Phase 4:** Das Modul hält eine Antwort bis 64 KiB zurück, bis die Regeln
  entschieden haben. Ein Treffer wird in Safe und Strict zu `403`. In einer
  größeren Antwort protokolliert Safe den Treffer, Strict bricht sie ab.
- **Grenzen:** Nur HTTP/1.1. Ist HTTP/2 in lighttpd aktiv, erhalten diese Anfragen
  `501`.

`lighttpd-stock` arbeitet mit einem unveränderten lighttpd. Ein eigener
Sidecar-Prozess nimmt die Anfragen an, wertet die Regeln aus und leitet erlaubte
Anfragen weiter.

- **Funktioniert:** Blockiert in allen vier Phasen mit dem Status oder Redirect,
  den die Regel setzt. Request-Bodys mit 3 MiB und 120 parallele Anfragen gehen
  durch.
- **Phase 4:** Das Sidecar hält eine Antwort bis 64 KiB zurück, bis die Regeln
  entschieden haben. Ein Treffer wird in Safe und Strict zu `403`. In einer
  größeren Antwort protokolliert Safe den Treffer, Strict bricht sie ab.
- **Grenzen:** Das Sidecar bearbeitet 128 Anfragen gleichzeitig und beantwortet
  weitere mit `503`, `--max-connections` erlaubt bis zu 1024. Es spricht nur
  HTTP/1.1 und schließt die Verbindung nach jeder Antwort.

[Guide](docs/connectors/lighttpd.de.md) ·
[Beispiele](examples/lighttpd/README.de.md) ·
[Offene Aufgaben](connectors/lighttpd/TODO.de.md)

### Wie es weitergeht <a id="status-next"></a>

| Ziel | Stand |
| --- | --- |
| Antworten bis 64 KiB zurückhalten und mit `403` antworten, wenn Phase 4 sie ablehnt | Fertig für Apache, NGINX und beide lighttpd-Profile; in Entwicklung für HAProxy; geplant für Envoy und Traefik |
| Strict stoppt auch größere Antworten mit `Content-Length` | Fertig für alle Profile mit Strict außer `traefik-native-uds`, dort geplant |
| `haproxy-spoe-spop` entfernen | In Entwicklung |
| Mehr parallele Anfragen | Fertig: Jedes gemessene Profil beantwortet 120 parallele Anfragen |
| Beispiele korrigieren | Fertig für `traefik-forwardauth`, `envoy-ext-authz` und NGINX; geplant für die Regeldateien |
| HTTP/2 für lighttpd; HTTP/3 für NGINX, HAProxy, Envoy und Traefik | Geplant; Apache httpd und lighttpd unterstützen kein HTTP/3 |
| Aufgezeichnete Runtime-Evidence für jeden Connector | Geplant |

## Host und Profil wählen

Es gibt sechs Hostfamilien und zehn logische Connector-Profile. Ein Profil
bezeichnet eine bestimmte Integrationstopologie und garantiert nicht, dass
jedes Protokoll oder jeder späte Eingriff unterstützt wird.

| Hostfamilie | Logische Profile | Einstieg |
| --- | --- | --- |
| Apache | `apache` | [Guide](docs/connectors/apache.de.md) / [Beispiele](examples/apache/README.de.md) |
| NGINX | `nginx` | [Guide](docs/connectors/nginx.de.md) / [Beispiele](examples/nginx/README.de.md) |
| HAProxy | `haproxy-htx`, `haproxy-spoe-spop` | [Guide](docs/connectors/haproxy.de.md) / [Beispiele](examples/haproxy/README.de.md) |
| Envoy | `envoy-ext-proc`, `envoy-ext-authz` | [Guide](docs/connectors/envoy.de.md) / [Beispiele](examples/envoy/README.de.md) |
| Traefik | `traefik-native-uds`, `traefik-forwardauth` | [Guide](docs/connectors/traefik.de.md) / [Beispiele](examples/traefik/README.de.md) |
| lighttpd | `lighttpd-patched`, `lighttpd-stock` | [Guide](docs/connectors/lighttpd.de.md) / [Beispiele](examples/lighttpd/README.de.md) |

Direkte/native Integrationen und Autorisierungswege sind nicht austauschbar.
SPOE/SPOP, ext_authz und forwardAuth benötigen für Response-Phasen den
dokumentierten Response-Companion oder Observer. Dieser hebt die Grenzen für
Request-Stichproben oder gepufferte Requests des Autorisierungswegs nicht auf.
Patched-Native-lighttpd und sein Stock-Sidecar sind getrennte Lösungen und
keine Fallback-Modi.

Der [Connector-Index](docs/connectors/README.de.md) unterscheidet logische
Profil-IDs, Profilnamen der Root-Lifecycle-Targets und aufgezeichnete
Integrationsmodi. Die [Body-Inspection-Matrix](docs/body-inspection-review-matrix.de.md)
beschreibt die tatsächlichen Grenzen aller zehn Profile.

## Schnellstart

Git, Make und die im [Build-Guide](docs/build/README.de.md) beschriebenen
Voraussetzungen verwenden. Toolchain- und Framework-Revisionen folgen dem
eingecheckten [Vertrag für Versions-Pins](docs/reference/version-pins.de.md),
nicht der zufällig neuesten Version auf dem Rechner.

```sh
git clone --recurse-submodules https://github.com/Easton97-Jens/ModSecurity-conector.git
cd ModSecurity-conector
make check-framework
make check-active-inventory
make quick-check
```

Bei einem vorhandenen Clone ohne Submodule zuerst
`git submodule update --init --recursive` ausführen. `FRAMEWORK_ROOT` zeigt
normalerweise auf `modules/ModSecurity-test-Framework`; nur mit einem
vertrauenswürdigen passenden Checkout überschreiben.

`make check-active-inventory` prüft das gesamte ausgewählte Testinventar,
ohne Tests zu starten. `make quick-check` führt statische Prüfungen und
zugelassene funktionale Teilmengen aus. Keiner der Befehle qualifiziert jeden
Host und jedes Profil für den Betrieb. `make test` führt die aktive Auswahl
aus und benötigt deren tatsächliche Compiler-, SDK- und Hostvoraussetzungen.
Fehlende Voraussetzungen dürfen nicht als Erfolg dargestellt werden.

## Befehle nach Aufgabe

Befehle im Repository-Hauptverzeichnis ausführen. Das Root-`Makefile` ist die
Befehlsreferenz; die verlinkten Guides beschreiben Voraussetzungen und Ausgaben.

| Aufgabe | Befehl oder Guide | Aussage des Ergebnisses |
| --- | --- | --- |
| Checkout prüfen | `make quick-check` | Statische Verträge und ausgewählte funktionale Teilmengen |
| Testauswahl ohne Ausführung prüfen | `make check-active-inventory` | Zulässigkeit des vollständigen aktiven Inventars |
| Standard-Testauswahl ausführen | `make test` | Ergebnisse der tatsächlich ausgewählten und ausgeführten Fälle |
| Eine Integration bauen | `make build-nginx` | Build-Erfolg dieser Route, kein Traffic-Verhalten |
| Hostkonfiguration validieren | `make check-config-apache` | Laden der Konfiguration, kein P1–P4-Laufzeitnachweis |
| Dokumentationspaare und Links prüfen | `make check-bilingual-docs` / `make check-doc-links` | Konsistenz der Dokumentation |
| Einen aufgezeichneten Lauf einordnen | [Tests und Nachweise](docs/testing-and-evidence.de.md) | Exaktes Profil, Regeln, Run-ID, Artefakte und Einschränkungen |

Normale lokale und CI-Tests verwenden eine gemeinsame maßgebliche Auswahl:
[config/testing/active-cases.json](modules/ModSecurity-test-Framework/connector_suite/config/testing/active-cases.json). Die
Kerngrenze von 100 Fällen und die getrennt autorisierte geschützte
Offline-Python-Ausnahme werden getrennt gezählt; die Ausnahme ergänzt keine
Connector-E2E-Fälle. Für Fallzahlen das Inventar und dessen Prüfausgabe
verwenden, statt aus einem Befehlsnamen vollständige Abdeckung abzuleiten.

Full-Lifecycle-Kampagnen sind Spezialarbeit und nicht der automatische nächste
Schritt. Sie benötigen einen gesonderten aktuellen Auftrag und
`ON_DEMAND_TESTS=1`. Das Flag ist keine allgemeine Umgehung und eröffnet keine
abgeschlossene I12-Arbeit erneut. Geschützte NGINX-Hostprüfungen behalten ihren
separat kontrollierten Ausführungsweg für den exakten Commit.

## Body-Inspection und Phase 4

| Phase | An die Engine gelieferte Daten |
| --- | --- |
| P1 | Request-Header |
| P2 | Request-Body |
| P3 | Response-Header |
| P4 | Response-Body |

**Body-Inspection-Limits gehören zu libModSecurity.** Request-Policy mit
`SecRequestBodyLimit`, `SecRequestBodyNoFilesLimit` und
`SecRequestBodyLimitAction` konfigurieren; Response-Policy mit
`SecResponseBodyLimit` und `SecResponseBodyLimitAction`. Body-Zugriff und
Response-MIME-Auswahl bleiben ebenfalls Engine-Einstellungen. Ohne explizite
Engine-Direktiven gilt die native Engine-Semantik; der Connector darf keine
Ersatzstandards einfügen oder Eingaben auf einen selbst gewählten
Inspection-Präfix kürzen.

| Phase-4-Modus | Bedeutung | Bedeutet nicht |
| --- | --- | --- |
| `off` | Native Interventions-/Fehlerbehandlung ohne zusätzliche Safe-/Strict-Late-Action-Policy | Engine oder Response-Inspection sind deaktiviert |
| `safe` | Unterstützte vorsichtige Behandlung einer Entscheidung nach Beginn der Response-Ausgabe | Native Reject-Ergebnisse oder echte Verarbeitungsfehler dürfen ignoriert werden |
| `strict` | Unterstützte strikte späte Hostaktion des ausgewählten Profils | Jedes Profil kann eine bereits begonnene Response abbrechen |

`all` ist ein Beispiellayout und kein vierter Phase-4-Modus. Eine
Strict-Konfiguration kann bereits beim Start abgewiesen werden, wenn dem
Profil die benötigte Hostaktion fehlt. Modi wählen niemals ein
Body-Größenlimit oder eine Engine-Limitaktion.

Alte Einstellungen wie `request_body_limit`, `response_body_limit`,
`body_limit_action` und `modsecurity_phase4_body_limit` wurden entfernt und
werden nicht stillschweigend als Kompatibilitätsoptionen akzeptiert. Den
[Migrationsguide](docs/migration.de.md) und den maßgeblichen
[Body-Limit-Vertrag](docs/phase4-mode-budget.de.md) beachten.
Arbeitsbuffer, einzelne Frames/Nachrichten, Metadaten, Timeouts, Dateiprüfungen
und die dokumentierten Host-Autorisierungslimits bleiben getrennte
Sicherheitsgrenzen.

## Repository-Übersicht

| Pfad | Inhalt |
| --- | --- |
| `common/` | Connector-neutrale Runtime-Verträge und gemeinsame Unterstützung |
| `connectors/` | Hostspezifischer Source, Integration, Metadaten und Harnesses |
| `docs/` | Nutzeranleitungen, Architektur, Verträge, Betrieb und Referenzen |
| `examples/` | Anzupassende und zu validierende Host-/Profilkonfigurationen |
| `ci/` und `tests/` | Parent-Prüfungen, Steuerung und Regressionstests |
| `reports/` | Laufbezogene Berichte, aktuelle Zusammenfassungen und historische Aufzeichnungen |
| `licenses/` | Externe Herkunft, Source-Basen und aufbewahrte Upstream-Hinweise |
| `modules/ModSecurity-test-Framework/` | Unabhängiges Framework-Submodule mit wiederverwendbaren Fällen, Schemas, Runnern und Normalizern |

Generierte Builds, Cache, Runtime, Logs und Nachweise außerhalb des Checkouts
halten. Dokumentierte Pfade wie `BUILD_ROOT` und `EVIDENCE_ROOT` sowie nicht
geheime, dateisystemsichere Run-IDs verwenden. Credentials oder sensible
Traffic-Bodies gehören niemals in versionierte Beispiele oder Review-Artefakte.

## Ergebnisse, Sicherheit und Herkunft

Ein erfolgreicher Build, Konfigurationscheck, eine Capability-Deklaration, ein
Smoke-Test oder Scanner belegt nur seinen eigenen Umfang. Diese README
behauptet keine Produktionsreife, CRS-Vollständigkeit, vollständige HTTP/2-
oder HTTP/3-Abdeckung, vollständige Matrix oder Strict-Unterstützung aller
Profile. [Reports](reports/README.de.md) beschreiben aufgezeichnete Läufe;
[Betrieb und Sicherheit](docs/operations-and-security.de.md) behandelt
Deployment-Entscheidungen. Schwachstellen gemäß [SECURITY.de.md](SECURITY.de.md)
melden.

### Lizenz

Projekteigene Inhalte stehen unter der [Apache License, Version 2.0](LICENSE).
Für Inhalte Dritter gelten die jeweiligen Lizenzbedingungen. Die
[Drittquellenhinweise](licenses/README.de.md) dokumentieren die Upstream-Quellen,
lokale Anpassungen und die aufbewahrten Hinweise. Die Herkunft einzelner
Dateien ist in den passenden `ORIGIN.md`- und `SOURCE_MAP.json`-Dateien beschrieben.

## Dokumentation

Der [Dokumentationsindex](docs/README.de.md) verlinkt aktuelle Konfigurations-
und Body-Inspection-Verträge, Compiler-Guides, aktive Tests, Versions-Pins,
CI-/Sonar-Analyse, Evidence-Abschlüsse und Betriebshinweise. Englisch und
Deutsch werden gemeinsam gepflegt. Generierte Referenzen müssen über ihre
Quelle bzw. ihren Generator geändert werden, nicht isoliert von Hand.
