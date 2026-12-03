# Change Record: CR-20261202-haproxy-p4-off-event-mode

**Sprache:** [English](CR-20261202-haproxy-p4-off-event-mode.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-haproxy-p4-off-event-mode |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Eine frische native HAProxy-H1-Antwortkörperprobe auf Parent `d056959c` und Framework `15fa99cb` konfigurierte den wirksamen HTX-Filter mit `phase4-mode off`. Der Client erhielt die vollständige 44-Byte-Antwort und eine erfolgreiche Folgeanfrage. Das ursprüngliche native Entscheidungsevent meldete jedoch `late_intervention_mode=safe`. Der Validator der Originalbelege wies den Off-Fall und den Gesamtlauf korrekt ab. Der Filter ordnete beim Befüllen dieses Eventfelds jeden Nicht-Strict-Wert pauschal `safe` zu.

## Akzeptanzkriterien

Das native direkte HTX-Entscheidungsevent meldet den genauen wirksamen Filtermodus Off, Safe oder Strict. Die vorhandene Off-Probe mit Originalbelegen akzeptiert den neuen Parent-Build und bindet weiterhin wirksame Konfiguration, natives Event, Clientbytes, Terminalzustand und Folgeanfrage. Strict-, Reject-, High-Limit- und MIME-Ausschluss-Kontrollen bleiben gültig; andere Profile und Gates bleiben unverändert.

## Implementierungsentscheidung und Begründung

Die drei deklarierten Phase-4-Modi werden beim Erzeugen des nativen Direktevents ausdrücklich abgebildet. Ein nicht gesetzter oder unbekannter Modus erhält kein Label, statt Safe zu behaupten. Nur Eventmetadaten ändern sich; Antwort- und Transportentscheidungen verbleiben in den bisherigen Zweigen.

## Geänderte Dateien

- `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`
- `connectors/haproxy/README.md` und `README.de.md`
- Dieser Change Record und sein englisches Gegenstück

## Ausgeführte Befehle

Der fehlgeschlagene native Hostlauf und das separate Wiederöffnen aller fünf Original-Receipts waren vor der Quelländerung abgeschlossen. `make check-haproxy-common-adoption`, `make check-haproxy-c-standard-wiring`, `make check-bilingual-docs` und `git diff --check` bestanden auf diesem Parent-Kandidaten mit explizitem Framework-Pfad. `make check-doc-links` wird getrennt erfasst. Native Kompilierung und Host-Retest werden in diesem Eintrag noch nicht behauptet.

## Security-Auswirkung

Falsche Metadaten konnten einen Off-Modus für einen Verbraucher als Safe erscheinen lassen. Der Patch stellt eine wahrheitsgemäße Modusmeldung her, ohne Regelwirkung, Audit-Fehler, Isolation, Schwärzung oder CI-Gates zu lockern.

## Runtime-Evidence

Vor dem Fix lieferte Off Client200/vollständige44Bytes/EOS und eine Folgeanfrage200/24Bytes/EOS bei wirksamem `phase4-mode off`, während das native P4-Event `safe` meldete; der Original-CLI-Validator wies diesen Widerspruch ab. Vier andere P4-Proben bestanden. Der alte Lauf und der unabhängige Cleanupbeleg liegen unter `runs/chat05-htx-h1-p4-hardened-host-20261202`. Ein frisches Hostresultat für diesen Parent-Commit steht noch aus.

## Bekannte Einschränkungen

Diese Änderung korrigiert das Label des nativen Direktevents. Sie belegt keinen kanonischen SPOP-P1–P4-Lifecycle und kein H2-Off-/Reject-Ergebnis.

## Verbleibende Risiken

Der finale Parent-SHA benötigt noch native Kompilierung, unabhängigen Review, revisionsgleichen Host-Retest sowie aktuelle CI- und SonarQubeCloud-Ergebnisse, falls er per PR geliefert wird.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige aktive Suite und der lokale manuelle Sonar-Scan werden nicht behauptet. Letzteren hat der Nutzer für diese Implementierung ausdrücklich ausgenommen; Cloud-Gates bleiben für die Lieferung bindend.

## Finaler Diff- und Review-Status

Der Diff ist auf das HAProxy-HTX-Eventlabel und die Begleitdokumentation beschränkt. Ein unabhängiger fokussierter Security-Review fand keine materielle Abschwächung; native Kompilierung und Host-Retest stehen noch aus.

## Vorbereitung der Master-Integration, 2026-12-03

Der PR-Zweig wurde ohne Umschreiben veröffentlichter Historie mit Parent-master `7c498c19b16e280bb7973491a25339b2e3f56f49` zusammengeführt. Git löste den Merge konfliktfrei. Der finale Produktdiff gegen diesen master bleibt auf den Eventlabel-Fix, das EN/DE-README-Paar von HAProxy und dieses Change-Record-Paar beschränkt; der aktuelle SPDX-Header von master bleibt erhalten. Der Framework-Gitlink bleibt beim unveränderten Master-Pin `3d7ac0666e924a1cb36118b3efa6a1e93e48c3be`.

Die repository-eigenen Prüfungen `check-haproxy-common-adoption`, `check-haproxy-c-standard-wiring`, `check-haproxy-htx-overlay`, `check-bilingual-docs`, `check-doc-links` und `git diff --check` wurden mit explizitem gepinntem Framework-Pfad erneut ausgeführt. Diese Prüfungen betreffen Quellverdrahtung und Dokumentation; ein neues Runtime-Ergebnis für den zusammengeführten Parent-Head wird nicht behauptet. Aktuelle CI, SonarQubeCloud Quality Gate und null neue offene Issues bleiben vor dem Merge von PR #488 erforderlich.

Die Vorbereitung wurde erneut aktualisiert, nachdem Parent-master durch Pin-PR #497 auf `5e2199dc84c2848bf05251307acdb6b2c4b9a441` vorgerückt war. Dieser zweite Vorwärts-Merge ist konfliktfrei und übernimmt dessen Framework-Pin `5e2dfc171db9b382b40ca764aff9ff19c7bcd256`, Workflow-Action-Projektionen und Project-Version-Lock. Der Produktdiff bleibt auf fünf Dateien beschränkt; lokale Quell-, Dokumentations- und Pin-Prüfungen verwenden genau diesen neuen Framework-Checkout. Ein neues natives Runtime-Ergebnis wird nicht behauptet.
