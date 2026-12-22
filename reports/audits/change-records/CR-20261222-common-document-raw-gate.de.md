# Geprüfte Common-Dokumente im Raw-Diff-Publisher zulassen

**Sprache:** [English](CR-20261222-common-document-raw-gate.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-common-document-raw-gate |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | c810a67d05f8a0a1894a819f1faa93f2cf5ca4c7 |

## Motivation und Problemstellung

Update-submodules-Lauf 51159273416 bestand die vollständige isolierte Read-only-Validierung, Quellinventarprüfung, Common-Dokumentrückführung und abschließende strenge Git-Zustandsprüfung. Anschließend stoppte der Publisher vor der Veröffentlichung: Seine separate Raw-Diff-Prüfung erlaubte die sechs bereits für vertrauenswürdige Ableitung, benannte Pfadzulassung und Staging registrierten Common-Dokumente noch nicht.

## Akzeptanzkriterien

Exakt diese sechs Dokumente als vorhandene mode 100644-Modifikationen in der tatsächlichen Raw-Diff-Prüfung des Publishers zulassen. Die Pflicht zu genau einem Framework-Gitlink und sämtliche Ablehnungen unbekannter Pfade, Modi und Statuswerte erhalten. Staging-/historische Git-Ausgabe und den vollständig aufgezeichneten fehlgeschlagenen Übergang prüfen.

## Implementierungsentscheidung und Begründung

Sechs wörtliche Pfade zum vorhandenen strengen Dokumentzweig von require_expected_update_raw ergänzen. Der unveränderte Zweig verlangt alten/neuen Modus 100644 und Status M. Es gibt weder Verzeichnispräfix noch Wildcard, freizügigen Fallback oder erweiterte Kandidaten-Artefakte. Die generierte Wartungs-PR-Beschreibung benennt zusätzlich die unabhängig abgeleiteten Common-Dokumente.

Parent-Regressionen extrahieren und führen die tatsächlich geprüfte Workflow-Funktion aus einer privaten Skriptdatei aus. Positivfälle umfassen alle registrierten Dokumente, Komponenten-Pin-Pfade und echte Git-Ausgabe aus Staging/Commits; Negativfälle prüfen unbekannte bzw. selbstverändernde Pfade, ausführbare Dateien/Symlinks/Moduswechsel, Add/Delete/Type/Rename und fehlende/doppelte/fremde Gitlinks.

## Geänderte Dateien

Update-submodules-Workflow, vorhandenes Parent-Regressionsskript für Common-Dokumente und dieses einzige zweisprachige Change-Record-Paar. Produkt-C/C++-Quellen, Helper-Ableitung, Framework-/MRTS-Quellen, Gitlink, Abhängigkeits-Locks und Revisions-Pins werden nicht geändert.

## Ausgeführte Befehle

RTK-umhülltes Parent-Regressionsskript: 26 Tests bestanden, darunter sieben neue Publisher-Methoden. Vierzehn bestehende Framework-Tests für lokale Git-/Publisher-Identität und Historie bestanden. Beim ursprünglichen Workflow schlugen die neuen gültigen Übergangsregressionen erwartungsgemäß fehl (acht fehlgeschlagene Assertions in sieben Methoden/Subtests); bestehende Ablehnungsprüfungen bestanden.

Die Wiedergabe sämtlicher 28 tatsächlicher Raw-Datensätze aus Lauf51159273416 bestand mit der korrigierten tatsächlichen Funktion. Externe publisher-raw-captured-replay.json enthält exakten Workflow-SHA-256 und Quellrevisionen. actionlint und kritische Ruff-Prüfungen bestanden; abschließende Zweisprachigkeits-, SPDX-, Format- und Diff-Prüfungen sind vor Veröffentlichung erforderlich.

## Security-Auswirkung

Genau ein Gitlink, exakte Gitlink-Übergangsprüfungen, strenge Modi/Statuswerte regulärer Dokumente, geschlossene benannte Pfade, primäre Pin-Prüfung, versiegelte Drei-Dateien-Artefakte, Quellisolation, PR-/App-Identität, Commit-Lineage und Aktualitätsprüfungen bleiben wirksam. Die neuen Pfade gleichen die letzte Prüfung an die bereits geprüfte vertrauenswürdige Dokumentableitung an.

## Runtime-Evidence

Die tatsächliche Publisher-Prüfung akzeptierte den vollständig aufgezeichneten Übergang und echte Staging-/Commit-Fixture-Datensätze. Das ist Control-Plane-Evidence. Die offizielle isolierte Read-only-Validierung bestand bereits auf Master c810a67d vor dieser eng begrenzten Publisher-Korrektur.

## Bekannte Einschränkungen

Der geschützte Publisher muss nach Integration über Update submodules laufen. Die lokale Ausführung seiner tatsächlichen Prüfung ersetzt weder gehostete Veröffentlichung noch Prüfungen des zugehörigen PRs oder abschließende Parent-/Framework-Laufzeitpaarprüfung.

## Verbleibende Risiken

Verpflichtende aktuelle CI und Quality Gates bleiben Merge-Voraussetzungen. Parent #585 benötigt weiterhin zuerst den eigenen Submodule-Update-PR und muss dessen Gitlink/Pins durch einen normalen Basis-Merge übernehmen.

## Nicht ausgeführte Prüfungen mit Begründung

Lokale vollständige native Runtime-/Quick-Check-Gruppen wurden für diese reine Raw-Diff-Änderung nicht wiederholt; der zugrunde liegende Code ist unverändert und vorherige lokale Prüfungen bestanden. Aktueller gehosteter Quick-Check und native CI bleiben verpflichtend. Keine neue Abhängigkeits- oder Protokollkampagne.

## Finaler Diff- und Review-Status

Der eng begrenzte Workflow-/Test-Diff wurde im bestehenden isolierten Task-Worktree auf einem neuen Branch geprüft. Die aktuelle Nutzerfreigabe umfasst notwendige Parent-Bootstrap-Korrekturen dieser C/C++-Bereinigung. Die Integration bleibt an alle verpflichtenden Prüfungen des aktuellen Heads gebunden.
