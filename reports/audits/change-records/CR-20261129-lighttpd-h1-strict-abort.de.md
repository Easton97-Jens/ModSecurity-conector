# Change Record: CR-20261129-lighttpd-h1-strict-abort

**Sprache:** [English](CR-20261129-lighttpd-h1-strict-abort.md) | Deutsch



## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-lighttpd-h1-strict-abort |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `6e4b4791e84070e3c4b44bee4a6161450387b46f` |

## Motivation und Problemstellung

Der bisherige gepatchte Strict-Zweig nach dem Commit setzte ohne ausgeführten Clientabbruch fort. Der ausgewählte H1-Pfad benötigt nach Response-Commit eine echte Transportaktion.

## Akzeptanzkriterien

Passenden gepatchten Host und Modul bauen und laden; Deny vor dem Commit erhalten; nach synchronisiertem committed Präfix muss Strict eine unvollständige Response mit gesunder Folgeanfrage erzeugen. Safe muss die Auslieferung mit wahrheitsgemäßem Hostereignis erhalten. Die vollständige kanonische Stock- und Patched-Abnahme bleibt offen.

## Implementierungsentscheidung und Begründung

Das Capability-Manifest beschreibt die betroffenen H1/P4-Quellenmechanismen als `implemented_not_asserted` und nennt historische begrenzte Diagnosen sowie die offene kanonische Abnahme ausdrücklich. Es kennzeichnet sie nicht als unterstützt oder verifiziert.

`http_chunk_msconnector_abort_response()` verwirft ungesendete Ausgabe, erhält Sendezähler und verwendet natives Backendfehler-Cleanup. Headercommit über `bytes_out > 0` erkennen, `abort_connection` erfassen und Reset-Commit-State-Synchronisierung nach abgeschlossenem P4 vermeiden. Strict benötigt `response_body_mode=streaming`. Der neue Export verlangt gemeinsamen Neubau von Host und Modul; das ABI-Strukturlayout bleibt v2.

## Geänderte Dateien

- `connectors/lighttpd/patches/0001-lighttpd-msconnector-stream-hooks.patch`
- `connectors/lighttpd/module/mod_msconnector.c`
- `connectors/profile_registry.c`
- `connectors/lighttpd/capabilities.json`
- `connectors/lighttpd/build/build_patched_core.sh`
- `connectors/lighttpd/build/build_patched_host.sh`
- `connectors/lighttpd/README.md`
- `connectors/lighttpd/README.de.md`
- `docs/connectors/lighttpd.md`
- `docs/connectors/lighttpd.de.md`

Dieses EN/DE-Change-Record-Paar dokumentiert die Änderung. Generierte Evidence wurde nicht bearbeitet.

## Ausgeführte Befehle

Die Vorbereitung auf aktueller Basis wiederholte den C17/-Werror-Stock-Build, Patch-Dry-Run/-Anwendung, frischen gepatchten Core-/Modulbuild, Hostkonfigurationsprüfung mit exakt gepinntem Framework, Sprach-/Pfad-/Linkprüfungen und Change-Record-Struktur erfolgreich. Die native Metadaten-Driftprüfung bestand. Die erste Capability-Prüfung lehnte die nun korrekten implemented_not_asserted-Zustände ab, weil die Framework-Hostmodelltabelle noch not_implemented verlangte; der aktualisierte getrennte Framework-Kandidat bestand anschließend die native Capability-Prüfung (sechs Connectoren, 60 Capabilities). Der Parent-Pin bleibt in dieser Vorbereitungsphase unverändert. Die govulncheck-Provisionierung meldete erneut ihre bestehende Modul-Prüfsummenabweichung; ein Security-Tool-Pass wird nicht behauptet.

Der Kandidat wurde von seiner ursprünglichen Basis `0c2698a2f75993510be85403827524f3d1958b77` auf die oben genannte aktuelle Delivery-Basis übertragen. Die neueren Master-Commits überschneiden sich nicht mit diesen Änderungspfaden. Der Framework-Pin bleibt bis zur getrennten Framework-Delivery auf `987cd75434a7fd46d18b5140cc35e45ec36a57c7`. Historische Runtime-Belege unten behalten ihre ursprüngliche Quellenzusammensetzung und qualifizieren diese neue Basis nicht.

`make -C connectors/lighttpd check-lighttpd-core-patch check-lighttpd-patched-host` bestand mit ausdrücklichen Framework-, Source-, SDK- und Candidate3-/Candidate4-Buildroots. Patchanwendung, nativer Host-/Modulbuild und Konfigurationsprüfungen bestanden. Eine tasklokale Python-H1-Diagnose lief unter `www-data`. Die Change-Record-Vorlage wurde mit `ci/tools/new-change-record.py` erstellt; Archivstrukturprüfung und `git diff --check` bestanden. `make check-bilingual-docs check-doc-links` bestand mit materialisiertem, exakt gepinntem Framework-Submodul im isolierten Klon.

## Security-Auswirkung

Strict H1 stoppt wartende Response-Daten nach spätem Regel-Deny. Bereits ausgelieferte Bytes können nicht zurückgenommen werden. Natives Reject und technische/API-/Auditfehler bleiben getrennt. Privilegien, Authentifizierung, Namespace-Kontrollen und Validierungsgates wurden nicht geändert. Der Nutzer erlaubte ausdrücklich die Fortsetzung ohne den blockierten Sonar-Hook für diese Aufgabe; ein neuer Secrets-Pass wird nicht behauptet.

## Runtime-Evidence

Frische begrenzte Diagnosen auf Delivery-Basis 6e4b4791 mit geändertem Kandidatenquellbaum und Framework 987cd754 wiederholten echten Stock-Host und frisch gebauten Sidecar unter UID/GID 33: beide Modi bestanden P1–P3 403, P4 200 mit 15/15 Bytes und Folgeanfrage 200/20; Safe erfasste log_only, Strict abort_connection. Der frische gepatchte Host mit Modul wiederholte Safe 49/49, Strict 21/49 bis EOF, Präfix vor Tail, natives Reject 65535/65537 in beiden Modi und Folgeanfrage 200/28. Gleichkontextige native Preflights bestanden; Cleanup stoppte alle Taskhosts und entfernte den Stock-Spool. Belege mit Quellen-/Binaryhashes liegen im externen Lauf lighttpd-delivery-20261129/parent-agent. Dies sind begrenzte Diagnosen mit canonical_qualification=false ohne Stock-Betreiberattestierung.

Begrenzte synthetische Loopback-H1-Diagnose, keine kanonische Abnahme: Candidate3 lieferte P1–P3 und kompaktes P4-Deny `403`, Allow/Folgeanfrage `200`; spätes Safe `200` mit 49/49 deklarierten Bytes, spätes Strict `200` mit 21/49 Bytes und anschließendem EOF. Der Präfix erreichte den Client vor Freigabe des Upstream-Tails. Candidate3-Strict-Ereignisse erfassten Regel `1100301`, `abort_connection` und 49 inspizierte Bytes; sein Hostlog enthielt kein `phase_sequence` mehr. Candidate2-Safe-Ereignisse erfassten `log_only`. Frühes Upstream-EOF lieferte getrennt 21/49 Bytes mit `upstream_disconnect`. Direkte Stock-Sidecar-Diagnosen beobachteten vollständige feste-CL-Auslieferung in Safe und Strict. Eine separate begrenzte Diagnose mit echtem Stock-Lighttpd-1.4.85-Host und frischem Sidecar unter UID/GID 33 zeigte P1–P3-Deny (403), P4 Safe und Strict mit 200 und 15/15 deklarierten Bytes bis EOF sowie eine gesunde 200-Folgeanfrage. Das Backend-Accesslog enthält nur P3, P4 und die Folgeanfrage. Das Strict-P4-Hostereignis war `abort_connection`, Safe erfasste `log_only`. Dieser Lauf ist ausdrücklich keine betreiberattestierte kanonische Abnahme.

Candidate4-Build und Hostprüfungen bestanden ebenfalls. Sein begrenzter synchronisierter H1-Limitfall setzte ausdrücklich `SecResponseBodyLimit 65536` und `SecResponseBodyLimitAction Reject`: Safe und Strict lieferten den bereits committed `200`-Präfix, stoppten nach 65535/65537 deklarierten Bytes mit EOF und bedienten eine gesunde `200`-Folgeanfrage. Der Clientpräfix lag vor der Freigabe des Upstream-Tails. Korrelierte Engine-`body_limit`-Deny- und Host-`body_limit`-`abort_connection`-Ereignisse erfassten `connection_aborted=true`. Ein `phase_sequence`-Fehler trat nicht auf. Das Modul verwendet denselben H1-Stopp nun für committed natives Reject in jedem Modus, statt den Deny-Pfad vor Commit aufzurufen. Dies bleibt synthetische Diagnoseevidenz.

## Bekannte Einschränkungen

HTTP/2, gzip/br, ungeprüfte File-/Zero-Copy-Pfade und Short-Write-Fault-Injection sind nicht abgenommen. Stock-Strict mit fester CL kann alle deklarierten Bytes vor seinem EOS-Shutdown ausliefern. Der kanonische gepatchte Framework-Lifecycle benötigt weiterhin eine zugelassene Ausführung. Der offizielle Stock-Echt-Host-Runner verlangt eine unabhängige Betreiber-Artefaktattestierung; die begrenzte Diagnose mit echtem Host erfüllt dieses Gate nicht.

## Verbleibende Risiken

Eine begrenzte native Diagnose belegt nicht jedes Host-/Protokollverhalten. Der lokale libmodsecurity-Merge von `SecResponseBodyMimeTypesClear` und folgendem `SecResponseBodyMimeType text/plain` in einem Ladevorgang verwarf die MIME-Auswahl; die Diagnose ließ Clear weg und prüfte P4-Ausführung. Wirksame MIME- und Limitkonfiguration müssen bei weiteren Läufen geprüft werden.

## Nicht ausgeführte Prüfungen mit Begründung

Der vollständige kanonische Lifecycle erzeugte vor dem 220-Sekunden-Timeout während der SDK-Bereitstellung kein Testergebnis. Stock-Host und Sidecar bestanden den nativen Preflight im selben Kontext unter UID/GID 33. Die unabhängige Betreiberattestierung für den offiziellen Stock-Runner steht aus; auch der kanonische gepatchte Namespace-Launcher bleibt nicht zugelassen. Hosted CI, Current-Head-Sonar-Quality-Gate und Deliveryprüfungen liefen nicht; für diese Änderung existiert kein PR.

## Finaler Diff- und Review-Status

Der Kandidatendiff wurde in einem isolierten Parent-Taskbranch geprüft; statischer Review fand keinen konkreten neuen Defekt im H1-Helper-/Resetpfad. Taskbranch-Publikation und folgende Abhängigkeitspin-Delivery werden getrennt dokumentiert. Dieser Record behauptet keine kanonische Abnahme, PR-Quality-Gate oder Masterintegration.
