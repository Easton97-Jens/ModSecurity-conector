# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Aktives Ziel und Befugnisse

Stand2026-12-22 UTC. Vollständige Migration des projekteigenen C/C++/Go-Codes
auf Rust über alle zehn Profile und das separate Framework. **Gesamtziel offen.**
Externe libModSecurity bleibt unverändert und ausschließlich über modsecurity-rs
angebunden. Referenzen erst nach vollständiger passender Abnahme entfernen.
Normale Zwischencommits/Pushes und Entwurfs-PRs mit Ziel rust sind autorisiert;
kein Merge, Force-Push oder master-Eingriff. C-Befunde gehören nur in die
ignorierte lokale0600-Datei. Lokales Sonar ist ausgenommen, unabhängige CI bleibt.
Keine Subagenten sind aktiv oder beauftragt.

## Checkouts und Lieferung

Originalcheckout bleibt mit Benutzeränderungen auf rust. Isolierter Worktree:
`/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`, Branch
`codex/rust-migration-20261222`, Rewrite-Basis
`27fc0e59ffa14042a0fc8eac0930459797af3252`.
[Parent-Entwurfs-PR580](https://github.com/Easton97-Jens/ModSecurity-conector/pull/580)
hat Ziel rust. Vorheriger veröffentlichter NGINX-Stand6cf4ae2c hatte grüne CI;
die Apache-Fortsetzung wird im selben PR geliefert. Tatsächliche Git-/PR-Heads
und privaten Lieferledger vor Fortsetzung abgleichen.

Framework ist ein eigenes Repository unter modules/ModSecurity-test-Framework,
Branch codex/rust-workspace-support-20261222, Basis
`1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3`.
[Framework-Entwurfs-PR307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307)
hat ebenfalls Ziel rust. Vorheriger Standcdb3fc81 hatte grüne lint-/test-common-CI.
Parent-Gitlink und Revisionspins bleiben gleich; schmutziges Submodul nicht
stagen. Spätere Einbindung ausschließlich über Update-submodules. MRTS bleibt
uninitialisiert und schreibgeschützt. Zielbranch-Abgleich bleibt vor Integration
nötig; Veröffentlichung erteilt keine Merge-Befugnis.

## Aktuelle Implementierung

- Stable1.100.1, tasklokales MSRV1.90.0, externe Builds/Caches/Toolchains.
  Unverändertes offizielles GitHub-SDK libModSecurity3.0.19, Commit
  3e7c72a5da28805b9b39b1f08da86eebe4b48aa1, Archiv-SHA256
  4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81.
  Wrapper meldet3.0.19;39 Symbole und finale Service-Verlinkung geprüft.
  API-Minimum3.0.18; System3.0.14 unverändert und abgewiesen.
- Core verbietet unsafe: besessene Konfiguration, geordnete Request-/Response-
  Phasen, EOS/Commit, getrennte Engine-/Host-Ausgänge, Cancel/Fail/Timeout,
  P5/Finalisierung/Snapshots und begrenzte lebende Companion-Leases. Kapazität
  bleibt bis zum Cleanup außerhalb des Registry-Mutex reserviert.
- MRC1-Listener/Verbindungen und Autorisierungs-/HTTP-/TCP-/Loopback-Komponenten
  sind implementiert. E4-Controller/CLI, tatsächliches Private-Binding-Backend,
  begrenzte Worker, vollständige Dienstübernahme/Fehler-/Differentialabnahme offen.
  Fünf Service-ELFs sind kein All-Host-PASS; Traefik-Go bleibt vorhanden.
- NativeOps verbietet unsafe, LoadedEngine hat keine ungeprüften Send-/Sync-
  Zusagen. Compile-fail-Doctests erhalten Threadbindung. Rc/Weak teilt nur auf
  dem Besitzerthread mit getrennten Regelsätzen; Engine-Cleanup endet vor der
  letzten Prozessreservierung. FFI-RwLock bleibt bestehen.
- NGINX: echte ABI-/Exporttabellen, Direktiven/Merge, private Master-Vorbereitung,
  Worker-/Reload-Lifecycle, Pool-/self_cell-Requests, asynchrone Bodies,
  Header-/Body-/Logfilter und P1–P5/Cleanup. Speicherbytes werden geliehen,
  bestehende Datei-FDs dupliziert und begrenzt/gelöscht gelesen.
- NGINX Phase4Off erhält Body-Inspektion; Safe nutzt die exakte abgeschlossene,
  committed Regelentscheidung und erfasst Fortsetzung ohne neue Phasen.
  Strict-Trunkierung ist geprüft, vollständige Transportmetadaten offen.
  Synchrone Budgets gelten nach Rückkehr, nicht als harte Unterbrechung.
- Offizielles ngx0.5.1 und nginx-sys-Commit
  1070e741708843c0b1c8fa740df7abf4e0c89e3f mit bindgen 0.73.2 bilden das
  kanonische1.31.8-Layout ab. ABI-Targets sind getrennt, Vendored-NGINX1.30.4;
  self_cell 1.3.0 vermeidet Lifetime-Transmute und geleakte Engine.
- Apache: echter security3_module-Deskriptor mit erhaltenem IfModule-Bezeichner,
  APXS-/APR-Bindings, Server-/VHost-Policies, private Master-Vorbereitung,
  Prefork-/APR-Request-Besitz, Body-Spool/Replay und progressive P3/P4-Filter.
  P1 beginnt wie der Referenzpfad in Fixups. Directory/Location und Worker/Event
  werden bis zu ihren Ports ausdrücklich abgewiesen. Vollständige Parität offen.
- Apache-SDK: unverändertes offizielles httpd 2.4.72, APR 1.7.6, APR-util 1.6.6,
  PCRE2 10.50 und Expat 2.11.0, vor externem Build digestgeprüft (248).
  Rein transportbezogene Host-Ausgänge erhalten ausdrücklich Status0; ein
  vorbereiteter Status beweist keine übertragene Statuszeile.
- Framework: Root-/Legacy-Erkennung, nextest0.9.154-Schema2-Receipts,
  Inventar-/Quellen-/Testidentitäten, getrennte Streams, bekannte Doctest-
  Annotationen und Prozessaufsicht. Gemeinsame native Source-/HTTP-/Lifecycle-
  Helfer erhalten NGINX-Defaults. Beide Host-Lanes prüfen reale Master-Mappings.
  Common-FNV-Prüfung mit lighttpd prüft lokale Konsistenz, keine Authentifizierung.

## Beobachtete Validierung

| Prüfung | Ergebnis und Grenze |
| --- | --- |
| Stable make test-rust mit strengem Clippy | Exit0 (269):594 Engine-Tests, zwei Compile-fail-Doctests,18 Mock-Tests, fünf Loader, Build/Fmt/Docs/Clippy und negative Backend-Auswahl. |
| MSRV1.90 Framework make rust-test | Exit0 (270):594 eindeutige Tests und zwei Doctests; alle neun Doctest-Pakete gelistet/ausgeführt. Einschließlich finaler IfModule-Fortsetzung. |
| MSRV-All-Target-Clippy | Exit0 (266).264 war durch schreibgeschützten separaten Buildroot blockiert, kein Codefehler. |
| Native Runtime | Elf echte Tests (229), auch in aktueller Gesamtprüfung; keine Vollprofil-Abnahme. |
| Direkter C-/Rust-Vergleich | Fünf gleiche SDK3.0.19-Fälle (230), vor Apache-Paket; keine vollständige Profil-/Fehlerabnahme. |
| NGINX-H1 | Drei Versionen1.28.3/1.30.4/1.31.8 mit je27 Fällen/123 Ereignissen/26Cleanups geprüft (243–245). Gemeinsame Helfer auf1.31.8 erneut mit27 Fällen und echten Mappings geprüft (263). |
| Apache2.4.72 Prefork H1 |28 HTTP-Fälle, sechs Ablehnungsfälle,131 Ereignisse/27Cleanup (268); echte65534-Worker vor/nach Reload, Modul-/Engine-Mappings, IfModule und sauberer Abbau. |
| Framework-Regressionen |41 eindeutige aktuelle Fälle (265); historische42 Fälle (222), sechs Common-/lighttpd-Fälle (221). |
| Cargo-Audit | Frische Datenbank, abgewiesene Warnungen, Exit0 (215); Apache nutzt bereits gebundene Pakete. |
| Historischer HTTP-Vergleich | 290 Parser-/Metadatenfälle gleich (139), vor dem nativen Paket. |
| Historischer Mutationsstand | Breite Mutation39 Misses/28unviable (047); Deadline10caught/1unviable (132). Kein Gesamtmutations-PASS. |

Fehlgeschlagene Zwischenläufe bleiben erhalten: ABI-/Safe-Versuche, Test-Compile-
und Doctest-Receiptfehler, frühe Apache-Hook-/Framing-Annahmen.262 fand nach dem
Helferumzug einen fehlenden tempfile-Import vor Hoststart;263 bestand nach
Korrektur.259 enthielt doppelt importierte unittest-Klassen;265 zählt41 eindeutige
Fälle. Keine Prüfung wurde für einen PASS abgeschwächt. Abschließende Doku-/
Generator-/CI-Ergebnisse separat bei Lieferung abgleichen.

## Versionen und nächste Arbeit

Versionsverfügbarkeit wurde für20 Host-/SDK-Einträge,217 Rust-Namen (137 ausgewählt,
31 mit neuerem Release), sechs Python-Namen,15 Go-Namen und33 CI-Einträge geprüft.
Zweisprachiger Prüfstand und Primärmetadaten liegen im privaten Run unter
versions/version-review.*. Keine blinden System-/Pin-Upgrades; MSRV bleibt1.90.
MRTS-Metadaten waren nicht abrufbar, Sonar war ausgenommen. Verfügbarkeit ist
keine qualifizierte Upgrade-Abnahme.

Lebende Pläne: .codex/plans/rust-migration.md und separater Framework-Plan.
Lokalen Fortschritt, übernommenen Plan, C-Mapping und Befunde aktuell halten.
Inventare erhalten133 Parent-/146 Framework-C/C++/Go-Pfade. Vollständige
Klassifikation und Parität bleiben offen. Private Runroots:
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222` und entsprechender
externer Framework-Run. Exakte Wurzeln/Revisionen, Framework-Python und externe
Outputs setzen; globale Checkout-Exporte können veraltet sein. Shell stets RTK.
Gebundene Host-/Framework-Läufe erst nach Abschluss relevanter Quellenänderungen
starten; Source-Bindings werden vor/nach Kindern geprüft.

Apache-Zwischenlieferung abschließen, danach Directory-/Location- und MPM-Besitz/
Lifecycle fortsetzen. Alle übrigen Native-/External-Profile, E3/E4-Verwaltung und
Dienstübernahme, begrenzte Mehrkernarchitektur, restliches Framework-C/Go,
Host-/Protokoll-/Differential-/Fehler-/Fuzz-/Mutations-/Last-/Ressourcenabnahme
sowie vollständige CI/Dokumentation bleiben erforderlich. Nicht beim kompilierten
Modul oder begrenzten NGINX-/Apache-Paket aufhören und Gesamtziel nicht vorzeitig
als abgeschlossen melden.
