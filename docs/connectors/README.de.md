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

## Build und Nachweise

Das Root-`Makefile` delegiert wiederverwendbare Tests an das eigenständig
versionierte Framework. `make build-<host>` belegt nur den ausgewählten Build.
Konfigurations- und Host-Laufzeittests haben eigene Voraussetzungen und
Nachweise. Ein blockierter oder nicht ausgeführter Test ist kein Erfolg.

Konfigurationsreferenzen werden aus Quellen und Renderer-Vertrag erzeugt.
Zuerst diese Quellen anpassen, danach die englischen und deutschen Referenzen
neu erzeugen. Historische Berichte können entfernte externe Wege beschreiben;
ihre datierten Ergebnisse sind keine aktuelle Connector-Auswahl.
