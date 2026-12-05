# Change Record: CR-20261204-b2-remove-stale-core-evidence

**Sprache:** [English](CR-20261204-b2-remove-stale-core-evidence.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261204-b2-remove-stale-core-evidence |
| Datum (UTC) | 2026-12-04 |
| Basis-Revision | `8ab5f1e3125ee7a2a2ae8c4271a46f3485b9f22a` |

## Motivation und Problemstellung

Review-Punkt B2: `reports/current/readiness.md` und
`reports/current/core-completion.md` (EN/DE) zitierten `PASS`-Ergebnisse des
Laufs des ausgewählten Kerns vom 2026-07-12 (Evidenz-Revision `e16e7f1`).
`common/` und `connectors/` haben sich danach geändert, daher trugen die
Berichte `status=stale`. Leser sahen trotzdem sechs `PASS`-Zeilen für Quellen,
die es in dieser Form nicht mehr gibt. Der Betreiber hat entschieden, den Kern
vorerst nicht erneut auszuführen und die veraltete Evidenz zu löschen.

## Akzeptanzkriterien

- `reports/current/core-completion.md` und das deutsche Gegenstück sind
  entfernt; der Berichtsindex verlinkt die Revision, die sie noch enthält.
- Der Readiness-Bericht sagt, dass kein Lauf des ausgewählten Kerns vorliegt,
  zeigt `NOT EXECUTED` für jeden Connector und behält seine Claim-Grenze.
- Der Readiness-Stempel lautet `status=none`. `check-readiness-evidence.py`
  akzeptiert ihn nur ohne Kernabschlussberichte und ohne `PASS`-Tabellenzelle
  und verlangt für einen Stempel mit Evidenz-Revision weiterhin beide
  Kernabschlussberichte.
- Das Repository-Konzept zitiert den entfernten Lauf nicht mehr als aktuelle
  Aussage.

## Implementierungsentscheidung und Begründung

- Der Readiness-Bericht bleibt: Die Framework-Claim-Prüfungen, die
  Connector-Leitfäden und der Berichtsindex nutzen ihn als aktuelle
  Statusquelle.
- `status=none` macht das Fehlen von Evidenz ausdrücklich und maschinell
  prüfbar; eine spätere Änderung kann kein `PASS` ohne Stempel und
  Kernabschlussbericht wieder einführen.
- Die Framework-Prüfungen `check-no-crs-doc-consistency` und
  `check-remaining-connectors-claim-policy`, die `make lint` ausführt,
  verlangten das Kernabschluss-Paar. Sie kennen den Modus ohne Lauf durch eine
  separate Framework-Änderung (`CR-20261204-b2-readiness-without-core-run` im
  Framework). Dieser Pull-Request übernimmt diese Framework-Revision über das
  eigene Submodul-Update aus `master` und ändert keinen Gitlink.
- `scripts/generate_repository_organization_inventory.py` ordnet historische
  Sechs-Connector-Berichtsnamen weiterhin `reports/current/core-completion.md`
  zu. Es ist ein Migrationsinventar-Generator, den keine Prüfung und kein
  Workflow ausführt; seine Framework-Testfixtures erwarten diese Zuordnung,
  daher bleibt er unverändert.
- `make check-six-connector-core-completion` bleibt: Es prüft die finalisierten
  Artefakte eines künftigen Laufs.

## Geänderte Dateien

- `reports/current/core-completion.md`, `reports/current/core-completion.de.md`
  (gelöscht)
- `reports/current/readiness.md`, `reports/current/readiness.de.md`
- `reports/README.md`, `reports/README.de.md`
- `docs/repository-concept.md`, `docs/repository-concept.de.md`
- `ci/tools/check-readiness-evidence.py`
- `reports/audits/change-records/CR-20261204-b2-remove-stale-core-evidence.md`
  (EN/DE)

## Ausgeführte Befehle

- `python -P ci/tools/check-readiness-evidence.py`: ok.
- Dieselbe Prüfung gegen temporäre Kopien außerhalb des Checkouts:
  `status=none` mit Kernabschlussberichten, `status=none` mit `PASS`-Zelle, ein
  veralteter Stempel ohne Kernabschlussberichte und ein fehlender deutscher
  Stempel scheitern jeweils; das bisherige `master`-Layout besteht weiterhin.
- Mit der Framework-Änderung: `make check-no-crs-doc-consistency` und
  `make check-remaining-connectors-claim-policy` bestehen für diesen Branch und
  für `master`. Mit dem bisherigen Framework scheitert
  `check-no-crs-doc-consistency` auf diesem Branch am fehlenden
  Kernabschlussbericht.
- Weitere Prüfungen: siehe Pull-Request; dieser Record nennt nur ausgeführte
  Befehle.

## Security-Auswirkung

Keine Änderung an Produktcode, CI-Berechtigungen oder Sicherheitsprüfungen. Der
Readiness-Bericht legt für aktuelle Quellen kein Runtime-Ergebnis mehr nahe;
die Stempelprüfung weist weiterhin jedes `PASS` ohne festgehaltene Evidenz ab.

## Runtime-Evidence

Keine; der Betreiber hat einen neuen Lauf des ausgewählten Kerns
zurückgestellt.

## Bekannte Einschränkungen

Bis zu einem neuen Lauf hat das Repository keine aktuelle Runtime-Evidenz für
den ausgewählten Kern. Aktuelle Evidenz sind Source-Contracts, Unit-Tests und
CI-Builds.

## Verbleibende Risiken

Ein künftiger Lauf muss das Kernabschluss-Paar wieder anlegen und beide
Berichte mit seiner Evidenz-Revision stempeln; die Prüfungen erzwingen das.

## Nicht ausgeführte Prüfungen mit Begründung

- Lauf des ausgewählten Kerns mit echten Servern: vom Betreiber zurückgestellt.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; SonarQube Cloud
  gilt für den Pull-Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Diff wurde vor dem Commit Datei für Datei geprüft. CI, Review
und das Quality Gate von SonarQube Cloud werden am Pull-Request abgelesen;
dieser Record trifft darüber keine Aussage.
