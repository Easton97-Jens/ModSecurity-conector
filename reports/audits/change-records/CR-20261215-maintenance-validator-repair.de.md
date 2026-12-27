# Change Record: CR-20261215-maintenance-validator-repair

**Sprache:** [English](CR-20261215-maintenance-validator-repair.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261215-maintenance-validator-repair |
| Datum (UTC) | 2026-12-15 |
| Basis-Revision | `b024f212607ca06107dbcb6b40c1054431d9f939` |

## Motivation und Problemstellung

Der Tool-Updater [49431001282](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/49431001282) löste Sonar v8.5.1 auf, obwohl der eingefrorene private Diagnosevertrag exakt v8.4.1 zulässt. Die erste PR-CI lehnte außerdem die Struktur des Change Records ab.

## Akzeptanzkriterien

Nur eingefrorenes Sonar von automatischen Kandidaten ausschließen; Abweichungen seiner freigegebenen Lock-Identität und explizite Updates ablehnen. Andere Actions/Tools bleiben aktualisierbar, alle Sicherheitsprüfungen bleiben erhalten. Beide Change Records müssen den zweisprachigen Dokumentationsvertrag erfüllen.

## Implementierungsentscheidung und Begründung

Die bestehende eingefrorene Identität im Resolver und in der Kandidatenstrukturvalidierung durchsetzen, statt die freigegebene Version zu ändern oder die private Rollenprüfung zu umgehen. Einen fokussierten Regressionstest ergänzen und die vorlagenkonformen zweisprachigen Überschriften und Identitätsfelder wiederherstellen.

## Geänderte Dateien

`ci/tools/update-workflow-tools.py`, `ci/tools/test-frozen-sonar-updater.py`, zweisprachige Dokumentation `docs/security/ci-security-tooling` und dieser Change Record.

## Ausgeführte Befehle

Isolierte Quellprüfung: ursprünglicher Kandidat abgelehnt; nach Entfernen nur des verbotenen Sonar-Eintrags aktualisierte der verbleibende exakte Kandidat 13 Dateien im privaten Testbaum. Vier fokussierte Unittests und Python-Syntaxprüfung bestanden. Die Folgekorrektur prüft beide Records mit dem bestehenden zweisprachigen Validator.

## Security-Auswirkung

Keine Berechtigung, Validierung, Sonar-Pin oder Qualitätsgrenze abgeschwächt. Kein MRTS- oder Gitlink-Update. Keine Wartungsaktualisierung wird durch diesen PR veröffentlicht.

## Runtime-Evidence

Die Wiederholung des erfassten exakten Kandidaten und fokussierte Tests liefern Evidenz für die Kandidatenvalidierung, keine vollständige native Runtime-Abnahme.

## Bekannte Einschränkungen

Native CI muss die gesamte Änderung verifizieren. Der Lighttpd-Stock-Sidecar-Sonar-Paritätsfehler wurde auch unabhängig von diesem PR auf master beobachtet und ist von der Wartungsreparatur getrennt.

## Verbleibende Risiken

Nach geprüfter Framework-Integration muss die reguläre Submodul-Wartung den Pin übernehmen, bevor die ursprünglichen Wartungsworkflows auf master erneut laufen. Der bestehende Lighttpd-Paritätsfehler erfordert ein separates Review.

## Nicht ausgeführte Prüfungen mit Begründung

RTK-/Projektumgebung des Operators und vollständige native CI standen im isolierten Scratch-Baum nicht zur Verfügung.

## Finaler Diff- und Review-Status

Die Folgekorrektur behebt ausschließlich die zweisprachigen Lintfehler. Draft-PR [#570](https://github.com/Easton97-Jens/ModSecurity-conector/pull/570) bleibt ohne Merge für CI und Review geöffnet.
