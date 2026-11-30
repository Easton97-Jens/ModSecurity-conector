# Change Record: CR-20261129-lighttpd-ci-contract-reconciliation

**Sprache:** [English](CR-20261129-lighttpd-ci-contract-reconciliation.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-lighttpd-ci-contract-reconciliation |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `cd3833c6791632e5ccaf8344ca73ce2bfdad0537` |

## Motivation und Problemstellung

Hosted-Lint für PR #472 lehnte den bisherigen privaten Sonar-Aktionspin ab, nachdem Framework 0c065dc den unabhängig geprüften ed2-Bootstrap auswählte. Getrennte native Dokumentationsprüfungen fanden den aggregierten Capability-Katalog vom September gegenüber den aktuellen sechs Manifesten veraltet, einschließlich der Lighttpd-H1/P4-Kandidatenzustände.

## Akzeptanzkriterien

Der vollständige aktive Parent-Scanschritt muss dem vertrauten Framework-Parentvertrag auf ed2de63098effb27933506a043cc7c55b7620568 entsprechen. Produzenten müssen diese Rolle bei normalen Updates erhalten. Nur vollständige historische Blöcke dürfen aus einer unveränderlichen vertrauten Basis normalisiert werden; alte oder veränderte Arbeitsbaumblöcke müssen scheitern. Aggregiertes JSON und EN/DE aus aktuellen Manifesten ohne Runtime-Promotion erzeugen. Erforderliche CI- und Cloud-Rücklesung am aktuellen Head folgen nach Publikation.

## Implementierungsentscheidung und Begründung

Nur den privaten Aktions-SHA im tatsächlichen Workflow und den zwei Parent-Produzenten-/Validator-Konstanten ändern. Vollständige Tokengrenze, Scannerversion, Upstream-Aktion, Argumente, exakte Revision, Gate-Warten und Matrix mit erforderlichem C++17 sowie unverbindlichem C++20/C++23 erhalten. Der Synchronisierer erkennt exakte frühere vollständige Blöcke nur für Rekonstruktion aus vertrauter Basis. Nur die belegten vollständigen Blöcke der vorherigen Aktion `9ae8ecc4` mit Upstream `v8.4.1` und der historischen Aktion `9ae8ecc4` mit Upstream `v8.4.0` dürfen normalisiert werden. Die unbelegte Aktion `ed2de630` mit Upstream `v8.4.0` wird selbst aus vertrauter Basis abgelehnt. Den vollständigen Quellenvertragskatalog mit dem nativen Collector regenerieren; die weiteren Apache-/Envoy-/Traefik-Änderungen spiegeln bereits versionierte Manifeste wider und sind keine neuen Produktänderungen.

## Geänderte Dateien

`.github/workflows/sonarqube.yml`, `ci/tools/sync-framework-component-versions.py`, `ci/tools/update-workflow-tools.py`, `reports/testing/generated/canonical/connector-capabilities.generated.json`, dessen `.md`- / `.de.md`-Begleiter und dieses EN/DE-Change-Record-Paar. Framework-Gitlink, Manifeste, Produktquellen, geschützter Broker und zentraler Action-/Tool-Lock bleiben unverändert.

## Ausgeführte Befehle

Der native Befehl connector_capabilities.py generate aktualisierte die drei versionierten Aggregatdateien ohne Runtime-Eingabe. Capability-Manifestprüfung (sechs Connectoren, 60 Capabilities), no-crs-doc-consistency und der zwingend ausgewählte Sonar-Standardmatrix-Test bestanden. Nachdem unabhängiger Review ein unbelegtes gemischtes Vorgängertupel entfernte, bestand direkter Offline-Migrations-/Mutationsbeleg 10 Tests. Ein früherer Entwurfsstand des fokussierten Security-/Updater-Laufs mit 13 Methoden hatte 12 bestandene Tests und einen archivierten Updaterfehler wegen des unveränderten fuzz-common.yml-Publisherinventars. Die archivierte Projektionssuite mit 14 Methoden meldete am früheren Entwurfsstand zwei Failure-Einträge und einen Subtestfehler in zwei von der alten 9ae-Rolle abhängigen Methoden; sie ist kein ausgewähltes Default-Gate. Native sync-Validate/-Check und Primary-Rekonstruktion aus vertrauter Basis bestanden. Actionlint am tatsächlichen Workflow, native Sprach-/Pfad-/Linkprüfungen, Python-AST und Diffprüfungen bestanden. Ruff war nicht verfügbar und wurde nicht installiert; ein Ruff-Pass wird nicht behauptet.

## Security-Auswirkung

Unveränderliche ed2-Aktionsmetadaten und Implementierung wurden unabhängig gegen die eingefrorene Framework-Prüfung geprüft. Die einzige Implementierungsänderung von 9ae zu ed2 betrifft die ausschließlich Framework-bezogene FIXTURE-Konstante; Parent-Modus-Verhalten bleibt unverändert. Keine Token-, Berechtigungs-, Fork-Guard-, Gate-, Compilerwarnungs-, Exclusion- oder geschützte Brokerkontrolle wird gelockert. Historische Normalisierung lässt niemals eine veraltete oder veränderte Arbeitsbaumrolle zu. Lokales Sonar-CLI, Hook und Scanner liefen nicht.

## Runtime-Evidence

Keine neue Runtime- oder kanonische Abnahme wird behauptet. Native Erzeugung ist ausschließlich Quellenvertrag: runtime_promotion=false und keine verifizierte/PASS-Capability wird eingeführt. Frühere begrenzte Stock-/Patched-Hostdiagnosen behalten ihre ursprünglichen Quellen- und Artefaktbindungen.

## Bekannte Einschränkungen

Archivierte Projektionstests behalten die historische 9ae-Erwartung und archiviertes Updaterinventar lehnt den bereits vorhandenen fuzz-common.yml-Workflow ab. Ihre nicht bestandenen Ergebnisse bleiben erhalten, ohne Framework-Tests zu ändern oder Publisher-Allowlisten zu erweitern. Erforderlicher aktiver Parentvertrag und ausgewählte CI-Kontrollen werden getrennt geprüft.

## Verbleibende Risiken

Neue Hosted-Prüfungen und vollständige PR-spezifische Cloud-Rücklesung müssen an den nächsten veröffentlichten Head gebunden sein. Katalogregeneration von Quellenzuständen ist keine Hostabnahme. Stock-Betreiberattestierung, gepatchter Namespace-Lifecycle und echte Host-Engine-Fehlerqualifikation bleiben im akzeptierten Kandidatenumfang offen.

## Nicht ausgeführte Prüfungen mit Begründung

Lokales Sonar bleibt auf Nutzeranweisung ausgesetzt. Dieses vorbereitete Follow-up hat keine neue Hosted-CI- oder Cloud-Analyse; das frühere Gate-/Nullbefund-Ergebnis von cd3833c6 wird nicht für diese Änderungen wiederverwendet. Für diese CI-/Katalogreparatur ist keine neue Connector-Runtime-Kampagne erforderlich.

## Finaler Diff- und Review-Status

Der Kandidat mit acht Dateien wurde für einen lokalen Taskbranch-Commit geprüft; die Publikation bleibt für gebündelte CI-Remediation zurückgestellt. Commit- und Publikationsidentitäten werden getrennt in der Task-Evidenz festgehalten. Push oder Merge wird nicht behauptet. Unabhängige Security- und Katalogprüfungen bestätigen die enge Aktionsmigration und das quellgetreue Aggregat; finale lokale Prüfungen und die nächsten Hosted-Ergebnisse am exakten Head bleiben getrennte Evidenz.
