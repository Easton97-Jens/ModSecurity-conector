# Geprüfte Common-Dokumente bei der Framework-Übernahme zurückführen

**Sprache:** [English](CR-20261222-common-document-roundtrip.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-common-document-roundtrip |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | bf18412cc97e23c3240244293bab08a27fe5de03 |

## Motivation und Problemstellung

Der vorgeschriebene Update-submodules-Lauf 51148209511 stoppte ohne PR-Veröffentlichung. Der native Framework-Renderer wies vier veraltete Common-Konfigurationsdokumente ab. Die schreibgeschützte Quellinventarprüfung bestand, aber die abschließende strenge Parent-Git-Zustandsprüfung wies die zwei projizierten Designdokumente als Worktree-Änderungen ab. PR #587 hatte diesen vollständigen Übergang nicht abgedeckt.

## Akzeptanzkriterien

Die sechs exakt benannten Common-Dokumente aus committeten Parent-Bytes ableiten, ihre native Form prüfen und ihre ursprünglichen Bytes nach der unveränderlichen Quellprüfung vor der unveränderten Clean-Parent-Git-Prüfung wiederherstellen. Der Publisher leitet dieselben Dokumente unabhängig ab. Die Kandidaten-Artefaktzulassung bleibt bei den ursprünglichen drei Datendateien; dieser vorbereitende PR ändert weder ausführbaren Import noch Pointer/Pins.

## Implementierungsentscheidung und Begründung

Die vertrauenswürdige Parent-Ableitung um vier feste generierte Common-Dokumente erweitern. Zwei Routentabellen erlauben die exakte alte Sechser- oder native Viererzuordnung. Vier generierte Dokumente erlauben feste, anzahlgeprüfte alte/native Textersetzungen; alle übrigen Bytes bleiben erhalten. Vor jedem Schreiben sämtliche Ziele gegen committete oder exakt projizierte Bytes prüfen. Die Rückführung verwendet dieselben zugelassenen Bytes und vorhandenen No-Follow-, Hardlink-, Modus-, Größen- und Race-Prüfungen.

Das unveränderliche schreibgeschützte Inventar wird vor der Rückführung geprüft. Der ursprüngliche strenge Parent-/Framework-/Nested-Zustandsvalidator bleibt unverändert und erhält keine Ausnahme für geänderte Pfade. Pfadzulassung und explizites Staging des Publishers umfassen nur die sechs benannten Common-Dateien. Artefaktversiegelung und -zulassung akzeptieren weiterhin exakt die Apache-EN/DE-Referenzen und das Konfigurationsinventar.

## Geänderte Dateien

Vertrauenswürdiger Parent-Dokumenthelfer, vorhandener Parent-Regressionstest, Update-submodules-Workflow und dieses einzige EN/DE-Change-Record-Paar. Framework-/MRTS-Quellen, Gitlink, Abhängigkeits-Locks und Revisions-Pins werden nicht geändert.

## Ausgeführte Befehle

RTK-umhülltes Parent-Regressionsskript: 19 Tests bestanden. Alle 48 bestehenden Updater-, Kandidatenzustands- und Übergabe-Regressionen bestanden. Der vollständige lokale make quick-check mit dem physisch gepinnten Framework-412-Checkout bestand. Kritische Syntax-, Testformat- und Diff-Prüfungen bestanden ebenfalls.

Eine prospektive Dokumentablaufprobe nutzte tatsächliche Parent-Quellen und die Ausgabe des offiziellen Framework-Renderers c8a56db5ead33bf7e00fdef61e46c768286ab8b9. Geprüft wurden alle 17 kanonischen Ausgaben, Ableitung der festen sechs Dokumente, Versiegelung/Zulassung der exakten drei Dateien, unabhängige Publisher-Ableitung/-Anwendung, die unveränderte strenge Parent-Git-Prüfung und vollständige Rückführung in einer sauberen Git-Fixture. Helper-SHA-256 und genaue Quellrevisionen liegen in externer Lauf-Evidence.

## Security-Auswirkung

Schreibgeschützter Namespace, unveränderliches Quellinventar, ursprüngliche Parent-/Framework-/Index-/HEAD-/Hook-/Lineage-/Nested-Prüfungen, geschlossene Artefaktpfade und begrenzte reine Datenveröffentlichung bleiben wirksam. Fremde oder teilweise transformierte Dokumentänderungen werden vor Schreibzugriffen abgewiesen. Die neue Rückführung lässt weder Quellmutation noch unregistrierte Pfade oder Kandidatencode zu.

## Runtime-Evidence

Der prospektive Dokument-/Renderer-/Artefakt-/Publisher-/Rückführungsablauf bestand: alle 17 nativen Ausgaben stimmen überein, ursprüngliche Bytes sind wiederhergestellt. Das ist Control-Plane-Evidence. Dieser PR ändert keinen Connector-C/C++-Laufzeitcode; vorherige Kompatibilitätsnachweise mit der neuesten Bibliothek gehören zum Bereinigungstask.

## Bekannte Einschränkungen

Der geschützte Linux-Namespace kann diese neue Workflow-Revision nicht von einem nicht ausgewählten Topic-Ref ausführen. Sein offizieller Master-Dispatch muss nach geprüfter Integration wiederholt werden. Die lokale Fixture-Probe ersetzt diesen gehosteten Lauf nicht.

## Verbleibende Risiken

Verpflichtende aktuelle CI und Sonar-Gates bleiben Merge-Voraussetzungen. Parent-Bereinigung #585 wartet weiter auf den eigenen Submodule-Update-PR; dessen Pointer/Pins muss sie durch einen normalen Basis-Merge erben.

## Nicht ausgeführte Prüfungen mit Begründung

Für diese Dokumentationssteuerungskorrektur ist kein neuer nativer Host-, CRS-, H2/H3- oder historischer Matrix-Lauf erforderlich. Es gibt weder Abhängigkeits-Upgrade noch Framework-/MRTS-Quelländerung oder direkte Submodule-Veröffentlichung.

## Finaler Diff- und Review-Status

Der begrenzte Helper-, Workflow- und Test-Diff wurde im isolierten Parent-Worktree geprüft. Zweisprachiger Record und lokale Prüfungen sind aktuell. Verpflichtende gehostete Prüfungen des aktuellen Heads und eine eigene Integrationsauswahl bleiben gemäß Parent-Master-Richtlinie erforderlich; die frühere #587-Freigabe erweitert die ausgewählte PR-Liste nicht.
