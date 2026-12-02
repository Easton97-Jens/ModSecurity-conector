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

Den reinen Inline-Helfer `msc_config_effective_phase4_mode` mit const-Eingabe in `msc_config.h` ergänzen und an allen sieben Laufzeitlesestellen in `mod_security3.c` und `msc_filters.c` verwenden. Nur `UNSET` wird auf den Common-Standard abgebildet. Parserzuweisung, Konfigurationserstellung und Common-Merge-Semantik bleiben roh, damit ein nicht gesetztes Kind seinen Elternwert erben kann. Ein Standardwert bei der Konfigurationserstellung würde ein nicht gesetztes Kind fälschlich in eine explizite Überschreibung `OFF` verwandeln.

## Geänderte Dateien

`connectors/apache/src/msc_config.h`, `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c` und dieses englisch/deutsche Change-Record-Paar. Keine Änderungen an Common, Framework, MRTS, Gitlinks, Abhängigkeiten oder Workflows.

## Ausgeführte Befehle

Bestanden: `rtk bypass cc -std=c17 -Wall -Wextra -Werror -Icommon/include -Iconnectors/apache/src <run>/phase4-default-regression.c common/src/config.c common/src/block_statuses.c common/src/http_status.c -o <run>/phase4-default-regression` und die erzeugte ausführbare Datei. Die laufprivate Regression deckt neun expandierte Szenarien ab: nicht zusammengeführter Standard/keine Mutation; drei explizite Modi; zwei geerbte Modi; zwei explizite Kindüberschreibungen; zusammengeführter Standard/Erhalt der Quelle. Bestanden: `rtk bypass bash <run>/run-compile-checks.sh`, das das ausgewählte Framework-Skript `check-apache-c-standards.sh` gegen diese Parent-Quelle mit den gepinnten HTTPD/APR/libModSecurity-Headern aufruft; C17, C23 und c2y kompilierten erfolgreich. `<run>` ist `/var/tmp/codex/ModSecurity-conector/runs/chat04-apache-20261129.pgnh2j/parent-default-phase4-validation`. Bestanden: `rtk bypass bash <run>/run-doc-checks.sh`: `ci/tools/new-change-record.py check`, `make check-bilingual-docs check-doc-links` (einschließlich Repository-Pfadreferenzen) und `git diff --check`. Der nicht bestückte Worktree verursachte zunächst fehlende Framework-Linkziele; das lokale Auschecken des exakten Parent-Gitlinks `8d5e7025f1ab0c07d91f58c61a69b5eca29a6654` ohne MRTS-Rekursion behob die Einrichtung und das vollständige Dokumentationsgate bestand.

## Security-Auswirkung

Die geänderte Grenze ist die Interventionspolicy für Antwortkörper samt begrenzten Ereignismetadaten. Eine ausgelassene Konfiguration muss natives `Off` wählen; explizites/geerbtes `Safe` und `Strict` muss seine Policy behalten. Der Helfer allokiert nichts, verändert keine Konfiguration und erhält ausschließlich bereits geparste interne Konfiguration. Ungültige Werte behalten das bestehende Validierungsverhalten. Lokale Sonar-Scans sind durch direkte Benutzeranweisung ausgesetzt; das Cloud Quality Gate bleibt eine gesonderte Lieferbedingung.

## Runtime-Evidence

Der Diagnose-Hostlauf vor dem Fix auf Parent `d056959c8c6ee7ff79d816ed6932481c0b58b963` zeigte keine Direktive `modsecurity_phase4_mode`, eine vollständige Antwort von 44 Byte und native Metadaten `response_committed_safe`/`log_only` statt des erwarteten nativen `Off`-Ergebnisses. Dies begründet den Fix und qualifiziert den geänderten Quellstand nicht. Frischer nativer Build und H1/H2-Hostabnahme auf dem finalen Parent/Framework-Revisionspaar liegen beim Aufgabenkoordinator und stehen in diesem Commit noch aus.

## Bekannte Einschränkungen

Die fokussierte native Regression nutzt die echte Common-Initialisierung und Merge-Implementierung sowie den produktiven Apache-Modusresolver; sie startet HTTPD nicht und führt keine vollständige Anfrage aus. Die Compilerprüfung belegt die Quellkompilation mit gepinnten Headern, keinen erfolgreichen Host-Lifecycle und kein Client-Transportverhalten. Die laufprivate Regression liegt außerhalb der automatischen Standardauswahl; eine dauerhafte wiederverwendbare Regression gehört zum Framework.

## Verbleibende Risiken

H1/H2/Konfigurations-Hostbelege des finalen Revisionspaars, verpflichtende CI und Cloud Quality Gate müssen vor der Lieferbereitschaft ausgewertet werden. Keine Master-Integration wird behauptet.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige native Hostabnahme und CI/Cloud-Prüfungen werden nach dem Einfrieren der Parent- und Framework-Quellrevisionen koordiniert. Lokale Sonar-Scans wurden wegen der Aussetzung durch den Benutzer nicht ausgeführt. Andere Connectoren, die eingefrorene historische I12-Kampagne, Sanitizer und breite Matrizen wurden für diese begrenzte Apache-Standardmoduskorrektur nicht ausgeführt.

## Finaler Diff- und Review-Status

Der Diff ist auf die drei Apache-Quell-/Headerdateien und das Change-Record-Paar begrenzt. Alle Laufzeitlesestellen des phase4-Modus nutzen den effektiven Resolver; die Quellsemantik von Parser/Erstellung/Merge bleibt erhalten. Dieser Worker führte keinen Push, Pull Request oder Merge aus. Change-Record-Struktur, zweisprachiger Inhalt/Struktur, Repository-Pfadreferenzen, Dokumentationslinks und finale Whitespace-Validierung bestanden. Die manuelle Prüfung bestätigte den begrenzten Umfang und gleichwertige englisch/deutsche Fakten. Die Hostabnahme des finalen Quellstands bleibt gesondert erforderlich.
