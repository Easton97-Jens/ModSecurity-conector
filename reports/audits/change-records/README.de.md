# Change-Record-Archiv

**Sprache:** [English](README.md) | Deutsch

Ein Pull Request fügt diesem Verzeichnis höchstens einen Change Record hinzu
und aktualisiert ihn bei späteren Commits desselben Pull Requests. Die
[Regeln für `reports/`](../../README.de.md#ein-record-pro-pull-request)
legen den Record und das Sieben-Tage-Archiv fest.

## Aktuelle Records

Jede `CR-*.md`-Datei in diesem Verzeichnis ist aktuell: Ihre letzte Änderung auf
`master` liegt höchstens sieben Tage zurück. Dieser Index listet keine Records,
daher ändern Pull Requests ihn nicht und geraten hier nicht in Konflikt.

## Archivzugriff

Ältere Change Records sind historische Nachweise. Sie werden aus dem Baum
entfernt und bleiben in der unten genannten Revision abrufbar.
`git show <revision>:reports/audits/change-records/<datei>` liefert eine
Originaldatei.

| Archiviert | Revision | Records |
| --- | --- | --- |
| 2026-12-24 | [`87d2ba32`](https://github.com/Easton97-Jens/ModSecurity-conector/tree/87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef/reports/audits/change-records) | 67 Einträge, deren letzte Änderung vor dem 2026-12-17 liegt; der Branch `master_archiv_20261224` zeigt auf dieselbe Revision |
| 2026-12-03 | [`85da0ff9`](https://github.com/Easton97-Jens/ModSecurity-conector/tree/85da0ff920fe4d52ef7d87d3e86504d3c24cbe62/reports/audits/change-records) | `20261109-02-private-sonar-callers` |
| 2026-11-30 | [`0c8252d1`](https://github.com/Easton97-Jens/ModSecurity-conector/tree/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records) | von #462 archivierte Records; der [ursprüngliche Index](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/README.de.md) enthält die damalige Auswahl und Erläuterungen |
