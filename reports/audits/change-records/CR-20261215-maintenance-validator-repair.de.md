# Change Record: CR-20261215-maintenance-validator-repair

**Sprache:** [English](CR-20261215-maintenance-validator-repair.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change ID | CR-20261215-maintenance-validator-repair |
| Basisrevision | `b024f212607ca06107dbcb6b40c1054431d9f939` |
| Datum (UTC) | 2026-12-15 |

## Problem, Entscheidung und Akzeptanz

Der Tool-Updater #49431001282 löste Sonar v8.5.1 auf, obwohl der private Diagnosevertrag v8.4.1 exakt bindet. Der Resolver schließt nur diese eingefrorene Action aus automatischen Kandidaten aus und weist eine abweichende Lock-Identität zurück. Die allgemeine Kandidatenvalidierung weist explizite Sonar-Änderungen früh ab; die bestehende separate private Rollenprüfung bleibt unverändert. Andere Actions/Tools bleiben aktualisierbar. Der neue fokussierte Regressionstest prüft diese Grenzen.

## Ausgeführte Prüfungen

Isolierte Quellprüfung: ursprünglicher Kandidat abgelehnt; nach Entfernen nur des verbotenen Sonar-Eintrags 13 Dateien im privaten Testbaum aktualisiert. Vier fokussierte Unittests und Python-Syntaxprüfung bestanden. Kein Sonar-Pin und keine Veröffentlichung einer Wartungsaktualisierung in diesem PR.

## Sicherheitswirkung und Grenzen

Keine Berechtigung, Qualitätsgrenze oder Validierung abgeschwächt. Kein MRTS- oder Gitlink-Update. Die RTK-/Projektumgebung und vollständige native CI-Prüfung standen hier nicht zur Verfügung; die Belege stammen aus einem isolierten Scratch-Quellbaum. Draft-PR; kein Merge. Der separate Framework-Fix muss über den regulären Submodul-Wartungsweg übernommen werden, bevor beide ursprünglichen Wartungsworkflows erneut auf master laufen.
