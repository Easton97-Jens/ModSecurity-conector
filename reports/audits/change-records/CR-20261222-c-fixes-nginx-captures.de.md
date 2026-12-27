# Change Record: CR-20261222-c-fixes-nginx-captures

**Sprache:** [English](CR-20261222-c-fixes-nginx-captures.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-c-fixes-nginx-captures |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `3e7f3cd32bb6f14128ba62a3bc4f94a7528e3ce4` |

## Motivation und Problemstellung

Das lokale Review zeigte veraltete Regelladefehler, Entscheidungsdaten mit zu kurzer Lebensdauer beim fehlgeschlagenen Transaktionsstart und eine überlange NGINX-Request-URI, die als interner Fehler gemeldet wurde. Der aktuelle Upstream-`master` enthält außerdem PR #460. Dessen Änderung erhält nummerierte Regex-Captures, die nach der Auswertung einer Transaktions-ID weiterverwendet werden.

Apache meldete ebenfalls einen internen Fehler, wenn sein Host eine URI oberhalb der Common-Metadatenkapazität annahm.

## Akzeptanzkriterien

- Ein Regelladefehler liefert eine aktuelle Diagnose. Backend-spezifische Fehler und Statistiken erfolgreicher Ladevorgänge bleiben verfügbar.
- Ein fehlgeschlagener nativer Transaktionsstart gibt die Transaktion frei und liefert eine Fehlerentscheidung mit dauerhaft gültigem Text. Eine reguläre native Entscheidung behält ihr Verhalten.
- NGINX akzeptiert die Kontroll-URI mit 16.383 Byte und liefert an der Common-Metadatengrenze für 16.384 Byte `414`. Das Event wird als `MSCONN_EVENT_PROTOCOL_ERROR` klassifiziert.
- Nummerierte Captures enthalten weiterhin den ursprünglichen Location-Treffer, nachdem die konfigurierte Transaktions-ID eine Regex-basierte Variable ausgewertet hat.
- Apache liefert an derselben URI-Grenze `414` und schreibt ein Protokollfehler-Event ohne die überlange URI.

## Implementierungsentscheidung und Begründung

Vor jedem Inline- und Datei-Backend-Aufruf wird die Fehlerausgabe initialisiert. `MSCONNECTOR_ERROR_RULE_LOAD_FAILED` greift, wenn das Backend ohne Fehlercode scheitert. Vor der Freigabe der fehlgeschlagenen Transaktion wird die native Entscheidung neu initialisiert. Für die Diagnose bleibt der ursprüngliche `msconnector_error` erhalten. Die URI-Längenprüfung an der kanonischen Metadatengrenze erhält die Reihenfolge vorheriger NGINX-Validierung und Interventionen.

PR #460 aus Upstream `a09a58221eff802d6afd61665fa248cc20a74152` wurde mit der Parent-Prüfung der Transaktions-ID übernommen. Die aktiven Regex-Offsets werden in einen Vektor voller Kapazität im Request-Pool kopiert. Anschließend wird der Capture-Zustand der Anfrage wiederhergestellt. [Upstream-PR #460](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/460)

Die entsprechende URI-Prüfung sitzt auch bei Apache an der Request-Metadatengrenze. Vor der Antwort `414` wird `MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL` erfasst. Das Event lässt die überlange URI weg und kennzeichnet die Kürzung, damit der typisierte Eintrag in die bestehende Ausgabe passt.

## Geänderte Dateien

- `common/src/rule_loader.c` und `common/runtime/msconnector_runtime_transaction.c`
- `connectors/nginx/src/ngx_http_modsecurity_access.c` und `connectors/nginx/src/ngx_http_modsecurity_module.c`
- `connectors/nginx/SOURCE_MAP.json`, `connectors/nginx/ORIGIN.md`, `connectors/nginx/ORIGIN.de.md`, `connectors/nginx/README.md` und `connectors/nginx/README.de.md`
- `CR-20261222-c-fixes-nginx-captures.md` und `CR-20261222-c-fixes-nginx-captures.de.md`
- `connectors/apache/src/mod_security3.c`, `connectors/apache/src/msc_filters.c`, `docs/connectors/apache.md` und `docs/connectors/apache.de.md`

## Ausgeführte Befehle

- `rtk make test-common-unit` bestand im normalen Build und mit ASan/UBSan gegen die Systembibliothek libModSecurity `3.0.14`.
- Der lokale C17-Test bestand unter ASan/UBSan. Er prüfte den Regellader und simulierte nach einer regulären Deny-Entscheidung einen Fehler der Event-Ausgabe. Freigegebener Speicher wurde bei der Prüfung nicht gelesen.
- Das Archiv für NGINX `1.31.11` entsprach der SHA-256-Prüfsumme des Frameworks. Der native Build mit `./configure` und `make` samt lokalem Modul war erfolgreich. `rtk make check-nginx-c-standards` bestand für C17, C23 und C2y.
- Die C++17-Include-Prüfung bestand für `msconnector/rule_loader.h` und zeigte den bestehenden Kompilierfehler bei `atomic_flag` in `msconnector_runtime.h`.
- `make check-doc-links` und die Change-Record-Strukturprüfung waren erfolgreich. `make check-bilingual-docs` bestand im Delivery-Worktree mit der exakt ausgecheckten Framework-Revision.
- `rtk make check-apache-c-standards` bestand für C17, C23 und C2y. `apxs -c` baute das Modul mit Apache `2.4.66` und libModSecurity `3.0.14`. Der isolierte H1-Test bestand bei Konfiguration, Grenzfällen, Folgeanfrage und Event-Prüfung.

## Security-Auswirkung

Die Common Runtime ersetzt Zeiger auf Speicher der nativen Transaktion vor deren Freigabe. Der Fehler beendet weiterhin den Vorgang, und die Diagnose bleibt verfügbar. Die Kapazität des URI-Speichers bleibt gleich. Die NGINX-Änderung erhält Routing-Ausdrücke mit nummerierten Captures. Die Bytes der Transaktions-ID durchlaufen weiterhin die bestehende Validierung.

Apache behandelt den Fehler an der Protokollgrenze und erfasst ihn, ohne die überlange URI in das JSONL-Event zu kopieren.

## Runtime-Evidence

Ein lokaler NGINX-`1.31.11`-Prozess mit libModSecurity `3.0.14` bestand den H1-Loopback-Test, nachdem der Host-Preflight `nobody:nogroup` und einen freien lokalen Port geprüft hatte. Sowohl die Anfrage mit Regex-Map als auch ihre Kontrolle lieferten die erwartete Datei und den Capture-Header. Die Längenfälle lieferten `200` beziehungsweise `414`. Die JSONL-Ausgabe enthielt ein Event `MSCONN_EVENT_PROTOCOL_ERROR` mit HTTP-Status `414`. Der NGINX-Master endete mit Status `0`.

Apache `2.4.66` mit libModSecurity `3.0.14` bestand den H1-Loopback-Test. Eine URI mit 16.383 Byte ergab `200`, 16.384 Byte ergaben `414`, und die reguläre Folgeanfrage ergab `200`. Die Ausgabe enthielt ein als gekürzt markiertes `MSCONN_EVENT_PROTOCOL_ERROR` mit Status `414` und leerer URI. Der Master endete mit Status `0`.

## Bekannte Einschränkungen

Die Ergebnisse gelten für die ausgewählten lokalen C-Änderungen und den H1-Test. Der Build nutzte die Systembibliothek, während das Framework libModSecurity `3.0.18` pinnt. Die Upstream-Übernahme umfasst PR #460.

## Verbleibende Risiken

Upstream-PR #462 und der weitergehende Befund zur Engine-Lebensdauer erfordern eine separate Prüfung am Parent-Verhalten. Der Diagnose-Lauf liefert keine Freigabe des gepinnten Deployment-Profils.

Das anschließende Quellreview fand eigene URI-Fehlerpfade in HAProxy HTX und gepatchtem lighttpd. HAProxy behandelt das Snapshot-Limit von 8.192 Byte als technischen Fehler `503`. Die von lighttpd verwendete Common Runtime ordnet überlange Request-Metadaten ihrem konfigurierten Fehlerstatus zu. Diese Zuordnungen bleiben Folgearbeiten ohne Host-Nachweis in dieser Änderung.

## Nicht ausgeführte Prüfungen mit Begründung

H2/H3-Laufzeit, die vollständige Connector-Matrix, die Integration mit gepinntem libModSecurity `3.0.18` und Remote-CI/SonarCloud lagen außerhalb dieses fokussierten lokalen Laufs.

## Finaler Diff- und Review-Status

Die Änderungen sind auf dem Parent-Branch `codex/c-fixes-nginx-captures-20261222` für einen Draft-PR vorbereitet. Die NGINX-Herkunftsdatei und die zweisprachige Dokumentation enthalten die Referenz auf Upstream-PR #460.
