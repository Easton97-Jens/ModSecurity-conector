# NGINX-Connector: Stand und offene Arbeiten

**Sprache:** [English](TODO.md) | Deutsch

Status: natives NGINX-Modul, geprüft mit HTTP/1.1, HTTP/2 und HTTP/3

Die [Tabelle in der README](../../README.de.md#was-jeder-connector-kann)
vergleicht alle vier Connectoren. Diese Seite nennt, was für NGINX erledigt ist
und was fehlt.

## Erledigt

Getestet am 25.12.2026 an einem laufenden NGINX 1.31.11 und libModSecurity
3.0.18:

- [x] Erlauben, Sperren und Umleiten in Phase 1 bis 4
- [x] Phase-4-Ergebnis für kleine und große Antworten in `safe`, `strict` und
  `off`
- [x] HTTP/1.1, HTTP/2 (mit und ohne TLS) und HTTP/3
- [x] Antworten, die der Server mit gzip komprimiert
- [x] OWASP CRS 4.30.0: normale Anfragen gehen durch, Angriffe werden gesperrt
- [x] Audit-Log, Neuladen unter Last und Ablehnen einer fehlerhaften Regeldatei
- [x] Abgebrochene Client-Verbindungen hinterlassen keine offenen Deskriptoren

Code und Build:

- [x] Das dynamische Modul ist der
  [unterstützte Build](../../docs/build/compilers/nginx.de.md). `config` behält
  einen statischen Zweig für das reine Test-Fixture des Body-Puffers.
- [x] Lizenz des importierten Codes: Apache-2.0, je Datei in
  [ORIGIN.de.md](ORIGIN.de.md) und `SOURCE_MAP.json` erfasst. Jeden weiteren
  Import prüfen.
- [x] Die Reihenfolge der Filter steht unter
  [Filterreihenfolge](README.de.md#filter-reihenfolge).

## Offen

- [ ] Die HTTP/2- und HTTP/3-Tests an einen Framework-Runner binden. Bis dahin
  bleiben fünf Protokoll-Flags in `capabilities.json` auf `not_implemented`,
  obwohl der Live-Test erfolgreich war; das steht als Grund bei den Flags.
- [ ] `make no-crs-baseline-nginx` und `make evidence-check-nginx` auf dem
  aktuellen Stand ausführen und die Artefakte aufbewahren. Beide sind
  **NOT EXECUTED**. Bis dahin steht in `capabilities.json` der Wert
  `implemented_not_asserted` und nicht `verified`.
- [ ] Capability-Flags für Audit-Log und Neuladen festlegen. Der Flag-Katalog
  gehört dem Framework.
- [ ] Lasttests mit vielen parallelen Verbindungen.
