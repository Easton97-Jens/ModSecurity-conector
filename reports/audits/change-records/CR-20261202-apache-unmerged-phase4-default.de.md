# Change Record: CR-20261202-apache-unmerged-phase4-default

**Sprache:** [English](CR-20261202-apache-unmerged-phase4-default.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-apache-unmerged-phase4-default |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Apache kann eine durch `msc_hook_create_config_directory` erstellte Verzeichniskonfiguration verwenden, ohne den Merge-Hook aufzurufen. Die Common-Initialisierung erhält `MSCONNECTOR_PHASE4_MODE_UNSET` für die Vererbung. Die native Laufzeit verglich diesen rohen Sentinel bisher direkt mit `OFF`, `SAFE` und `STRICT`; ein ausgelassenes `modsecurity_phase4_mode` umging dadurch den Standardzweig `Off` und fiel in das späte Safe-Interventionsverhalten.

## Akzeptanzkriterien

Einen nicht zusammengeführten Modus `UNSET` als `MSCONNECTOR_DEFAULT_PHASE4_MODE` (`OFF`) auflösen, ohne die Quelle zu verändern. Explizites `OFF`/`SAFE`/`STRICT`, die Vererbung elterlicher `SAFE`/`STRICT`-Werte und explizites kindliches `OFF` erhalten. Für Laufzeitentscheidungen und Ereignismetadaten denselben effektiven Modus verwenden. Apache-Quellen kompilieren und gesonderte Host-Abnahmebelege für den finalen Quellstand erhalten.

## Implementierungsentscheidung und Begründung

Den reinen Inline-Helfer `msc_config_effective_phase4_mode` mit const-Eingabe in `msc_config.h` ergänzen. Sechs Laufzeitlesestellen in `mod_security3.c` und `msc_filters.c` nutzen den Resolver. Die siebte Lesestelle ist das direkte Strict-Prädikat für bereits ausgegebene Antworten `conf->common_config.phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT`. Dieses Prädikat ist zum Vergleich des aufgelösten Modus mit Strict äquivalent, weil Common `UNSET` auf `OFF` abbildet; es erhält zugleich den statischen Vertrag des gepinnten Frameworks. Nur `UNSET` wird auf den Common-Standard abgebildet. Parserzuweisung, Konfigurationserstellung und Common-Merge-Semantik bleiben roh, damit ein nicht gesetztes Kind seinen Elternwert erben kann. Ein Standardwert bei der Konfigurationserstellung würde ein nicht gesetztes Kind fälschlich in eine explizite Überschreibung `OFF` verwandeln.

CI zeigte, dass die native Extraktionsfixture des gepinnten Frameworks `mod_security3.h` einbindet und die Resolverdeklaration über diesen Header benötigt. Dort `msc_config.h` einbinden, damit Fixture und nativer Code denselben Inline-Helfer sehen. Diese Folgekorrektur behebt die Headersichtbarkeit und erhält das genaue Strict-Prädikat des gepinnten statischen Orakels. Die Äquivalenz setzt voraus, dass der Common-Standard `OFF` bleibt.

## Geänderte Dateien

`connectors/apache/src/msc_config.h`, `connectors/apache/src/mod_security3.h`, `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c` und dieses englisch/deutsche Change-Record-Paar. Keine Änderungen an Common, Framework, MRTS, Gitlinks, Abhängigkeiten oder Workflows.

## Ausgeführte Befehle

Die folgenden Prüfungen bestanden für den ursprünglichen Parent-Fix, der als `05fc652ba9d047e24f1522e654bcbac0aa926feb` qualifiziert wurde: `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Icommon/include -Iconnectors/apache/src <run>/phase4-default-regression.c common/src/config.c common/src/block_statuses.c common/src/http_status.c -o <run>/phase4-default-regression` und die erzeugte ausführbare Datei. Die laufprivate Regression deckt neun expandierte Szenarien ab: nicht zusammengeführter Standard/keine Mutation; drei explizite Modi; zwei geerbte Modi; zwei explizite Kindüberschreibungen; zusammengeführter Standard/Erhalt der Quelle. `rtk bypass bash <run>/run-compile-checks.sh` rief das ausgewählte Framework-Skript `check-apache-c-standards.sh` mit den gepinnten HTTPD/APR/libModSecurity-Headern auf; C17, C23 und c2y kompilierten erfolgreich. `<run>` ist `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/parent-default-phase4-validation`. `rtk bypass bash <run>/run-doc-checks.sh` bestand `ci/tools/new-change-record.py check`, `make check-bilingual-docs check-doc-links` (einschließlich Repository-Pfadreferenzen) und `git diff --check`. Der nicht bestückte Worktree verursachte zunächst fehlende Framework-Linkziele; das lokale Auschecken des exakten Parent-Gitlinks `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` ohne MRTS-Rekursion behob die Einrichtung. Diese früheren Ergebnisse behalten ihre Quellbindung.

Für den Kandidaten der CI-Folgekorrektur führte der Aufgabenkoordinator die Prüfungen des exakt gepinnten Frameworks `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` mit expliziten isolierten Connector-/Framework-/Interpreterwurzeln und externen Ausgaben aus: `make check-apache-common-adoption ON_DEMAND_TESTS=1` endete mit 0 (27 Checker-Tests), `run-active-tests.py --group apache` endete mit 0 und `make check-apache-c17` endete mit 0. Die direkte native Lifecycle-Fixture bestand drei Tests. Der Beleg der aktiven Gruppe ist `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/ci-fixture-temp/apache-active.log`. Diese lokalen Ergebnisse prüfen die CI-Korrekturebene; die Hostneuqualifikation der finalen Revision bleibt getrennt.

## Security-Auswirkung

Die geänderte Grenze ist die Interventionspolicy für Antwortkörper samt begrenzten Ereignismetadaten. Eine ausgelassene Konfiguration muss natives `Off` wählen; explizites/geerbtes `Safe` und `Strict` muss seine Policy behalten. Der Helfer allokiert nichts, verändert keine Konfiguration und erhält ausschließlich bereits geparste interne Konfiguration. Ungültige Werte behalten das bestehende Validierungsverhalten. Der Nutzer hat die lokalen Sonar-Secrets-Scans später wieder freigegeben; das Cloud Quality Gate bleibt eine gesonderte Lieferbedingung.

## Runtime-Evidence

Der Diagnose-Hostlauf vor dem Fix auf Parent `d056959c8c6ee7ff79d816ed6932481c0b58b963` zeigte keine Direktive `modsecurity_phase4_mode`, eine vollständige Antwort von 44 Byte und native Metadaten `response_committed_safe`/`log_only` statt des erwarteten nativen `Off`-Ergebnisses. Dies begründet den Fix.

Der ursprüngliche Fix auf Parent `05fc652ba9d047e24f1522e654bcbac0aa926feb` mit Framework `f6bfe1ca8a1bd23d0c9230ffeffcc1c0947260d2` bestand natives H1 r6 (21/21, Launcher und Original-Evidencecheck 0), H2 r5 (15/15, Originalprüfung 0) sowie alle fünf Zusatzgruppen mit Preflight/Ausführung/Originalprüfung/Launcher jeweils 0. Der unabhängige kombinierte Audit, Hostcleanup für 115 Ports (0 belegt, 0 lebende Taskprozesse) und die exakte Restaurierung aller 7 ACLs bestanden. Belege unter `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/` sind unter anderem `final-independent-evidence-audit-r6.json`, `final-host-cleanup-r6.json` und `final-acl-restoration-r6.json`.

Diese historischen r6/r5-Belege qualifizieren ausschließlich das exakte ursprüngliche Revisionspaar. Die anschließende CI-Folgekorrektur für Headersichtbarkeit und Strict-Prädikat änderte die Parent-Quelle; ihre spätere Abnahme wurde gesondert gemessen.

Die native r15-Abnahme auf dem gepushten Paar Parent `9fb3b786949cb0be92cdec9b49c2dfba3ae34d01` / Framework `0033f1c8936bd9b5c5dc6484e84acde5d61f5fcf` bestand H1 21/21 mit Launcher und gesondertem Original-Evidencechecker jeweils Exit 0, H2 15/15 mit allen vier Originalstufen Exit 0 und alle vier Zusatzgruppen (`h1-config`, `h1-current`, `h1-error`, `h2-error`) mit Preflight/Ausführung/Originalprüfung/Launcher jeweils Exit 0. Die fünf begrenzten ACLs wurden bytegenau restauriert; ein unabhängig frisch erfasster ACL-Dump entsprach der Baseline. Der Hostcleanup beobachtete 81 geprüfte Ports, 0 belegte Ports und 0 lebende Taskprozesse. Der korrigierte unabhängige Audit bestand in `r15-final-independent-audit-after-strict-fix.json`; der erste `r15-final-independent-audit.json` bleibt `NOT_VERIFIED`, weil sein zusätzlicher Strict-Vergleich fälschlich alle 45 Zielbytes verlangte. Die Korrektur folgt dem authentifizierten Präfixbereich von 18–45 Byte des gepinnten Originalorakels; ursprüngliche Laufzeitbelege und Originalvalidator blieben unverändert.

Bei Strict empfing der r15-Client 18 von 45 Fixture-Bytes vor `RST_STREAM` Code 2. Peer- und Folgestream empfingen jeweils HTTP 200 und 26 Byte auf derselben h2-Verbindung. Dies belegt das gemessene Präfix und den Reset, ohne eine allgemeine Verhinderung der Offenlegung zu behaupten. Die exakte P5/F4-CI endete erfolgreich: Parent 59 terminale Checks (54 erfolgreich, 5 übersprungen), 25/25 Workflows und 6/6 Pflichtchecks; Framework 21 terminale Checks (18 erfolgreich, 3 übersprungen) und 14/14 Workflows. Beide primären SonarQube-Cloud-Analysen banden diese exakten Heads und meldeten 0 neue Issues sowie Quality Gate OK. `r15-current-head-ci-cloud.json` erhält diese Beobachtungen.

Spätere Master-Abgleiche ändern den Parent- und/oder Framework-SHA. Die r15-Belege bleiben Nachweise für P5/F4 und sind keine Belege für den finalen Head jener späteren Revisionen. Prüfungen und Lieferfakten des aktuellen Heads werden im laufbezogenen PR-Bericht gepflegt; eine Master-Integration wird hier nicht behauptet.

## Bekannte Einschränkungen

Die fokussierte native Regression nutzt die echte Common-Initialisierung und Merge-Implementierung sowie den produktiven Apache-Modusresolver; sie startet HTTPD nicht und führt keine vollständige Anfrage aus. Die Compilerprüfung belegt die Quellkompilation mit gepinnten Headern, keinen erfolgreichen Host-Lifecycle und kein Client-Transportverhalten. Die laufprivate Regression liegt außerhalb der automatischen Standardauswahl; eine dauerhafte wiederverwendbare Regression gehört zum Framework.

## Verbleibende Risiken

Validierung ist revisionsgebunden: Die abgeschlossene r15-Abnahme qualifiziert P5/F4; spätere Quell- oder Master-Abgleichsrevisionen benötigen eigene anwendbare Belege. Aktuelle CI und SonarQube Cloud mit 0 neuen Issues/erfolgreichem Quality Gate bleiben Lieferbedingungen. Der laufbezogene PR-Bericht hält den beobachteten Prüfstatus des aktuellen Heads fest. Keine Master-Integration wird behauptet.

## Nicht ausgeführte Prüfungen mit Begründung

Die historische Hostabnahme des ursprünglichen Revisionspaars und die spätere Host-/CI-/Cloud-Abnahme von r15 stehen oben mit ihren exakten Revisionen. Eine optionale archivierte Event-Sink-Fixture wurde versucht, konnte aber wegen fehlender Apache-Symbole `ap_bucket_error_create` und `ap_pass_brigade` in ihrer lokalen Fixture nicht linken; für diese Diagnose außerhalb der aktiven CI-Auswahl wird kein PASS behauptet. Während der früheren Aussetzung wurden lokale Sonar-Scans nicht ausgeführt; die später wiederaufgenommenen Secrets-Prüfungen stehen im laufbezogenen Bericht. Andere Connectoren, die eingefrorene historische I12-Kampagne, Sanitizer und breite Matrizen wurden für diese begrenzte Apache-Standardmoduskorrektur nicht ausgeführt.

## Finaler Diff- und Review-Status

Der kumulative Diff ist auf vier Apache-Quell-/Headerdateien und das Change-Record-Paar begrenzt. Sechs Laufzeitlesestellen des phase4-Modus nutzen den effektiven Resolver; das verbleibende direkte Strict-Prädikat liefert unter dem Common-Standard `OFF` dasselbe Ergebnis. Die Quellsemantik von Parser/Erstellung/Merge bleibt erhalten. Der Aufgabenbranch wurde für die PR-/CI-Prüfung gepusht; die spätere r15-Abnahme auf P5/F4 steht oben. Frühere Dokumentations- und Whitespaceprüfungen behalten ihre ursprüngliche Quellbindung. Die manuelle Prüfung dieser Aktualisierung bestätigt den Vier-Dateien-Aufgabenumfang und gleichwertige englisch/deutsche Fakten. Spätere Master-Abgleiche und Dokumentationskorrekturen behalten gesonderte Prüfungsfakten ihres finalen Heads im laufbezogenen PR-Bericht.
