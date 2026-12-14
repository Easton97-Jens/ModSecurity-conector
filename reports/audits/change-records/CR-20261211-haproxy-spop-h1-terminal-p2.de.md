# Change Record: CR-20261211-haproxy-spop-h1-terminal-p2

**Sprache:** [English](CR-20261211-haproxy-spop-h1-terminal-p2.md) | Deutsch

Checkpoint für Parent-Quellen und Komponentenvalidierung. Frische Hostqualifikation und Delivery-Gates bleiben offen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-haproxy-spop-h1-terminal-p2 |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `958c99a0c6641ec3e9e368204eab5083d2873b91` |

## Motivation und Problemstellung

Der Response-Companion muss natives Response-Body-Reject von einem technischen Connectorfehler unterscheiden und eine saubere terminale Intervention durch die SPOP-Owner-Bridge erhalten. Eine erfolgreiche Anfrage benötigt außerdem vor der Übergabe ihres Transaktionshandles an den Response-Companion einen nativen P2-Snapshot, damit die Zulassung tatsächlichen Bodyabschluss und geprüfte Länge derselben Transaktion prüfen kann.

## Akzeptanzkriterien

Natives Response-Reject in einem geschlossenen typisierten Ergebnis bewahren; MRC1 v3 auf allen Peers verlangen; HAProxy-Ausgabe bei Reject in jedem Modus stoppen; technische RELEASE-/Close-Fehler erhalten; widersprüchliche native Metadaten verwerfen; quelleneigenen P2-Status, EOS, gesehene/geprüfte Bytezahlen und Trunkierung in der bestehenden Entscheidungszeile ausgeben. Vor kanonischer Runtime-Abnahme sind frische Host- und Clientbelege erforderlich.

## Implementierungsentscheidung und Begründung

RESULT-Payload-Byte 3 Bit 0 transportiert erfolgreiches natives Response-Body-Reject ausschließlich bei RESPONSE_EOS oder OUTCOME mit DENY/403, ohne Protokollfehler und mit leeren Regel-/Redirect-Feldern. Unbekannte oder widersprüchliche Felder schlagen fail-closed fehl. Die native SPOP-Owner-Bridge übernimmt den Body-Limit-Typ und akzeptiert Reject nur für die native Response-Body-Phase mit Deny403, Aktion deny, Fehlerklasse BODY_LIMIT sowie ohne Redirect oder Regel. Exakte v3-Gleichheit verwirft ältere Peers vor einer möglichen Fehlklassifikation einer untypisierten Entscheidung. HAProxy protokolliert eine saubere Strict-/Reject-Aktion erst nach erfolgreichem terminalem Cleanup; technische Fehler bleiben Fehler. Envoy-/Traefik-Go-Peers verwenden v3 und verwerfen ununterstützte typisierte Ergebnisse als Protokollfehler.

Der native P2-Produzent erfasst `status`, `eos_seen`, `body_bytes_seen`, `body_bytes_inspected` und `body_truncated` vor der Handleübergabe in der bestehenden atomaren SPOP-Entscheidungszeile. Geprüfte Bytes verwenden nach erfolgreicher P2 die nativ behaltene Bodylänge. ProcessPartial kann mit kürzerem geprüftem Präfix und Trunkierung Allow bleiben; dies ist von vollständiger Bodyprüfung unterscheidbar.

## Geänderte Dateien

Common-Protokoll-/Client-/Transportquellen unter `common/runtime/`; HAProxy-HTX-Overlay, natives Binding und aufgeteilte SPOP-Runtime-Owner-Bridge, Entscheidungslog und Produktionshandler; Go-Response-Observer-Peers von Envoy und Traefik. Aktualisierte EN/DE-Dokumentationspaare behandeln den Transaktionsphasenvertrag und diese Connectorprotokolle. Wiederverwendbare Regressionsfixtures, Schemas und kanonische Zulassung gehören zum getrennten Framework-Repository. Parent-Framework-Gitlink und Revisionspins sind aus dieser Quelländerung ausgeschlossen.

## Ausgeführte Befehle

Der Hauptagent meldete folgende Prüfungen gegen die isolierten Kandidaten mit Taskartefakten unter `/var/tmp/codex/ModSecurity-conector/runs/chat05-continuation-20261211/` und dem bestehenden expliziten libModSecurity-Include-/Bibliothekspräfix:

- `rtk bypass make -C connectors/haproxy build-spoa-runtime BUILD_ROOT=<task>/build MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib`: Exit 0 nach der finalen BODY_LIMIT-Guardkorrektur; C17-SPOP-Produktionsbuild und optionale Rule-ID-Probe erfolgreich.
- `rtk bypass env MODSECURITY_INCLUDE_DIR=<prefix>/include MODSECURITY_LIB_DIR=<prefix>/lib OUTPUT_ROOT=<task>/unit-output MODE=plain make test-common-unit`: Exit 0; Kapazität sowie 31 Authorization-Parser-, 60 Traefik-Decoder- und 77 HAProxy-Decoderfälle bestanden. Dieser Lauf lag vor der finalen Owner-Bridge-Guardkorrektur; der nachfolgende native Owner-Konvertierungstest und SPOP-Build decken diese Korrektur ab.
- Mit expliziten Parent-/Framework-Roots, Revision, Python-Importpfaden, externem Cache und kurzem externem TMPDIR führte Framework-Python 3.15.2 `-P -m unittest -q` die vier Module `test_haproxy_spop_h1_{observer,admission,dispatch,retention}` aus: Exit 0, 68 Tests bestanden.
- Derselbe ausgewählte Interpreter führte `-P -m unittest -q connector_suite.modsecurity_connector_tests.test_haproxy_htx_filter_security_contract connector_suite.modsecurity_connector_tests.test_haproxy_native_companion_events` mit H1-On-Demand-Profil und expliziten nativen Abhängigkeitspfaden aus: Exit 0, 19 Tests bestanden, einschließlich tatsächlicher Owner-Konvertierung und nativer P2-Beobachtungen.
- Frameworks `response_companion_client_test.c` und `response_companion_transport_test.c` wurden gegen die Parent-Common-Quellen mit GCC C17, `-O2 -Wall -Wextra -Werror -Wconversion -pthread` kompiliert und aus externem Taskspeicher ausgeführt: beide Exit 0. Eine begrenzte Integerkonvertierung im Transporttest wurde vor dem erfolgreichen Build korrigiert.
- `rtk bypass ... ci/tools/new-change-record.py create --name haproxy-spop-h1-terminal-p2 --date 2026-12-11 --base-revision 958c99a0c6641ec3e9e368204eab5083d2873b91`: Exit 0 mit konfiguriertem Framework-Interpreter und explizitem Importkontext; erzeugte die Vorlage dieses Recordpaares.

Dies sind Komponenten-/Buildergebnisse. Framework-eigene Teständerungen und deren finale Revision werden getrennt dokumentiert.

## Security-Auswirkung

Response-Größe oder -Inhalt können native Limits auslösen. Die private MRC1-Grenze bewahrt deren Typ und verwirft unbekannte Flags, widersprüchlichen Status/Operation/Text und alte Protokollversionen. Die native Owner-Bridge validiert die ursprüngliche BODY_LIMIT-Entscheidung, statt Reject allein aus dem Status abzuleiten. P2-Metadaten sind nativer Transaktionszustand und beweisen kein Weiterleitungs- oder Pufferverhalten. Eine angeforderte Stream-Abbruchaktion erzeugt keinen beobachteten Clienttransportzustand. Technische terminale Cleanup-Fehler bleiben sichtbar.

## Runtime-Evidence

Dieser Record behauptet keine frische native HAProxy-Hostabnahme und kein kanonisches PASS. Die fokussierten Tests prüfen kompilierte Komponenten und native Ereignisproduktion. Quellengebundenes Strict-/Reject-Hostverhalten, rohe Clientantwort, legitime Folgeanfrage, Cleanup und aufbewahrte Originalbelege bleiben für das final committete Parent-/Framework-Paar erforderlich.

## Bekannte Einschränkungen

MRC1 v3 verlangt koordinierte Observer-/Listener-Upgrades; v1/v2-Peers schlagen fail-closed fehl. Envoy-/Traefik-Go-Response-Observer verwerfen typisiertes natives Response-Reject und werden hier nicht für eine saubere Reject-Hostwirkung qualifiziert. ProcessPartial-Prüfung bleibt ausdrücklich partiell. Bereits weitergeleitete Bytes lassen sich nicht zurückholen.

## Verbleibende Risiken

Der aktuelle native H1-Hostlauf und die kanonische Original-/Retention-Zulassung stehen aus. H2-P4-Qualifikation und die historische SPOP-Mehrfalldiagnose bleiben getrennte offene Arbeit. Ein erfolgreicher Komponententest beweist weder Downstream-Trunkierung noch Streamisolation oder den regulären Mehrfallrunner. Vor Delivery-Freigabe sind CI und SonarQubeCloud-Ergebnisse der aktuellen Quellen erforderlich.

## Nicht ausgeführte Prüfungen mit Begründung

Frische native Host-/Clientqualifikation, kanonische Übernahme, vollständige Repository-Dokumentations-/Linkgates, PR-CI und SonarQubeCloud-Prüfungen ohne neue Issues auf finaler Quelle sind an diesem Checkpoint noch nicht abgeschlossen. Sie bilden die nächsten quellengebundenen Validierungs- und Delivery-Meilensteine. Eine PR-Nummer oder ein Mergeresultat wird hier nicht vergeben.

## Finaler Diff- und Review-Status

Der ältere lokale Record vom 3. Dezember wurde aus diesem Kandidaten entfernt. Der unabhängige Quellreview fand nach der Korrektur des nativen BODY_LIMIT-Guards keinen weiteren konkreten Defekt. Staged-Diff-Whitespace-Prüfung und fokussierte EN/DE-Paarprüfungen bestanden. Dieser Record deckt Komponentenevidenz ab; aktuelle native Hostbelege, PR-CI, SonarQubeCloud und Delivery-Gates werden getrennt verfolgt. Es sind keine rohen Logs, Payloads, Zugangsdaten oder sensiblen Umgebungswerte enthalten.
