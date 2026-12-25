# Change Record: CR-20261225-connector-parity

**Sprache:** [English](CR-20261225-connector-parity.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-connector-parity |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `0a2b9afb9a8a8fe029de86655a61f04fdc8dec7d` |

## Motivation und Problemstellung

Die vier Connectoren beantworteten denselben Regeltreffer unterschiedlich. Eine Sperre in Phase 4 ergab auf einem Server `403`, auf einem anderen eine abgebrochene Antwort und auf einem dritten die ursprüngliche Antwort. HTTP/2 funktionierte nur teilweise, HTTP/3 nur mit NGINX. Außerdem sahen die Regeln auf jedem Server eine andere Anfrage: Bei HTTP/2 auf HAProxy begann `REQUEST_FILENAME` mit `http://`. Pfadregeln griffen deshalb nicht, und das OWASP CRS sperrte jede Anfrage.

## Akzeptanzkriterien

- Eine Antwort bis 64 KiB bekommt auf jedem Server, in jedem Modus und über jedes unterstützte Protokoll den Status oder die Umleitung einer Phase-4-Regel.
- Eine größere Antwort bekommt auf jedem Server das Ergebnis des gewählten Modus.
- Die Regeln bekommen auf jedem Server denselben Pfad, dieselbe Serveradresse und dasselbe Protokoll.
- Die README nennt je Connector, was funktioniert und was fehlt.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| Common | `response_hold.h` enthält die Grenze von 65536 Byte und die Liste der Medientypen, die nie zurückgehalten werden. Die Runtime übergibt das Antwortprotokoll als `HTTP/<version>`. |
| Apache | Der Ausgabefilter hält eine Antwort bis 64 KiB zurück. Bei einer größeren hält er die letzten Bytes zurück, bis Phase 4 entschieden ist. Die Regeln bekommen den Pfad einer absoluten URI und die Adresse, die die Verbindung angenommen hat. |
| NGINX | Das Zurückhalten gilt für weitergeleitete, in Chunks gesendete und Fehlerantworten in jedem Modus. Langsame Clients und HTTP/3-Clients bekommen vollständige Antworten. Beendet ein Backend seine Antwort zu früh, folgt `502`. |
| HAProxy | Der HTX-Filter hält die Antwort im Channel-Puffer zurück, das braucht `tune.bufsize 81920`. Mit `HAPROXY_HTX_QUIC=1` gebaut prüft er HTTP/3. Die Regeln bekommen den Pfad statt der absoluten URI. `haproxy -c` lädt die Regeln. HAProxy lehnt `filter compression` vor dem Filter ab, weil die Regeln sonst komprimierte Bytes sähen. |
| lighttpd | Die Stream-Hook-Schnittstelle hat Version 3. Sie deckt HTTP/2, lokale Dateien und das Zurückhalten ab. Der Build kann mit `LIGHTTPD_PATCHED_OPENSSL=1` `mod_openssl` enthalten. Die Serveradresse stammt nicht mehr aus dem `Host`-Header. |
| Dokumentation | Die README hat eine Tabelle je Connector. Neue Seiten beschreiben das Ergebnis von Phase 4 und die Protokolle. Die TODO-Dateien nennen den getesteten Stand und beschreiben jede offene Aufgabe mit Grund, Stand, Schritten, Dateien und Abschlusskriterium. |

Ein Zurückhalten ohne Grenze würde große Downloads verzögern und viel Speicher brauchen. Die Grenze von 64 KiB galt bereits für lokale NGINX-Antworten.

## Geänderte Dateien

- `common/include/msconnector/`, `common/src/`, `common/runtime/`, `common/docs/`
- `connectors/apache/`, `connectors/nginx/`, `connectors/haproxy/`, `connectors/lighttpd/`
- `README.md`, `docs/` und die deutschen Gegenstücke
- `examples/*/configuration-reference.md`, `examples/common/` und `reports/connector-configuration-inventory.json`, alle generiert
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Connector-Builds von Apache 2.4.72, NGINX 1.31.11, HAProxy 3.2.28 und lighttpd 1.4.85 | Bestanden |
| Live-Prüfungen über HTTP/1.1 und unverschlüsseltes HTTP/2 in `safe`, `strict` und `off` | In jedem Modus bestanden: Apache 237, NGINX 221, HAProxy 171, lighttpd 227 Prüfungen |
| Dieselben Prüfungen über TLS | Mit denselben Zahlen bestanden |
| Dieselben Prüfungen mit HTTP/3 in allen drei Modi | In jedem Modus bestanden: NGINX 268, HAProxy 216 Prüfungen |
| OWASP CRS 4.30.0, 24 Prüfungen je Host | Auf allen vier Hosts bestanden |
| Neuladen, Neustart und parallele Anfragen | Bestanden: 8 Prüfungen auf Apache, NGINX und HAProxy, 7 auf lighttpd |
| Komprimierung in `strict` | Auf Apache, NGINX und HAProxy bestanden. Auf lighttpd erwarten 5 Prüfungen eine komprimierte Antwort, die der Host unkomprimiert sendet; Inhalt und Sperren stimmen |
| Framework-Testsuite, 436 Module, gegen diese Änderung und gegen `master` | 275 bestehen und 161 bestehen nicht, in beiden Fassungen gleich viele. Kein Modul ist schlechter als vor der Änderung |
| `make lint` | Bestanden |
| `make check-documentation`, Prüfung des Änderungsberichts und der Konfigurationsreferenz | Bestanden |

## Security-Auswirkung

Die Änderung schließt Wege an den Regeln vorbei:

- Pfadregeln greifen jetzt bei HTTP/2- und HTTP/3-Anfragen auf HAProxy und bei Anfragen mit absoluter URI auf Apache und HAProxy.
- Der Client kann `SERVER_ADDR` auf lighttpd nicht mehr über den `Host`-Header wählen.
- HAProxy startet nicht mit einer Filterreihenfolge, die große Antworten vor Phase 4 verbirgt.
- Der Modus `off` bricht einen späten Treffer auf jedem Server ab. HAProxy leitete ihn vorher weiter.

Eine Antwort bis 64 KiB je Anfrage bleibt im Speicher, bis sie vollständig ist.

## Runtime-Evidence

Die Host-Läufe waren lokale Entwicklungsprüfungen mit libModSecurity 3.0.18. Ein kanonischer Nachweislauf wurde weder erhoben noch behauptet. Die Capability-Dateien verwenden deshalb `implemented_not_asserted`.

## Bekannte Einschränkungen

- Apache kann Teile eines in Chunks gesendeten Request-Bodys weiterleiten, bevor Phase 2 entschieden ist. Eine getrennte Änderung folgt.
- Regeln sehen den Text einer Antwort nicht, die das Backend bereits komprimiert hat.
- Die Server bereiten einige Anfragen weiterhin unterschiedlich auf. Die Unterschiede stehen in `docs/connectors/README.de.md`.
- Die Änderung braucht eine Framework-Revision, die das Zurückhalten kennt.

## Verbleibende Risiken

- HAProxy-Installationen mit dem voreingestellten `tune.bufsize` bekommen eine Warnung, und eine Antwort, die nicht in den Puffer passt, wird nicht zurückgehalten.
- Das erste Byte einer kleinen Antwort kommt erst, wenn die Antwort vollständig ist. Backends, die lange kleine Teile senden, sollten `text/event-stream` oder einen anderen ausgenommenen Medientyp verwenden.
- Es wurde kein Lasttest ausgeführt.

## Nicht ausgeführte Prüfungen mit Begründung

- Ein kanonischer Nachweislauf für alle vier Server. Er braucht nach dem Merge einen sauberen Stand von Connector und Framework.
- Lasttests. Dieses Repository enthält keinen Lasttest.
- Der optionale HTTP/2-Abnahmelauf des Frameworks für HAProxy. Er importiert ein entferntes Modul und startet nicht; die Live-Tests decken HTTP/2 stattdessen ab.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gelesen. Leerzeichen, Links, die EN/DE-Paare und die generierten Referenzen wurden geprüft.
