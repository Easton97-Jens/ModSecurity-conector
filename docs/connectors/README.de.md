# Connector-Dokumentation

**Sprache:** [English](README.md) | Deutsch

Dieser Index beschreibt die vier verbleibenden C/C++-Integrationen. Jede läuft
als natives Modul im Hostprozess oder als in einen gepatchten Host einkompilierter
Filter. Die ModSecurity-Phasen sind P1 Request-Header, P2 Request-Body, P3
Response-Header und P4 Response-Body. Quellcode, Build und Capability-Metadaten
belegen für sich genommen kein Laufzeitverhalten.

| Host | Logisches Profil | Native Integration | Guide |
| --- | --- | --- | --- |
| Apache | `apache` | Über APXS gebautes HTTPD-Modul | [Apache](apache.de.md) |
| NGINX | `nginx` | NGINX-HTTP-Modul | [NGINX](nginx.de.md) |
| HAProxy | `haproxy-htx` | In einen gepatchten HAProxy-Quellbaum einkompilierter HTX-Filter | [HAProxy](haproxy.de.md) |
| lighttpd | `lighttpd-patched` | Natives Modul mit passendem gepatchtem lighttpd-Core | [lighttpd](lighttpd.de.md) |

Voraussetzungen stehen im [Build-Guide](../build/README.de.md), die
dokumentierten Phasengrenzen in der
[Body-Inspection-Matrix](../body-inspection-review-matrix.de.md).
Der [aktuelle Readiness-Bericht](../../reports/current/readiness.de.md)
und laufbezogene Artefakte benennen die tatsächlich geprüften Revisionen.

## Was die Regeln sehen

Alle Connectoren übergeben eine Anfrage in derselben Form:

- `REQUEST_URI` und `REQUEST_FILENAME` enthalten den Pfad, auch bei HTTP/2,
  HTTP/3 und der absoluten Form `GET http://host/pfad`.
- `SERVER_ADDR` und `SERVER_PORT` sind Adresse und Port, an denen die
  Verbindung angenommen wurde. `SERVER_NAME` stammt aus dem `Host`-Header.
- `REQUEST_PROTOCOL` und `RESPONSE_PROTOCOL` lauten `HTTP/1.1`, `HTTP/2.0` oder
  `HTTP/3.0`, je nach Protokoll des Clients.

Diese Unterschiede entstehen in den Servern selbst:

| Anfrage | Apache | NGINX | HAProxy | lighttpd |
| --- | --- | --- | --- | --- |
| Pfad mit `//`, `/./` oder `/../` | Unverändert | Unverändert | Unverändert | Wird vor den Regeln bereinigt; das Backend bekommt denselben bereinigten Pfad |
| Prozentkodierte normale Zeichen in der Query, zum Beispiel `%41` | Unverändert | Unverändert | Unverändert | In `REQUEST_URI_RAW` und `QUERY_STRING` dekodiert |
| Derselbe Header zweimal gesendet | Ein Wert, mit Komma verbunden | Zwei Werte | Zwei Werte | Ein Wert, mit Komma verbunden |
| `GET http://host` ohne Pfad | Pfad `/` | Pfad `/` | Pfad `/` | `400` |
| Fragment (`#`) in der Anfragezeile | `400` | Angenommen | `400` | Angenommen, Fragment entfernt |
| `OPTIONS *` | Apache antwortet ohne Regeln | `400` | Regeln laufen | Regeln laufen |
| HTTP/1.0-Anfrage | `RESPONSE_PROTOCOL` ist `HTTP/1.0` | `RESPONSE_PROTOCOL` ist `HTTP/1.1` | `HTTP/1.0` | `HTTP/1.0` |

`ARGS` enthält auf jedem Server dieselben dekodierten Werte. Eine Regel auf
einen mehrfach gesendeten Header sollte einen Operator wie `@contains` statt
`@streq` verwenden.

## Build und Nachweise

Das Root-`Makefile` delegiert wiederverwendbare Tests an das eigenständig
versionierte Framework. `make build-<host>` belegt nur den ausgewählten Build.
Konfigurations- und Host-Laufzeittests haben eigene Voraussetzungen und
Nachweise. Ein blockierter oder nicht ausgeführter Test ist kein Erfolg.

Konfigurationsreferenzen werden aus Quellen und Renderer-Vertrag erzeugt.
Zuerst diese Quellen anpassen, danach die englischen und deutschen Referenzen
neu erzeugen. Historische Berichte können entfernte externe Wege beschreiben;
ihre datierten Ergebnisse sind keine aktuelle Connector-Auswahl.
