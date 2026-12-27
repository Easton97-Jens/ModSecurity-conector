# Change Record: CR-20261225-apache-request-hold

**Sprache:** [English](CR-20261225-apache-request-hold.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-apache-request-hold |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `377ce5c7951287d2e0c9c86137454e22a84d00ce` |

## Motivation und Problemstellung

ModSecurity entscheidet Phase 2, wenn der Request-Body vollständig ist. Apache-Handler wie `mod_proxy` lesen den Body in Teilen und leiten sie sofort weiter. Ein Backend konnte deshalb Teile einer Anfrage erhalten, die Phase 2 kurz danach ablehnte. NGINX und lighttpd entscheiden Phase 2, bevor das Backend etwas bekommt.

## Akzeptanzkriterien

- Vor der Entscheidung von Phase 2 läuft kein Handler, und kein Backend wird angesprochen.
- Eine erlaubte Anfrage erreicht ihren Handler mit unverändertem Body, bei bekannter Länge und in Chunks, über HTTP/1.1 und HTTP/2.
- Der Speicherbedarf wächst nicht mit der Größe des Bodys.
- Ein Body über der Grenze bekommt `413`.

## Implementierungsentscheidung und Begründung

- Ein neuer Handler-Hook läuft vor allen anderen Handlern. Er liest den vollständigen Body durch den vorhandenen Filter `MODSECURITY_IN`, der Phase 2 am Ende des Bodys entscheidet.
- Der neue Eingabefilter `MODSECURITY_HOLD` bewahrt den Body auf und übergibt ihn danach dem Handler. Bis zu 64 KiB bleiben im Speicher. Ein größerer Body kommt in eine temporäre Datei, die mit der Anfrage verschwindet.
- `LimitRequestBody` gilt. Apache wendet es nicht auf weitergeleitete Anfragen an, deren Body es sonst nicht aufbewahrt. Für sie nutzt das Anhalten deshalb eine Grenze von mindestens 1 GiB. `0` bedeutet keine Grenze.
- Es gibt keine neue Direktive. `modsecurity off` in einer Location schaltet den Connector und das Anhalten zusammen ab.

Der frühere Plan in `apache-phase-gate-plan.de.md` sah eine größere Änderung mit eigener Zustandsmaschine vor. Der Hook macht sie überflüssig, deshalb wurden die beiden Dateien entfernt.

## Geänderte Dateien

- `connectors/apache/src/msc_request_hold.c`, `msc_request_hold.h` und `mod_security3.c`
- `connectors/apache/build/apxs-wrapper.in`, `SOURCE_MAP.json` und `capabilities.json`
- `README.md`, `connectors/apache/README.md`, `connectors/apache/TODO.md`, `docs/AI-HANDOFF.md`, `docs/connectors/apache.md`, `docs/connectors/request-body-hold-policy.md` und ihre deutschen Fassungen
- Entfernt: `docs/connectors/apache-phase-gate-plan.md` und die deutsche Fassung
- Dieses Paar von Änderungsberichten

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Connector-Build für Apache 2.4.72 | Bestanden |
| Compilerprüfung der Apache-Quellen mit C17, C23 und C2y | Bestanden |
| Anhaltetest mit eigenem Backend und Prüf-Handler, 126 Prüfungen | Bestanden. Der Build vor dieser Änderung besteht 32 der 122 Prüfungen nicht, die er ausführen kann |
| Live-Prüfungen über HTTP/1.1 und unverschlüsseltes HTTP/2 in `safe`, `strict` und `off` | Bestanden, 239 Prüfungen in jedem Modus |
| Dieselben Prüfungen über TLS in `safe` und `strict` | Bestanden, 239 Prüfungen in jedem Modus |
| OWASP CRS 4.30.0, 24 Prüfungen | Bestanden |
| Neuladen, Neustart und parallele Anfragen, 8 Prüfungen | Bestanden |
| Komprimierung in `strict`, 63 Prüfungen | Bestanden |
| `make check-documentation`, Prüfung des Änderungsberichts und der Konfigurationsreferenz | Bestanden |

## Security-Auswirkung

Die Änderung schließt eine Lücke: Ein abgelehnter Request-Body erreicht kein Backend und kein Skript mehr. Die temporäre Datei kann nur der Benutzer des Apache-Prozesses lesen, und sie wird mit der Anfrage gelöscht.

Ein Angreifer kann Apache nun dazu bringen, große Bodys auf der Platte abzulegen. `LimitRequestBody` begrenzt das, und für weitergeleitete Anfragen gilt die Grenze von 1 GiB, solange keine höhere gesetzt ist. `SecRequestBodyLimit` mit `SecRequestBodyLimitAction Reject` setzt eine niedrigere Grenze: Sobald die Engine den Body ablehnt, legt der Connector nichts mehr ab.

## Runtime-Evidence

Die Host-Läufe waren lokale Entwicklungsprüfungen mit libModSecurity 3.0.18. Ein kanonischer Nachweislauf wurde weder erhoben noch behauptet. Die Fähigkeitsdatei verwendet deshalb `implemented_not_asserted`.

## Bekannte Einschränkungen

- Ein Handler sieht das erste Byte des Bodys erst, wenn der Body vollständig ist. Ein Backend, das schon während des Sendens antwortet, funktioniert mit eingeschaltetem Connector nicht.
- `LimitRequestBody` kann die Grenze für weitergeleitete Anfragen nicht unter 1 GiB senken.

## Verbleibende Risiken

- Uploads brauchen temporären Speicherplatz in der Größe des Bodys.
- Es wurde kein Lasttest ausgeführt.

## Nicht ausgeführte Prüfungen mit Begründung

- Ein kanonischer Nachweislauf. Er braucht nach dem Merge eine saubere Parent- und Framework-Revision.
- Lasttests. Dieses Repository enthält keinen.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde gelesen. Whitespace, Links und die EN/DE-Paare wurden geprüft.
