# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Stand und Ziel

Stand **2026-12-20 UTC** (Codex). Ziel ist der Ersatz der bisherigen
Connector-Implementierungen des Parent durch Rust für alle zehn Host-Profile.
Die Rust-Connectoren nutzen libModSecurity **v3.0.18** als externe Engine.
Arbeitsplan ist die lokale, von Git ignorierte
`RUST_MIGRATION_PLAN.local.md`; das ausführliche Ausführungsprotokoll steht in
der lokalen `RUST_MIGRATION_PROGRESS.md`.

Parent-Branch: `rewrite-rust-connector`. Framework-Pin: `1fdfcf41`
(`easton97-jens-framework-rust-inventory`); er stellt libModSecurity **v3.0.17**
bereit. Es gibt keinen Pull Request; kein Merge ist freigegeben.

## Relevante Komponenten

- `modsecurity-rs`: FFI zu libModSecurity v3.0.18 (C-API ist Obermenge von
  3.0.14; neu sind `msc_get_rules_messages_size`/`_rule_ids`). `build.rs`
  verweigert Header älter als 3.0.18 und trägt `MODSECURITY_LIB_DIR` als rpath
  ein. RAII-Typen `Engine`, `RuleSet`, `Transaction`; ein prozessweiter
  `RwLock` ordnet alle Aufrufe; Mock-Backend hinter dem Feature `mock`.
- `modsecurity-core`: Common-Wellen A–D und die Runtime bis E2d1 sind im
  Fortschrittsprotokoll erfasst. Gemeinsame Arbeiten für die Connector-Ports
  stehen im Plan.
- `modsecurity-connectors`: Alle sechs Crates bauen mit dem aktuellen Workspace
  und dem libModSecurity-3.0.18-SDK. Envoy ext_proc lädt echte Regeln und führt
  P1–P4 im `STREAMED`-Profil aus. HAProxy hat einen startbaren SPOP-Dienst für
  das reine Request-Profil und einen minimalen Allow/Deny-PoC
  (`modsecurity-connector-haproxy`) mit modsecurity-core-Request-Strukturen und
  dem modsecurity-rs-Mock-Engine. Der begrenzte Stock-lighttpd-Sidecar führt P1–P4 vor
  der Antwortfreigabe aus. Die Native-Engine-Crate stellt die bestehende sichere
  FFI-Anbindung für die Connector-Binaries bereit. Apache und NGINX bestanden
  HTTP-Tests über den Sidecar. Ihre nativen Host-Callbacks bleiben offen,
  ebenso HAProxy HTX und gepatchtes lighttpd. Traefik hat einen Rust-MSE1-Dienst
  für das vorhandene Go-Hostplugin. Envoys gRPC-Composite-Pfad benutzt dieselbe
  native Transaktion über ext_authz und Response-ext_proc. Traefik forwardAuth
  und Envoys separater HTTP/MRC1-Dienst stehen aus.
- Die Connector-Crates verbieten `unsafe`-Code. Core-Speicherlöschung,
  libModSecurity-FFI und Mock enthalten noch bestehendes `unsafe` und sind im
  Plan erfasst.
- `make test-rust` → `ci/tools/run-rust-tests.sh`.

Der Code in `connectors/` dient als Verhaltensreferenz. Jede bisherige
Implementierung wird entfernt, sobald das passende Rust-Profil Parität belegt.

## Entscheidungen und Befunde

- **Basis v3.0.18.** Sie behebt mehr als 15 Sicherheitshinweise und ändert
  Verhalten: Phase 4 läuft für jede Response, nicht gesetzte Body-Limits
  bekommen Standardwerte mit Aktion `Reject`, Phase 2 läuft auch bei
  `SecRequestBodyAccess Off`. Lokal aus dem Release-Tarball gebaut (SHA-256
  geprüft) nach `/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix`.
- **Prozessweiter Engine-Zustand.** Paralleles Regel-Laden stürzte ab
  (SIGSEGV); Regeln mit `SecDebugLog` laden, während Transaktionen laufen,
  ebenso (SIGSEGV in 3 von 3 Läufen ohne Lese-Sperre). Der `RwLock` behebt
  beides; Tests halten beide Fälle fest. `msc_cleanup` baut GeoIP, libxml2
  und curl für den ganzen Prozess ab: eine Engine pro Prozess.
- **Rückgabewerte.** Transaktionsaufrufe: nur 1 ist Erfolg. Body-Appends:
  1 angenommen, 0 bedeutet erreichtes `ProcessPartial`-Limit (kein Fehler).
  Regelaufrufe: nur negativ ist ein Fehler.
- **Durch Tests festgehaltene Engine-Semantik.** Deny braucht
  `SecRuleEngine On`; der dritte `msc_process_uri`-Parameter ist die Methode;
  eine Intervention wird einmal gemeldet; Redirect-URLs behalten ihre genauen
  Bytes.
- **ext_proc.** Header-Werte kommen in `raw_value`. Der native Einstieg
  braucht `ENGVOYEXT_PROC_RULES_FILE` und verwendet einen Engine-Thread.
  Beobachtete Nachrichten bleiben unbeantwortet. Bis zur Freigabe der
  Response-Header setzt Envoy normalisierte Sperrentscheidungen um. P4
  verwendet den bisherigen Modus `off` und protokolliert späte Eingriffe.
- Unabhängige Reviews (FFI, ext_proc, Port-Treue) und Differentialvergleiche
  jedes portierten Moduls mit dem C-Code stützen diese Punkte.

## Ausgeführte Prüfungen und Grenzen

| Umfang | Ergebnis und Grenze |
| --- | --- |
| `cargo build --offline --locked --workspace --all-targets` und `cargo build --offline --locked --workspace --release` | Bestanden gegen libModSecurity 3.0.18. Startbare Binaries für Envoy, HAProxy SPOP für Requests, Stock-lighttpd-Sidecar und Traefik native UDS. |
| `cargo test --offline --locked --workspace --exclude modsecurity-core` | 41 Connector- und 20 FFI-Tests bestanden, einschließlich Start mit gültigen und ungültigen Regeln. |
| Lokaler Envoy 1.40.2, HTTP/1.1 mit TLS | P1, P2 und P3 lieferten 403. Erlaubte Anfrage und Folgeanfrage lieferten 200. Native Audit-Regel 1004 traf in P4. |
| Lokale lighttpd 1.4.82, Apache 2.4.66 und NGINX 1.28.3, HTTP/1.1-Sidecar | 18 Fälle bestanden. P1–P4 sperrten auf jeder Route, erlaubte Anfrage und Folgeanfrage liefen durch. Natives Audit und Origin-Zugriff pro Fall geprüft. |
| Lokaler HAProxy 3.2.25, SPOP 2.0 ohne Response-Phasen | Beide Request-Phasen sperrten mit 403 ohne Origin-Zugriff. Allow und Folgeanfrage lieferten 200. |
| Lokaler Envoy-gRPC-Composite-Pfad und Traefik native UDS | HTTP/1.1, HTTP/2 und HTTP/3 bestanden in den geprüften Profilen mit getrennten P1/P2/P3-Sperren und P4-Audit. |
| NGINX-Sidecar-Frontend, Apache-Sidecar-Frontend und HAProxy SPOP | NGINX und HAProxy bestanden zusätzlich zu HTTP/1.1 auch HTTP/2 und HTTP/3. Apache bestand zusätzlich zu HTTP/1.1 auch HTTP/2. Das installierte Apache hat kein HTTP/3-Modul. |
| `cargo test --offline --locked --package modsecurity-core` | 453 bestanden. Zwei Tests scheiterten bei der Änderung des Dateibesitzers mit `chown` und `EINVAL` in der Sandbox mit nur einem gemappten Benutzer. |
| `cargo test --offline --locked` für alle sechs Connector-Crates ohne SDK | 32 bestanden auf Rust 1.93.1 einschließlich Loopback-gRPC. |
| `cargo build --package modsecurity-connector-haproxy` + `cargo test --package modsecurity-connector-haproxy` | Baut cdylib/staticlib/rlib, 5 Tests bestehen (Allow/Deny-PoC, HTX-Mapping, SPOP-Codec). Erfordert Mock-Backend, weil installiertes libModSecurity 3.0.14 < 3.0.18 ist. |
| Wire-Vergleich gegen C | 4.096 SPOP- und acht MSE1-Frames waren bytegleich. |
| Früherer Lauf `make test-rust` gegen v3.0.18 | bestanden: fmt; ext_proc 17, Core 116, Engine 17; Mock 10 |
| Build gegen 3.0.14-Header | vom Versionsschutz verweigert (beabsichtigt) |
| Race-Test ohne Lese-Sperre | SIGSEGV 3/3 (der Test erkennt die Race) |
| Differentialvergleiche C ↔ Rust (Welle A) | 0 unbeabsichtigte Abweichungen |
| `cargo clippy` | nicht ausgeführt: nicht installiert (kein rustup) |
| Parent-Doku-Prüfungen über `make` | durch den Python-Pin 3.15.2 blockiert. Diagnoseläufe mit 3.15.3 erreichten beide Framework-Prüfungen, die den Checkout ablehnten. Die gezielte Prüfung lokaler Links und technischer Literale in den aktualisierten Dokumentationspaaren bestand. |
| CI auf dem Branch | rot seit `bd3de150` (zwei gelöschte Report-Dateien, die das Framework-Inventar braucht); nicht durch die Rust-Commits verursacht |

## Offene Arbeit

1. Den libModSecurity-Pin im Framework von v3.0.17 auf v3.0.18 anheben
   (Framework-Repository); bis dahin erfüllt die Framework-Bereitstellung den
   Rust-Build nicht.
2. Weitere Envoy-Body-Modi, Host-Protokolle, Fehlerfälle und späte Host-Aktionen
   prüfen. Host-Felder konvertieren und die sicheren
   Mapper und Codecs in die übrigen nativen und Dienst-Einstiegspunkte
   integrieren. Gemeinsame Response-, Autorisierungs- und Finalisierungsarbeit
   steht separat im Plan.
3. Den lokalen Rust-CI-Workflow mit MSRV und Stable prüfen. Das Envoy-Binary
   enthält den Linux-SDK-Suchpfad. Der allgemeine Suchpfad für abhängige
   Binaries und die Entscheidung zu `zeroize` sind offen.
4. Vor einem Pull Request: Framework-Gitlink und Pins aus dem Diff halten
   (Workflow `update-submodules`).

## Aus dem Repository abgeleitete Start-, Build- und Testbefehle

```sh
P=/var/tmp/codex/ModSecurity-conector/libmodsecurity-v3.0.18/prefix
MODSECURITY_INCLUDE_DIR=$P/include MODSECURITY_LIB_DIR=$P/lib \
OUTPUT_ROOT=/var/tmp/codex/ModSecurity-conector rtk make test-rust
rtk bypass git diff --check
```
