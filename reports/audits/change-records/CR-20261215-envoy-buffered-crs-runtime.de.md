# Change Record: Envoy-CRS-Lauf mit gepuffertem Request-Body

**Sprache:** [English](CR-20261215-envoy-buffered-crs-runtime.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261215-envoy-buffered-crs-runtime |
| Datum (UTC) | 2026-12-15 |
| Basis-Revision | `ca39c6e1aedd4f4e44b65da7d40e83e397e47b35` |
| Produktfix | `88fa917a24c4a27bdb930a91575586174e68a4f3` |
| Zugehörige Auswertung | [Envoy-Ergebnisse in Parent-PR #564](https://github.com/Easton97-Jens/ModSecurity-conector/blob/agent/parent-todo-refresh-20261214/reports/testing/2026-12-15-envoy-ext-proc-test-results.de.md) |

## Motivation und Problemstellung

Das ausgewählte CRS/no-MRTS-Envoy-Profil setzt `request_body_mode=buffered`, um einen Phase-2-Deny vor der Backendweiterleitung zu halten. Die native Common-Runtime-Bridge wies bisher jeden Request-Modus außer `STREAMING` zurück; der Dienst endete vor einer Hostanfrage. Der direkte gepinnte Lauf `envoy-crs-direct-r1` reproduzierte den Fehler in `ext-proc-config-check.stderr.log`.

## Akzeptanzkriterien

Die ausgewählte gepufferte CRS-Route muss starten, den SQLi-Request vor der Backendweiterleitung abweisen, die Streaming-Route erhalten, Request `NONE` und nichtstreamende Responses ablehnen und ohne MRTS vollständig aufräumen. Der Lauf muss die genauen Produkt- und Framework-Revisionen binden.

## Implementierungsentscheidung und Begründung

Die Bridge lässt jetzt ausschließlich `STREAMING` oder `BUFFERED` für Requests zu und verlangt weiterhin `STREAMING` für Responses. Requests mit `NONE` und nichtstreamende Responses bleiben abgewiesen; bei Ablehnung wird die Runtime freigegeben. Ein vom Request gesteuerter Moduswechsel, Regeln und Entscheidungen zur Backendweiterleitung wurden nicht geändert. Der Go-Kommentar beschreibt den tatsächlichen Zulassungsvertrag.

## Geänderte Dateien

- `connectors/envoy/ext_proc/internal/processor/common_runtime_bridge.c`: enge Moduszulassung und zutreffender Fehlertext.
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`: zutreffender Konstruktorvertrag im Kommentar.
- Dieses EN/DE-Change-Record-Paar. Framework- und MRTS-Gitlinks bleiben unverändert.

## Ausgeführte Befehle

- Das gepinnte Framework-Skript `run-with-crs-no-mrts.sh envoy <run-id>` führte die echte CRS-v4.30.0-Hostroute auf dem Quellkandidaten und dem exakten Produktcommit aus; der finale Exakt-Commit-Aufruf endete mit Exit 0.
- Framework-Runtime-Normalisierer und `five_connectors_with_crs_no_mrts.py validate` bestanden auf dem Zwischenstand nach Ergänzung des fehlenden Python-Pfads; im finalen Exakt-Commit-Aufruf liefen beide ebenfalls.
- Secrets-Scans der geänderten Quellen und dieses Record-Paars bestanden. Die begrenzte Modusprüfung fand keine offensichtliche Umgehung.

## Runtime-Evidence

Der echte Envoy-Hostlauf `envoy-crs-buffered-fixed-r3` mit CRS v4.30.0/no-MRTS auf dem noch nicht committeten Kandidaten lieferte den erwarteten SQLi-Deny (HTTP 403, Regel 942270). Die Runtime-Normalisierung meldete `PASS`; Cleanup- und no-MRTS-Prüfungen bestanden. Der getrennte Kompatibilitätsvalidator meldete `CONTRACT_VALIDATED` ohne Fehler oder Abweichungen. Das äußere Skript endete nur deshalb mit Exit 1 nach dem Hostlauf, weil dem Aufrufer der Framework-`PYTHONPATH` fehlte; Normalisierung und Validator liefen danach mit diesem Pfad direkt und endeten beide mit Exit 0. Dieser Zwischenlauf ist kein Exakt-Commit-Nachweis.

Der erste Exakt-Commit-Versuch `envoy-crs-buffered-88fa917-r4` baute das Produkt, endete aber vor Hoststart, weil der Aufrufer sein privates Testausgabeverzeichnis noch nicht angelegt hatte. Nach dessen Anlage endete der vollständige Exakt-Commit-Lauf `envoy-crs-buffered-88fa917-r5` mit **Exit 0**. Sein Runtime-Ergebnis ist **PASS**; der ausgewählte Fall `crs_sqli_anomaly_block` lieferte HTTP **403** für Regel **942270**. Das Kompatibilitätsergebnis lautet `CONTRACT_VALIDATED` ohne Fehler oder Abweichungen; Cleanup- und no-MRTS-Prüfungen bestanden. Das Manifest bindet Produktcommit `88fa917a24c4a27bdb930a91575586174e68a4f3` und gepinntes Framework `0bf377f873acc405d290f980dbb99421777a33d5`. Lokale Aufgabenartefakte bleiben unter der externen CRS-Laufwurzel erhalten und werden nicht in den PR aufgenommen.

## Security-Auswirkung

Der Fix lässt die explizite gepufferte Request-Konfiguration der ausgewählten CRS-Hold-Route zu. Die Response bleibt streaming; die bestehenden Common-Append-/EOS-, Regel-, Deny- und Cleanup-Prüfungen gelten weiter. Eine begrenzte Gegenprüfung fand keine offensichtliche Modusumgehung.

## Bekannte Einschränkungen

Der ausgewählte CRS-Fall verwendete die geprüfte Fixed-Length-Body-Fixture. Er beweist weder einen echten Chunked-Wire-Hold mit null Backendempfang noch die Inspektion komprimierter Antworten.

## Verbleibende Risiken

Parent-PR #564 pinnt noch den früheren Produktquellstand; seine Envoy-CRS-CI bleibt bis zur Integration dieses getrennten Fixes rot. Der Sechs-Routen-Readiness-Kern und die CI auf dem aktuellen Head bleiben getrennte Gates.

## Nicht ausgeführte Prüfungen mit Begründung

Der vollständige Sechs-Connector-Kern wurde auf diesem isolierten Zwei-Dateien-Fixbranch nicht wiederholt. Ein tiefer Sicherheitsscan entfiel auf Nutzerwunsch; die begrenzte Gegenprüfung und bestehende Kontrollen blieben erhalten.

## Finaler Diff- und Review-Status

Der Produktfix ist als `88fa917a` committet; sein echter CRS-Lauf auf dem exakten Commit bestand. Der Branch ändert nur zwei Envoy-Produktdateien und dieses EN/DE-Change-Record-Paar. Kein Framework- oder MRTS-Gitlink wurde geändert. Die CI auf dem aktuellen Head wird nach dem Öffnen des PR geprüft.
