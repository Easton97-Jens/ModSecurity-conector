# Alte Connector-Pfade entfernen und native C-Konfiguration härten

**Sprache:** [English](CR-20261222-native-connector-cleanup.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-native-connector-cleanup |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | 399769a2d40f854c73076062767064130fa73caf |

## Motivation und Problemstellung

Der Produktcode behält Apache, NGINX, HAProxy HTX und gepatchtes lighttpd. Verbliebene Parent-Wartungsregistrierungen, Anleitungsvorlagen und aktuelle Common-Dokumentation verwiesen weiterhin auf entfernte Envoy-/Traefik-Implementierungen.

## Akzeptanzkriterien

Veraltete Wartungs- und Dokumentationspfade entfernen; native C/C++-Produktrouten sowie benötigte Build-, Test- und CI-Infrastruktur behalten; begrenzte Kompatibilität mit der neuesten offiziellen GitHub-libModSecurity prüfen. Das getrennt geprüfte Framework über den eigenen Update-submodules-Workflow übernehmen.

## Implementierungsentscheidung und Begründung

Den ausschließlich für Envoy bestimmten Go-Komponenten-Updater und seine Kopplung an das entfernte Modul aus der allgemeinen Sprachwartung entfernen. Generatorregistrierungen und Workflow-Projektionen auf beibehaltene Hosts beschränken. Das unbenutzte Traefik-Provenance-Fehlerlabel entfernen; der begrenzte Unknown-Fallback bleibt. Aktuelle EN/DE-Common-Anleitungen und Verträge korrigieren; gemeinsame native Transaktions-, Companion- und Ressourcenkontrollen behalten.

Der gemeinsame Runtime-Konfigurationsparser klassifiziert die sechs ASCII-Leerzeichenbytes jetzt explizit und verwendet feste Diagnosen, statt Konfigurationsschlüssel in Fehlermeldungen zu kopieren. Das adressiert vier ältere Befunde im nativen lighttpd-Sonar-Projekt; sämtliche Konfigurationsablehnungen und Größenprüfungen bleiben erhalten.

## Geänderte Dateien

Parent-Wartungsrichtlinien und -werkzeuge, Anleitungs- und Repository-Inventargeneratoren, Sonar-Architekturprojektion, Common-Runtime/-Unit-Tests sowie drei EN/DE-Paare der Common-Dokumentation. Dieser Diff ergänzt ein Change-Record-Paar. Framework-Übernahme und zugehörige Revisions-Pins wurden getrennt in PR #591 integriert und aus master übernommen; dieser PR hat gegenüber seiner Basis keinen Framework-Gitlink- oder Abhängigkeits-Pin-Diff.

## Ausgeführte Befehle

Offizielle libModSecurity 3.0.19, Commit 3e7c72a5da28805b9b39b1f08da86eebe4b48aa1, mit ihren gepinnten Submodulen gebaut. Alle vier nativen Routen gebaut und ihre dynamische Bibliotheksauflösung geprüft. Common-Unit-Runner MODE=all: drei Tests normal sowie mit ASan/UBSan/Leak-Erkennung unter C17, -Wall -Wextra -Werror -Wconversion bestanden; Parser31 Fälle je Modus bestanden.

Die Regression über die öffentliche Runtime-API schlägt beim ursprünglichen Parser für einen Steuerzeichen-Schlüssel fehl. Der korrigierte vollständige Common-Lauf besteht gegen libModSecurity 3.0.19, einschließlich gültiger Leerzeichen, sämtlicher 128 hoher Bytewerte am Schlüsselanfang, isolierter Diagnosen und Null-/Ein-Byte-Fehlerpuffer. Acht Framework-Tests für Common-Quellen bestanden. Admission des Kandidaten, Wartungs-, Dokumentations- und Quellenbindungsprüfungen wurden ebenfalls ausgeführt. Ergebnisse des endgültigen committeten Paars und aktueller Prüfungen liegen in der Run-Evidence und den PR-Prüfungen.

## Security-Auswirkung

Native Pfad-/Worker-Identität, geschlossene Eingabeparser, Herkunftsnachweise, Redaktion, Ressourcenbegrenzungen, Compilerdiagnosen und verpflichtende CI-Gates bleiben wirksam. Die allgemeine Go-Toolchain-Wartung bleibt Infrastruktur und benötigt das entfernte Envoy-Modul nicht mehr. Diagnosequellen, Action-Digests und Abhängigkeitsversionen werden nicht still neu freigegeben.

## Runtime-Evidence

Tatsächlicher begrenzter HTTP/1-Verkehr mit Parent bc8eab70 und offiziellem Framework 68ff91f6 nutzte die neu gebaute Bibliothek: Apache 2.4.66 und NGINX 1.31.11 Allow/P1/P2; HAProxy 3.2.28 HTX kompakte P1–P4-/Safe-Prüfung mit Barrier-/First-Byte-Kontrollen; gepatchtes lighttpd 1.4.85 eigenständige P1-Allow/Block-/Konfigurations-/Cleanup-Prüfung. Alle task-eigenen Hosts wurden beendet. Der installierte Apache-Testhost unterscheidet sich vom konfigurierten httpd-Quell-Pin 2.4.72.

Der normale master-Merge führt keine Änderungen an den Connector-Quellen ein. Die feste Diagnose für die entfernte Body-Policy behält den etablierten Generator-Marker 'was removed' und den Hinweis zur Migration auf native Regeln. Das übernommene Framework c8a56db5 ergänzt gegenüber dem getesteten Framework ausschließlich zwei Entwicklungs-Abhängigkeitsdeklarationen; ausführbare Quellen und kanonische CI-Locks sind unverändert. Der Lauf des endgültigen committeten Paars wird getrennt nachgewiesen.

## Bekannte Einschränkungen

Dies ist begrenzte HTTP/1-Kompatibilitäts-Evidence. Sie qualifiziert nicht jede Hostkonfiguration, jedes Protokoll oder jede Produktfähigkeit. Historische Berichte bleiben historisch. Entfernte Dokumentationspfade werden an ihrer Generatorquelle korrigiert, ohne nicht vorhandene Anleitungsseiten anzulegen.

## Verbleibende Risiken

Die Qualifikation des endgültigen committeten Paars und aktuelle gehostete Prüfungen bleiben Integrationsvoraussetzungen. Die lesende Versionsprüfung fand neuere Abhängigkeiten/Werkzeuge und NGINX-Connector-Upstream v1.0.6; die externe Evidence listet sie, diese Bereinigung aktualisiert oder übernimmt sie nicht vollständig.

## Nicht ausgeführte Prüfungen mit Begründung

Kein vollständiger lokaler CRS-, H2/H3-, historischer I12- oder lighttpd-P2–P4-Lauf. Dafür werden ausgewählte Host-/Protokollnachweise benötigt. Gehostete CRS-Prüfungen mit der konfigurierten Repository-Bibliothek ersetzen die begrenzten lokalen Tests gegen libModSecurity 3.0.19 nicht.

## Finaler Diff- und Review-Status

Die Änderung wird aus einem isolierten Topic-Worktree gegen master nach getrennter Integration von Framework #309 und Parent #582/#587/#588/#590/#591 geliefert. Der Nutzer hat die task-eigene master-Integration nach grünen Pflichtprüfungen freigegeben. Ursprünglicher Checkout und MRTS bleiben während der Umsetzung erhalten; abschließende Wiederherstellung sowie aktuelle CI/Quality Gates sind weiterhin erforderlich.
