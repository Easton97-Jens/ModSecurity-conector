# Change Record: CR-20261211-haproxy-p4-native-observation

**Sprache:** [English](CR-20261211-haproxy-p4-native-observation.md) | Deutsch

Stand der nativen P4-Beobachtung und Komponentenprüfung. Vollständige Host- und H2-Qualifikation bleiben offen.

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

Dieser Record behauptet keinen vollständigen HAProxy-Hostlauf, H2-Streamreset, keine Nachbarstreamisolation und keinen kanonischen Zulassungs-PASS. Die SPOP-EOS-Seam führt echten Owner-Task, Binding-Beobachtungsgetter, Writer und Common-JSONL-Serialisierung aus; native EOS-, RELEASE- und Abort-Operationen sind kontrollierte Seams. Der Sinkfehler verwendet eine echte Pipe mit geschlossenem Leser und EPIPE.

## Bekannte Einschränkungen

Die optionale Liste geloggter Regel-IDs kann fehlen oder unvollständig sein; daraus entsteht eine explizit unvollständige Beobachtung. Geloggte Matches belegen keine ursächlich disruptive Regel. Stream-Flush belegt weder Clienttransport noch dauerhafte Speicherung. Die Framework-Validierung muss alle Beobachtungszeilen mit einer später bestätigten Hostwirkung korrelieren.

## Verbleibende Risiken

HTX- und SPOP-Hostbuilds für den exakten Quellstand, vollständige Host-/Clientausführung, H2-Response- und Nachbarstreamwirkung, Framework-Zulassung sowie finale Parent-PR-CI und das SonarQubeCloud-Gate mit null neuen Issues bleiben erforderlich.

## Nicht ausgeführte Prüfungen und Begründung

Host- und Framework-Qualifikation benötigen die separat vorbereitete Laufzeitkampagne mit gebundenem Quellstand. CI und SonarQubeCloud für den aktuellen Quellstand laufen nach lokaler Prüfung über den PR. Die integrierten Plain- und ASan/UBSan-Runnerprüfungen sind erfolgreich abgeschlossen.

## Abschließender Diff- und Reviewstand

Die unabhängige Quellprüfung fand nach der EOS-Korrektur keinen neuen konkreten Befund. Die integrierten Plain- und ASan/UBSan-Runnerprüfungen bestanden. Quellprüfung und C-Seams belegen nur Komponentenverhalten; endgültiger kombinierter Diff, Hostqualifikation, Framework-Zulassung und PR-Liefergates bleiben Gegenstand der Hauptagentenprüfung.
