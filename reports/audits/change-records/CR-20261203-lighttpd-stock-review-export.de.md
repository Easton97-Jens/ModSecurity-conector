# Change Record: CR-20261203-lighttpd-stock-review-export

**Sprache:** [English](CR-20261203-lighttpd-stock-review-export.md) | Deutsch

Dieser Record beschreibt den Parent-Einstieg für ein Prüfpaket; er behauptet keine Stock-Hostabnahme.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-lighttpd-stock-review-export |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `5e2199dc84c2848bf05251307acdb6b2c4b9a441` |

## Motivation und Problemstellung

Der offizielle Stock-Lighttpd-Hostrunner verlangt eine unabhängig ausgestellte Betreiber-Attestierung für das genaue Host-/Sidecar-/SDK-/Quell-Tupel. Die manuelle Zusammenstellung erschwert Prüfung und spätere Neugenerierung. Der Parent braucht einen expliziten geschützten Einstieg zum Build von Produkt-Sidecar und Framework-Smoke und anschließendem Export von Prüfmaterial, ohne eine Attestierung auszustellen.

## Akzeptanzkriterien

Das On-Demand-Ziel muss explizite Stock-Host-/Modulpfade, eine neue externe Prüf-Ausgabewurzel und SDK-Pfade verlangen, den gepinnten Framework-Exporter und native Manifeste nutzen und Host-/Abnahmestatus offenlassen. Der Parent-Gitlink muss den genauen Framework-Helfercommit bezeichnen.

## Implementierungsentscheidung und Begründung

Ein geschütztes Make-Ziel wird nach dem vorhandenen Stock-Sidecar-Builder ergänzt. Es baut den Framework-Runtime-Begin-Smoke in einem neuen privaten Buildverzeichnis und übergibt sein tatsächliches Testmanifest, die aufgelöste SDK-Bibliothek sowie externe Stock-Host-/Modulpfade an den Framework-Exporter. Der Aufrufer wählt ein privates Review-Elternverzeichnis; der Exporter erzeugt darin das feste Kind `stock-review`. Die 15-Feld-Attestierung und der offizielle Runner bleiben außerhalb des Ziels. Gepinnt wird Framework-Commit 88a8de24bc8e2bbc01c486560b9493fdf6e8cbec (Framework-PR #227); dieser enthält die nun von Parent-Master verwendete Framework-Master-Linie. Der eingecheckte Versions-Synchronisierer setzt Parent-Versionslock und feste Workflow-Referenzen auf denselben Commit.

## Geänderte Dateien

connectors/lighttpd/Makefile ergänzt prepare-lighttpd-stock-artifact-review. Das gepaarte Stock-Sidecar-README erklärt Aufruf und Grenzen. Framework-Gitlink, Versionslock und feste CI-Workflow-Referenzen zeigen nach Synchronisierung auf den geprüften Helfercommit; dieser gepaarte Change Record dokumentiert die Parent-Grenze.

## Ausgeführte Befehle

Der Make-Aufruf ohne Opt-in endete vor dem Build mit Exit 2. Eine make -n-Darstellung mit expliziten Parametern gelang. Die integrierten Framework-Helfertests bestanden 23/23 für Stock und 18/18 für die gepatchte Diagnose; Framework-Dokumentations- und Archivprüfungen bestanden. Ein positiver nativer Export mit neun Eingaben gelang auf dem ersten sauberen PR-Paar (Parent 7a733001, Framework 0f992b2c); er ist revisionsgebunden und qualifiziert dieses aktualisierte Paar nicht. Der Synchronisierer validierte die Eingaben, schrieb 23 feste Ziele und bestand `--check` ohne Reständerung. Nativer Export und Parent-Prüfungen für das finale Paar stehen bei dieser Record-Aktualisierung noch aus.

## Security-Auswirkung

Das Ziel bereitet nur Prüfeingaben vor. Es erzeugt keine Betreiber-Attestierung, startet den offiziellen Hostrunner nicht und schwächt dessen Validierung nicht. Der Exporter verwirft falsche saubere Quellpaare und unsichere Artefakte; ein späterer Austausch durch denselben Benutzer bleibt außerhalb seiner Garantie. ON_DEMAND_TESTS=1 und explizite Pfade sind vor dem Build erforderlich.

## Runtime-Evidence

Ein neuer Stock-Hostlauf wird nicht behauptet. Ein früherer echter Stock-Hostlauf und eine Artefaktprüfung gehörten zu älteren Quellrevisionen und können dieses Paar nicht abnehmen. Das Paket dieses Ziels muss vor einem offiziellen Runner-Versuch unabhängig geprüft werden.

## Bekannte Einschränkungen

Stock braucht weiterhin eine externe vom Betreiber ausgestellte Attestierung für das genaue neue Binary und einen offiziellen Runtime-Beleg. Gepatchtes H1 braucht weiter eine geschützte ausführbare Build-/SDK-Übergabe, zulässigen privaten Namespace, unabhängige Live-Regelprovenienz und geschützte P1–P4-Evidenz. Der neue Framework-Helfer ist nur diagnostisch.

## Verbleibende Risiken

Der Parent-Branch hat aktuellen Parent-Master vor der Gitlink-Aktualisierung integriert; daher müssen Parent-Integrationstests und PR-Gates auf dem finalen Paar laufen. Das Prüfpaket ist durch seinen Eigentümer veränderbar und ersetzt keine Betreiberprüfung. H2- oder Produktionsfähigkeit wird nicht hochgestuft.

## Nicht ausgeführte Prüfungen mit Begründung

Positiver Export auf aktuellem Paar, Parent-Dokumentations-/Buildchecks sowie gehostete CI und SonarCloud auf dem endgültigen Parent-PR-Head stehen aus. Die wiederhergestellte Sonar-SSH-Bridge wurde für Secrets-Scans der betroffenen Eingaben genutzt; das ist keine vollständige lokale Codequalitätsprüfung.

## Finaler Diff- und Review-Status

Der begrenzte Make-/README-/Gitlink-/Pin-Diff wurde auf Opt-in-Reihenfolge, genaue Revisionsgleichheit und Trennung von Host/Attestierung geprüft. Finale Integrationsbelege und Lieferstatus stehen in PR #499 und der lokalen Lighttpd-Übergabe; kein Master-Merge wird behauptet.
