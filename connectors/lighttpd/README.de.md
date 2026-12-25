# Nativer lighttpd-Connector

**Sprache:** [English](README.md) | Deutsch

Die verbleibende Integration baut das C-Modul
[`module/mod_msconnector.c`](module/mod_msconnector.c) mit dem passenden
gepatchten lighttpd-Core. Der Patch stellt ausgeliehene Request- und
HTTP/1.1-Identity-Response-Entity-Hooks bereit. Das Modul bildet Hostdaten
über [`src/lighttpd_modsecurity_mapper.c`](src/lighttpd_modsecurity_mapper.c)
und Common Runtime auf libModSecurity ab.

`make -C connectors/lighttpd build-lighttpd-patched-host` benötigt einen
externen `BUILD_ROOT` und die gewählten lighttpd/libModSecurity-Build-Eingaben.
`check-lighttpd-patched-host` prüft das bereitgestellte Binary, das passende
Modul und das Laden der Konfiguration. Build oder Konfigurationsprüfung sind
noch kein P1–P4-Laufzeitnachweis. Der native Runtime-Smoke ist ein getrennt
freigegebener Hosttest; vor Verhaltensannahmen den
[lighttpd-Guide](../../docs/connectors/lighttpd.de.md) und die
[Capability-Deklaration](capabilities.json) lesen.

Das Modul ist repository-eigen. Die Hostherkunft steht in
[ORIGIN](ORIGIN.de.md) und im [Versionsvertrag](lighttpd-version.contract).

## Phase-4-Ergebnis je Antworttyp

Eine Antwort bis 64 KiB wartet, bis Phase 4 entschieden ist. Der Client erhält
dann in jedem Modus den Status oder die Weiterleitung der Regel. Eine größere
Antwort wird weitergeleitet, während sie geprüft wird; für einen späten Treffer
gilt der gewählte Modus. Alle vier Connectoren folgen dieser Regel. Tabelle,
Ausnahmen und Fehlerstatus stehen in
[Was der Client sieht, wenn eine Phase-4-Regel anschlägt](../../docs/phase4-response-result.de.md).

Bei lighttpd gilt:

- Das Warten gilt bei jedem Wert von `server.stream-response-body`. Bei `0`,
  der Voreinstellung von lighttpd, sammelt der Host die ganze Antwort. Dann
  erhält auch eine größere Antwort den Status der Regel.
- Bei `2` puffert das Modul eine geprüfte Antwort wie bei `1`, außer das
  Backend verlangt schrittweise Auslieferung.
- lighttpd bietet HTTP/1.1 und mit `mod_h2` auch HTTP/2. HTTP/3 gibt es dort
  nicht.

## Redirect-Regeln

Eine Regel mit `redirect:` antwortet in allen vier Phasen mit dem Status der
Weiterleitung und dem `Location`-Header, solange noch kein Teil der Antwort
weitergeleitet wurde. Ein Ziel mit einem Zeilenumbruch wird abgelehnt; der
Client erhält dann `400` ohne `Location`-Header.
