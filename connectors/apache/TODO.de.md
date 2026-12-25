# Apache-Connector: Stand und offene Arbeiten

**Sprache:** [English](TODO.md) | Deutsch

Status: natives Apache-Modul, geprüft mit HTTP/1.1 und HTTP/2

Die [Tabelle in der README](../../README.de.md#was-jeder-connector-kann)
vergleicht alle vier Connectoren. Diese Seite nennt, was für Apache erledigt
ist und was fehlt.

## Erledigt

Getestet am 25.12.2026 an einem laufenden Apache 2.4.72 und libModSecurity
3.0.18:

- [x] Erlauben, Sperren und Umleiten in Phase 1 bis 4
- [x] Phase-4-Ergebnis für kleine und große Antworten in `safe`, `strict` und
  `off`
- [x] HTTP/1.1 und HTTP/2, mit und ohne TLS
- [x] Antworten, die der Server mit gzip komprimiert
- [x] OWASP CRS 4.30.0: normale Anfragen gehen durch, Angriffe werden gesperrt
- [x] Audit-Log, Neuladen unter Last und Ablehnen einer fehlerhaften Regeldatei
- [x] Abgebrochene Client-Verbindungen hinterlassen keine offenen Deskriptoren

Code und Build:

- [x] Der Autotools-/APXS-Build funktioniert mit den Apache-Entwicklungstools.
- [x] Lizenz des importierten Codes: Apache-2.0, je Datei in
  [ORIGIN.de.md](ORIGIN.de.md) und `SOURCE_MAP.json` erfasst. Jeden weiteren
  Import prüfen.

## Offen

- [ ] Den Request-Body zurückhalten, bis Phase 2 entschieden ist. Heute kann
  das Backend Body-Bytes schon vor der Entscheidung bekommen. Entwurf:
  [Prüfung vor dem Weiterleiten](../../docs/connectors/apache-phase-gate-plan.de.md).
- [ ] `make no-crs-baseline-apache` und `make evidence-check-apache` auf dem
  aktuellen Stand ausführen und die Artefakte aufbewahren. Beide sind
  **NOT EXECUTED**. Bis dahin steht in `capabilities.json` der Wert
  `implemented_not_asserted` und nicht `verified`.
- [ ] Capability-Flags für Audit-Log und Neuladen festlegen. Der Flag-Katalog
  gehört dem Framework.
- [ ] Lasttests mit vielen parallelen Verbindungen.
