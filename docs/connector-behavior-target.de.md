# Gemeinsames Verhalten aller Connectoren

**Sprache:** [English](connector-behavior-target.md) | Deutsch

Alle Connectoren sollen dieselbe Anfrage gleich beantworten. Diese Seite legt das
Ziel dafür fest. Sie beschreibt nicht, was ein Connector heute kann: Die gemessenen
Unterschiede stehen im [Status in der README](../README.de.md#status-comparison),
aufgezeichnete Nachweise im
[Readiness-Bericht](../reports/current/readiness.de.md).

## Geltungsbereich

Das Ziel gilt für diese Profile:

`apache`, `nginx`, `haproxy-htx`, `envoy-ext-proc`, `traefik-native-uds`,
`lighttpd-patched`, `lighttpd-stock`

Envoy erfüllt das Ziel mit `envoy-ext-proc`. `envoy-ext-authz` ist eine
eingeschränkte Variante: Der Autorisierungsdienst kann eine späte Antwort nicht
abbrechen. Deshalb hat er keinen Modus `strict`, setzt einen späten Treffer in `off`
nicht durch und ändert den Status einer Antwort
in Phase 4 nicht. Wo alle Connectoren sich gleich verhalten müssen,
`envoy-ext-proc` verwenden.

`haproxy-spoe-spop` wird entfernt. Für `traefik-forwardauth` gibt es noch kein
Ziel, weil das Beispiel nicht startet.

## Regeln und Antworten

„Backend“ gibt an, ob die Anfrage die Anwendung erreichen darf.

| Situation | `off` | `safe` | `strict` | Backend |
| --- | --- | --- | --- | --- |
| Keine Regel trifft zu | Vollständige Originalantwort | Vollständige Originalantwort | Vollständige Originalantwort | Ja |
| Phase 1 oder 2 sperrt | Status der Regel | Status der Regel | Status der Regel | Nein |
| Phase 1 leitet um | Status und Ziel der Regel | Status und Ziel der Regel | Status und Ziel der Regel | Nein |
| Phase 3 sperrt oder leitet um | Status und Ziel der Regel | Status und Ziel der Regel | Status und Ziel der Regel | Ja |
| Phase 4 sperrt, Antwort bis 64 KiB | Status der Regel | Status der Regel | Status der Regel | Ja |
| Phase 4 sperrt, längere Antwort | Verbindung endet vorzeitig, für den Client erkennbar | Vollständige Antwort, Treffer wird protokolliert | Verbindung endet vorzeitig, für den Client erkennbar | Ja |
| Die Anwendung bricht eine Antwort bis 64 KiB ab | `5xx` | `5xx` | `5xx` | Ja |

Die Grenze von 64 KiB schließt eine Antwort mit genau 65.536 Byte ein. Sie gilt für
Antworten mit `Content-Length` und für Antworten in Chunks. Ein Request-Body ohne
Längenangabe wird wie einer mit `Content-Length` behandelt. `HEAD` liefert den
Status der Anwendung.

Hat ein Host von einer längeren Antwort noch nichts gesendet, dürfen `off` und `strict`
auch mit dem Status der Regel antworten.

`off` schaltet die Prüfung nicht ab. Der Modus mildert die Entscheidung der Engine
nur nicht ab, deshalb beendet ein später Treffer die Antwort wie in `strict`. Das
entspricht den
[Phase-4-Ergebnissen](https://github.com/Easton97-Jens/ModSecurity-conector/blob/e35695d/docs/phase4-response-result.de.md),
die `master` für Apache, NGINX, HAProxy und lighttpd bereits dokumentiert.

## Phase-4-Log

Jeder Connector kann seine Treffer und Entscheidungen aus Phase 4 protokollieren. Jeder
Treffer ergibt einen Eintrag mit der Regel-ID, und zwar in allen drei Modi und auch dann,
wenn die Antwort schon ausgeliefert wurde. In einem separaten Log ist ein Eintrag eine
JSON-Zeile.

Der Betreiber wählt für jeden Connector das Ziel:

| Ziel | Ergebnis |
| --- | --- |
| Separates Log | Der Connector schreibt die Zeilen in eine eigene Datei |
| Allgemeines Log | Die Treffer stehen im normalen Log des Hosts |
| Aus (Voreinstellung) | Kein Phase-4-Log |

Die Wahl ändert nur das Log. Der Connector entscheidet mit jedem Ziel gleich.

## Grenzwerte, die jedes Profil erreichen muss

| Eigenschaft | Ziel |
| --- | --- |
| Request-Body | 1 MiB geht durch. Einen niedrigeren Standardwert des Hosts muss das Beispiel anheben. |
| Request-Header | 90 zusätzliche Header gehen durch |
| Gleichzeitige Anfragen | 120 Anfragen von je einer Sekunde sind alle erfolgreich |

Das sind Mindestwerte. Ein Host darf mehr zulassen. Der Status für eine Anfrage über
einer Grenze ist noch nicht vereinheitlicht: Heute ist es je nach Host `413`, `500`
oder `503`.

## Protokolle

| Protokoll | Ziel | Ausnahme |
| --- | --- | --- |
| HTTP/1.1 | Alle Profile | Keine |
| HTTP/2 | Alle Profile | Keine |
| HTTP/3 | NGINX, HAProxy, Envoy, Traefik | Apache httpd und lighttpd |

Weder Apache httpd noch lighttpd enthält HTTP/3 in einer Veröffentlichung (Stand:
25. Dezember 2026). Für Apache gibt es ein
[externes Modul, das seine Entwickler als experimentell bezeichnen](https://codeit.guru/apache-http3-pr-699-mpm-quic-backport-2-4-68/).
Die lighttpd-Entwickler nennen HTTP/3
[geplant, aber nicht fertig](https://redmine.lighttpd.net/boards/3/topics/9787).
Ein Connector kann kein Protokoll ergänzen, das seinem Host fehlt. Wenn Clients mit
diesen Hosts HTTP/3 brauchen, muss ein Proxy mit HTTP/3 davor laufen.

## Einen Connector prüfen

Das Framework enthält das Ziel in maschinenlesbarer Form und vergleicht einen
laufenden Host damit. Den Host mit den Framework-Regeln
`tests/rules/no-crs-baseline.conf` und einem Loopback-Port als Upstream starten und
dann im Framework diesen Befehl ausführen:

```sh
make check-connector-parity PARITY_PROFILE=nginx PARITY_MODE=strict \
  PARITY_URL=http://127.0.0.1:8080 PARITY_BACKEND_PORT=8081
```

Das Ergebnis ist eine Prüfung für die Entwicklung und kein kanonischer
Laufzeitnachweis.
