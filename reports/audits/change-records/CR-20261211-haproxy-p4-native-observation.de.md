# Change Record: CR-20261211-haproxy-p4-native-observation

**Sprache:** [English](CR-20261211-haproxy-p4-native-observation.md) | Deutsch

Native P4-Beobachtung mit Komponentenprüfung und begrenzter nativer H2-Profilqualifikation. Vollständige aktive Abnahme und PR-Auslieferung bleiben offen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-haproxy-p4-native-observation |
| Datum (UTC) | 2026-12-11 |
| Basisrevision | `fc9572c8c7f8ad33b2d09c8fd903062a4dfad333` |

## Motivation und Problemstellung

Ein gesundes natives P4-Allow kann geloggte Regelmatches ohne Intervention enthalten. Der native Owner benötigt für dieselbe Transaktion eine vollständige, begrenzte Beobachtung dieser Matches. Der normale SPOP-Response-Companion-Pfad endet mit EOS und anschließendem RELEASE ohne OUTCOME; eine nur an OUTCOME gebundene Matchausgabe verliert diesen Pfad. Native Matchbeobachtungen dürfen außerdem nach einem tatsächlichen Abbruch keine gesunde Hostaktion erfinden.

## Abnahmekriterien

Neue P4-Matches geordnet und mit explizitem Abschluss ausgeben, auch bei null Matches. Unvollständige native Beobachtungen als unvollständig erhalten. Beobachtungen bei gesundem SPOP-EOS vor RELEASE ohne erforderliches OUTCOME ausgeben. Später bestätigte Hostwirkungen getrennt halten, widersprüchliche oder abgebrochene Beobachtungen erhalten und verpflichtende Sinkfehler durch das Owner-Cleanup weitertragen. Die neuen Parent-Regressionsseams mit beiden optionalen API-Varianten über den bestehenden Common-Unit-Runner ausführen.

## Implementierungsentscheidung und Begründung

Das Binding erfasst begrenzte Snapshots nativ geloggter Regel-IDs vor der P4-Eingabe und nach erfolgreichem P4-Abschluss. Nur ein konsistentes Präfix und ein vollständiger nativer API-Lesevorgang erlauben neue `rule_match`-Zeilen mit anschließendem `phase_complete` und dem Grund `native_phase4_matches_complete`. Fehlende oder inkonsistente optionale API-Daten erzeugen `observation_incomplete`. Geloggte IDs bleiben Beobachtungsmetadaten und benennen keine ursächlich disruptive Regel.

Der native HTX-Pfad verwendet diese Beobachtungs-API. Der SPOP-Owner schreibt native Beobachtungen nach gesundem Allow-EOS vor normalem RELEASE. Vor einem bestätigten OUTCOME bleiben tatsächliche Aktion leer, sichtbarer Status `0` und Transport `not_observable`. Ein später validiertes OUTCOME erzeugt eine getrennte `host_outcome`-Zeile und erhält tatsächliche Hostaktion, Abbruchzustand und Transportkonsistenz. Event-Sinkfehler bleiben erhalten; RELEASE nach einem verpflichtenden Schreibfehler verbraucht den Owner durch Abort-Cleanup.

## Geänderte Dateien

Natives HAProxy-Binding und Header, HTX-Filter, aufgeteilte native SPOP-Brücke, zwei Parent-C-Regressionsseams, Common-Unit-Runner und gepaarte HAProxy-Connector-/Quelldokumentation. Wiederverwendbare Zulassungsvalidatoren und Hostbelege bleiben Framework-Verantwortung. Diese Änderung enthält kein Framework-Gitlink- oder Revisionspin-Update.

## Ausgeführte Befehle

Der Implementierungsworker meldete erfolgreiche strikte C17-Builds mit `-Wall -Wextra -Werror -Wconversion` und die Ausführung beider Binding- und echter SPOP-EOS-Task-Seams, jeweils mit und ohne optionale native Liste geloggter Regel-IDs. Die Syntaxkompilierung der aufgeteilten SPOP-Runtime bestand ebenfalls. Der Hauptagent prüfte den Quellstand separat und behielt die exakten lokalen Task-Befehlsausgaben.

Das vorhandene Target `make test-common-unit` delegiert an `common/tests/run-unit-tests.sh`. Der integrierte Runner wurde so ausgeführt:

```sh
rtk bypass env \
  MODSECURITY_INCLUDE_DIR='<prefix>/include' \
  MODSECURITY_LIB_DIR='<prefix>/lib' \
  OUTPUT_ROOT='<verified-run-root>' \
  MODE=all CC=gcc GITHUB_STEP_SUMMARY= \
  sh common/tests/run-unit-tests.sh
```

Ergebnis: Exit 0, `common unit tests: PASS`, acht erfolgreiche Binärausführungen im Plain-Modus und acht mit ASan/UBSan. Jeder Modus enthält die vorhandenen Capacity-, Authorization-Parser-, Traefik-Decoder- und HAProxy-SPOP-Decoder-Tests sowie beide P4-Seams mit und ohne optionale Liste geloggter Regel-IDs. Das geprüfte finale Log enthält getrennte Summarybezeichnungen für die API-Varianten und leeres stderr. Rohdaten verbleiben unter `<verified-run-root>/h2-integrated-unit-all-final.stdout.log` und im zugehörigen stderr-Log. `sh -n common/tests/run-unit-tests.sh` bestand ebenfalls. Während der finalen Ausführung änderte sich keine vom Runner verwendete Quelle.

## Sicherheitsauswirkung

Die Vollständigkeit nativer Beobachtungen lässt sich nicht aus fehlenden optionalen API-Daten ableiten. Beobachtungszeilen erhalten den Unterschied zwischen nativem Allow und bestätigter Hostwirkung. Weder ein unbeobachtetes OUTCOME noch ein gutartiger Regelmatch können nach einem Abbruch einen gesunden Transport belegen. Begrenzte Snapshots und geprüfte Serializer begrenzen Metadaten; verpflichtende Sinkfehler bleiben durch das Cleanup terminal.

## Laufzeitbelege

Die SPOP-EOS-Seam führt echten Owner-Task, Binding-Beobachtungsgetter, Writer und Common-JSONL-Serialisierung aus; native EOS-, RELEASE- und Abort-Operationen sind kontrollierte Seams. Der Sinkfehler verwendet eine echte Pipe mit geschlossenem Leser und EPIPE. Diese C-Seams belegen Komponentenverhalten.

Die vorbereiteten HTX-/SPOP-Builds bestanden bei Parent
`d8b629e135d8090ce4130b61bbf05a7a8f6e3162` und Framework
`15dfb99ed7bb8294e4bf2872b7e7da8b288de61a`. `h2-htx-dec12-06` und
`h2-spop-dec11-04` bestanden jeweils zwölf native Profilfälle und die separate
erneute Bundle-Prüfung mit `complete_profile=true`, `evaluated=12` und ohne
fallbezogenes `NOT_EXECUTED`. Portable Task-Referenzen sind
`chat05-continuation-20261211/h2-htx-runtime-06/report.json`,
`chat05-continuation-20261211/h2-spop-runtime-04/report.json` sowie die zugehörigen
`h2-htx-runtime-06.bundle-validate.stdout.log` und
`h2-spop-runtime-04.bundle-validate.stdout.log` unter derselben Task-Wurzel.

- HTX-Receipt: `02f62d7984cc63735648ea976a31860e550cc8489a8e93c967700c5ae88feb52`
- SPOP-Receipt: `86a45865ce5c96e7a682d3cdbb15712c5c6486ec8c80ed18dd6bb63b2af65ef4`

Die Framework-Regressionsprüfung nach dem Merge bestand 71/71 H1-Tests und
65/65 H2-Tests.

Diese Receipts qualifizieren ausschließlich das aufgezeichnete geprüfte Quellpaar, Framework `15dfb99ed7bb8294e4bf2872b7e7da8b288de61a` und Parent `d8b629e135d8090ce4130b61bbf05a7a8f6e3162`. Jeder spätere PR-Stand benötigt eine eigene Hostqualifikation und eigene Liefergates. `catalog_promotion`
bleibt `not_performed`; der SPOP-Bericht enthält
`full_acceptance_campaign=NOT_RUN`. Die historischen 51 Fälle und die
vollständige aktive Matrix bleiben offen. Das separate Parent-Framework-Gitlink-/Pin-Update und die Gates des abhängigen Parent-PRs stehen noch aus.

## Bekannte Einschränkungen

Die optionale Liste geloggter Regel-IDs kann fehlen oder unvollständig sein; daraus entsteht eine explizit unvollständige Beobachtung. Geloggte Matches belegen keine ursächlich disruptive Regel. Stream-Flush belegt weder Clienttransport noch dauerhafte Speicherung. Die Framework-Validierung muss alle Beobachtungszeilen mit einer später bestätigten Hostwirkung korrelieren.

## Verbleibende Risiken

HTX-/SPOP-Builds für den exakten Quellstand, beide nativen H2-Profilkampagnen mit jeweils zwölf Fällen und die getrennten Framework-Bundle-Zulassungen bestanden für das aufgezeichnete Quellpaar. Finale Parent-PR-CI, SonarQubeCloud-Gate mit null neuen Issues, vollständige aktive Kampagne und Qualifikation jedes späteren Quellstands bleiben erforderlich.

## Nicht ausgeführte Prüfungen und Begründung

Die separat vorbereiteten quellgebundenen Hostkampagnen und Framework-Bundle-Prüfungen bestanden für das oben genannte Paar. CI und SonarQubeCloud für den endgültigen Quellstand laufen nach lokaler Prüfung über den PR. Vollständige aktive Abnahme, Liefergates und jeder spätere Lauf für den endgültigen Quellstand bleiben offen. Die integrierten Plain- und ASan/UBSan-Runnerprüfungen sind erfolgreich abgeschlossen.

## Abschließender Diff- und Reviewstand

Die unabhängige Quellprüfung fand nach der EOS-Korrektur keinen neuen konkreten Befund. Die integrierten Plain- und ASan/UBSan-Runnerprüfungen bestanden. Quellprüfung und C-Seams belegen Komponentenverhalten; die getrennten nativen Kampagnen und Bundle-Zulassungen qualifizieren ihr aufgezeichnetes Quellpaar. Endgültiger kombinierter Diff, Qualifikation des endgültigen Quellstands und PR-Liefergates bleiben Gegenstand der Hauptagentenprüfung.
