# Change Record: CR-20261225-haproxy-transaction-id

**Sprache:** [English](CR-20261225-haproxy-transaction-id.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261225-haproxy-transaction-id |
| Datum (UTC) | 2026-12-25 |
| Basis-Revision | `267adf73ef8692085a8a2d495af995327a597f6b` |

## Motivation und Problemstellung

Der native HTX-Filter für HAProxy nannte eine Transaktion `haproxy-htx-<Stream-Nummer>`. HAProxy beginnt diesen Zähler in jedem Prozess bei null. Nach einem Neustart oder Reload standen dieselben IDs erneut in derselben Ereignisdatei, ein Ereignis ließ sich also keiner einzelnen Anfrage zuordnen. Ein Laufzeittest, der zwei HAProxy-Läufe zusammenfasst, lehnte die doppelten IDs ab.

## Akzeptanzkriterien

- Transaktions-IDs bleiben eindeutig, wenn HAProxy neu startet und an dieselbe Ereignisdatei anhängt.
- Die ID stammt weiterhin nur vom Host und nie aus einem Request-Header.
- Eine Zeile des Zugriffslogs lässt sich mit den Ereignissen ihrer Anfrage verbinden.
- Entscheidungen und Grenzen ändern sich nicht.

## Implementierungsentscheidung und Begründung

- Die ID lautet jetzt `haproxy-htx-<Start>-<Stream>`. Neu ist die Startzeit des HAProxy-Prozesses in hexadezimalen Mikrosekunden, die HAProxy bereits bereitstellt.
- Der Filter legt die ID in der Variable `txn.modsec.transaction_id` ab. Eine `log-format`-Zeile kann sie mit `%[var(txn.modsec.transaction_id)]` ausgeben. Kann HAProxy die Variable nicht speichern, bleibt nur dieses Logfeld leer.
- Eine zufällige ID wurde erwogen. Sie wäre ebenfalls eindeutig, enthielte aber nicht mehr die Stream-Nummer, die HAProxy als `%rt` ausgibt.

## Geänderte Dateien

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/haproxy/README.md` und `README.de.md`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

Alle Dienste lauschten nur auf 127.0.0.1.

| Befehl | Ergebnis |
| --- | --- |
| Build von HAProxy 3.2.29 mit dem Filter und libModSecurity 3.0.19 | keine neue Compilerwarnung |
| Zwei HAProxy-Läufe mit einer gemeinsamen Ereignisdatei, je 100 Anfragen, 20 parallel | 200 verschiedene IDs im Zugriffslog, dieselben 200 IDs in der Ereignisdatei |
| Dieselben Läufe: Statuscodes | je Lauf 50 Anfragen mit 200 und 50 mit 403, wie erwartet |
| Prüfung des aktiven Inventars und die Gruppen `haproxy` und `common` | Exit 0 |
| 44 Prüfskripte des Repositorys | dasselbe Ergebnis wie auf der Basisrevision, bis auf zwei Skripte, die das initialisierte Framework-Submodul brauchen |

## Security-Auswirkung

Die Änderung verbessert die Nachvollziehbarkeit von Sicherheitsereignissen. Die Startzeit des Prozesses steht in den Ereignissen und bei passender Konfiguration im Zugriffslog. Sie geht weder an Clients noch an den Upstream.

## Runtime-Evidence

Die lokalen Läufe sind Entwicklungsprüfungen. Es wurde keine laufbezogene Runtime-Evidence erhoben oder beansprucht.

## Bekannte Einschränkungen

- Zwei HAProxy-Prozesse, die in derselben Mikrosekunde starten und in dieselbe Ereignisdatei schreiben, könnten weiterhin gleiche IDs verwenden.
- Der Stream-Zähler von HAProxy hat 32 Bit und beginnt nach etwa 4 Milliarden Streams in einem Prozess von vorn.
- Werkzeuge, die die alte Form `haproxy-htx-<Nummer>` lesen, müssen angepasst werden. Das betrifft auch HAProxy-Tests auf Abruf im Framework, die in einer eigenen Änderung folgen.

## Verbleibende Risiken

Keine über die genannten Einschränkungen hinaus.

## Nicht ausgeführte Prüfungen mit Begründung

- HAProxy-Host-Kampagnen des Frameworks: Sie laufen auf Abruf und lesen die alte Form der ID.
- Lokaler Sonar-Secrets-Scan: `gitleaks` hat die Änderung stattdessen geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud geliefert.
