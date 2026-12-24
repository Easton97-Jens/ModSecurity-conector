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

## Envoy-Prüfung, 2026-12-23

Alle vierzehn Namen aus dem ursprünglichen Migrationsauftrag wurden anhand offizieller crates.io-Metadaten und per Prüfsumme verifizierter Releasearchive erneut geprüft. Paketmanifeste, vorhandene Lizenztexte, ausgewählte Rust-API-Einstiege/Buildskripte und Repository-Wartungsmetadaten wurden gelesen. Die Entscheidungen gelten für implementierte Anforderungen; Vergleichskandidaten wurden nicht gebaut oder vermessen und werden nicht pauschal verworfen. Unter diesen vierzehn hat nur ausgewähltes envoy-types tatsächliche Workspace-/Hostnachweise.

| Release | Entscheidung für den aktuellen Bedarf | Angegebenes MSRV | Angegebene Lizenz | Normale/Build-Deklarationen |
| --- | --- | --- | --- | --- |
| [envoy_extproc_sdk 0.4.0](https://crates.io/crates/envoy_extproc_sdk/0.4.0) | Nur Vergleich. Asynchrone RequestProcessor-Phasen und close sind relevant; ein Ersatz ergänzt jedoch envoy-types ^0.7.7 und 19 direkte Deklarationen neben dem implementierten Besitz-/Phasenvertrag. Gemessener Nutzen und gleichwertige Lifecycle-Nachweise fehlen. | 1.90 | Apache-2.0 | 19/0 |
| [envoy_http 0.2.2](https://crates.io/crates/envoy_http/0.2.2) | Kein aktueller Bedarf: Hyper-Webframework mit Context/Endpoint/Router/Server; keine Envoy-Proxy-Filter-/Dienst-ABI-Anbindung. | ohne Angabe | MIT OR Apache-2.0 | 11/0 |
| [envoy-types 0.8.0](https://crates.io/crates/envoy-types/0.8.0) | Ausgewähltes 0.8.0 erhalten. Tatsächliche ext_proc/ext_authz-Aufrufer nutzen generierte v3-Nachrichten/-Dienste mit prost/tonic 0.14; aktueller Workspace und begrenzte Hostpfade bestehen auf tatsächlichem Rust 1.90 und Stable. | 1.88 | Apache-2.0 | 5/0 |
| [chio-envoy-ext-authz 0.1.2](https://crates.io/crates/chio-envoy-ext-authz/0.1.2) | Angegebenes MSRV 1.93 passt nicht zum aktuellen 1.90-Vertrag. Check übersetzt über EnvoyKernel in Chio ToolCallRequest/Verdict; prost 0.13/tonic 0.12 und Codegenerierung ergänzen ein weiteres Modell statt des nativen Transaktions-/Response-Besitzvertrags. | 1.93 | Apache-2.0 | 9/2 |
| [ext-proc-http-bridge 0.1.2](https://crates.io/crates/ext-proc-http-bridge/0.1.2) | Nur Vergleich. Handler/HandlerAction/LazyBody kapseln HTTP-Requests/-Responses und Sofortantworten; laut Upstream ohne Trailer. envoy-types ^0.7.7 dupliziert ausgewähltes 0.8.0. Ein Port benötigt Besitz-, Byte-, Limit-, Streaming- und Cancel-Gleichwertigkeit. | 1.89 | MIT OR Apache-2.0 | 13/0 |
| [envoy-dynamic-modules-rust-sdk 0.1.1](https://crates.io/crates/envoy-dynamic-modules-rust-sdk/0.1.1) | Für den Versuch das nachstehende offizielle SDK verwenden. Dieses historische Paket hat andere HttpFilter/HttpFilterInstance-APIs, bindgen 0.65.1 und ein archiviertes Upstream-Repository; ein ABI-/Laufzeitabgleich mit Envoy 1.40.2 ist nicht belegt. | ohne Angabe | Apache-2.0 | 2/1 |
| [envoy-grpc-ext-proc 0.1.2](https://crates.io/crates/envoy-grpc-ext-proc/0.1.2) | Keine zusätzliche Typfamilie: prost/tonic 0.14-ext_proc-Stubs mit vendored-protoc/Buildgenerierung duplizieren den bestehenden envoy-types-Dienstbedarf; sie liefern keinen nativen Core-Besitz. Archiv: 1752 Dateien / 5389821 entpackte Bytes. | ohne Angabe | MIT | 4/2 |
| [envoy-ext-proc-stubs 0.1.1](https://crates.io/crates/envoy-ext-proc-stubs/0.1.1) | Keine zusätzliche ältere Typfamilie: prost 0.11/tonic 0.8-Stubs und Build-time-protoc; keine Registry-Repository-URL. Archiv: 1383 Dateien / 4294343 entpackte Bytes. Bestehende v3-Typen bedienen bereits die erforderlichen Pfade. | ohne Angabe | MIT | 3/2 |
| [envoy-dummy-stats 0.1.1](https://crates.io/crates/envoy-dummy-stats/0.1.1) | Keine Filterrolle: Programm erzeugt synthetische Envoy-Histogrammmetriken über HTTP. Dummy-Ausgabe belegt keine tatsächliche WAF-Performance, Mehrkern- oder Lastwirkung. | ohne Angabe | MIT OR Apache-2.0 | 8/0 |
| [evoxy-abi 1.0.0](https://crates.io/crates/evoxy-abi/1.0.0) | Angegebenes MSRV 1.94 passt nicht zu 1.90. Reines FilterRequest/FilterResponse/MtlsIdentity-Drahtmodell statt offiziellem Host-ABI-SDK; keine direkten Abhängigkeiten. | 1.94 | Apache-2.0 | 0/0 |
| [xds-api 0.2.0](https://crates.io/crates/xds-api/0.2.0) | Kein aktueller xDS-Verwaltungsaufrufer: generierte v3-Konfigurations-/Client-/Servertypen mit prost 0.13/tonic 0.12; duplizieren benötigte ausgewählte 0.14-Typen, ohne WAF-Filter oder Prozessor-Lifecycle zu implementieren. | 1.81 | Apache-2.0 | 5/0 |
| [xfcc-parser 0.2.0](https://crates.io/crates/xfcc-parser/0.2.0) | Kein aktueller Parser-Aufrufer. X-Forwarded-Client-Cert-Parser mit nom 7.1.3/strum 0.25; keine Authentifizierung oder Peer-Vertrauensgrenze. Implementierte Transporte nutzen ausdrückliche vertrauenswürdige Host-/native Verbindungsmetadaten. | ohne Angabe | BSD-3-Clause | 2/0 |
| [proxy-wasm 0.2.7](https://crates.io/crates/proxy-wasm/0.2.7) | Alternative Guest-ABI statt nativem dlopen-SDK. Ein WASM-Guest kann native libModSecurity nicht direkt laden; ein Remote-Engine-Pfad benötigt eigene Hostcall-/Body-/Besitznachweise. Proxy-Wasm und Traefik-HTTP-Wasm sind getrennte ABIs. | 1.71 | Apache-2.0 | 3/1 |
| [envoy-sdk 0.1.0](https://crates.io/crates/envoy-sdk/0.1.0) | Keine aktuelle native Rolle: WebAssembly-Komfortschicht über proxy-wasm-experimental 0.0.7. Die Repository-Abfrage ergab 404; Verfügbarkeit bleibt ungeprüft, keine behauptete Löschung. | ohne Angabe | Apache-2.0 | 4/0 |

MSRV bezeichnet das angegebene Minimum und kein lokales Kompatibilitäts-PASS; ohne Angabe bleibt es unbekannt. Anzahlen zählen normale/Build-Abhängigkeitsdeklarationen einschließlich optionaler Einträge, keinen aufgelösten transitiven Graphen. Lizenzen sind angegebene Bezeichner, keine vollständige rechtliche Freigabe. Die Archive von envoy_http, chio-envoy-ext-authz, evoxy-abi und envoy-sdk enthalten keinen Lizenztext. Für evoxy-abi wurde ein Text an der exakten VCS-Revision abgerufen; die drei übrigen fehlenden Texte bleiben ungeprüft. Chios verpackte VCS-Revision war über GitHub 404 nicht verfügbar; das historische Dynamic-SDK-Repository ist archiviert. Das Repository-404 von envoy-sdk ist eine Zugriffs-/Verfügbarkeitsbeobachtung. Fehlende Metadaten gelten nicht als kompatibel.

Die OSV-Abfrage der 14 exakten Releases lieferte am 2026-12-23 keine indizierten Advisory-IDs. Das betrifft nur diese direkten Versionen und belegt weder ihre transitiven Graphen noch das Fehlen unentdeckter Fehler. Produkt-Cargo.lock und alle 159 Paketidentitäten bleiben durch diese Bewertung unverändert.

### Offizielles natives SDK: Compiler-Nachweis, experimenteller Umfang

Bevorzugt wird [Envoys offizielles Rust-SDK am ausgewählten Commit](https://github.com/envoyproxy/envoy/tree/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust), Paket envoy-proxy-dynamic-modules-rust-sdk 0.1.0, Apache-2.0, edition 2021. Es ist ein anderes Paket als envoy-dynamic-modules-rust-sdk 0.1.1. Der offizielle Tag v1.40.2 verweist auf b2d89e0ae53916f28770771fbdd49c5c99c5c5a2, exakt die Quellrevision der ausgewählten Envoy-Binärdatei. Alle 37 SDK-/Quell-/Lizenz-/Symlink-Einträge wurden gegen Git-Blobs geprüft; passende ABI-Header bleiben erhalten.

Die unveränderten Default-Feature-Bibliotheksprüfungen 1318/1319 bestehen mit tatsächlichem Rust 1.100.1 und1.90.0, Warnungen als Fehler, getrennten Targets und einer tasklokalen Lockdatei:
9ddd21ed8d06d7554321dac5e237d9384d460d210afa3979bf56670e86d85a06.
Das SDK deklariert smallvec 1 und Build-time-bindgen 0.73.2; diese Lockdatei wählt smallvec 1.16.7 und 37 Pakete. Rust 1.90 erzeugte sie mit Cargos bestehender Einstellung incompatible-rust-versions=fallback. Produktmanifeste/Lockdatei bleiben unverändert. Vollständige Graphmetadaten und Lizenzbezeichner sind erfasst, einschließlich fehlender MSRV und älterer Lizenzangaben mit Schrägstrichen; das ist weder eine Kompilierung aller Features/Tests noch eine vollständige Lizenzfreigabe. Frischer RustSec-Audit 1320 weist Warnungen ab und besteht ohne bekannte Schwachstellen/Warnungen oder Ausnahmen; Graph-/Quell-/Lockprüfung 1321 besteht.

Die [gebundene HTTP-SDK-API](https://github.com/envoyproxy/envoy/blob/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/sdk/rust/src/http.rs) verlangt Sync für Filterkonfigurationen und lässt Stream-Hooks threadlokal laufen. Hostpuffer sind während Callbacks geliehen; Wiedereintritt, Local Replies ohne vorherigen Decode und nicht-panikendes Drop sind zu beachten. Das [gebundene ABI](https://github.com/envoyproxy/envoy/blob/b2d89e0ae53916f28770771fbdd49c5c99c5c5a2/source/extensions/dynamic_modules/abi/abi.h) bietet keine Prozess-Sicherheitsgrenze; seine Versionszeichenfolge ist eine Diagnose und kein ABI-Abnahme-Gate. Ungeprüfte Send/Sync-Implementierungen oder eine Tokio-Runtime innerhalb von Envoy-Callbacks sind nicht zulässig.

Eine weitere native WAF-Umsetzung benötigt, falls verfolgt, ursprüngliches Core-P1-P5 über modsecurity-rs, ausdrückliche Besitzer/Queues/Fristen/Cleanup, Hard-Hang/Mehrkern und volle Konfigurations-/Protokoll-/Altfälle-Abnahme. Das native Beispiel bleibt experimentell für vertrauenswürdigen kontrollierten Traffic; externe gRPC-Produktionsziele bleiben erforderlich.

### Native SDK-Untersuchung: tatsächliches offizielles Beispiel, 2026-12-23

Die verlangte zusätzliche Untersuchung eines nativen Moduls umfasst jetzt echte ABI-/Callback-Nachweise. Das unveränderte [versionierte offizielle Rust-Beispiel](https://www.envoyproxy.io/docs/envoy/v1.40.2/_downloads/a120ce227dc59aacd6a2d511769ad66c/lib.rs), SHA256 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4, wurde gegen das exakt gewählte SDK gebaut und von der tatsächlichen Envoy 1.40.2-Binärdatei geladen. Sein heruntergeladenes [Manifest](https://www.envoyproxy.io/docs/envoy/v1.40.2/_downloads/dae0c0e6d6f47ad31c692cee5b1fc0da/Cargo.toml) nennt SDK 726d7acb73934085cbbccc83ea47fdd78b583d7e; deshalb wählt ein gesonderter ausdrücklicher tasklokaler Buildadapter das gegen Git-Blobs geprüfte SDK b2d89e0ae53916f28770771fbdd49c5c99c5c5a2. Ursprüngliches Rust und SDK-Quellen bleiben unverändert; der Adapter gilt weder als Upstream-Manifest noch als Produktabhängigkeitsänderung.

Beide tatsächlichen Compiler bauen ELF64/x86_64-cdylibs mit erforderlichen ABI-Exporten (1330/1331). Die private Adapter-Lockdatei ist 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a; ihr eigener 33-Paket-Graph besteht frisches RustSec 1332 mit Warnungen als Fehler ohne Ausnahmen. Echte Hostläufe 1333/1334 bestehen je acht HTTP-Fälle über zwei Konfigurationen und drei tatsächliche Startablehnungen. Binäre ursprüngliche Responsebytes, POST-Inputbytes, gechunkte Upstream-Bodies und HEAD sind geprüft; konfigurierter Responseheader und abschließender Bodysuffix werden tatsächlich beobachtet. Fehlendes Modul, unbekannter Filter und ungültige Konfiguration verweigern den Start. Ursprüngliche Inputs/Outputs, Host-Access, Live-Modulmappings, exakte Artefakt-/SDK-/Compileridentitäten und vollständiger ungezwungener Prozess-/Origin-Abbau bestehen unabhängiges 1335.

Das sind 16 HTTP-Fälle/sechs Startablehnungen und null native WAF-Transaktionen. Das Beispiel überschreibt Responseheader-/Body-Hooks; eigenständig beobachtete Requesthooks, Core P1-P5, libModSecurity-Integration, Hard-Hang-Isolation, Mehrkern, H2/H3/TLS und Produktionsverhalten werden daraus nicht abgeleitet. Dieses Beispiel linkt und mappt keine libModSecurity. Die zusätzliche SDK-Untersuchung des ursprünglichen Auftrags ist abgeschlossen; ein vollständiger nativer WAF-Filter wäre eine getrennte optionale Umsetzung mit obiger Besitz-/Lifecycle-/Worker-Abnahme. Verbindliche Fertigstellung externer ext_proc/ext_authz und die Abnahme aller zehn Migrationsprofile bleiben offen. Das Beispiel bleibt experimentell für vertrauenswürdigen kontrollierten Traffic und ersetzt keine externen gRPC-Produktionsziele.

## Geprüfte Parallelitätskandidaten, 2026-12-24

Für die neun verlangten Kandidaten wurden Release-Archive per Prüfsumme,
Manifeste, enthaltene Lizenztexte/README und öffentliche APIs geprüft. Die sieben
zugehörigen GitHub-Repositories waren beim Review verfügbar und nicht archiviert.
OSV-Abfragen der genauen neun Releases lieferten keine indizierten IDs; das ist
kein Audit eines aufgelösten transitiven Graphen, vollständiger Source-Review
oder Sicherheitszertifikat. Festgehaltene Release-/MSRV-/Lizenzdaten:

| Kandidat | Geprüftes Release / deklarierte MSRV / Lizenz | Aktuelle Entscheidung |
| --- | --- | --- |
| rayon | 1.12.0 / 1.80 / MIT OR Apache-2.0 | Parallele Iteratoren benötigen einen konkreten unabhängigen CPU-Schritt. Sie können vorhandene threadgebundene native Handles nicht verschieben. Keine Übernahme oder Geschwindigkeitsbehauptung. |
| tokio | 1.55.0 / 1.85 / MIT | Ausgewähltes Tokio 1.54.2 bleibt für vorhandene asynchrone I/O und begrenzte Kindprozesse erhalten. io-std/process-Features gelten im Native-Engine-Modus. Das neuere verfügbare Release wird ohne stilles Upgrade des geprüften Graphen festgehalten. |
| tokio-util | 0.7.20 / 1.85 / MIT | Direkt ausgewählt, optional mit native-engine: TaskTracker/CancellationToken besitzen, beenden und warten begrenzte Relay-Jobs vor Kind-Shutdown ab. Das unterbricht keinen nativen Callback und belegt allein kein P5. Das rt-Feature ergänzt ein Buildzeit-futures-macro0.3.34 (MSRV1.71, MIT OR Apache-2.0); keine ursprüngliche ausgewählte Version wird geändert. |
| crossbeam | 0.8.5 / 1.61 / MIT OR Apache-2.0 | Kein festgestellter Bedarf für eine zusätzliche synchrone Parallelitätsfassade im asynchronen Prozess-Piloten. |
| crossbeam-channel | 0.5.17 / 1.60 / MIT OR Apache-2.0 | Begrenzte Kanäle sind für passende Thread-Grenzen nützlich; Blockieren asynchroner/nativer Host-Event-Loops wird nicht akzeptiert. Vorhandene Tokio-Kanäle bedienen diesen Piloten. |
| parking_lot | 0.13.0 / 1.95 / MIT OR Apache-2.0 | Neueste Version überschreitet Workspace-MSRV1.90; kein Ersatz des erforderlichen RwLock und keine ungemessene Sperr-Leistungsbehauptung. |
| dashmap | 6.2.1 / 1.65 / MIT | Reine Metadaten-Maps belegen weder Teilen nativer Handles noch entfallen die Single-Claim-/Gesamtbudget-Invarianten. Keine erforderliche Aufrufstelle. |
| arc-swap | 1.9.5 / nicht angegeben / MIT OR Apache-2.0 | Möglich für künftige unveränderliche Generations-Snapshots; Retirement muss echte native Besitzer weiterhin bis zum Cleanup halten. Hier nicht übernommen. |
| loom | 0.7.3 / 1.73 / MIT | Kandidat für Modellprüfung reiner Zulassungsmetadaten nach Stabilisierung der API. Gewöhnliche Acht-Thread-Tests sind kein Loom-/Modellprüfungs-Ergebnis. |

Der Prozess-Pilot verwendet std Arc/Mutex und deklariert bereits aufgelöste
hyper-util0.1.22/Tower0.5.3 direkt in der importierenden Envoy-Crate, optional
mit native-engine. Die ursprünglichen 159 Paketidentitäten bleiben unverändert; tokio-util/rt
ergänzt das einzelne Buildzeit-futures-macro0.3.34, insgesamt160 aufgelöste Pakete.
Manifest, Lizenztexte und Abhängigkeits-/API-Umfang wurden geprüft; frischer
vollständiger Lock-Audit1377 weist Warnungen ohne Ausnahmen ab und meldet keinen
bekannten indizierten Advisory. Die
Protokollumsetzung bleibt besessen und begrenzt; native Handles und Callbacks
bleiben außerhalb des Metadaten-Mutex. Echte 1/2/4/CPU-Anzahl-Leistung,
Sperrkonkurrenz, Langzeit-/native Heap-Messungen und breitere Besitz-/Modelltests
bleiben gemäß ADR-007 erforderlich.

## Alternativen

Automatische Übernahme aller Kandidaten fügt Abhängigkeiten ohne Bedarfsnachweis hinzu. Pauschale Ablehnung anhand alter MSRV, transitiver Präsenz oder Artefakttyp ist ebenfalls unbelegt. Gegen einen konkreten Vertrag auswählen und verifizieren.

## Offene Evaluierung

Folgende Kandidaten gelten ohne konkrete Bewertung weder als verworfen noch angenommen:

- Runtime: bitflags, scopeguard, smallvec, memchr, nom, winnow sowie weitere
  bytes-/http-Nutzung; Sicherheit: secrecy, getrandom, tempfile, cap-std, ipnet.
- Transport: socket2, http-body, http-body-util, rustls und weitere
  tokio-util-/Tower-/rustix-/Hyper-Nutzung über den begrenzten Adapter oben hinaus. TLS-Eignung folgt dem tatsächlichen
  Listener-/Peer-Vertrag, keiner pauschalen Zuständigkeit aller Hosts für TLS.
- FFI: bindgen, cbindgen, libloading, static_assertions, trybuild. Generierte
  Deklarationen sind zulässig; jede FFI benötigt ABI-, Pointer-, Unwind- und
  Lebenszeitprüfung. Andere ModSecurity-Wrapper bleiben Vergleichsreferenzen;
  Engine-Zugriffe erfolgen ausschließlich über modsecurity-rs.
- Konfiguration/Framework: serde, serde_json, toml, schemars, jsonschema, clap,
  tracing, tracing-subscriber, metrics und metrics-exporter-prometheus. Ein
  manueller Writer/Parser ist nicht automatisch sicherer, schneller oder bytegleich.
- Parallelität: Die oben geprüften Kandidaten benötigen vor jeder zusätzlichen
  Übernahme weiterhin die übrige Besitz- und Messarbeit aus ADR-007.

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

## Traefik-Wasm-Kandidaten, 2026-12-24

Der aktuelle offizielle Host ist Traefik 3.8.3, unabhängig mit veröffentlichtem
Archivprüfwert und tatsächlichem Programm/Version aufbewahrt. Registry-
`http-wasm-guest 1.2.0` (MIT, deklarierte MSRV 1.85.1, Standard-Loggingfeature)
ist für eine eigenständige Framework-API-Fixture gewählt. Sein Prüfwert lautet
`12b3699eceda2bc9a34ecf1682aee225032f3a3d53dea5db59bc6843c56a6e53`.
Tatsächliche Rust 1.90 und Stable 1.100.1 kompilieren die gesperrte Fixture mit
strengem Clippy und laden ihr Wasm im echten gewählten Host. Die Fixture hat
15 Registry-Pakete: 14 exakte Parent-Identitäten plus dieses SDK. Parent-Cargo.lock
und seine 160 gewählten Paketidentitäten bleiben gleich.

Das bereits im Parent gewählte `wasi 0.11.1+wasi-snapshot-preview1` liefert die
Preview1-ABI. Sein Crate enthält MIT-/Apache-2.0-/Apache-LLVM-Lizenzmaterial und
deklariert keine MSRV. Das neueste `wasi 0.14.7+wasi-0.2.4` ist Preview2 und
ersetzt es nicht allein aufgrund der neueren Version. Geprüftes
`wasmedge_wasi_socket 0.5.5` (Apache-2.0, undeklarierte MSRV) ergänzt bytes/
dns-parser/libc/rand und bietet IP-Sockets statt der benötigten Unix-Pfad-API;
es wird weder übernommen noch als compilergeprüft bezeichnet. Frische OSV-
Abfragen der exakten Kandidatenversionen liefern keine indizierten Advisories;
das ist weder transitives Audit noch Zertifizierung lokalen Codes.

Der gewählte Host verwendet `http-wasm-host-go 0.7.0` und `wasi-go 0.8.0`.
Tatsächlich kompilierte Imports passen zu seiner WasmEdgeV2-Erweiterung; schmale
geprüfte Gast-FFI liefert Unix-/IP-Connect, nichtblockierende Preview1-Ein-/Ausgabe
und Polling mit einer absoluten Frist. Host-Socket-Optionen für Empfangs-/Sende-
Timeouts sind nicht unterstützt. Das gepflegte `wasi-go`-Repository ist zu
dispatchrun umgezogen; seine geprüfte Quellrevision ist
`43bb9af840990928135ff2d372d2af8648431680`. Paket-/Quell-/API-Prüfung und echte
Host-Ergebnisse sind getrennt aufgezeichnet. Diese Auswahl nur für die Fixture
übernimmt weder Produktionsmiddleware noch schließt sie die
[Antwortstrom-/Lebenszyklusanforderungen](ADR-005-native-host-bindings.de.md#traefik-host-api-beobachtung-2026-12-24) ab.
