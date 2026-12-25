# lighttpd-Connector: Stand und offene Arbeiten

**Sprache:** [English](TODO.md) | Deutsch

Status: natives lighttpd-Modul für einen gepatchten Host, geprüft mit HTTP/1.1 und HTTP/2

Die [Tabelle in der README](../../README.de.md#was-jeder-connector-kann)
vergleicht alle vier Connectoren. Diese Seite nennt, was für lighttpd erledigt
ist und was fehlt.

## Erledigt

Getestet am 25.12.2026 an einem laufenden lighttpd 1.4.85 mit den Patches des
Connectors und libModSecurity 3.0.18:

- [x] Erlauben, Sperren und Umleiten in Phase 1 bis 4
- [x] Phase-4-Ergebnis für kleine und große Antworten in `safe`, `strict` und
  `off`
- [x] HTTP/1.1 und HTTP/2, mit und ohne TLS
- [x] Antworten, die der Server mit gzip komprimiert. lighttpd komprimiert nur
  Antworten, die schon vollständig vorliegen. Backend-Antworten über 64 KiB
  können den Client deshalb unkomprimiert erreichen.
- [x] OWASP CRS 4.30.0: normale Anfragen gehen durch, Angriffe werden gesperrt
- [x] Audit-Log, Neuladen unter Last und Ablehnen einer fehlerhaften Regeldatei
- [x] Abgebrochene Client-Verbindungen hinterlassen keine offenen Deskriptoren

Code und Build:

- [x] Der gepatchte Server und das native Modul werden zusammen gebaut und auf
  passende Version geprüft.
- [x] Der Build kann `mod_openssl` für HTTP/2 über TLS enthalten
  (`LIGHTTPD_PATCHED_OPENSSL=1`).

## Offen

- [ ] `make no-crs-baseline-lighttpd` und `make evidence-check-lighttpd` auf
  dem aktuellen Stand ausführen und die Artefakte aufbewahren. Beide sind
  **NOT EXECUTED**. Bis dahin steht in `capabilities.json` der Wert
  `implemented_not_asserted` und nicht `verified`.
- [ ] Capability-Flags für Audit-Log und Neuladen festlegen. Der Flag-Katalog
  gehört dem Framework.
- [ ] Lasttests mit vielen parallelen Verbindungen.

Die Kennzeichen `link_verified`, `minimal_runtime_smoke` und
`partial_runtime_path` in `metadata.c` beschreiben den Build. Sie sind kein
Ergebnis eines kanonischen Laufs.
