# Change Record: CR-20261222-native-uri-admission

**Sprache:** [English](CR-20261222-native-uri-admission.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-native-uri-admission |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `e0c1b2c342460c680bbe89a003821982eadad7b8` |

## Motivation und Problemstellung

HAProxy behandelte eine Request-URI oberhalb seiner Snapshot-Kapazität als technischen Fehler `503`. Das lighttpd-Modul reichte die überlange URI an die Common Runtime weiter und wählte den konfigurierten technischen Fehlerstatus. Beide Hosts können Request-Zeilen oberhalb dieser Metadatengrenzen annehmen.

## Akzeptanzkriterien

- HAProxy akzeptiert `8192` URI-Bytes und liefert für `8193` Byte vor dem nativen Transaktionsstart `414`. Das Event kennzeichnet Transaktion und Protokollfehler. Die abgewiesene Anfrage erreicht den Backend-Server nicht.
- Lighttpd akzeptiert `16383` URI-Bytes und liefert für `16384` Byte vor dem nativen Transaktionsstart `414`. Wiederholte Callbacks erhalten den terminalen Zustand und wählen keine zweite Antwort.
- Reguläre Folgeanfragen sind erfolgreich. Bereits begonnene Ausgabe und andere technische Fehler behalten ihr bisheriges Fehlerverhalten.

## Implementierungsentscheidung und Begründung

Die HAProxy-HTX-URI-Länge wird vor der Allokation des Header-Snapshots geprüft. Der Protokollfehler bleibt in der vorhandenen Entscheidungsstruktur gespeichert. Die streambasierte Transaktions-ID entsteht vor der Erfassung. Der vorhandene geschützte Host-Antwortpfad wählt `414` nur für diesen P1-Protokollstatus.

Lighttpd prüft die gemappte URI vor dem nativen Common-Start. Der vorhandene Request-Kontext wird als fehlgeschlagen markiert und speichert, ob die Host-Fehlerantwort ausgewählt wurde. Die bestehenden Response-Start- und Wiederholungsprüfungen behandeln spätere Callbacks.

## Geänderte Dateien

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/lighttpd/module/mod_msconnector.c`
- `docs/connectors/haproxy.md`, `docs/connectors/haproxy.de.md`, `docs/connectors/lighttpd.md`, `docs/connectors/lighttpd.de.md`
- Dieses Change-Record-Paar.

## Ausgeführte Befehle

- `rtk make -C connectors/haproxy build-htx-overlay` baute den gepinnten HAProxy-Host `3.2.28` gegen die Systembibliothek libModSecurity `3.0.14`. Das Quellarchiv entsprach der eingecheckten SHA-256-Prüfsumme. Der geänderte Filter kompilierte außerdem mit GNU17, GNU23 und GNU2y unter `-Wall -Wextra -Werror`.
- `rtk make -C connectors/lighttpd build-lighttpd-patched-host` baute lighttpd `1.4.85` und das C17-Modul. Das Quellarchiv entsprach der eingecheckten SHA-256-Prüfsumme.
- Die isolierten H1-Prüfungen bestanden für beide URI-Grenzen, reguläre Folgeanfragen sowie die HAProxy-Prüfungen auf Backend-Isolation und Protokollfehler-Event.
- Der lokale lighttpd-Test verwendete die exakte Quelltextextraktion des Frameworks und bestand mit ASan/UBSan. Er prüfte URI-Abweisung vor dem nativen Start, wiederholte Callbacks, begonnene Ausgabe und einen technischen Kontrollfehler.
- `test_native_128_byte_buffer_limit_applies_to_allow_and_evidence_writers` bestand. `check-haproxy-htx-overlay`, `check-haproxy-common-adoption` und `check-lighttpd-common-adoption` bestanden.

- Der lokale HAProxy-Aufrufertest bestand ebenfalls mit ASan/UBSan. Er prüfte genau eine Host-Antwort bei erneutem Eintritt, den P1-URI-Status und andere technische Fehlerformen.
- Zweisprachige Dokumentation, lokale Links, Change-Record-Struktur und Whitespace-Prüfung des finalen Diffs bestanden.

## Security-Auswirkung

Die Längenabweisung erfolgt vor Engine-Verarbeitung und Weiterleitung. HAProxy schreibt ein begrenztes Event mit einer vom Host abgeleiteten Transaktions-ID. Lighttpd erhält seinen terminalen Zustand und berücksichtigt bereits begonnene Ausgabe. Diagnosen enthalten festen Text anstelle von URI-Bytes.

## Runtime-Evidence

HAProxy `3.2.28` lieferte `200` beziehungsweise `414` für URI-Längen von `8192` und `8193` Byte. Drei angenommene Anfragen erreichten den Loopback-Backend-Server. Die abgewiesene Anfrage erzeugte ein korreliertes `MSCONN_EVENT_PROTOCOL_ERROR` mit Status `414` und leerer URI.

Gepatchtes lighttpd `1.4.85` lieferte `200` beziehungsweise `414` für URI-Längen von `16383` und `16384` Byte. Die reguläre Folgeanfrage lieferte `200`. Beide Läufe verwendeten die Systembibliothek libModSecurity `3.0.14` und prüften vor dem Hoststart die separate Identität `nobody:nogroup`. Die Task-eigenen Prozesse wurden beendet.

## Bekannte Einschränkungen

Die Beobachtungen gelten für die ausgewählten lokalen H1-Tests. Die HAProxy-Host-Header benötigen GNU-Erweiterungen. Ein ISO-C17-Versuch scheiterte an Upstream-`typeof` und `asm`, bevor die nativen GNU-Standardprüfungen bestanden. Lokal wurde Bibliotheksversion `3.0.14` verwendet.

## Verbleibende Risiken

Die weitergehende Connector- und Transportfreigabe richtet sich nach ihren eigenen Nachweisen. Die ausgewählten Änderungen zur URI-Annahme benötigen keine neue Laufzeitkonfiguration.

## Nicht ausgeführte Prüfungen mit Begründung

H2/H3-Verkehr, die vollständige Connector-Matrix und die lokale Integration gegen gepinntes libModSecurity `3.0.18` lagen außerhalb der fokussierten H1-Validierung.

## Finaler Diff- und Review-Status

Die begrenzten Änderungen sind im eigenen Parent-Worktree auf Branch `codex/native-uri-improvements-20261222` vorbereitet. Diff und Auslieferungsstand werden vor der Veröffentlichung geprüft.
