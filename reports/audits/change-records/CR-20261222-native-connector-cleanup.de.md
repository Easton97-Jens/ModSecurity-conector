# Alte Connector-Pfade entfernen und native C-Konfiguration härten

**Sprache:** [English](CR-20261222-native-connector-cleanup.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-native-connector-cleanup |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | 2c2e6277898b009fd421dde44e5734e23d041093 |

## Motivation und Problemstellung

Der Produktcode behält bereits Apache, NGINX, HAProxy HTX und gepatchtes lighttpd. Verbliebene Parent-Wartungsregistrierungen, Anleitungsvorlagen und aktuelle Common-Dokumentation verwiesen weiterhin auf entfernte Envoy-/Traefik-Implementierungen.

## Akzeptanzkriterien

Veraltete Wartungs- und Dokumentationspfade entfernen; native C/C++-Produktrouten sowie benötigte Build-, Test- und CI-Infrastruktur behalten; begrenzte Kompatibilität mit der neuesten offiziellen GitHub-libModSecurity prüfen. Framework-Integration und der eigene Gitlink-Update-Workflow bleiben getrennt.

## Implementierungsentscheidung und Begründung

Den ausschließlich für Envoy bestimmten Go-Komponenten-Updater und seine Kopplung an das entfernte Modul aus der allgemeinen Sprachwartung entfernen. Generatorregistrierungen und Workflow-Projektionen auf beibehaltene Hosts beschränken. Das unbenutzte Traefik-Provenance-Fehlerlabel entfernen; der begrenzte Unknown-Fallback bleibt. Aktuelle EN/DE-Common-Anleitungen und Verträge korrigieren; gemeinsame native Transaktions-, Companion- und Ressourcenkontrollen behalten.

Der gemeinsame Runtime-Konfigurationsparser klassifiziert die sechs ASCII-Leerzeichenbytes jetzt explizit und verwendet feste Diagnosen, statt Konfigurationsschlüssel in Fehlermeldungen zu kopieren. Das adressiert vier ältere Befunde im nativen lighttpd-Sonar-Projekt; sämtliche Konfigurationsablehnungen und Größenprüfungen bleiben erhalten.

## Geänderte Dateien

Parent-Wartungsrichtlinien und -werkzeuge, Anleitungs- und Repository-Inventargeneratoren, Sonar-Architekturprojektion, Common-Runtime/-Unit-Test sowie drei EN/DE-Paare der Common-Dokumentation. Die vorausgesetzten Synchronizer-Änderungen gehören zu PR #582; dieser abhängige Diff ergänzt nur sein eigenes Change-Record-Paar. Framework-Gitlink und Abhängigkeits-Pins bleiben unverändert.

## Ausgeführte Befehle

Offizielle libModSecurity 3.0.19, Commit 3e7c72a5da28805b9b39b1f08da86eebe4b48aa1, mit ihren gepinnten Submodulen gebaut. Alle vier nativen Routen gebaut und ihre dynamische Bibliotheksauflösung geprüft. Common-Unit-Runner MODE=all: drei Tests normal sowie mit ASan/UBSan/Leak-Erkennung unter C17, -Wall -Wextra -Werror -Wconversion bestanden; Parser31 Fälle je Modus bestanden. Admission des Framework-Kandidaten und gezielte Wartungstests wurden getrennt geprüft. Abschließende Syntax-, Record- und Diff-Prüfungen werden mit den PR-Ergebnissen dokumentiert.

Die neue Regression über die öffentliche Runtime-API schlägt beim ursprünglichen Parser für einen Steuerzeichen-Schlüssel fehl. Nach der Korrektur bestehen alle drei Common-Tests im vollständigen MODE=all-Lauf normal sowie mit ASan/UBSan/Leak-Erkennung gegen libModSecurity 3.0.19. Zusätzlich geprüft werden gültige Leerzeichen, sämtliche 128 hohen Bytewerte am Schlüsselanfang, isolierte Diagnosen und Null-/Ein-Byte-Fehlerpuffer. Acht Framework-Tests für Common-Quellen bestanden.

## Security-Auswirkung

Native Pfad-/Worker-Identität, geschlossene Eingabeparser, Herkunftsnachweise, Redaktion, Ressourcenbegrenzungen, Compilerdiagnosen und verpflichtende CI-Gates bleiben wirksam. Die allgemeine Go-Toolchain-Wartung bleibt Infrastruktur und benötigt das entfernte Envoy-Modul nicht mehr. Diagnosequellen, Action-Digests und Abhängigkeitsversionen werden nicht still neu freigegeben.

## Runtime-Evidence

Tatsächlicher begrenzter HTTP/1-Verkehr nutzte gepinnte Framework-412e200b-Harnesses mit der neu gebauten Bibliothek: Apache 2.4.66 und NGINX 1.31.11 Allow/P1/P2; HAProxy 3.2.28 HTX kompakte P1–P4-/Safe-Prüfung mit Barrier-/First-Byte-Kontrollen; gepatchtes lighttpd 1.4.85 eigenständige P1-Allow/Block-/Konfigurations-/Cleanup-Prüfung. Alle task-eigenen Hosts wurden beendet. Der installierte Apache-Testhost unterscheidet sich vom konfigurierten httpd-Quell-Pin 2.4.72.

## Bekannte Einschränkungen

Dieses Topic baut auf PR #582 auf und hängt von Framework-Bereinigung PR #309 ab. Der alte Framework-Gitlink enthält noch Snapshots des entfernten Updaters und alter Adapterquellen. Seine Admission mit altem Pin qualifiziert diese endgültige Bereinigung nicht; das getrennt geprüfte Framework muss vor der abschließenden Parent-Integration über Update submodules übernommen werden.

## Verbleibende Risiken

Die Qualifikation des endgültigen committeten Parent-/Framework-Laufzeitpaars und aktuelle gehostete Prüfungen bleiben Integrationsvoraussetzungen. Die lesende Versionsprüfung fand neuere Abhängigkeiten/Werkzeuge und NGINX-Connector-Upstream v1.0.6; die externe Evidence listet sie, diese Bereinigung aktualisiert oder übernimmt sie nicht.

## Nicht ausgeführte Prüfungen mit Begründung

Kein vollständiger CRS-, H2/H3-, historischer I12- oder lighttpd-P2–P4-Lauf. Dafür werden ausgewählte Host-/Protokollnachweise benötigt. Historische Berichte bleiben historisch. Unbenutzte Dokumentationsgeneratoren werden an ihrer Quelle korrigiert, ohne nicht vorhandene Anleitungsseiten anzulegen.

## Finaler Diff- und Review-Status

Die Änderung wird aus einem isolierten Topic-Worktree als abhängiger Draft-PR geliefert. Der Nutzer hat Framework #309, den eigenen Update-submodules-Workflow und die Integration von Parent #582/#585 nach grünen Pflichtprüfungen freigegeben. Parent #582 ist integriert. Ursprünglicher Worktree und MRTS bleiben erhalten; aktuelle CI und Quality Gates sind weiterhin verpflichtend.
