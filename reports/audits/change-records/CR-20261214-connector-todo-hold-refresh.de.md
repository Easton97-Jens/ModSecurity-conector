# Change Record: CR-20261214-connector-todo-hold-refresh

**Sprache:** [English](CR-20261214-connector-todo-hold-refresh.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-connector-todo-hold-refresh |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `5de01ac9` (master nach #559/#562) |

## Motivation und Problemstellung

Die Connector-TODO-Listen beschreiben noch den Stand vor #559: Das Envoy-Template wird als nicht-`BUFFERED`-`STREAMED` beschrieben, die Hold-Modi als Opt-in, und die Request-Body-Hold-Richtlinie wird nicht referenziert. Die Listen sollen den nächsten Runner auf die korrekten offenen Tore zeigen.

## Akzeptanzkriterien

Alle sechs Connector-TODOs (EN/DE) tragen datierte Notizen zur Hold-Richtlinie je Connector: die Blocking-Bundle-Defaults für Envoy, HAProxy HTX und Traefik nativ, den haltenden Zustand und das Backend-Receipt-Tor für NGINX und lighttpd sowie das reine Design des Apache-Gates als verbleibende Connector-Lücke. Checkboxen werden nur für belegte Teilpunkte geändert; gezielte Laufzeitproben werden nicht als vollständiger Kernlauf ausgegeben.

## Implementierungsentscheidung und Begründung

Datierte Annotationen halten die weiterhin offenen Hold-Tore sichtbar. Die ursprüngliche Fassung vom 14.12. hatte noch keinen neuen Host-Lauf. Die getrennte Bestandsaufnahme vom 15.12. liefert gezielte Nachweise, aber keinen erfolgreichen Kernlauf über alle sechs Routen. Die Annotationen nennen die gemergten Quellen (#549/#551/#554/#559, Framework #289/#295), damit der nächste Evidence-Lauf weiß, welcher Mechanismus auszuüben ist.

## Geänderte Dateien

- `connectors/{apache,envoy,haproxy,lighttpd,nginx,traefik}/TODO.md` samt `.de.md`-Gegenstücken
- die sechs Guide-Paare unter `docs/connectors/` sowie zweisprachige Leserdokumente für Tests, Build, Migration, Security und Referenzverträge
- dieses EN/DE-Change-Record-Paar, der EN/DE-Testindex und sechs getrennte EN/DE-Connector-Berichte unter `reports/testing/`

## Ausgeführte Befehle

- `check-bilingual-docs` (Parent-CI-Kopie): `bilingual docs ok`.
- `check-repository-path-references.py`: `PASS`.
- `check-doc-links.py`: `doc links ok`.
- `ci/tools/new-change-record.py check`: PASS.
- `git diff --check`: sauber.

## Security-Auswirkung

Keine. Nur Dokumentation; es wird kein Code, keine Konfiguration, kein Check und keine Evidence-Datei geändert.

## Runtime-Evidence

Zu den ursprünglichen Annotationen gehörte kein Host-Nachweis. Die getrennte Bestandsaufnahme vom 15.12.2026 steht im verlinkten Testbericht unter `reports/testing/`. Die zentrale Readiness wartet weiterhin auf akzeptierte Evidence über alle sechs Routen.

## Testbestand und Einzelresultate vom 15.12.2026

Die gezählten Inventar- und Laufresultate stehen im [Testindex](../../testing/2026-12-15-six-connector-test-results.de.md); er verlinkt die sechs ausführlichen Connector-Berichte und ihre Nachweisgrenzen. Die zentrale Readiness wartet weiterhin auf akzeptierte Evidence über alle sechs Routen.

## Bekannte Einschränkungen

Für die zentrale Readiness fehlt weiterhin ein akzeptierter kanonischer Kernlauf über sechs Routen. Die Kandidatenresultate und gezielten Host-Proben sind im verlinkten Testbericht nach Geltungsbereich getrennt.

Folgender Commit: Die Traefik-Phase-1-Dokumentationspunkte (Upstream-Traefik-Quellcode, Lizenz für eine Upstream-Integration) sind mit Begründung abgehakt — es wird kein Upstream-Traefik-Quellcode importiert, und die repo-eigenen Quellen tragen die Apache-2.0-Lizenz des Repositorys, gemäß `ORIGIN.md`.

Folgender Commit 15.12.2026: Die TODO-Annotationen bilden die gemergte CRS-Arbeit ab (Framework #297 gepufferte Envoy-Zelle, #298 Traefik-Hold-Zelle) sowie die gemergte h1-h2-Lane (#299). Die AI-HANDOFF-Build-Tabelle, der generierte libmodsecurity-Compiler-Guide und die Guide-Generator-Konstanten bleiben ein eigener Parent-Folgepunkt; dieser PR behauptet ihre Erneuerung nicht.

Aktuelle Bestandsaufnahme 15.12.2026: Die sechs Guide-Paare enthalten kurze datierte Ampelblöcke. Nutzerdokumentation verwendet Klartext statt interner Fund-/Kampagnenkennungen. Die Testdokumentation unterscheidet 77 zugelassene Ausführungen / 100 entfaltete aktive Fälle von 1.156 Offline-Ausnahme-Selektoren / 2.644 entfalteten Offline-Fällen. Diese Inventarzahlen behaupten keinen vollständigen Test-PASS.

## Verbleibende Risiken

Die Annotationen sind nachzuziehen, wenn das Apache-Gate landet oder die gepufferte Host-Evidence aufgezeichnet wird; erst dann können die referenzierten TODO-Punkte mit echter Evidence abgehakt werden.

## Nicht ausgeführte Prüfungen mit Begründung

Ein erfolgreicher kanonischer Sechs-Routen-Kern und die vollständige aktive/Offline-/Runtime-Matrix liegen noch nicht vor. Die tatsächlich abgeschlossenen Einzelprüfungen stehen im verlinkten Testbericht. Der lokale Sonar-Free-Secrets-Scan der gelesenen oder geänderten Dateien war sauber; eine tiefe Codeanalyse wird nicht behauptet.

## Finaler Diff- und Review-Status

Entwurf zur Review. Dieser Parent-Diff ändert nur Dokumentation; Framework-Verhaltenstests liegen in einem getrennten Framework-Branch. Keine MRTS-, Gitlink-, Workflow- oder Parent-Produktquellcode-Änderung.
