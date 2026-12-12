# Change Record: CR-20261212-submodule-document-projection

**Sprache:** [English](CR-20261212-submodule-document-projection.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-submodule-document-projection |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation und Problemstellung

Der offizielle Validator von `Update submodules` lehnte Framework-Master `791b980f3a8c2296565fdfc0c78d8da141be493a` ab: Sein quellgestützter Renderer ändert die beiden Apache-Konfigurationsreferenzen und das Konfigurationsinventar. Parent-Master pinnt noch Framework `b24dbe7981f9e067e9f1445f165ff5819668b7da`, dessen Renderer die alten Bytes erwartet. Ein eigenständiger Dokumentations-PR oder ein reines Gitlink-Update würde jeweils an einer der Prüfungen scheitern. Pin und drei generierte Dateien benötigen eine gemeinsam geprüfte Veröffentlichung.

## Akzeptanzkriterien

Die bestehende schreibgeschützte Validierung muss weiterhin sämtliche Parent- und Framework-Quellen prüfen. Kandidatencode darf nur als unprivilegierter Validator ohne Publisher-Token laufen. Der Publisher darf ausschließlich die drei registrierten generierten Dokumente als geprüfte Daten mit exakter Parent-, Kandidaten- und Workflow-Laufidentität übernehmen. Der entstehende Pin-PR muss die normalen Generator- und CI-Prüfungen ohne Projektionsmodus bestehen.

## Implementierungsentscheidung und Begründung

Der Parent-Generator behält standardmäßig sein bisheriges Verhalten. Nur im exakten Validator-Namespace mit `/source` und `/external` kann er alle 21 registrierten Renderer-Ausgaben prüfen, die 18 unveränderten Ausgaben mit den unveränderlichen Parent-Dateien vergleichen und die drei geänderten Ausgaben in einem frischen externen Verzeichnis ablegen. Der Framework-Checker und `connector.mk` verwenden diese ausdrückliche Projektion nur im selben Namespace; ihre Framework-Änderungen werden getrennt ausgeliefert.

Nachdem der Kandidaten-Namespace beendet ist und die bestehende Quellinventarprüfung bestanden hat, versiegelt ein vertrauenswürdiger Parent-Helfer die drei Dateien mit einem Manifest aus Größen, SHA256-Hashes, Parent-SHA, Kandidaten-SHA und Laufversuch. Der Validator lädt diesen festen Baum als Artefakt hoch. Der Publisher lädt ihn aus demselben Workflow-Lauf, prüft Struktur und Identität erneut und kopiert die zugelassenen Bytes, ohne Framework-Kandidatencode zu importieren. Die Staging-Pfad- und Rohmodus-Listen des Workflows enthalten genau diese drei zusätzlichen regulären Dateien neben den bestehenden Gitlink- und Komponenten-Pin-Pfaden.

## Geänderte Dateien

- `.github/workflows/update-submodules.yml`
- `ci/tools/generate-connector-config-reference.py`
- `ci/tools/submodule-document-projection.py`
- Dieser Change Record und sein englisches Gegenstück

## Ausgeführte Befehle

Der bisher gepinnte Framework-Renderer und sein Checker bestehen weiterhin im Parent-Vorbereitungsbaum: 21 generierte Dateien aktuell und quellgestützte Referenzprüfung PASS. Gezielte lokale Tests bestanden: 6 Framework-Checker-Projektionstests, 9 Parent-Generator-Projektionstests, 14 Artefakt-Versiegelungs-/Übernahmetests, 13 bestehende lokale Updater-Git-Tests und ein neuer Pfad-/Modus-Grenztest für die projizierten Dokumente. Der Grenztest verlangt 100644-Änderungen für diese drei Dateien. Der Workflow-YAML-Checker bestand; alle 27 eingebetteten Bash-Schritte bestanden `bash -n`; `git diff --check` bestand. Eine lesende Sicherheitsprüfung fand keinen nachgewiesenen Fehler an der Vertrauensgrenze.

Der frühere offizielle Updater-Lauf `48969915323` scheiterte vor der Veröffentlichung an den drei veralteten generierten Dateien. Diese Vorbereitung wurde noch nicht im privaten GitHub-Host-Namespace ausgeführt. Framework-Projektionsunterstützung, erneuter offizieller Updater-Lauf sowie CI und SonarQubeCloud-Gate mit null neuen Issues für den entstehenden Pin-PR bleiben erforderlich.

## Security-Auswirkung

Der Publisher mit Token erhält ausschließlich begrenzte UTF8-/JSON-Dokumentbytes aus der abgeschlossenen tokenlosen Validierung. Symlinks, Hardlinks, ausführbare Dateien, fremde Pfade, doppelte Einträge, zu große Dateien sowie abweichende Hashes oder Identitäten werden abgewiesen.

## Runtime-Evidence

Dieser Parent-Vorbereitungs-PR ändert kein Connector-Laufzeitverhalten. Die lokalen Artefakt-Versiegelungs-/Übernahmetests prüfen den Datenübergabevertrag. Die echte Artefaktübergabe und der gestagte Pin-/Dokumentbaum benötigen den offiziellen Workflow als abschließenden Beleg.

## Bekannte Einschränkungen

Der private GitHub-Host-Namespace hat die vorbereitete Artefaktprojektion noch nicht ausgeführt. Framework-Projektionsunterstützung und der erneute offizielle Updater-Lauf stehen aus.

## Verbleibende Risiken

Der abgeschlossene offizielle Workflow muss vor der Integration des entstehenden Pin-PRs belegen, dass sein zugelassenes Artefakt und der gestagte Pin-/Dokumentbaum übereinstimmen.

## Nicht ausgeführte Prüfungen mit Begründung

Der erneute offizielle Updater-Lauf sowie CI und SonarQubeCloud-Gate mit null neuen Issues für den entstehenden Pin-PR warten auf die Parent-Vorbereitung und die Framework-Projektionsänderungen. Eine erfolgreiche gehostete Übergabe wird noch nicht behauptet.

## Finaler Diff- und Review-Status

Der Vorbereitungs-Diff und die gezielten Tests wurden lokal geprüft. PR-CI, Cloud Quality Gate und Master-Integration stehen noch aus.
