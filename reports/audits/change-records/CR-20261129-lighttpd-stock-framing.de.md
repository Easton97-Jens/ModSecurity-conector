# Change Record: CR-20261129-lighttpd-stock-framing

**Sprache:** [English](CR-20261129-lighttpd-stock-framing.md) | Deutsch


## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-lighttpd-stock-framing |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `6e4b4791e84070e3c4b44bee4a6161450387b46f` |

## Motivation und Problemstellung

Der Stock-Sidecar verwendete strtoull für Content-Length und akzeptierte vorzeichenbehaftete Darstellungen abweichend vom Common-Parser. Jede Backend-Response mit Body ohne Content-Length wurde mit 502 abgewiesen. Der Nutzer wählte zuerst Close-delimited-Responses.

## Akzeptanzkriterien

Vorzeichenbehaftete oder überlaufende Content-Length vor unsicherer Weiterleitung ablehnen; normalen HTTP-Header-Whitespace und gültige Dezimalwerte akzeptieren. Gültige finale Close-delimited-Responses bis zum sauberen EOF streamen, P4 einmal abschließen, No-Body-Regeln für Status/Methode erhalten und Timeout/Socketfehler von EOS unterscheiden. Transfer-Encoding: chunked bleibt abgelehnt.

## Implementierungsentscheidung und Begründung

Ein zweites Follow-up zu PR #472 deklariert den Zustandspointer des Empfangshelpers als const, da er den Austauschzustand nur liest. Der vorherige Head 75a1e550 hatte ein grünes C++17-Gate am exakten Head, aber einen c:S995-Befund für diesen Parameter; der Typqualifizierer ändert kein Laufzeitverhalten. Frische Cloud-Rücklesung am aktuellen Head bleibt erforderlich.

Follow-up zu PR #472: SonarCloud meldete c:S3776 für sidecar_read_response_body (28 gegenüber 25). Ein framingspezifischer Empfangshelper wählt nun begrenzte Content-Length-Reads oder Reads bis zum sauberen EOF. Die Response-Schleife erhält dieselbe absolute Deadline, Upstream-Fehlerklassifikation, Behandlung von sauberem EOF, Append-/Forward-Reihenfolge und Bytezählung. Dies ist eine strukturelle Umformung; eine frische Cloud-Analyse muss das Verschwinden des Befunds bestätigen.

Common-Content-Length-Parser für Request- und Response-Felder verwenden. Andere Sidecar-Dezimaleingaben nutzen geprüfte Stellenakkumulation. Der Response-Empfang unterscheidet sauberes EOF und verwendet die bestehende begrenzte Chunk-Schleife für Identity-Bodys unbekannter Länge. Connection: close und fehlende Content-Length bleiben erhalten; keine vollständige Response-Pufferung.

## Geänderte Dateien

Parent: connectors/lighttpd/stock_sidecar/stock_sidecar.c, connectors/lighttpd/stock_sidecar/README.md und README.de.md sowie dieses Change-Record-Paar. Externe Testabhängigkeit: fokussierte Tests im getrennten Framework-Repository; Quelle und Delivery bleiben Framework-eigen.

## Ausgeführte Befehle

Das ausschließlich aus const bestehende c:S995-Follow-up bestand einen weiteren C17/-Werror-Build und 10 fokussierte Tests am echten C-Sidecar in 18.491 Sekunden ohne Skips: numerische Content-Length, zulässiges OWS, Chunked-Ablehnung, sauberer/leerer Close-delimited-Abschluss, Timeout, Deadline bei ständig lesbarem Stream, Reset, HEAD/No-Body und 304-Metadatensemantik. Das vorherige vollständige Stock-Modulergebnis mit 70 bestandenen Tests und einem Skip bleibt an die obige strukturelle Umformung gebunden; für die reine Qualifiziereränderung wird kein vollständiger neuer Suitelauf behauptet.

Das strukturelle Follow-up zu PR #472 bestand einen frischen C17/-Werror-Stock-Build und die ausdrücklich ausgewählten On-demand-Stock-Vertrags-/Katalogmodule: 71 Tests in 104.129 Sekunden, 70 bestanden und ein Service-UID-Namespace-Skip. Beim ersten Setupversuch fehlte der Ausgabeordner; der nächste Default-Discovery-Versuch lehnte den alten verschachtelten Framework-Quelldigest korrekt ab. Der finale On-demand-Lauf prüfte den geänderten C-Quelltext ohne Änderung dieses Default-Zulassungsgates. Zweisprachige Dokumentation, Change-Record-Struktur und Diffprüfungen bestanden.

Die Vorbereitung auf aktueller Basis wiederholte den C17/-Werror-Stock-Build, Patch-Dry-Run/-Anwendung, frischen gepatchten Core-/Modulbuild, Hostkonfigurationsprüfung mit exakt gepinntem Framework, Sprach-/Pfad-/Linkprüfungen und Change-Record-Struktur erfolgreich. Die native Metadaten-Driftprüfung bestand. Die erste Capability-Prüfung lehnte die nun korrekten implemented_not_asserted-Zustände ab, weil die Framework-Hostmodelltabelle noch not_implemented verlangte; der aktualisierte getrennte Framework-Kandidat bestand anschließend die native Capability-Prüfung (sechs Connectoren, 60 Capabilities). Der Parent-Pin bleibt in dieser Vorbereitungsphase unverändert. Die govulncheck-Provisionierung meldete erneut ihre bestehende Modul-Prüfsummenabweichung; ein Security-Tool-Pass wird nicht behauptet.

Der Kandidat wurde von seiner ursprünglichen Basis `0c2698a2f75993510be85403827524f3d1958b77` auf die oben genannte aktuelle Delivery-Basis übertragen. Die neueren Master-Commits überschneiden sich nicht mit diesen Änderungspfaden. Der Framework-Pin bleibt bis zur getrennten Framework-Delivery auf `987cd75434a7fd46d18b5140cc35e45ec36a57c7`. Historische Runtime-Belege unten behalten ihre ursprüngliche Quellenzusammensetzung und qualifizieren diese neue Basis nicht.

Das Parent-Target build-lighttpd-stock-sidecar bestand mit C17 und -Werror im externen Buildroot stock-fixed1 mit vorhandenem ModSecurity-SDK. Elf fokussierte Loopback-Tests am echten C-Sidecar bestanden: 10/10 in stock-framing-final.log und der synchronisierte Reset-Fall 1/1 in stock-close-reset-test-v3.log. Die final gemeinsam gestarteten Stock-Framework-Testmodule bestanden 70 Tests; ein Service-UID-Test wurde wegen der lokalen User-Namespace-Abbildung übersprungen (stock-all-final.log, insgesamt 71). Enthalten sind die vollständige Sidecar-Loopback-Klasse, Launcher-/Source-Vertragsklassen und vier neue Prüfungen des offiziellen Strict-Katalogfalls. Das Standalone-C-Harness wurde gegen die Common-Headers-Implementierung gelinkt. Parent check-bilingual-docs, check-doc-links, Change-Record-Struktur und Diffprüfungen bestanden; die govulncheck-Provisionierung meldete eine nicht fatale Prüfsummenabweichung und wird nicht als bestanden behauptet.

## Security-Auswirkung

Numerisches Framing lehnt Vorzeichen und Überlauf bereits beim Parsen ab, statt sich auf die Spool-Zulassung zu verlassen. Doppelte Längen und nicht unterstützte Transferkodierung bleiben fail-closed. Ein Austausch pro Verbindung und Connection: close bleiben erzwungen. Es wird kein Request-Smuggling-Exploit behauptet. Lokales Sonar ist auf ausdrückliche Nutzeranweisung ausgesetzt; kein neuer Scan-Pass wird behauptet.

## Runtime-Evidence

Frische begrenzte Diagnosen auf Delivery-Basis 6e4b4791 mit geändertem Kandidatenquellbaum und Framework 987cd754 wiederholten echten Stock-Host und frisch gebauten Sidecar unter UID/GID 33: beide Modi bestanden P1–P3 403, P4 200 mit 15/15 Bytes und Folgeanfrage 200/20; Safe erfasste log_only, Strict abort_connection. Der frische gepatchte Host mit Modul wiederholte Safe 49/49, Strict 21/49 bis EOF, Präfix vor Tail, natives Reject 65535/65537 in beiden Modi und Folgeanfrage 200/28. Gleichkontextige native Preflights bestanden; Cleanup stoppte alle Taskhosts und entfernte den Stock-Spool. Belege mit Quellen-/Binaryhashes liegen im externen Lauf lighttpd-delivery-20261129/parent-agent. Dies sind begrenzte Diagnosen mit canonical_qualification=false ohne Stock-Betreiberattestierung.

Die elf fokussierten Tests führten den echten C-Sidecar mit privatem synthetischem Backend aus. Sie prüfen die Ablehnung vorzeichenbehafteter/überlaufender Content-Length, zulässigen Header-Whitespace, sauberes Close-delimited-EOS und Folgeanfragen, leere/No-Body-Fälle, erhaltene Chunked-Ablehnung, die absolute Deadline und einen synchronisierten Upstream-Reset. Deadline-Ablauf und Reset erzeugen kein erfundenes P4-EOS oder erfolgreiches P4-Regelereignis. Ein getrennter begrenzter Echt-Host-Regressionslauf mit Stock-Lighttpd 1.4.85 und neuem Sidecar-Binary (SHA-256 aa62ca450ea4ec747bf2fbd021e464e432d635bc99db28ae8baad748a57ec154) bestand den nativen gleichkontextigen Preflight unter UID/GID 33: Safe und Strict lieferten jeweils P1–P3 403, P4 200 mit allen 15 deklarierten Bodybytes sowie eine gesunde 200-Folgeanfrage. Safe protokollierte log_only, Strict abort_connection; Host und Sidecar wurden gestoppt und der private Spool entfernt. Evidenz: stock-fixed1-regression4/review.json im externen Host-Runroot. Das echte Staticfile-Backend sendet Content-Length; Close-delimited wird durch die Tests am tatsächlichen C-Sidecar belegt. Dieser begrenzte Lauf ist keine offizielle Qualifikation und enthält keine unabhängige Betreiberattestierung.

## Bekannte Einschränkungen

Transfer-Encoding: chunked, TLS, H2 und Connection-Reuse liegen außerhalb dieser Änderung. Sauberes Close-delimited-EOF kann nicht beweisen, ob der Ursprung mehr Bytes senden wollte. P4 läuft bei EOS nach bereits weitergeleiteten Bytes; Strict kann diese Bytes nicht zurücknehmen.

## Verbleibende Risiken

Ein Backend, das nicht schließt, bleibt durch die bestehende absolute Austausch-Deadline begrenzt. Reset/Timeout dürfen nicht als sauberes EOS gelten. Die echte Stock-Hostzulassung verlangt weiterhin unabhängige Betreiber-Artefaktattestierung.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige kanonische Stock-Hostqualifikation lief mangels unabhängiger Betreiberattestierung nicht. PR #472 auf ad4b6b62073a647a1d9497525224836b8f06affa hatte ein grünes C++17-Quality-Gate und einen offenen PR-spezifischen c:S3776-Befund. Das Follow-up verlangt frische CI- und SonarCloud-Rücklesung am aktuellen Head. Der Service-UID-Loopbacktest wurde unter der lokalen User-Namespace-Abbildung übersprungen; der getrennte Echt-Host-Lauf prüfte UID/GID 33 nach nativem Preflight. Lokales Sonar bleibt auf Nutzeranweisung ausgesetzt.

## Finaler Diff- und Review-Status

Der Kandidatendiff wurde in einem isolierten Parent-Taskbranch geprüft. Parent-Framework-Gitlink und MRTS bleiben in dieser Vorbereitungsphase unverändert. Taskbranch-Publikation und folgende Abhängigkeitspin-Delivery werden getrennt dokumentiert. Produktbuild, Komponententests, begrenzte Hostregression und Dokumentationsprüfungen bestanden; die offizielle Hostqualifikation bleibt gated. Dieser Record behauptet kein PR-Quality-Gate oder Masterintegration.
