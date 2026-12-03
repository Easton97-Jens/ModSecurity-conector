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

Ein geschütztes Make-Ziel wird nach dem vorhandenen Stock-Sidecar-Builder ergänzt. Es baut den Framework-Runtime-Begin-Smoke in einem neuen privaten Buildverzeichnis und übergibt sein tatsächliches Testmanifest, die aufgelöste SDK-Bibliothek sowie externe Stock-Host-/Modulpfade an den Framework-Exporter. Die 15-Feld-Attestierung und der offizielle Runner bleiben außerhalb des Ziels. Gepinnt wird Framework-Commit 0f992b2c123976f6d2b2be5ab9bd31c2c286df04 (Framework-PR #227); damit werden auch zwischenzeitliche Framework-Master-Commits seit dem alten Gitlink 5e2dfc17 eingebunden.

## Geänderte Dateien

connectors/lighttpd/Makefile ergänzt prepare-lighttpd-stock-artifact-review. Das gepaarte Stock-Sidecar-README erklärt Aufruf und Grenzen. Der Framework-Gitlink zeigt auf den geprüften Helfercommit; dieser gepaarte Change Record dokumentiert die Parent-Grenze.

## Ausgeführte Befehle

Der Make-Aufruf ohne Opt-in endete vor dem Build mit Exit 2. Eine make -n-Darstellung mit expliziten Parametern gelang. Die integrierten Framework-Helfertests bestanden 20/20 für Stock und 14/14 für die gepatchte Diagnose; Framework-Dokumentationschecks bestanden. Positiver nativer Export auf diesem committeten Parent-/Framework-Paar und Parent-Dokumentations-/Buildchecks stehen beim ersten Commit dieses Records noch aus.

## Security-Auswirkung

Das Ziel bereitet nur Prüfeingaben vor. Es erzeugt keine Betreiber-Attestierung, startet den offiziellen Hostrunner nicht und schwächt dessen Validierung nicht. Der Exporter verwirft falsche saubere Quellpaare und unsichere Artefakte; ein späterer Austausch durch denselben Benutzer bleibt außerhalb seiner Garantie. ON_DEMAND_TESTS=1 und explizite Pfade sind vor dem Build erforderlich.

## Runtime-Evidence

Ein neuer Stock-Hostlauf wird nicht behauptet. Ein früherer echter Stock-Hostlauf und eine Artefaktprüfung gehörten zu älteren Quellrevisionen und können dieses Paar nicht abnehmen. Das Paket dieses Ziels muss vor einem offiziellen Runner-Versuch unabhängig geprüft werden.

## Bekannte Einschränkungen

Stock braucht weiterhin eine externe vom Betreiber ausgestellte Attestierung für das genaue neue Binary und einen offiziellen Runtime-Beleg. Gepatchtes H1 braucht weiter eine geschützte ausführbare Build-/SDK-Übergabe, zulässigen privaten Namespace, unabhängige Live-Regelprovenienz und geschützte P1–P4-Evidenz. Der neue Framework-Helfer ist nur diagnostisch.

## Verbleibende Risiken

Der Parent-Gitlink übernimmt zwischenzeitliche Framework-Master-Änderungen; daher müssen Parent-Integrationstests und PR-Gates auf dem finalen Paar laufen. Das Prüfpaket ist durch seinen Eigentümer veränderbar und ersetzt keine Betreiberprüfung. H2- oder Produktionsfähigkeit wird nicht hochgestuft.

## Nicht ausgeführte Prüfungen mit Begründung

Positiver Export auf aktuellem Paar, Parent-Dokumentations-/Buildchecks sowie gehostete CI und SonarCloud auf dem endgültigen Parent-PR-Head stehen aus. Lokales Sonar ist auf Nutzeranweisung ausgesetzt; eine vollständige lokale Codequalitätsprüfung wird nicht behauptet.

## Finaler Diff- und Review-Status

Der begrenzte Make-/README-/Gitlink-Diff wurde auf Opt-in-Reihenfolge und Trennung von Host/Attestierung geprüft. Finale Integrationsbelege und Lieferstatus werden in einer Folgeaktualisierung ergänzt; kein Master-Merge wird behauptet.
