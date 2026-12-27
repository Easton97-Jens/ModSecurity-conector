# Common-Routendokumentation mit dem Framework-Update projizieren

**Sprache:** [English](CR-20261222-atomic-native-route-docs.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-atomic-native-route-docs |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | 4c01e42ea85f2464a2d9ad9618889b241697bee9 |

## Motivation und Problemstellung

Update-submodules-Lauf 51130524405 wies Framework 68ff91f6 zurück, weil die Common-Designtabellen im Parent noch sechs Routen auswählen. Framework 412e200b verlangt diese sechs Zeilen; das neue Framework verlangt vier. Auch eine vorgezogene Dokumentkorrektur scheitert am alten Vertrag. Deshalb müssen die beiden Tabellen mit dem Framework-Zeiger wechseln.

## Akzeptanzkriterien

Dieselben vier Routenzeilen mit dem Zeiger prüfen und veröffentlichen; Änderungen aus committeten Parent-Bytes ableiten; übrigen Text, Git-Zustands- und Read-only-Prüfungen, den Drei-Dateien-Vertrag für Kandidatenartefakte und die unveränderte MRTS-Auswahl erhalten.

## Implementierungsentscheidung und Begründung

Das vertrauenswürdige Parent-Werkzeug akzeptiert genau die native Vier-Routen-Tabelle oder ihren exakten Vorgänger mit sechs Routen und entfernt nur die beiden alten Zeilen. Zielbytes müssen dem Commit oder der exakten Projektion entsprechen. Unsichere Dateien werden abgelehnt und die Ziele beim atomaren Ersetzen geprüft. Der Workflow projiziert diese Daten nach Git-Zustands- und Pin-Prüfung vor dem unveränderlichen Quell-Snapshot. Der Publisher berechnet dieselben Daten unabhängig aus seinem geprüften Parent-Commit. Nur die zwei festen Common-Designpfade ergänzen seine explizite Veröffentlichungsliste.

## Geänderte Dateien und Tests

Parent-Projektionswerkzeug; Update-submodules-Workflow; Quick-check-Workflow; eigene Parent-Unit-Tests. Keine Änderungen an Framework-/MRTS-Quellen, Revisionspins oder Gitlink.

## Ausgeführte Befehle

Dreizehn neue funktionale Regressionen bestanden: exakte Inhaltserhaltung, Idempotenz, native Baseline, fremde Änderungen, ungültige oder doppelte Routen, Datei- und Vorfahren-Symlinks, Hardlinks, ausführbare Dateien, ungültige Revisionen, Größenbegrenzung und Ablehnung von Common-Dokumenten in Kandidatenartefakten. Kritische Ruff-Prüfungen bestanden. Alle 43 bestehenden Regressionen für Dokumentprojektion, Kandidatenzustand und lokalen Updater bestanden. Auch die projizierten echten EN/DE-Parent-Dateien bestehen den Common-Designvertrag des offiziellen Framework68. Gehostete Prüfungen des aktuellen Heads werden mit der PR-Evidenz dokumentiert.

## Security-Auswirkung

Git erhält das Repositoryverzeichnis über den Arbeitsverzeichnisparameter; jeder Objektausdruck wird an der Prozessgrenze validiert. Repositorypfade mit Leerzeichen bleiben Daten. Kandidatenartefakte akzeptieren weiterhin nur die bisherigen drei Pfade. Die Common-Tabellen stammen aus festen Parent-Git-Blobs und nicht aus Kandidatencode oder vom Kandidaten gelieferten Dokumenten. Prüfungen für Head, Hooks, Index, Abstammung, verschachtelte Metadaten, unveränderlichen Namespace und Quellinventar bleiben erhalten. Die Projektion erfolgt vor dem Snapshot und ist während der Kandidatenausführung schreibgeschützt.

## Runtime-Evidence

Dieser gepaarte Record beschreibt die Übernahmegrenze. C/C++-Bereinigung und Laufzeitnachweise mit aktueller Bibliothek bleiben im abhängigen Parent-PR #585.

## Nicht ausgeführte Prüfungen mit Begründung

Der korrigierte gehostete Update-submodules-Lauf benötigt diese Voraussetzung auf master. Diese Infrastrukturänderung behauptet keine neue Connector-Laufzeitkampagne.

## Bekannte Einschränkungen

Die neue Voraussetzung benötigt eine eigene ausdrückliche Master-Integrationsfreigabe. Danach den vorgeschriebenen Workflow erneut ausführen, seinen Zeiger-/Dokument-Diff und aktuelle Gates prüfen sowie #585 aktualisieren und qualifizieren.

## Verbleibende Risiken

Der korrigierte geschützte Dispatch und sein erzeugter PR benötigen nach Integration dieser Voraussetzung noch die Ende-zu-Ende-Prüfung. Vor der abhängigen Bereinigung sind CI und Quellinventarnachweise des exakten aktuellen Heads zu sichern.

## Finaler Diff- und Review-Status

Begrenzte Parent-Voraussetzung; ursprünglicher Checkout und MRTS bleiben erhalten. Vor der Integration sind exakte Projektionsquellen, feste Pfadmengen und beide Workflow-Aufrufe zu prüfen.
