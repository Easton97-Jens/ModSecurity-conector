# Change Record: CR-20261222-rust-runtime-native-backends

**Sprache:** [English](CR-20261222-rust-runtime-native-backends.md) | Deutsch

Zwischenstand für den vom Nutzer verlangten Draft-PR mit Ziel `rust`; die vollständige Rust-Migration bleibt offen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-rust-runtime-native-backends |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `27fc0e59ffa14042a0fc8eac0930459797af3252` |

## Motivation und Problemstellung

Den gemeinsamen Runtime-Response-Lebenszyklus vervollständigen und ungenutzte Registry-Platzhalter durch den Besitz lebender nativer Transaktionen ersetzen. Backend-Auswahl und finales SDK-Linken explizit halten. Dies ist ein Migrationspaket, keine Abnahme aller zehn Host-Profile.

## Akzeptanzkriterien

Geordnete P3/P4/EOS-Verarbeitung, monotone Commit-Zustände, getrennte Engine-/Host-Ergebnisse, begrenzte Companion-Zulassung, einmaliger Claim, Ablauf und einmaliges Cleanup müssen beobachtbar sein. Native und Mock-Builds bleiben getrennt. Echte Allow-/P1–P4-Entscheidungen müssen zur erhaltenen C-Referenz passen. Workspace-/Host-Prüfungen bleiben eigene Kriterien.

## Implementierungsentscheidung und Begründung

Bestehende generische Core-Runtime und NativeOps verwenden. Beanspruchte Transaktionen gehen an RAII-Sitzungen; Kapazität bleibt bis nach nativem Cleanup außerhalb des Mutex reserviert. MRC1 und HTTP-Autorisierung verwenden dieselben Live-Leases und sichere gemeinsame Deadline-I/O. URI-/Host-/Versionsbytes durch Parser, Mapper, Contract, Events und FFI erhalten. Loopback-Zulassung begrenzen und Antwortbesitz bis zum vollständigen Schreiben halten. OS-Zufall, zeroize und subtle nutzen. SDK-Pfade als Cargo-Metadaten weiterreichen und finale Artefakte verlinken. Referenzen für Host-Parität erhalten.

## Geänderte Dateien

Core-Runtime/Response/Registry, Rohmetadatensichten, HTTP-Parser/TCP/Listener und gemeinsame Socket-I/O; NativeOps und native Integrationstests; FFI-Backend-/Build-Metadaten und gelöschte temporäre C-Strings; gemeinsame Buildunterstützung; Rust-Testrunner; MSRV-Pin/Lockfile; Envoy-Antwortbesitz und begrenzte Clippy-Korrekturen; zweisprachige Architektur-/Connector-/ADR-Dokumentation. Framework-Workspace-Erkennung ist eine separate Repository-Änderung. MRTS und Parent-Gitlink sind unverändert. Lokale C-Befund- und Mapping-Dateien werden ignoriert.

## Ausgeführte Befehle

Laufwurzel: `/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222`; exakte Befehle/Umgebung/Exit-Codes in validation.jsonl und nummerierten Logs. Vollständiges make test-rust bestand Build, fünf finale Dienst-Linkage-Prüfungen, 585 Tests (0 failed/ignored) und Docs mit Warnungen als Fehler; danach Apache-/NGINX-Gerüst-Clippy fehlgeschlagen (135, Exit 2). Alle acht Dienst-/Core-/FFI-Crates bestanden striktes All-Targets-Clippy unter Stable und Rust 1.90 (133/134). Neun native Runtime-/MRC1-/HTTP-Tests bestanden (136). C-/Rust-Vergleich: fünf gleiche Runtime-Fälle (137), zusätzlich 290 gleiche HTTP-Head-/Metadatenfälle (139). Separate Mock-Gates bestanden (140). Aktueller cargo-audit mit deny warnings ohne bekannte Schwachstellen/Warnungen (138). Breite Response-/Registry-Mutation behält 39 übersehene Fälle (047); Cleanup erkannte 10/10 (078). Deadline-Mutation mit allen Core-Tests: 9 erkannt, 1 nicht baubar, 1 Timeout (127); deterministische Clock-/Poll-Tests erkennen alle 10 baubaren Mutationen, 1 nicht baubar (132). Keine vollständige Migration oder Host-Abnahme abgeleitet.

## Security-Auswirkung

Core verbietet eigenes unsafe. FFI-RwLock und native Versionsverweigerung erhalten; keine unbelegten Send/Sync-Zusicherungen. Der aktuelle Nutzer verlangt ausdrücklich den Upload des gesamten Rust-Code-/Dokumentationsstands. C-Befunde bleiben ausschließlich in der ignorierten lokalen Datei; Rohbefunde und sensible Logs werden nicht aufgenommen.

## Runtime-Evidence

Das SDK ist das per SHA-256 geprüfte Release libModSecurity 3.0.18. Native Bibliothekstests prüfen echte Regelentscheidungen und Cleanup. C-Referenz: `f6804b6f6ac5c472fcde09735faa4cbafbc8a87d`; ihre Runtime-C-Datei ist bytegleich mit der erhaltenen Runtime dieses Branches. Verglichen wurden Entscheidung, Status, Regel-ID, Body-Zähler und finales Cleanup. Keine neue native Host-Abnahme wird beansprucht.

## Bekannte Einschränkungen

Vollständige MRC1-Differential-/Fehlerprüfung und Dienstübernahme, HTTP-Controller/CLI/Private-Binding-Implementierung, begrenzte Worker, native Host-ABIs, Traefik-Go-Ersatz, Framework-/CI-Anpassung und Abnahme aller Profile bleiben offen. HTTP-Parser, TCP-Verarbeitung und Listener-Zulassung sind implementierte Komponenten, kein fertiger Server. Byte-Parität weiterer Felder/Protokolle bleibt zu prüfen. Die Basis entfernte bereits Common-C-Header/-Quellen; exakte Referenz bleibt extern erhalten.

## Verbleibende Risiken

Bestehende native Host-Gerüste und Send/Sync-Zusicherungen von LoadedEngine benötigen weiterhin Prüfung. Bibliothekstest, ELF-Laufzeitpfad oder kompilierte DSO belegen weder natives Modulladen noch alle Protokolle, späte Host-Aktionen oder Produktionsreife.

## Nicht ausgeführte Prüfungen mit Begründung

Profilübergreifende Host-/Protokoll-/Differential-, Fuzz-, Last-, Sanitizer-, Release- und GitHub-Prüfung bleiben unvollständig. Mutationsläufe sind mit übersehenen Fällen und begrenztem Umfang dokumentiert. Lokales Sonar setzte der aktuelle Nutzer aus; CI-Gates bleiben aktiv. Aktuelle Change-Record-Archivprüfung bestanden (156). Zweisprachigkeitsprüfung scheitert weiter an zwei geerbten Root-Dokumenten ohne deutsche Begleiter (153); frühere Linkprüfung scheiterte am geerbten Report-Verzeichnislink in connectors/README.de.md (150). Der Link wurde in beiden Sprachen korrigiert und die Linkprüfung bestand (176). Die zwei geerbten Begleiter-Lücken bleiben offen; der Draft-PR ist nicht vollständig qualifiziert.

## Finaler Diff- und Review-Status

Snapshot im isolierten Worktree auf `codex/rust-migration-20261222` für einen Draft-PR mit Ziel `rust` vorbereitet. Kein Merge ist autorisiert. Die ausgewählte öffentliche Rewrite-Basis weicht von `rust` ab, einschließlich älterer Entfernungen; Basisabgleich und vollständige Abnahme bleiben vor Integration erforderlich. Parent und Framework werden getrennt geliefert, ohne Parent-Gitlink-Änderung. Der lokale Ausführungsplan erfasst sämtliche offenen Anforderungen des Gesamtauftrags.

Der Nutzer verlangt die neueste offizielle GitHub-Engine. Die Fortsetzung pinnt
SDK 3.0.19 und Archiv-SHA-256
`4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81`.
Unverändertes Upstream-configure/build/install bestanden (160). Der Wrapper meldet
3.0.19 zur Laufzeit; 39 deklarierte FFI-Symbole werden exportiert. Dreißig FFI-/
Runtime-Tests bestanden (162); fünf direkte C-/Rust-Fälle mit identischem SDK
stimmten überein (164). Vollständiges make bestand erneut 585 Tests, finale
Loaderprüfungen, Build/fmt/docs, bleibt aber Exit 2 wegen bestehender Apache-/
NGINX-Gerüste (163). Alle acht Dienst-/Core-/FFI-Crates bestanden mit diesem SDK
striktes Clippy unter Stable und Rust 1.90 (169/170). CI-Engine-Pin und Push-Trigger
erfassen nun die verlangte Rust-Arbeit; kein Gate und keine Berechtigung wurden
abgeschwächt. API-Mindestgrenze 3.0.18 ist vom Validierungs-SDK 3.0.19 getrennt.
