# Change Record: CR-20261211-haproxy-p4-native-observation

**Sprache:** [English](CR-20261211-haproxy-p4-native-observation.md) | Deutsch

Stand der nativen P4-Beobachtung und Komponentenprüfung. Vollständige Host- und H2-Qualifikation bleiben offen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-haproxy-p4-native-observation |
| Datum (UTC) | 2026-12-12 |
| Basisrevision | `bc5479ad3471c1eed388a5c48494310792780cab` |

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

Der aktuelle Komponentenstand integriert den H2-P4-Produzenten mit dem H1/B9-Quellstand der oben genannten Basisrevision. Die EOS-Fixture bindet das getrennte native Bridge-Modul ein und prüft EOS mit anschließendem OUTCOME und RELEASE, einen Sinkfehler nach der ersten physischen Matchzeile sowie einen Sinkfehler beim Schreiben der getrennten Hostwirkung. Assertions erhalten dauerhafte IO-Fehler, Abort-Cleanup und die ausbleibende Wiederholung nativer Matches.

Das vorhandene Target `make test-common-unit` delegiert an `common/tests/run-unit-tests.sh`. Der integrierte Runner wurde am 2026-12-12 so ausgeführt:

```sh
rtk bypass env \
  MODSECURITY_INCLUDE_DIR='<prefix>/include' \
  MODSECURITY_LIB_DIR='<prefix>/lib' \
  OUTPUT_ROOT='<verified-run-root>' \
  MODE=all CC=gcc GITHUB_STEP_SUMMARY= \
  sh common/tests/run-unit-tests.sh
```

Ergebnis: Exit 0, `common unit tests: PASS`, acht erfolgreiche Binärausführungen im Plain-Modus und acht mit ASan/UBSan. Jeder Modus enthält die vorhandenen Capacity-, Authorization-Parser-, Traefik-Decoder- und HAProxy-SPOP-Decoder-Tests sowie beide P4-Seams mit und ohne optionale Liste geloggter Regel-IDs. Das abgeschlossene gemeinsame Log heißt `h2-integrated-unit-all.log`; eine gesonderte Aussage über leeres stderr wird nicht getroffen. Während der finalen Ausführung änderte sich keine vom Runner verwendete Quelle.

Das aktuelle native Binding und der produktive SPOP-Agent wurden ebenfalls erfolgreich mit C17 und `-Wall -Wextra -Werror -Wconversion` gebaut, Exit 0. Das abgeschlossene Buildlog heißt `h2-integrated-production.log`. Diese Build- und Komponentenprüfungen qualifizieren weder die tatsächliche HTX-Hostschleife noch das endgültige native Host-Quellenpaar.

## Sicherheitsauswirkung

Die Vollständigkeit nativer Beobachtungen lässt sich nicht aus fehlenden optionalen API-Daten ableiten. Beobachtungszeilen erhalten den Unterschied zwischen nativem Allow und bestätigter Hostwirkung. Weder ein unbeobachtetes OUTCOME noch ein gutartiger Regelmatch können nach einem Abbruch einen gesunden Transport belegen. Begrenzte Snapshots und geprüfte Serializer begrenzen Metadaten; verpflichtende Sinkfehler bleiben durch das Cleanup terminal.

## Laufzeitbelege

Dieser Record behauptet keinen vollständigen HAProxy-Hostlauf, H2-Streamreset, keine Nachbarstreamisolation und keinen kanonischen Zulassungs-PASS. Die SPOP-EOS-Seam führt echten Owner-Task, Binding-Beobachtungsgetter, Writer und Common-JSONL-Serialisierung aus; native EOS-, RELEASE- und Abort-Operationen sind kontrollierte Seams. Die Sinkfehler nach einem Teil der Matches und beim Schreiben der Hostwirkung verwenden echte Pipes mit geschlossenem Leser und EPIPE.

## Bekannte Einschränkungen

Die optionale Liste geloggter Regel-IDs kann fehlen oder unvollständig sein; daraus entsteht eine explizit unvollständige Beobachtung. Geloggte Matches belegen keine ursächlich disruptive Regel. Stream-Flush belegt weder Clienttransport noch dauerhafte Speicherung. Die Framework-Validierung muss alle Beobachtungszeilen mit einer später bestätigten Hostwirkung korrelieren.

## Verbleibende Risiken

HTX- und SPOP-Hostbuilds für den exakten Quellstand, vollständige Host-/Clientausführung, H2-Response- und Nachbarstreamwirkung, Framework-Zulassung sowie finale Parent-PR-CI und das SonarQubeCloud-Gate mit null neuen Issues bleiben erforderlich.

## Nicht ausgeführte Prüfungen und Begründung

Host- und Framework-Qualifikation benötigen die separat vorbereitete Laufzeitkampagne mit gebundenem Quellstand. CI und SonarQubeCloud für den aktuellen Quellstand laufen nach lokaler Prüfung über den PR. Die aktuellen integrierten Plain- und ASan/UBSan-Runnerprüfungen sind erfolgreich abgeschlossen; ein gesondertes aktuelles `sh -n`-Ergebnis wird nicht behauptet.

## Abschließender Diff- und Reviewstand

Die unabhängige Quellprüfung fand keinen neuen konkreten Sicherheitsbefund in der H1/B9-Integration. Die Testprüfung identifizierte die fehlende Abdeckung des OUTCOME-Sinkfehlers; die finale Fixture deckt ihn ab und bestand in den integrierten Plain- und ASan/UBSan-Läufen. Quellprüfung und C-Seams belegen nur Komponentenverhalten; endgültiger kombinierter Diff, Hostqualifikation, Framework-Zulassung und PR-Liefergates bleiben Gegenstand der Hauptagentenprüfung.
