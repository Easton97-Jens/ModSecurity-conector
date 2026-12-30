# Ausführungsroadmap der Rust-Migration

**Sprache:** [English](RUST_MIGRATION_EXECUTION_PLAN.md) | Deutsch

Aktualisiert am 2026-12-29. **Die Gesamtmigration bleibt unvollständig.** Diese
versionierte Roadmap ersetzt unbelegte Abschluss-/Abhängigkeitsbehauptungen der
übernommenen Checkliste vom 2026-12-21. Der detaillierte Ausführungsvertrag bleibt
lokal; aktuelle Nachweise stehen im [Change Record](reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

## Ziel und Grenzen

Alle projekteigenen C-/C++-/Go-Implementierungen der neun Profile, gemeinsamen
Runtime, Verwaltungswerkzeuge und des separaten Frameworks durch gleichwertiges
Rust ersetzen. Externe libModSecurity sowie unveränderte Drittanbieterhosts/-
bibliotheken behalten ihre Sprache. Engine-Zugriffe erfolgen ausschließlich über
`modsecurity-rs`. Generierte ABI-Deklarationen sind zulässig. Referenzen bis zur
vollständigen Abnahme des jeweiligen Rust-Ersatzes erhalten; ein Build genügt
nicht zum Entfernen.
Der Nutzer hat HAProxy SPOP/SPOA am 2026-12-29 ausdrücklich entfernt; HAProxy
HTX bleibt das einzige HAProxy-Profil. Der Entfall ändert den Umfang und ist
keine bestandene Profilabnahme.

Sicherheitskontrollen, Verhalten, Tests, CI und Benutzeränderungen erhalten.
Sicheres Rust außerhalb geprüfter FFI-Grenzen, eindeutigen Besitz, geordnete
P1-P5 je Transaktion und begrenzte Ressourcen verwenden. C-Befunde ausschließlich
in der ignorierten lokalen Datei halten. Zwischenstände nur in Entwurfs-PRs mit
Ziel `rust` veröffentlichen; Merge und Master-Integration benötigen eigene
Autorisierung.

## Nachweisbezogener Reifegrad

Die Tabelle erhält den früheren Profilzwischenstand; damalige abgewiesene oder
nicht implementierte Grenzen sind historisch. Aktuelle Quellen und begrenzte
Fortschritte stehen im jeweiligen Crate-Leitfaden und Change Record. Die HAProxy-
Zeile berücksichtigt den HTX-only-Umfang. Keine Zeile ist eine vollständige
Protokoll-/Produktionsfreigabe.

| Profil | Zwischenstand | Nachweisgrenze und verbleibende Arbeit |
| --- | --- | --- |
| Apache nativ | PARTIALLY_IMPLEMENTED | Echtes Modul, APR-Pools/Replay/Filter und begrenztes Prefork-H1 geprüft. Directory/Location und Worker/Event werden noch abgewiesen; vollständige Abnahme offen. |
| NGINX nativ | FUNCTIONALLY_INTEGRATED | Echtes DSO, Konfiguration, asynchroner Body, P1-P5/Pools/Worker und begrenzte H1-Nachweise. Vollständige Versions-/Protokoll-/Fehler-/Limit-/Differential-/Lastabnahme offen. |
| HAProxy HTX | PARTIALLY_IMPLEMENTED | Nativer HTX-Filter mit direkter Engine und begrenzte frühere HTTP/1-Nachweise vorhanden. Die HTX-only-Quelländerung benötigt frische Build-/Hostprüfung; vollständige Betriebs-/Protokoll-/Worker-Abnahme bleibt offen. |
| Envoy ext_proc | COMPILED | Rust-gRPC-Dienst-/Engine-Tests; vollständige frische Envoy-Abnahme offen. |
| Envoy ext_authz | COMPILED | gRPC-Autorisierungs-/Composite-Komponenten; gemeinsame HTTP-Verwaltung und volle Host-Parität offen. |
| Traefik native UDS | PARTIALLY_IMPLEMENTED | Rust-MSE1-Engine-Dienst kompiliert; Go-Middleware-Ersatz und Host-Qualifikation offen. |
| Traefik forwardAuth | PARTIALLY_IMPLEMENTED | Gemeinsame Autorisierungs-/Parser-/Transport-Komponenten vorhanden; vollständige Host-Middleware-/Response-Integration offen. |
| lighttpd patched | PARTIALLY_IMPLEMENTED | Mapping kompiliert; echtes natives Plugin offen. |
| lighttpd stock | PARTIALLY_IMPLEMENTED | Gemeinsame Runtime/CLI, privater Request-Spool, fortlaufende Response/beobachtete Schreibvorgänge und Receipts bestehen begrenzte Programm-/SDK-Prüfungen; volle Host-Parität offen. |

## Implementierte Pakete und nächste Meilensteine

- Gemeinsame Runtime: besessene Konfiguration, nativer Engine-Besitz, geordnete
  Phasen, Streaming/EOS, Response-Commitment, Engine-/beobachtete Host-Ausgänge,
  Cancel/Fail/Timeout, Logging, Finalisierung und Snapshots. Breite Fehler-/
  Differential- und Mutationsqualifikation offen.
- E2e/E3: lebende begrenzte Companion-Registry, einmalige Leases, Ablauf und
  Cleanup-Reservierungen, MRC1-Verbindung/-Listener und private IPC. Übernahme in
  alle Dienste, vollständige Protokoll-Differential-/Fehlerabnahme und Controller-
  Integration offen.
- E4: Autorisierungspipeline, byteerhaltender HTTP-Parser, deadline-begrenzte TCP-
  Verarbeitung und Loopback-Zulassung. Controller/CLI, echtes Private-Binding-
  Backend, begrenzte Worker und vollständige Dienstübernahme offen.
- NGINX: verbleibende Abnahmedimensionen des [Crate-Leitfadens](modsecurity-connectors/nginx/README.de.md)
  abschließen. Quell-/Build-ABI-Stände trennen. Bei Apache bleiben Verzeichnis-/MPM-Abnahme offen; HAProxy HTX und lighttpd nativ bleiben getrennt.
- Traefik: tatsächliche Rust-WASM-Host-Kommunikation/Bodies prüfen, eigene Go-
  Adapter ersetzen und externe native Engine erhalten. Native Envoy-Dynamic-
  Module bleiben separate Experimente neben erforderlichen gRPC-Profilen.
- Parallelität: threadgebundene native Handles und prozessweiten RwLock erhalten.
  NGINX nutzt Host-Worker; externe Dienste benötigen konfigurierbare begrenzte
  Engine-Worker, Zulassung/Queues, Backpressure, Überlastschutz, Drain und Reload.
- Framework: Root-Workspace-Erkennung und echte inventargebundene Receipts sind
  implementiert. Native Host-Nachweise bleiben vom Standardinventar getrennt.
  Eigene C-/Go-Helfer, Verwaltung/Paketierung/Deployment und CI fertig migrieren.
  Separat liefern; Parent-Gitlink nur über eigenen Workflow aktualisieren.
- Abhängigkeiten: konkrete Bedarfe gemäß ADR-005/006/007 auswählen. Unbenutzte
  thiserror-/num_enum-Deklarationen wurden entfernt; ein Katalogeintrag ist keine
  implementierte Integration. Offene Versions-/Lizenz-/MSRV-/Advisory-/API-/
  Ressourcenevaluierung und relevante QA-Werkzeuge vervollständigen.

## Prüfung und Abschlusskriterien

Repository-eigenes `make test-rust` mit externem `OUTPUT_ROOT`, ausgewähltem
vorhandenem SDK und strengem Clippy verwenden. Backend-Trennung samt negativen
Kombinationen, MSRV 1.90 und Stable, finale ELF-/Loader-Pfade, Dokumentation und
alle erforderlichen Features prüfen. Nötige Host-FFI nur gegen passende Quellen/
generierte Header bauen; tatsächliches Laden und Laufzeitverhalten belegen.

Zum Abschluss gehören alle neun echten Host-Profile, anwendbares H1/H2/H3,
geordnete Phasen, Payload-/Limit-/Redirect-Verhalten, Fehler, Cancel/Timeout,
Audit, Reload, Shutdown und Cleanup. Erhaltene C-/Go-Differentialvergleiche,
relevante Fuzz-/Property-/Mutations-/Sanitizer-Tests, reproduzierbare Last-/Worker-/
Ressourcen-/Latenzmessungen sowie offene CI-/Framework-Migration abschließen.
Kein aktiver Build darf von alten eigenen Implementierungen abhängen. Dokumentation
und erfolgreich gepushte Zwischenstände müssen dem genauen geprüften Stand
entsprechen. Ein Build, Zwischen-PR oder einzelne Welle erfüllt das Gesamtziel
nicht.

Aktuelles SDK ist das unveränderte offizielle GitHub-Release libModSecurity
v3.0.19; das API-Minimum bleibt 3.0.18. Die ursprünglichen Quellinventare enthalten
weiter 133 Parent- und 146 Framework-C-/C++-/Go-Pfade zur Klassifikation und
Paritätsverfolgung. Diese Restarbeit wird nicht als abgeschlossen ausgegeben.

Apache: Der [Crate-Leitfaden](modsecurity-connectors/apache/README.de.md) hält das native Prefork-Paket und die offenen MPM-/Scope-Grenzen fest. Aktuelles explizites SDK ist httpd 2.4.72 mit APR 1.7.6, APR-util 1.6.6, PCRE2 10.50 und Expat 2.11.0. Der Versionsabgleich erfasste 20 Host-/SDK-Einträge, 217 Rust-Namen, sechs Python-Namen, 15 Go-Namen und 33 CI-Einträge. Verfügbarkeit ist keine getestete Upgrade-Freigabe; MRTS-Metadaten waren nicht abrufbar, Sonar war ausgenommen.
