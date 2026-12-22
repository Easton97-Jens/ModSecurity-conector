# ADR-006: Rust-Bibliotheken für konkrete Anforderungen

**Sprache:** [English](ADR-006-rust-library-selection.md) | Deutsch

## ID

ADR-006

## Status

accepted

## Datum

2026-12-22

## Kontext

Angenommen ist die Auswahlregel; Kandidatenevaluierung und projektweite QA bleiben unvollständig.

Die Migration benötigt sichere gemeinsame Runtime, native Host-Bindings,
Transport und Verifikation. Eine Crate wird für einen tatsächlichen Aufrufer und
geprüften Vertrag ausgewählt, nicht allein wegen ihrer Nennung im Katalog.
Die Workspace-MS​​RV ist Rust 1.90.

Der bisherige ADR behauptete ungenutzte thiserror-/num_enum-Integrationen,
verwarf Host-Bindings wegen einer nicht selbst erzeugten cdylib und behandelte
transitive Abhängigkeiten als ausreichend für künftige direkte Imports. Diese
Schlüsse belegten keine Eignung und werden hier ersetzt. Host-Entscheidungen
gehören in ADR-005 und benötigen vor einem Ersatz frische Nachweise.

## Entscheidung

Bestehende Abhängigkeiten für implementierte Aufrufer erhalten. Jede importierende
Crate deklariert ihre direkte Abhängigkeit; ein Cargo.lock-Eintrag allein ist
weder Annahme- noch Ablehnungsgrund. Ungenutzte Deklarationen entfernen.
Drittanbieter erben nicht die Core-Einschränkung forbid(unsafe_code).

| Bibliothek / Mechanismus | Implementierter Bedarf und Entscheidung |
| --- | --- |
| zeroize 1.9.2 | Sichere Lösch-Wrapper löschen Companion-Handles, Zufallsbyte-Puffer, kanonische IDs und temporäre FFI-CString-Kopien bei Drop. modsecurity-rs deklariert es direkt mit std für CString. Beliebige Kopien, Engine-Allokationen und CPU-Register sind davon nicht erfasst. |
| httparse 1.10.1 | Direkte Core-Abhängigkeit für geliehene HTTP-Autorisierungsheader. Bereits transitiv gelockt, kein weiteres aufgelöstes Paket. Strikter CRLF-Wrapper und eigene C-kompatible Request-Zeilenprüfung erhalten den Dienstvertrag. URI-/Host-/Versionsbytes bleiben unverändert. |
| subtle 2.6.1, Default-Features deaktiviert | Neue direkte Core-Abhängigkeit für ConstantTimeEq über zwei validierte Companion-Handles fester Länge. Diese Feature-Auswahl hat keine transitiven Pakete. Kein Timing-Nachweis für gesamte Registry oder Transport. |
| rustix / bestehendes os-Modul | Bestehende sichere Linux-OS-Schnittstelle einschließlich OS-Zufall für opake Handles. Keine zweite Zufallsquellenimplementierung. |
| std-Besitz / Drop / Mutex / Atomics | Live-Transaktionsleases, begrenzte Registry-Metadaten, Cleanup und native Besitzerreservierung. Native Callbacks laufen außerhalb des Registry-Mutex. |
| thiserror / num_enum | Ungenutzte Deklarationen entfernt. Typisierte Fehlercodes und Konvertierungen bleiben; keine Source-Chain-/Derive-Migration behauptet. Bei konkretem Nutzen erneut prüfen. |
| bytes / http / Tokio / Hyper-Familie / tonic / envoy-types | Bestehende Dienst-Crates verwenden sie. Ihre Präsenz belegt keine Host-Abnahme oder vollständige Integration der gemeinsamen Runtime. |

Die versionierte [subtle-API](https://docs.rs/subtle/2.6.1/subtle/trait.ConstantTimeEq.html)
definiert die Vergleichsoperation; der Handle-Typ erzwingt gleiche feste Längen.
Die [zeroize-Dokumentation](https://docs.rs/zeroize/1.9.2/zeroize/) beschreibt
Löschvertrag und Grenzen. Lokale Cache-Manifeste nennen BSD-3-Clause für subtle
und Apache-2.0 OR MIT für zeroize; beide bauen mit MSRV 1.90. Ein erfolgreicher
Build ersetzt keinen Advisory- oder Abhängigkeitsaudit.

Die [versionierte httparse-Header-API](https://docs.rs/httparse/1.10.1/httparse/fn.parse_headers.html)
wird ohne ihren strengeren Request-Zeilenparser verwendet. MIT OR Apache-2.0
ist lizenzkompatibel; der implementierte Pfad besteht Rust-1.90-Prüfungen und
290 C-Parser-/Metadaten-Vergleichsfälle. Performance und vollständige
Kandidatenevaluierung bleiben offen.

## Auswahl nativer NGINX-Abhängigkeiten

Tatsächliche Imports verwenden offizielles `ngx` 0.5.1 (Apache-2.0, angegebenes
MSRV 1.81), `nginx-sys` mit offiziellem Commit
`1070e741708843c0b1c8fa740df7abf4e0c89e3f` (Apache-2.0, angegebenes MSRV 1.85)
und dessen `nginx-src` 1.30.0+1.30.4 (Apache-2.0 AND BSD-2-Clause, angegebenes
MSRV 1.85). Die Git-Quelle ist gebunden, weil ihr Generator bindgen 0.73.2 das
beobachtete Bitfeld-Layout des kanonischen NGINX 1.31.8 korrigiert; keine eigenen
Offsets ersetzen das ABI. Die veröffentlichte ngx-API bleibt erhalten.

`self_cell` 1.3.0 bindet die besessene Runtime-Referenz an eine geliehene Request-
Transaktion ohne Lifetime-Transmute oder geleakte Engine. Metadaten bieten
Apache-2.0 OR GPL-2.0-only; ausgewählt wird Apache-2.0. Kein Cargo-MSRV ist
angegeben; Workspace-MSRV muss durch tatsächliche Builds/Tests belegt werden.
Vorhandenes zeroize löscht begrenzte Datei-Lesepuffer. Native Host-Ausführung
nutzt die NGINX-Event-Loop ohne zusätzliche asynchrone Runtime.

Die Lockdatei ergänzt 60 aufgelöste Pakete einschließlich Build-time-bindgen/clang
und Download-/Build-Abhängigkeiten der Vendored-Quellen. Neue Paketmanifeste und
angegebene MSRVs wurden geprüft; bestehendes libc 0.2.191 bleibt erhalten.
`cargo-audit` mit frischer Datenbank und abgewiesenen Warnungen bestand (215).
Das bestätigt keine unveröffentlichten Fehler, sämtliche Lizenzen, Performance
oder alle Host-Versionen/ABIs. Zweisprachiger NGINX-Crate-Leitfaden und Change
Record halten tatsächliche Laufzeitgrenzen fest. Weitere NGINX-Konfigurations-/
Parser-/Discovery-Crates bleiben Kandidaten für Verwaltungswerkzeuge; das native
Modul überlässt Konfigurationsgrammatik und -prüfung derzeit dem echten Host.

## Alternativen

Automatische Übernahme aller Kandidaten fügt Abhängigkeiten ohne Bedarfsnachweis hinzu. Pauschale Ablehnung anhand alter MSRV, transitiver Präsenz oder Artefakttyp ist ebenfalls unbelegt. Gegen einen konkreten Vertrag auswählen und verifizieren.

## Offene Evaluierung

Folgende Kandidaten gelten ohne konkrete Bewertung weder als verworfen noch angenommen:

- Runtime: bitflags, scopeguard, smallvec, memchr, nom, winnow sowie weitere
  bytes-/http-Nutzung; Sicherheit: secrecy, getrandom, tempfile, cap-std, ipnet.
- Transport: socket2, tokio-util, http-body, http-body-util, tower,
  rustls und weitere rustix-/Hyper-Nutzung. TLS-Eignung folgt dem tatsächlichen
  Listener-/Peer-Vertrag, keiner pauschalen Zuständigkeit aller Hosts für TLS.
- FFI: bindgen, cbindgen, libloading, static_assertions, trybuild. Generierte
  Deklarationen sind zulässig; jede FFI benötigt ABI-, Pointer-, Unwind- und
  Lebenszeitprüfung. Andere ModSecurity-Wrapper bleiben Vergleichsreferenzen;
  Engine-Zugriffe erfolgen ausschließlich über modsecurity-rs.
- Konfiguration/Framework: serde, serde_json, toml, schemars, jsonschema, clap,
  tracing, tracing-subscriber, metrics und metrics-exporter-prometheus. Ein
  manueller Writer/Parser ist nicht automatisch sicherer, schneller oder bytegleich.
- Parallelität: Rayon, crossbeam/channel, parking_lot, dashmap, arc-swap und loom
  benötigen die Besitz- und Messarbeit aus ADR-007.

Pro Kandidat Version/Revision, Wartungsbeleg, Lizenz, MSRV, Abhängigkeitskosten,
Advisories, benötigte Features und gemessene Ressourcenwirkung festhalten.
Eine vollständige Evaluierung dieses Katalogs wird nicht behauptet.

## Test- und Nachweiswirkung

cargo-mutants 27.1.0 ist tasklokal installiert und prüft neuen Response-/Registry-Code.
Ein fertiger Lauf muss erkannte, übersehene, nicht baubare und abgebrochene
Mutationen zählen; Installation und saubere Baseline sind kein Mutations-PASS.

cargo-audit 0.23.0 ist tasklokal installiert. Das aktuelle Lockfile besteht
den Lauf mit Warnungen als Fehler und frisch abgerufener RustSec-Datenbank
(keine bekannten Schwachstellen/Warnungen). Dies zertifiziert weder lokalen
Code noch unveröffentlichte Fehler.

Framework verwendet task-lokales cargo-nextest 0.9.154 mit vollständigem
Inventar, eindeutigen Testergebnissen und separat inventarisierten Rustdoc-Tests.
Exakte bekannte Compile-fail-/Should-panic-Pretty-Zusätze werden vorhandenen
Quellidentitäten zugeordnet; fremde, fehlende und doppelte Ergebnisse bleiben
Fehler. cargo-deny, cargo-geiger, cargo-llvm-cov, cargo-fuzz, proptest, arbitrary,
insta, loom, trybuild, criterion und testcontainers sind noch bedarfsgerecht zu
bewerten/einzusetzen. Bestehende CI-Scanner bleiben aktiv.
Dieser ADR behauptet weder unimplementierte CI-Jobs noch historische Testzahlen
als aktuelle Validierung.

## Konsequenzen

Abhängigkeiten folgen konkreter Implementierung und expliziter Prüfung. Core
bleibt sicheres Rust; externe Engine und notwendige Host-FFI sind eigene Grenzen.
Zweisprachige Architektur-/Connector-Dokumentation und lokaler Fortschrittsstand
müssen Implementierung, Build-, Runtime- und Host-Nachweise unterscheiden.

## Sicherheitsauswirkung

Neue Abhängigkeiten benötigen Supply-Chain-/Lizenzprüfung. OS-Zufall, Vergleich fester Längen und Löschung dienen begrenzter Capability-Verarbeitung; sie zertifizieren nicht gesamten Transport oder native FFI.

## Betroffene Dokumentation

Zweisprachige Architektur-/Connector-Dokumentation, Migrationsfortschritt und [aktueller Change Record](../../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Apache nutzt bindgen 0.73.2 direkt für die ausgewählten APXS-/APR-Header und
self_cell 1.3.0 für Request-/Runtime-Besitz. Beide Pakete sind bereits gebunden;
Cargo.lock fügt dem Apache-Eintrag lediglich vorhandene direkte Abhängigkeiten
hinzu. zeroize 1.9.2 löscht den begrenzten Spool-Scratch. Es gibt keinen zweiten
APR-Pool-Owner und keine handgeschriebenen Struktur-Offsets. Aktuelle Versionen
aller verwalteten Pakete wurden separat gegen offizielle Register geprüft;
neuere Releases sind kein automatischer MSRV-/ABI-/Freigabenachweis.
