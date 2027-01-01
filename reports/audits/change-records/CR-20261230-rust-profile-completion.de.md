# Change Record: CR-20261230-rust-profile-completion

**Sprache:** [English](CR-20261230-rust-profile-completion.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261230-rust-profile-completion |
| Datum (UTC) | 2026-12-30 |
| Basis-Revision | `5c93451466c71a910254f68ee67d14451f488ca0` |
| Geprüfte Implementierungsrevision | `ab813205e5a9b6d361314d9cb2c43e510dc28cd4` |
| Geprüfte Framework-Revision | `df38935ade8ef9a1d0eea22f0e26b0abbc40519c` |
| MTP1-qualifizierte Parent-Revision | `02034754fe3927d92836903bed8fa230c722e186` |
| MTP1-qualifizierte Framework-Revision | `09af377d815a7fa4bce955a19997c822cd91ed71` |

Status: `IN_PROGRESS`. Vollständige Profilabnahme: `0/9`.
Dieser Record begleitet den aktuellen Parent-Migrations-PR und wird für spätere
Pakete desselben PRs fortgeschrieben. Die Apache-Ergebnisse gelten nur für den
protokollierten Quellstand und Prefork/H1. Ein späterer Dokumentationscommit ist
kein neuer Lauf und qualifiziert keinen neueren HEAD zur Laufzeit.

## lighttpd-Rust-Host-ABI-Bibliothek, 01.01.2027

Das neue `modsecurity-connectors/lighttpd/host-abi/` enthält die echte Rust-
Hostbibliothek, tatsächliche Bindgen-/Layoutgeneratoren, SDK-Deklarationswrapper,
Definitionenverzeichnis, Herkunftsangaben und EN/DE-Anleitung. Ihr eigenständiger
Workspace führt keine SDK-Pflicht oder neuen Defaultfälle im Root-Workspace ein.
Der Komponenten-Lock wurde durch Cargo aus bestehenden Parent-Paketidentitäten
erzeugt; kein Drittanbieterpaket wird aktualisiert. Normaler Parent-Hostproduzent
und getrennte Framework-Aufnahme für Rust-Hosts sind noch offen; der bisherige
Consumer für C-gepatchte Hosts bleibt unverändert.

Ein vollständig frischer normaler Cargo-Lauf auf tatsächlichem Rust1.100.1
besteht alle33reinen und alle36nativen eigenen Methoden mit0Fehlern/ignorierten/
gefilterten Fällen. Das sind36eindeutige Definitionen in beiden Feature-
Auswahlen. Alle21echten SDK-Typdatensätze erzeugen kompilierte Rust-Const-
Assertions; bindgen erzeugt0zusätzliche Laufzeit-Layouttests. Tatsächliches NM
definiert jeden der33benötigten Rust-Exporte genau einmal. Das statische Archiv
`38a8c5cd70cb33c83599a1d6132497c0080b90b139205ae3fad284910cb13ea6`
und beide echten Test-ELFs wurden unabhängig erneut gehasht. Ergebnis8437c90c
und unabhängiger Artefaktreview95ed2180binden Snapshot1ec3ee2a,685Eingaben,
fünf Werkzeuge, gewählte lighttpd1.4.85-Deklarationen und libclang21.1.8.
Die originalen C-Implementierungen bleiben bytegleich; das frische SDK projiziert
nur vier Deklarationsheader. Die nativen Features berücksichtigen das tatsächlich
definierte HAVE_SPLICE.

Frühere Fehler bleiben erhalten: Der vorhandene Bereichstest lieferte hinter
EOF zuerst-2statt0; Begrenzung der vorzeichenbehafteten Restlänge korrigiert dies
bei unveränderten Assertions. Der erste native Build meldete danach13SDK-
Namensdiagnosen; sechs Konstantenaliase werten jetzt tatsächliche Headermakros
aus, und der Layoutgenerator bildet C `proc` auf tatsächliches Rust `proc_` ab,
ohne C-Feld oder Offset zu ändern. Keine numerisch handgeschriebene ABI und
kein C-Implementierungsshim werden eingeführt.

Der erste strenge All-Target-Clippy-Nachlauf behält sein FAIL. Der korrigierte
Stand besteht jetzt die normalen33/36Tests,21SDKlayouts,33Exporte und Clippy
aller Targets mit `-D warnings`. Ergebnis `3bac00b3` bindet Quelle `01cf5e07`
und Archiv `e9f0435d101066126af9f72514d14dacb7aa46d2fd8cb4d7e69d982623f630d1`.
Die ursprüngliche V3-Qualifikation bleibt verlustfrei in einer vollständig
zurückgelesenen47-Dateien-Capsule erhalten. Dieser Nachlauf nutzt normales
Cargo-Abhängigkeitscaching im aktuellen nicht versiegelten Komponentenworkspace;
er beansprucht kein weiteres kaltes Target. Eigene API-Safety-Verträge,
Tupelinitialisierung und ein identischer u32-Cast sind korrigiert. Generierte
Bindings verwenden dieselbe isolierte Lintgrenze wie vorhandene Parent-FFI-
Module; eigener Code behält strenges Linting. Die bestehende Const-Assertion
weist auch einen tatsächlichen SDK-/Feature-Widerspruch ab.

Rust1.90, Parent9, echte externe Objekt-/Rebind-/Delegatennachweise, finaler
Host-/Modullink und Laufzeitabnahme bleiben offen. Dieser Bibliotheksstand
ersetzt den aktiven C-Hookpfad nicht und nimmt kein Profil ab.
Die Gesamtmigration bleibt IN_PROGRESS,0/9. Quellpaarzulassung und echte CI
am neuen Head sind eigene Liefernachweise;065cbdb3qualifiziert keine neuen Dateien.

### Öffentliche SDK-Projektion und echte externe Objekte

Das neue offline arbeitende project_sdk.py und die bytegleiche Datei
declarations-only.patch reproduzieren den Quellschritt über den versionierten
Versionsvertrag. Elf eingefrorene Framework-Verhaltenstests scheitern zuerst
allein an der fehlenden Implementierung und bestehen anschließend ohne Skips.
Ruff und funktionaler Quellreview bestehen. Die getrennte stdlib-Messung deckt
217/268 ausführbare Projektorzeilen ab (80,9701%, Zeilen-, keine Branchabdeckung);
kein Paket ist installiert. Das normale55-Test-Aggregat besteht getrennt. Der
literale Patch erhält dasselbe dateigenau eingegrenzte Git-Whitespace-Datenattribut
wie der vorhandene releasegebundene Patch; Kontextbytes und Upstream-Einrückung
bleiben erhalten. Die tatsächliche CLI projiziert
das ausgewählte offizielle897120-Byte-Archiv:340Dateien/5632313Originalbytes,
mit vollständigem Readback identisch zur konfigurierten SDK-Quelle (Receipt
`0ca41296`). Die reine Quellphase belegt6537600B innerhalb ihrer getrennten
16MiB-Reserve. Eine vorläufige Metadatenprognose nahm fälschlich weniger als
4MiB an und stoppte vor Erzeugung einer Ausgabe; die gemessenen5,6MB werden
finanziert und nicht durch veränderte Produktgrenzen verborgen.

Ein getrennter tatsächlicher CMake-Lauf baut jetzt alle59 frischen Objekte:
58aktive Produkteinheiten und den ursprünglichen Lemon-Generator. Originale
Releasedateien, config.h, neun konfigurierte Rezepte und tatsächliches
BUILD_TESTING=ON bleiben gleich. Ursprüngliche Warn-/ABI-Flags und18zusätzliche
Sektions-/Inliningkontrollen bleiben erhalten. Ergebnis `bb8f0d88` bindet echte
Objekt-/Tool-/Befehlsidentitäten und Zeitstempel. Der beobachtete SDK-Stagepeak
beträgt19925848B, Compiler-TMP/Otherpeak254154B; die ursprünglichen140GiB-/
Freiraumgrenzen bleiben. Das ist externe Objektproduktion, kein final mit Rust
verknüpfter Host und keine Laufzeitabnahme. Rebinding, sechs Originalhelper-Aliasse,
finaler33-Provider-Link, Parent9 und Hostabnahme bleiben offen.

### Parent-Owner: Entwicklungsstand und Typprüfung (2027-01-01)

Das opt-in Feature `native-rust-host-abi2` aktiviert `native-patched` und die
Parent-Ownerregistry/Slothelper mit `Box`. Das siebenteilige OwnerV3-Overlay
umfasst Lighttpd-Paketmanifest, Buildskript, nativen Adapter und dessen vier
Owner-/Slot-Implementierungs-/Testmodule. Es wählt das echte generierte SDK über
`LIGHTTPD_HOST_SOURCE`, `LIGHTTPD_HOST_BUILD` und die NUL-getrennte Argumentdatei
`LIGHTTPD_HOST_CLANG_ARGS`. Ohne das neue Feature bleiben bisheriger Build-/
Resetcode und drei vorhandene native Testdefinitionen bytegleich; dieser
Checkpoint ändert keine Abhängigkeiten oder Lockdateien.

Das eingefrorene Parent-Paket besteht `cargo clippy --all-targets` mit
`--locked --offline`, `--no-default-features --features native-rust-host-abi2`
und `-- -D warnings` auf physischem Rust `1.100.1`, libclang `21`, lighttpd
`1.4.85` und libModSecurity `3.0.19`. Ergebnis `2ac2a5ec` und Log `9d61382c`
binden diese private Quellprojektion; spätere Veröffentlichung ist kein neuer
nativer Lauf. Alle neun eigenen nativen Methoden sind typgeprüft, nicht als
vollständige native Suite ausgeführt. Die vier reinen std-Slotmethoden bestehen
getrennt tatsächlich auf Rust `1.100.1` und `1.90.0` (Ergebnis `1ea0c1cb`). Der
frühere reine Library-Befehl endete mit Exit null; sein Wrapper behält den
Ressourcenlimit-FAIL (`0b252a5e`), getrennt von der später erfolgreichen
All-Target-Typprüfung. Kein alter Fehler wird umetikettiert.

Die Ausführung aller neun nativen Methoden, vollständige Host-ABI-MSRV-
Qualifikation, finales externes Rebinding/Delegate-Linken, Rust-Host-Builder
und Framework-Consumer sowie HTTP-/Profilabnahme bleiben offen. Frühere
Host-ABI-Bibliotheksbelege werden durch diesen Parent-Checkpoint weder erneut
ausgeführt noch erneuert. Das Entwicklungsfeature ist kein fertiger Rust-Host-
Build-/Laufzeiteinstieg. Status bleibt `IN_PROGRESS`, vollständige Abnahme
`0/9`; andere Profilhistorien und bestehende Consumer bleiben erhalten.

### Parent: echter Native9-Testlink-Checkpoint (2027-01-01)

Der öffentliche Quellstand enthält jetzt das exakte dreiteilige V3-Overlay:
Lighttpd-Manifest, Buildskript und `build-support/host-test-link.rs`. Das opt-in
Feature `native-rust-host-test-link` aktiviert `native-rust-host-abi2` und liest
eine absolute Datei `LIGHTTPD_HOST_TEST_LINK_ARGS` mit NUL-terminierten
UTF-8-Argumenten. Es erhält ausgewählte 56-Objektreihenfolge, gewöhnliches Rust-
Archiv, die geschlossene Liste mit 53 zulässigen Retentionsnamen und Bibliothekssuffix. Echte Runnerobjekte
dürfen ihren ursprünglichen Basename oder genau zwei ASCII-Ziffern plus
Bindestrich und diesen Basename verwenden. SHA-/SDK-/Compilerqualifikation der
Eingaben bleibt beim Produzenten. Das echte Server-`main` wird nur in einer
getrennten Testlink-Kopie umbenannt; kein C-Ersatzprovider oder Layoutfixture
ersetzt die ausgewählten externen C-/Rustdefinitionen.

Der dauerhafte Cargo-Integrationstest `tests/host_test_link.rs` importiert den
Helper mit `#[path = "../build-support/host-test-link.rs"]`, referenziert `emit`
und erhält alle elf V3-Parsermethoden inline mit unveränderten Assertions.
Diese Fälle bestanden tatsächlich auf physischem Rust 1.100.1 und 1.90.0
(`9a73d87b`); diese Quellintegration behauptet keine erneute Ausführung des
neuen Cargo-Harness. SPDX-Header und Formatierung mit physischem Rust1.90 bleiben
erhalten. Neun Zielassertionen, bestehende View-/Stock-/Patched-Tests, Legacyroute,
Root-Lock, Abhängigkeiten, Pins, Gitlink und MRTS bleiben unverändert.

Ein normaler Parent-Lauf auf physischem Rust 1.100.1 verwendete `cargo test --locked
--offline --lib -p modsecurity-connector-lighttpd --no-default-features --features
native-rust-host-test-link` mit echtem generiertem SDK und echten Providern.
Das rohe Testlog `683f4740` meldet 15/15, 0 failed/ignored/filtered: 9 Zielmethoden,
4 bestehende Viewmethoden und 2 Stock-/Patched-Methoden. Das ursprüngliche
Gesamtergebnis `0af46b0e` bleibt FAIL: Roots Nachverarbeitung zählte fälschlich
alle 13 `native_patched::*`-Methoden als genau 9 Ziele. Dieser Zählfehler trat nach
dem erfolgreichen Cargo-Testprozess auf; Clippy wurde von diesem Wrapper nicht
erreicht.

Unabhängiger Readback `9158cc36` bestätigt 15 Namen und die exakte 9-Zielteilmenge,
alle 115 Linkargumente der NUL-Datei (56 echte Objekte und 53 Retentionsroots), das
gebundene Rust-Archiv `e9f0435d` und 2260 neu gehashte geschützte Dateien. Seine
Aussage ist auf tatsächliche Tests/Linkeingaben/Artefaktreadback begrenzt. Der
Registry-Vorhervergleich lag in Roots Prozesszustand und wurde durch dieses
Review nicht unabhängig wiederholt. Getrenntes Ergebnis `1c1c09a3` / Log
`671070ed` hält tatsächliches All-Target-Clippy `-D warnings` PASS für denselben
Library-/Testlinkumfang fest; der unabhängige Readback hat diesen Clippybefehl
weder erneut ausgeführt noch unabhängig qualifiziert. Die Quellprojektion
verwendet lighttpd 1.4.85, libclang 21 und libModSecurity 3.0.19.

Das frühere Objektergebnis `6421835e` und unabhängige Review `435280a0`
qualifizieren 23 Rebindings, sechs reine C-Helper und 20 echte C-Aliasse vor dem
Testlink. Ein getrennter echter Lauf mit sechs Tools erzeugt nun Host und zwei
separate Modul-DSOs aus den 56/1/1 Eingaben (`0f23fb0d`), prüft alle 33 Rust-
Exporte, 20 echten C-Aliasse und `main` und erhält die Originaleingaben. Ein
normaler Parent-`cargo build --lib` mit `native-rust-host-abi2` und ohne das
Testlink-Feature besteht ebenfalls (`9fcdb7f5`): natives Modul
`619c4a1db65d487bc70eff310cdefe3721bced1960d48839244e2ae205680ef1`,
1687440 Bytes. Unabhängiger tatsächlicher Artefaktreview dieser neuen Link-/
Modulausgaben bleibt offen. Kein Host wurde ausgeführt. Vollständige native
MSRV-Qualifikation, Integration von Rust-Host-Builder/Framework-Consumer und
HTTP-/Profilabnahme bleiben offen. Die Quellmetadaten ergänzen nur Helper und
dauerhaften Harness: 358 Parent- plus 127 Framework-Eingaben, 485 vollständige
Referenzen, 13 Core+1 Offline und unverändert 70 Selektoren/92 Defaultfälle. Es
entsteht kein zusätzliches öffentliches Profil. Formatierung und kanonische
Metadatenautoren sind die Integrationsprüfungen; Cargo-/Harness-/Doku-/
Zulassungsprüfungen des aktuellen Quellstands und Hosted-CI bleiben getrennte
Root-Arbeit. Die Gesamtmigration bleibt `IN_PROGRESS`, 0/9.

## NGINX-Integration gepufferter Antworten, 30.12.2026

Zehn Rustdateien integrieren ausdrückliche Bodymodi, begrenzte anonyme
Antworterfassung, einmalige Allow-Wiedergabe und erzeugte Ablehnung vor Commit.
Streamingstandard und ursprünglicher Core-Owner bleiben erhalten. Body-/Header-
Close verwenden die Verträge der gewählten unveränderten NGINX1.31.11-Aufrufer;
P4 ohne Body erhält ausdrücklich reine Headersemantik, ausstehende erzeugte
Ausgabe lässt nur leere Drains zu.

Die finalen privaten Ausgabetests sind auf echtem Rust1.90.0 und1.100.1 identisch:
27 ausgeführt,0failed/ignored/filtered nach echtem RED20pass/7semantischen
Assertionfehlern. Der frühere26er-Checkpoint bleibt erhalten. Root prüft alle zehn
Quellhashes, reviewt die zwei vorherigen Funktionsblocker und formatiert nur die
integrierten Kopien mit physischem1.90; private Quellen/Tests bleiben unverändert.

Die folgende normale Stable-Qualifikation ist am 2026-12-31 protokolliert.
Der qualifizierte Stable-Checkpoint verwendet Parent
`1064c09d57a9bff3aadb779c19247e619bf56c72` und Framework
`9e7ff47907235a625252c8d49d4c35175318943f`, unveränderten Stock-NGINX
`1.31.11`/H3, SDK `3.0.19` und physisches Rust `1.100.1`. Der vollständige normale
Paket-/FFI-Build besteht; alle 36 Libtests bestehen mit 0 failed/ignored/filtered,
und Clippy aller Targets besteht mit `-D warnings`. Modul
`682bcb6965ba43f28388ef3edd100dd24656fa3b3b9745354e6c0b042415b4ab`
bleibt nach der Qualifikation unverändert.

Ergebnis `nginx-buffered-stable-resume-v1/result.json` (`4ceff5c9`) und unabhängiges
`independent-qualified-review-v1.json` (`be2a21ac`, 53 checks/0 findings) halten diesen
Checkpoint fest. Das neue
`productions/nginx-1.31.11-rust-1.100.1-BUILD-REVIEW.json` (`fbae259d`) besteht den
gewöhnlichen Framework-Consumer `select_artifacts` mit 26 Inputs ohne Neubuild.
Der historische DRAFT, initiale STOP und 58 Produktkeeper bleiben unverändert.

Die spätere Framework-Startkorrektur erhält alle 35 bestehenden Katalogtests,
15 Originalphasentests und 5 neuen Startregressionen; der integrierte 55-Test-Lauf
und Ruff bestehen. Das ändert die aufgezeichnete Quellidentität des Builds nicht.
Das MSRV-Ergebnis `c1f82228` besteht den vollständigen normalen Paket-/FFI-Build
mit physischem Rust `1.90.0`, alle 36 ungefilterten Libtests mit
0 failed/ignored/filtered und Clippy aller Targets mit `-D warnings`. Sein Modul ist
`ab99bb9c3a4ccbc3077926126f3477d4a2a21da89c744f68a7a4ed4ce4314d21`.
Der unabhängige Datenreview `d54902f5` umfasst 15 Gruppen und bleibt ein Teilreview.
Root schloss seine sieben Restgruppen in
`root-completed-qualified-review-v1.json` ab; ein unabhängiger Gesamt-PASS wird
nicht behauptet. Der MSRV-PASS-BuildReview `16defc2c` besteht den tatsächlichen
gewöhnlichen Consumer.

Der tatsächliche H1-Originalfalllauf verwendet Parent
`e6f4249c3bd1b8cad53c5eeaccbfe56ac922e0e5` und Framework
`95b29e1945740bf0d96f0948dba54f9ae12d1da8`. Jeder Compiler führt vier normale
CLI-Lanes mit fünf unveränderten Deny-Originalen aus: P1-Paar und P2/P3/P4.
Zusammen sind das acht CLI-Läufe, 10 Transaktionen, 42 Events, 10 normale
P5-Cleanups und vier Origin-Requests; HTTP- und native Readiness-Transaktionen
sind jeweils 0. Jede Cleanupgruppe endet mit 0 PIDs. Ergebnis `f810d043` und
unabhängiger gespeicherter Hostreview `f0c430fe` bestehen; die Compilerergebnisse
behalten getrennt Stable `0382161d` und MSRV `d60d1fe9` als Identität.

Der neue H3-Lauf mit Parent `2b82f642` / Framework `a24fa31a` besteht auf
beiden physischen Compilern mit den unveränderten qualifizierten Modulen:
zwei normale CLI-Läufe,42 HTTP-Fälle,40 native Transaktionen,192 Events und
40 normale P5-Cleanups. Buffered-Allow liefert jeweils exakt18 Bodybytes mit
Digest `c09c17ba`; ursprünglicher Worker-/Transaktionsowner bleibt über Precommit-
P4/EOS und P5 erhalten. Ergebnis `53551cd9` und unabhängiger gespeicherter
Datenreview `920d67dc` bestehen. Initiale und neu geladene Worker nutzen65534;
Cleanup ist ungezwungen mit0 verbliebenen Host-PIDs. Der erste Preflight-BLOCKED77
`26a3602e` bleibt erhalten. Genau ein öffentliches www chmod0755 korrigiert
Umask0077 nach echtem RED/GREEN und101 bestandenen Lanetests.
Die neuen H2-Läufe mit Parent `dd3f2899` / Framework `6a373347` bestehen auf
beiden Compilern: zwei normale CLI-Läufe,36 HTTP-Fälle,34 native Transaktionen,
162 Events und34 normale P5-Cleanups. Initial-/Reload-TLS1.3/h2-Wiredaten, echte
Strict-/Default-Off-Resets, HEAD, parallele/Folgeanfragen und Originalowner bestehen.
Ergebnis `03f8e073` und unabhängiger gespeicherter Datenreview `c95b5d01` bestehen.
Artefakte, Worker-UID/GID65534, Mappings und vollständiges ungezwungenes Cleanup
sind geprüft; alle früheren H3-Belege bleiben unverändert. Diese H2-Lane liefert
keinen zusätzlichen Buffered-Allow-Nachweis. Weitere Profil- und Altcodeablöse-
kriterien bleiben offen; vollständige Abnahme bleibt `IN_PROGRESS`, `0/9`.
Quellabschluss bleibt `321+127/full448`. Rohdaten, STOPs,58 Keeper und Teilreviews
bleiben erhalten. Das stillgelegte Stable-Target darf nie wieder Compilerziel
werden. Frühere Hostresultate behalten ihre eigene Quell-/Artefaktidentität.

Originalfalladapter, Korrektur vorheriger Phasen-Events und Quellregistrierung
sind getrennte Framework-Arbeit. Allein auf Basis dieser Build-/Unitresultate
wird keine C-Referenz retiriert.

## Motivation und Problemstellung

Der Nutzer verlangt den vollständigen funktional gleichwertigen Rust-Ersatz
projekteigener C/C++/Go-Implementierungen und die Fertigstellung aller neun
verbleibenden Profile. Die Ausgangsarbeitsliste inventarisierte 273
C-family/Go-Pfade; eingebettete Implementierungen und Patches erfordern weitere
Klassifizierung und Ersatzprüfung. Inventar oder reine Quellentfernung
belegen keine Gleichwertigkeit.

Das erste ausgewählte Parent-Paket ist die Apache-Responsefilter-Änderung in
`modsecurity-connectors/apache/src/ffi/response.rs`, Quellübergang
`d409` → `8b5`. Es behandelt `AP_FILTER_ERROR` und leere Datenbrigaden und ist
in Implementierungsrevision `ab813205e5a9b6d361314d9cb2c43e510dc28cd4` integriert.
Der zugehörige Framework-GET/P4-Caller und seine Regressionen sind eine getrennte
Repository-Änderung; die tatsächlichen Hostläufe verwenden Framework
`df38935ade8ef9a1d0eea22f0e26b0abbc40519c`.

## Akzeptanzkriterien

Das Apache-Inkrement benötigt Kompilierung der aktuellen Quellen, fokussierte
Native-Tests, Clippy und passende echte Hostbeobachtungen. Die protokollierten
Stable-Prefork/H1-Paketprüfungen bestehen jetzt unter den unten gebundenen
Identitäten. Weitere MPM-, MSRV-, Originalfall- und vollständige Profilabnahmen
bleiben eigene Anforderungen. Reine Framework-Ergebnisse ersetzen keine
Parent-Code- oder Hostprüfungen.

Die Migration muss Verhalten für Apache native, NGINX native, HAProxy HTX,
Envoy ext_proc, Envoy ext_authz, Traefik native-UDS, Traefik forwardAuth,
lighttpd patched native und lighttpd stock sidecar erhalten. Jede
Projektimplementierung wird erst nach der passenden Gleichwertigkeits- und
Hostevidenz ihres Rust-Ersatzes retiriert; Referenzen mit exakter Revision
bleiben außerhalb des retirierten aktiven Baums erhalten. Vollständiger
Abschluss verlangt weiterhin die übrige Implementierungsarbeit und `9/9`
abgenommene Profile.

## Implementierungsentscheidung und Begründung

Die Arbeit setzt vorhandene Rust-Implementierungen fort und gleicht fehlendes
Verhalten paketweise ab. HAProxy direct Rust ist vorhanden; HAProxy SPOP wurde
aus dem verbleibenden Umfang entfernt. Traefiks eigene Go-Implementierung und
lighttpds eigene Hook-Implementierung bleiben Ersatzarbeit. Diese Fakten
allein qualifizieren keines ihrer vollständigen Profile.

Das Apache-Responsedelta verwendet den bestehenden Rust-/Native-Callbackvertrag.
Seine begrenzte echte Hostregression, der originale P3-Fall, zehn Rust-Unittests
und All-Target-Clippy bestehen jetzt mit Rust `1.100.1`, Apache `2.4.72`
Prefork/H1 und libModSecurity `3.0.19`. Beide Hostläufe verwenden dieselbe
Rust-DSO und Apache-ABI. Die externe Engine bleibt über `modsecurity-rs`
angebunden und wird nicht ersetzt. Root verantwortet separate Framework-Caller,
Tests und offizielle Metadaten.

Für Traefik native-UDS hat der Nutzer ausdrücklich volle Funktion gewählt:
fehlende externe Host-API vorbereiten und Abnahme bis zu deren Verfügbarkeit
offen halten. Vorhandene UDS-Socketunterstützung ist nicht der Blocker. Ein
privater EN/DE-API-Vorschlag und versionierter Regressionsvertrag sind
vorbereitet: 112074 Bytes und 35 `NOT_RUN`-Vektoren. Streamingcallbacks,
begrenzter Spool/Backpressure, tatsächliche Write-/Aborteffekte und
Lifecycle-Anforderungen sind beschrieben; die Implementierung ist
`NOT_IMPLEMENTED`, es gab keine Upstream-Veröffentlichung und keine gepufferte
Herabstufung. Die vollständige Native-UDS-Abnahme bleibt offen. Ein künftiges
H2-Reset-ACK benötigt zusätzlich explizite typisierte Rust/MSE1-Serviceunterstützung;
das bestehende H1-Abort-Outcome darf nicht als H2 umetikettiert werden.

Getrennt bestehen für den Framework-Rust-MTP1-Testpeer jetzt Stable-/MSRV-
Component-, Service-, Vier-Unit- und strenge Clippy-Gates samt unabhängigen
Datenreviews. Root entfernte lokal nur dessen qualifizierte Go-Testfixture;
produktive Go-Middleware und obige externe Native-UDS-API-Anforderung bleiben.

## Geänderte Dateien

- Parent-Implementierung: `modsecurity-connectors/apache/src/ffi/response.rs`; Root verantwortet die Integration.
- `modsecurity-connectors/README.md` / `modsecurity-connectors/README.de.md` und `docs/AI-HANDOFF.md` / `docs/AI-HANDOFF.de.md`: aktueller Neunprofilumfang, quellgebundene Peerergebnisse und offene Anforderungen.
- `reports/audits/change-records/CR-20261230-rust-profile-completion.md` und `reports/audits/change-records/CR-20261230-rust-profile-completion.de.md`: dieses Fortschrittsrecord-Paar.

Spätere Parent-Pakete aktualisieren denselben Record und dessen Dateiliste.
Framework-GET/P4-Caller, Tests und Metadaten bleiben eine getrennte Änderung.
Der Traefik-API-Vorschlag ist privates Aufgabenmaterial, kein weiterer
versionierter Bericht und keine Produktimplementierung. Dieses
Parent-Paar wird neben dem bestehenden Framework-Recordpaar fortgeschrieben;
die Fixtureentfernung gehört zu dessen getrennter Quelländerung.

## Ausgeführte Befehle

Die folgenden Angaben sind aufbewahrte beobachtete Ergebnisse, keine in diesem
Recordupdate erneut ausgeführten Befehle. Tatsächliche argv, ausgewählte
Umgebung und Stagestatus stehen in
`finish-nine-profiles-20261230/apache-native-stable-prefork-v2/result.json`.

| Befehl oder Verfahren | Tatsächlicher Status | Evidenzebene |
| --- | --- | --- |
| Frühere native `ci/tools/new-change-record.py create` und `check` für diesen Record | Exit 0; gepaarte Scaffolds und Recordschema PASS. | Nur Dokumentationsstruktur. |
| Frühere Framework-Apache-Regression | RED: ein Fehler, `47 != 48`. | Caller-/Testregression, keine Parent-Runtime-Evidenz. |
| Frühere Framework-Apache-Native-/Katalog-Unitmodule nach dem Port | Exit 0; 51 PASS: 23 Native-Caller- und 28 Katalogtests. | Framework-Unitebene, getrennt gebunden. |
| Früheres Ruff für beide geänderten Framework-Pythondateien | Exit 0. | Begrenzter Python-Lint. |
| Früheres physisches Rust-1.90-rustfmt, response.rs, Edition 2021 | Exit 0; Stable-rustfmt war an diesem Checkpoint nicht verfügbar. | Nur Quellformatierung. |
| Erster privater Supervisorversuch | Setup-`STOP`: `TypeError`, `'PosixPath' object is not callable`; null Childstages und null Native-Receipts. | Aufbewahrter Setupfehler vor jedem Child; kein Produkt-FAIL und kein natives RED. |
| Physische `rustc`-, Cargo-, rustdoc-, SDK- und Apache-Identitätsprüfungen im v2-Lauf | Exit 0; Rust/Cargo/rustdoc `1.100.1`, LLVM `23.1.5`, SDK `3.0.19`, Apache `2.4.72`. | Tatsächlich ausgewählte Tool-/Hostidentitäten. |
| `cargo fetch --locked --target x86_64-unknown-linux-gnu` | Exit 0; eine überwachte Dependencystage. | Abhängigkeitsverfügbarkeit, keine Hostqualifikation. |
| `/var/tmp/codex/ModSecurity-test-Framework/runs/rust-migration-20261222/venv3153-base-sync/bin/python -B -P -m connector_native_tests.apache_native --apache-prefix /var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222/apache-2.4.72/prefix --worker-parent /var/tmp/codex/ModSecurity-conector/finish-nine-apache-workers-20261230-v2 --mpm prefork --empty-p4-precommit` | Exit 0; 48 Prüfungen PASS, 45 originale native Transaktionen, 209 originale Events, 45 normale P5-Cleanups. | Tatsächlicher Apache-Prefork/H1-Paketlauf. |
| `/var/tmp/codex/ModSecurity-test-Framework/runs/rust-migration-20261222/venv3153-base-sync/bin/python -B -P -m connector_native_tests.apache_catalog --apache-prefix /var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222/apache-2.4.72/prefix --worker-parent /var/tmp/codex/ModSecurity-conector/finish-nine-apache-workers-20261230-v2 --mpm prefork --case tests/cases/no-crs-baseline/deny_response_header_marker_403.yaml` | Exit 0; originaler P3-YAML-Fall PASS; 1 Originalfall plus 1 Readiness-Transaktion, 10 Events, 2 normale P5-Cleanups. | Originalfall auf echtem Host; 239 Client-Bodybytes entsprechen 239 Accesslog-Bodybytes. |
| `cargo test --locked --offline -p modsecurity-connector-apache --lib` | Exit 0; 10 bestanden, 0 fehlgeschlagen, 0 ignoriert. | Rust-Komponententests im selben erzeugten ABI-Target. |
| `cargo clippy --locked --offline -p modsecurity-connector-apache --all-targets -- -D warnings` | Exit 0. | All-Target-Clippy mit verbotenen Warnungen in diesem ABI-Target. |
| v2-Supervisoraggregat | `PASS`, Exit 0; 2026-12-30 09:59:03–10:01:33 UTC. | Diese begrenzte lokale Phase; keine gehostete CI oder vollständige Profilabnahme. |
| Protokollierte Stable-/MSRV-Rustpeer-Tests und All-Target-Clippy `-- -D warnings` | Je Compiler Exit 0; je 4 Rust-Tests, 0 fehlgeschlagen/ignoriert; begrenztes Clippy PASS. | Peerquellpaar und Receipts unten. |
| Protokollierte Stable-/MSRV-Component- und Produktservice-Peerläufe | Vier Läufe PASS; zusammen 16 normale Transaktionen / 64 Originalevents / 16 normale P5. | Signalkontrollen getrennt gezählt; keine Traefik-Hostqualifikation. |
| Unabhängige Stable-/MSRV-Stored-Data-Reviews | PASS für beide aufbewahrten Ergebnissätze; keine neue Native-Ausführung. | Exakte unabhängige Reviewhashes unten. |

Die Tabelle übernimmt die wörtlichen Native-argv aus dem aufbewahrten Ergebnis.
Framework-PR `345` behält seine eigene Quellgrenze; keines der Parent-PASS-
Ergebnisse wird daraus abgeleitet.

## Security-Auswirkung

Dieses Paket betrifft Migrationsverhalten und Evidenzführung. C-Befunde oder
eine neue Sicherheitsbewertung sind nicht enthalten. Bestehende Validierungs-
und Testanforderungen bleiben anwendbar.

## Runtime-Evidence

Die Apache-Beobachtungen unten sind an Implementierung
`ab813205e5a9b6d361314d9cb2c43e510dc28cd4` und Framework
`df38935ade8ef9a1d0eea22f0e26b0abbc40519c`, Profil
`apache-rust-native-prefork-h1`, physisches Rust `1.100.1`, Apache `2.4.72` und
libModSecurity `3.0.19` gebunden. Beide Summaries erfassen den Parent-Worktree
als dirty und den Framework-Worktree als clean; die exakten Quelldigests unten
identifizieren den beobachteten Stand. Das sind keine Clean-HEAD- oder
späteren HEAD-Runtime-Behauptungen.

| Bindung | SHA256 |
| --- | --- |
| Parent-Rust-Quellbundle | `554b3b13fc0dbfb246318f93d6537f39791849a600b766425129c4fd1d5ec621` |
| Framework-Quellbundle | `ea56fd4aacc918255ddd33d16e431271c64c9a26e44d3ccf3f1290c2d697b942` |
| Ausgewählte response.rs | `8b5b6951859700508fad0b2c8a65146c9a95cb0f2ec9676a661cd376e573b30e` |
| Rust-DSO beider Hostläufe | `a67a6964fda00f31b63b02e2cdb14b7564d90ca342ac3d90d392836c54dff140` |
| Apache-ABI-Identität beider Läufe | `e66a15ee315b183471d477271120baf6e9f7f6241db151585207f338d1f2848d` |

Die GET/P4-Prüfung mit leerer Antwort nutzt echte native Regel `992006`.
Ihr ursprünglicher Responsedatensatz hat 0 gesehene/geprüfte Bytes,
`eos_seen=true` und `headers_sent=false`, `body_started=false`,
`response_committed=false` beim nativen Deny. Der Client erhält HTTP 403.
Null geprüfte Originalentitybytes bedeuten nicht, dass die erzeugte
Ablehnungsseite keine Bytes hat.

Der unveränderte originale P3-YAML-Fall erzeugt HTTP 403 mit 239 Client-Bodybytes
und 239 Accesslog-Bodybytes. Seine eine Originaltransaktion ist von der
zusätzlichen Readiness-Transaktion getrennt. Beide Host-Summaries prüfen
originale Common-Projektion/-Verknüpfungen und vollständiges Cleanup:
Master-Exit 0, Prozessgruppe beendet, private Workerprojektion entfernt und
Echo-Backend gestoppt. Rust-Tests und Clippy verwenden dasselbe ABI-Target;
der DSO-Digest bleibt unverändert.

Aufbewahrte private Receipts unter `finish-nine-profiles-20261230/`:

| Receipt | SHA256 |
| --- | --- |
| `apache-native-stable-prefork/result.json`, aufbewahrter Setup-STOP | `cfc6e6449471a758068bc1f552e79cd957ce405aaffc6cd6a2ecbfdf2655b18e` |
| `apache-native-stable-prefork-v2/result.json` | `903a2d6524ccfe06d8c2415adaa1a70b03400613b1794ba295dc8a79f3bf38de` |
| `apache-native-stable-prefork-v2/output/native/apache-native-h9zt5lgf/summary.json` | `61dc97bbaffca1daac65f5c09748fe67786148911c7797680c2d346e9896c663` |
| `apache-native-stable-prefork-v2/output/catalogue/apache-native-4sag37f3/summary.json` | `17d07c1f74737b4bdd6523eb9f82b9bac4bc4306cacaed4392c1374da3a7ed25` |
| `traefik-external-host-api/SOURCE_READY.json`, nur privater Vorschlag | `b720f78505006707b70186808e115d6cbc58a9dcf0d0e7a7c7e2d487ab43d874` |

Dieses Recordupdate verändert keinen Produktcode. Eine spätere
Dokumentationsrevision erweitert die protokollierte Runtime-Evidenz nicht auf
andere Quellen oder Profile. Die vollständige Profilabnahme bleibt `0/9`.

Der Rust-MTP1-Component-/Service-Peer ist für das getrennte protokollierte
Quellpaar Parent `02034754fe3927d92836903bed8fa230c722e186` / Framework
`09af377d815a7fa4bce955a19997c822cd91ed71` mit SDK `3.0.19` qualifiziert.
Stable verwendet physisch Rust `1.100.1` / LLVM `23.1.5`, MSRV Rust `1.90.0`
/ LLVM `20.1.8`. Je Compiler bestehen die vier Rust-Tests von `mtp1-rust-client`
(0 fehlgeschlagen/ignoriert) und All-Target-Clippy für `mtp1-peer-fixture` mit
verbotenen Warnungen. Je Compiler bestehen Component- und tatsächlicher
Produktservice-Peermodus: jeder Lauf mit 4 originalen nativen Transaktionen,
16 Originalevents und 4 normalen P5-Cleanups. Über diese vier Läufe: 16 normale
Transaktionen, 64 Originalevents und 16 normale P5-Cleanups.

Jeder normale Servicelauf erfasst 13 Observerframes und 2 erwartete EOF-
Beobachtungen. Separate Admission-/Signal-Kontrollen sind keine normalen
Laufzahlen: je Compiler eine Signal-Kontrolltransaktion mit 4 Fehler-/
Abbruchevents und nativem P5-Cleanup. Diese zwei Kontrollen bleiben vom
16/64/16-Total getrennt. Sämtliche protokollierten eigenen Prozesse, Sockets
und Workerprojektionen sind bei Abschluss entfernt. Unabhängige Stored-Data-
Reviews bestehen für beide Compilerläufe; diese Readbacks sind keine weiteren
Native-Ausführungen.

Die Summaries binden Parent-Rust-Quelldigest
`554b3b13fc0dbfb246318f93d6537f39791849a600b766425129c4fd1d5ec621`
und Framework-Quelldigest
`946a49fa07e44a7e41e1e422ede3bb251d9ccb5949f29fe64f9e89f7d2714b73`
bei Parent dirty/Framework clean. Das qualifiziert den Peervertrag dieser
Quellstände, keinen Clean-/Latest-HEAD oder tatsächlichen Traefik-Hostlauf.

Nach beiden Qualifikationen und unabhängigen Reviews entfernte Root lokal nur
`connector_native_tests/fixtures/traefik_mtp1/rust_peer_test.go`.
Originalbytes bleiben unter historischer Framework-Gitreferenz
`09af377d815a7fa4bce955a19997c822cd91ed71:connector_native_tests/fixtures/traefik_mtp1/rust_peer_test.go`
erhalten, SHA256
`ae31180b603b802ed4fb9bed047c91103ea6ea77d25b906dd799fe622bea4a7a`.
Damit ist der Ersatz dieses Testpeers geprüft; produktive Go-Middleware,
echte Traefik-Hostabnahme und vollständige Neunprofilabnahme bleiben offen.
Aktuelle Quelllieferung oder Runtime-Ergebnisse späterer HEADs werden nicht
abgeleitet.

| Peer receipt | SHA256 |
| --- | --- |
| `traefik-rust-peer-stable-v1/result.json` | `6139692ac01fa8f4558ca3945f27b412f24d86f886af87b308413364e62777a6` |
| `resources/mtp1-stable-independent-data-review.json` | `a78223aa279e95f2d09c68bbec2d3837eb5490268c11aaaf2eaa07851be69551` |
| `traefik-rust-peer-msrv-v1/result.json` | `491395b59d90bba1dfa2df300017431a0a2270965632dd2fdacc98015715b5ac` |
| `resources/mtp1-msrv-independent-data-review.json` | `4419720b958f03858fea34dc93588f9bf0cf783353ddbc7dcfbada657c57e4d8` |

## Bekannte Einschränkungen

Die Gesamtmigration bleibt unvollständig. Übrige C-family/Go-, eingebettete
und Patchimplementierungen sowie alle neun vollständigen Profilgates bleiben
offen. Aktuell verbleiben272 getrackte C-family/Go-/Include-Dateien
(Parent123/Framework149), nach der einen qualifizierten Testfixtureentfernung. Apache
Worker/Event, MSRV und weitere originale P2/P4-Katalogfälle bleiben für dessen
Responsequellcheckpoint NOT_RUN. Die obigen MTP1-Peer-Component-/Service-/
Compilergates sind für ihr exaktes Paar geschlossen; echte Traefik-/produktive
Middleware- und volle Native-UDS-Abnahme bleiben offen. Volle Anforderung und
externe API-Voraussetzung bleiben ohne gepufferte Herabstufung erhalten.

## Verbleibende Risiken

Das bestandene Paket deckt nicht jede MPM-, Compiler-, Protokoll-, Lifecycle-,
Nebenläufigkeits-, Last- und übrige Implementierungsanforderung ab.
Hosteffekte und Originalfälle außerhalb der gebundenen Läufe benötigen eigene
Evidenz. Der private Traefik-Vorschlag beschreibt eine Voraussetzung, nicht
deren Verfügbarkeit oder erfolgreiche Runtime-Implementierung.

## Nicht ausgeführte Prüfungen mit Begründung

Aufbewahrte Apache- und spätere Stable-/MSRV-Peer-Ergebnisse sind beobachtete
Erfolge; für dieses Vier-Record-Dokumentationsupdate wurde nichts wiederholt.
Apache Worker/Event, MSRV und weitere originale P2/P4-/Vollprofilprüfungen
bleiben am gebundenen Checkpoint NOT_RUN. Alle 35 vorgeschlagenen externen
Traefik-API-Vektoren bleiben NOT_RUN und die API NOT_IMPLEMENTED. Echte
Traefik-Host-/produktive Middleware- und vollständige Profilabnahme bleiben offen.

Der offizielle Archivautor erfasst jetzt direkte Rust-Fixturetests ohne
automatische Auswahl: echter RED, danach dieselben acht Python-Tests GREEN;
Ruff/AST PASS. Das erzeugte Archiv enthält 9863 verfügbare Definitionen in744
Quellrecords, darunter die vier tatsächlichen MTP1-Rust-Tests; die stillgelegte
Go-Definition fehlt. Standard70 Selektoren/92 Fälle und Rust13 Selektoren/13
Fälle bleiben unverändert; beide offiziellen Bindingautoren bestehen ohne
Änderung. Auch die13 Peer-Python-Tests bestehen nach Go-Entfernung. Alle fünf
eigenständigen Framework-Dokumentationsprüfungen sowie Parent-Bilingual-/Link-
und Recordschema-Prüfung bestehen. Beim ersten Parent-Bilinguallauf fehlte
CONNECTOR_REVISION; er stoppte vor der Prüfung. Mit explizitem0203/09af-Kontext
besteht der korrigierte Aufruf. Finale Lieferung/aktuelle Head-CI bleiben offen.
Kein neuer Nativlauf, Coverage-, Gesamtmigrations-, Merge- oder späterer-HEAD-
Runtime-Erfolg wird daraus abgeleitet.

## Finaler Diff- und Review-Status

Die bestehende zweisprachige Recordidentität bleibt erhalten. Begrenzte
MTP1-Peer-Compiler-/Component-/Servicegates sind am exakten protokollierten
Quellpaar geschlossen; qualifizierte lokale Go-Fixtureentfernung ist von offener
echter Traefik-/produktiver Middleware-/Vollprofilabnahme getrennt. Apache-
Evidenz behält ihr ursprüngliches Paar und ihren Umfang. Root verantwortet
aktuelle Autoren, Dokumentation, Git/Lieferung und CI. Status IN_PROGRESS,
vollständige Abnahme 0/9.

### Ungenutzten Treiber mit eingebettetem C-Mock entfernen

Parent entfernt ausschließlich `tests/cargo-test.rs`, ein ungenutztes Rust-
Skript mit eingebettetem C-Mock. In den geprüften Projektpfaden wurde kein
ausführender Cargo-/Make-/CLI-/CI-Aufrufer gefunden. Das aktive Feature `mock`
wählt weiterhin `modsecurity-rs/src/mock.rs`; tatsächlicher Aufrufer bleibt
`ci/tools/run-rust-tests.sh`. Die zehn vorhandenen `mock_ffi_test.rs`-Tests
bestanden auf Stable/MSRV im bestehenden Rust-CI52730684124 bei02034754; die
acht geprüften Ersatz-/Aufruferblobs sind unverändert. Die Entfernung ergänzt
keinen C-/Go-Fallback, keine Abhängigkeit und ändert den aktiven Rust-Mock
nicht. Der exakte entfernte Quelltext bleibt beim vorigen Parent9827d4df
erreichbar.

Die getrennte Framework-Änderung entfernt genau diesen kanonischen
Registrypfad und leitet311Parent+124Framework-Bindings (14vollständige Zeilen
mit435Quellen) über ausdrücklich gewähltes `--refresh-rust-membership` ab.
Normale Digest-only-Pflege und Quellzulassungs-Guards bleiben erhalten. Elf
aussagekräftige neue Regressionen erhalten alle elf alten Tests: beobachtet
22Tests/24Assertionsfehler im RED, danach identische22GREEN/0Skips,
unabhängige funktionale Gegenprüfung, Ruff und93,617% Autor-Zeilenabdeckung.
Dies sind Framework-Prüfungen, keine Parent-Hostabnahme. Finale Prüfung der
committeten Kombination und normale Checkpointlieferung stehen noch aus, bis
das exakte neue Quellpaar unten festgehalten wird.

Die getrennte vorherige Framework-Resource-Smoke-Stilllegung ist f01bd965;
zusammen mit dessen Go-Peer-Stilllegung beträgt die aktuelle Zahl getrackter
C-/C++-/Go-/Include-Pfade123Parent+148Framework=271. Das Entfernen des `.rs`-
Containers dieses eingebetteten Fragments ändert die endungsbasierte Zahl
nicht. Produktives Traefik-Go, lighttpd-C-Hooks und übrige Connectorarbeiten
bleiben offen; vollständige Abnahme0/9.

### Authentifizierter Stilllegungscheckpoint

Die tatsächliche CLI-Quellzulassung besteht auf Parent
`7c0970a1a5ab6d5af1fa551aa693575ac6034866` und ausgewähltem Framework
`c74759603dc4d93bc947d464e2ee3a04fe8a59c5`, mit expliziter exakter
Entwicklungsrevision, `rust-product-v1` und `--check`. Sie nimmt13Corefälle
und1getrennte Offline-Definition auf, wählt13Fälle/13Ausführungen;
Zulassungs-SHA256
`bf456257c98e87abd400366cb92616a6e9945d1eba1bd65f0349a92070446c5e`.
Dies prüft Quellen/Katalog, keine native Ausführung und kein Profil. Der
Produktionsgitlink bleibt42f34b33 und benötigt weiterhin seinen separaten
Workflow.

Die strikte Prüfung fand zunächst24öffentliche Quelldateien im taskeigenen
Parent-Checkout mit privaten Umask-Rechten. Alle311Inhalte waren blobgleich.
Root stellte nur exakte Gitmodi644/755 wieder her, mit Identitäts-/Hashprüfung
pro Datei; ursprünglicher Nutzercheckout und Quellbytes bleiben erhalten.
Die Modusprüfung bleibt strikt. Alle47fokussierten Units, Ruff, kanonische
Autoren/Archiv und fünf Framework-Dokumentationsprüfungen bestehen; Parent-
Bilingual- und Recordprüfungen bestanden ebenfalls. Gesamtmigration bleibt
IN_PROGRESS,0/9abgenommen. Spätere Dokuheads behalten die exakte Identität
dieses Quellnachweises.

### Sonar-Konfiguration nach Root-Teststilllegung

Der tatsächliche Parent109-CI-Lauf52767016253/Job163321867376 prüfte die
gebundene Quelle und scheiterte danach vor der Analyse: sonar.tests verwies
auf den entfernten Root-Testordner. Nur diese veraltete Property und die
unbenutzte Test-Inclusions-Property werden mit den passenden strikten
Workflow-Erwartungen entfernt. Dieselben drei Quellwurzeln enthalten weiterhin
alle217getrackten Rustdateien einschließlich Crate-Tests mit gleichem
**/*.rs-Einschluss. Der Inline-Verifier weist jetzt ein fehlendes konfiguriertes
Quellverzeichnis sowie einen neuen Roottest außerhalb dieser Bereiche ab.
Keine Coverage-/Quellausschlüsse oder Scanneroptionen kommen hinzu; exakter
SHA, sauberer Checkout, offizieller signierter Scanner und finales Quality Gate
bleiben erhalten.

Framework führt echtes Inline-Python mit begrenzter lesender Gitindexfixture
aus. Acht Methoden zeigen RED(5bisherigePASS/3neueAssertionsfehler/0Errors/Skips)
und danach GREEN8/0Errors/Skips; alle acht Methoden-ASTs bleiben erhalten.
Nur die exakte Property-Key-Menge im alten Helper ändert7→5. Ruff und
Diffprüfungen bestehen. Kein lokaler Scanner läuft; der gewöhnliche Workflow
des nächsten Heads bleibt der tatsächliche Analyse-/Quality-Gate-Nachweis.
Andere fehlgeschlagene aktuelle Gates werden nicht übergangen.

### Gepufferte Apache-Antwort: integrierte Quellen und begrenzte Qualifikation

Das nächste Parent-Inkrement ergänzt ausdrücklich gewähltes
`modsecurity_response_body_mode buffered` und ein konfiguriertes/geerbtes
`modsecurity_response_capture_limit` in `1..=67108864` Bytes; `streaming`
bleibt Default. APR-Spooling hält die Originalausgabe bis EOS und abgeschlossener
P4 zurück; Allow gibt sie anschließend genau einmal weiter. HTTP-Ersatz behält
Apaches Fehlerbehandlung und echte Transportentscheidungen dessen Verbindungs-
abbruch; Limits/Fehler wählen keinen Streaming-Fallback. Native Engine-Limits
bleiben getrennt. Die drei neuen Rust-Dateien unter
`modsecurity-connectors/apache/` sind `src/buffered.rs`, `src/buffered/tests.rs`
und `src/ffi/buffered.rs`. Acht bestehende Rust-Dateien binden Konfiguration,
Kontext, erzeugte SDK-Deklarationen und Request-/Responseverarbeitung an.
Das gepaarte [Apache-README](../../../modsecurity-connectors/apache/README.de.md)
beschreibt Modi, Limits, Kindprozessquoten und verbleibende Hostpflichten.

Die tatsächliche v4-Qualifikation verwendet die isolierte Quellbasis Parent
`473098e2863d36e2c58f1f38990d8fc375884478` / Framework
`2a906c39591068317d5b058005f9d89caa744634` mit vollständigem Implementierungspatch-SHA256
`6c498b96fa7e8062e23bc872037d3353da391227a10961b68ae86a2f05114811`.
Alle elf integrierten Rust-Dateien entsprechen jetzt diesem qualifizierten
Snapshot; die README-Änderungen sind ein Dokunachtrag. Das ist keine neue
Zulassung eines committeten Quellpaars. Der frühere v3-Kandidat bestand Build
und alle 30 Librarytests, stoppte aber in Clippy mit zwei Diagnosen unveränderlicher
Schleifenbedingungen. V4 liest den durch APR veränderten Ringkopf jedes Mal
neu und bricht ausdrücklich am Sentinel ab. Keine Warnungsunterdrückung oder
geänderter Schleifenrumpf ersetzt diese Korrektur; alle 30 Testdefinitionen bleiben bytegleich.

Tatsächlich verwendet wurden Rust/Cargo/rustdoc `1.100.1`, Apache-SDK `2.4.72`
und externe libModSecurity `3.0.19`. Diese exakten Befehle endeten jeweils mit 0:

```sh
cargo build --locked --offline -p modsecurity-connector-apache --all-targets --message-format=json-render-diagnostics
cargo test --locked --offline -p modsecurity-connector-apache --lib --message-format=json-render-diagnostics
cargo clippy --locked --offline -p modsecurity-connector-apache --all-targets --message-format=json-render-diagnostics -- -D warnings
```

All-Target-Build und All-Target-Clippy mit verbotenen Warnungen bestehen. Der
Librarylauf besteht 30 Tests mit 0 Fehlern, 0 ignorierten und 0 gefilterten Tests. Die
vier Transportstatus-Regressionen sind im immer gebauten Modul enthalten:

- `buffered::transport_rejection_tests::done_routes_each_real_transport_decision_to_abort`
- `buffered::transport_rejection_tests::done_does_not_make_another_terminal_action_a_success`
- `buffered::transport_rejection_tests::other_negative_and_nonterminal_statuses_stay_errors`
- `buffered::transport_rejection_tests::http_replacements_keep_the_existing_status`

Der Lauf endete nach `49.103774 s`; alle taskeigenen Kindprozesse sind beendet.
Ergebnis-SHA256: `0eea5b216d63fb3cb6e58289774564703f9851ba03067c0105aeb688ef14db6f`.
SHA256 des gebauten Moduls: `334bb974af50d2b085f6983bfe0664cd33f64eacf52c2caa6aa693307ffa034f`.
SHA256 des ausgeführten Test-ELF: `8e8480a22130b056a75c3c86321ad77f3c013fe8db4699d94463ff1645a2d953`.

Die separate Framework-Registry wechselt 311→314 Parentpfade. Ihr Ableitungsziel
umfasst 314 Parent + 124 Framework-Bindings und 14 vollständige Zeilen mit 438 Indizes.
Offizieller Autorenrefresh und Zulassung des neuen committeten Paars bleiben
separate Prüfungen; ein solches PASS wird hier nicht behauptet. Default 70
Selektoren/92 Fälle und 13 core + 1 offline bleiben erhalten. Produktionsgitlink/-pins
benötigen weiterhin ihren separaten Workflow.

Diese Qualifikation belegt nur isolierten Build/Units/Clippy. Daraus folgen kein
neuer Apache-Hostlauf, kein erfolgreicher ursprünglicher vollständiger Body-P4-
Fall, keine Worker-/Event-Runtime und keine vollständige MSRV-, Protokoll- oder
Lastabnahme der neuen Änderung. Frühere Hostbelege behalten ihr ursprüngliches
Quellpaar. Gesamtmigration bleibt IN_PROGRESS; 0/9 Profile sind abgenommen.

### Gemeinsames Phase-Release-Gate und qualifizierte C-Referenzstilllegung

Der integrierte Vertrag `modsecurity-core::phase_release` verwendet den
unveränderten Typ `Phase`. `PhaseRelease` erfasst geordnetes P1/P2/P3 nur bei
exaktem final_allow1; andere Records verriegeln Stop. P4 ist kein gültiger Record.
`check` akzeptiert P2/P3; andere Grenzen einschließlich einer P4-Abfrage liefern
Stop ohne Mutation. Expliziter Stopp ist idempotent. Pufferung/Finalität/
Lebensdauer bleiben Hostaufgaben. Neues Modul/Tests sind über die bestehende
Core-`lib.rs` angebunden, ohne C-ABI-Brücke. Alle14eingefrorenen neuen Tests sind
bytegleich; die beiden vorhandenen Phase-Tests bleiben unverändert. Nach Prüfung
auf aktive Verbraucher in den aktuellen Parent- und Framework-Checkouts und bestandenem vollständigem Core-
Check unten sind die passenden Referenzdateien
`common/include/msconnector/phase_release.h` und
`common/tests/phase_release_test.c` stillgelegt. SHA256 des Stilllegungsbelegs:
`fc58895d2c2c34522700927f3e0f8e5b1ab97237b1022c85981dd9549811a931`.

Die tatsächliche Qualifikation mit physischem Rust/Cargo/rustdoc `1.100.1`
führt aus:

```sh
cargo build --locked --offline -p modsecurity-core --all-targets --message-format=json-render-diagnostics
cargo test --locked --offline -p modsecurity-core --lib --message-format=json-render-diagnostics -- --test-threads=1
cargo clippy --locked --offline -p modsecurity-core --all-targets --message-format=json-render-diagnostics -- -D warnings
```

All-Target-Build und All-Target-Clippy mit verbotenen Warnungen bestehen. Die
gesamte ungefilterte Core-Librarysuite besteht561Tests einschließlich aller14
Phase-Release-Methoden, mit0Fehlern,0ignorierten und0gefilterten Tests. Die
Laufdauer beträgt `57.986263 s`; alle eigenen Kindprozesse sind beendet.
Ergebnis-SHA256:
`e00168763cfd5c61f52717127f8c76f8e8746acc7c11fc8e593002b52044a881`.
SHA256 des ausgeführten Core-Test-ELF:
`db6c27501aecc9347dad94ea1106d6f5a5d888aa227f126809843e17281f25f1`.
SHA256 der gebauten Core-rlib:
`02fd989aa2913f838202604381a587dfa7649536cdad3a994a3333310ab0d55c`.
Der unabhängige Review gespeicherter Daten besteht, SHA256:
`752ecfa83e0fcde3314219dccaa7a156fa94f1f7a1368354a92e6ba33437114e`.

Frühere echte eigenständige Tests bestanden je16Fälle auf `1.100.1` und `1.90.0`
(14neue Vertragsfälle und2vorhandene Phase-Fälle). Das ist kein vollständiges
Core-MSRV-Ergebnis. Ganze-Core-MSRV dieses Quellstands und Hostausführung bleiben
`NOT_RUN`. Dies ist Core-Build-/Unit-/Clippy-Evidenz, keine Produktpaarzulassung,
kein neuer Apache-Hostnachweis, keine ursprüngliche vollständige Body-P4-Abnahme
und keine vollständige Profilqualifikation. Bestehende Apache-Belege oben bleiben
unverändert; Gesamtannahme bleibt bei `0/9` offen.

Das Core-README-Paar beschreibt API und Hostpflichten, korrigiert die Registry auf
neun kanonische Profile plus getrennte Stock-Übersetzungsroute und ersetzt alte
Go-Testpeer-Beschreibungen durch die qualifizierte Rust-MTP1-Fixture. Produktive
Go-Middleware bleibt getrennt. Die Übergabe erfasst den36Unit-/Ruff-Nachweis des
Framework-Original-P2/P4-Callers aus drei Dateien ohne Hostbehauptung. Frühere
offizielle Default-/Rust-/Archivchecks bestehen für316Parent+124Framework,
14Zeilen mit440Quellen (9886verfügbare Definitionen/744Quellen,87native Quellen);
fünf Framework-Dokumentationschecks bestehen ebenfalls vor diesem ausschließlich
Parent betreffenden Dokunachtrag. Parent-Dokumentationschecks, neue committete
Kombinationszulassung und aktuelle Head-CI bleiben eigene Folgeprüfungen; keine
künftige Revision und kein PASS werden hier erfunden.

### Originale Framework-Interventionsvektoren in Rust erhalten

Vier angehängte Methoden in `intervention.rs::tests` erhalten sämtliche
Originaleingaben und Erwartungen der Framework-Normalisierungsfixture:
38 CHECK-Stellen ergeben 41 Vektoren (3 Redirect, 14 Status, 7 Request-Limit
und 17 Response-Limit). Produktionsmodul, Helfer und zehn bisherige Methoden
bleiben bytegleich. Die unabhängige Quellprüfung bestätigt Konstruktoren,
Feldmutationen und Assertions einschließlich rohem disruptive=2 sowie None-/
Leerwertunterschieden. Das ergänzt genaue Abdeckung vorhandenen Verhaltens;
kein künstlicher Implementierungs-RED oder C-Lauf wird behauptet. Rustfmt1.90
besteht als reine Formatprüfung.

Tatsächlicher Core-All-Target-Build, alle 565 ungefilterten Librarytests und
All-Target-Clippy mit `-D warnings` bestehen auf physischem Rust 1.100.1,
mit null fehlgeschlagenen, ignorierten oder gefilterten Tests. Alle vierzehn
Phasenfreigabe- und vier neuen Originalvektormethoden sind beobachtet. Ergebnis
`56bdb656f4564a1edbac07812b1fd958aca867ddcce26ce1e02c993003baf243`
behält insgesamt STOP: Die abschließende Artefakt-Metadatenprüfung hatte die
exakte Cargo-Sidecardatei `debug/libmodsecurity_core.d` nicht zugeordnet. Die
unabhängige Datenprüfung
`b56bc70c70286408363ecd353ab02521504f427c9ea125b69039d077bcbd949a`
bestätigt Stufenlogs, Source316, Artefakte, Prozess-Cleanup und Ressourcengrenzen.
Bytes/Hash/Modus/Inode/Linkzahl dieser Datei sind unverändert; nur Zeitstempel
änderten sich. Weitere unerwartete Targetänderungen bestehen nicht. Das belegt
die genannte Codequalifikation, ohne den ursprünglichen Supervisor-STOP
umzuschreiben.

Der erste Versuch stoppte vor Tests, weil seine konservative Reservierung
Initialbytes nach Cargos Entfernen einer alten Zwischenbibliothek doppelt
zählte. Der getrennt geprüfte Nachlauf reserviert Initialbytes einmal, erhält
alle absoluten Grenzen und bewahrt den ersten STOP. Beide Läufe ändern keine
Quellguards, Tests, Warnungen oder Quality Gates.

Ausgeführtes Test-ELF: `2749fa5fae39bc5e55280802fe8aafb1075e703a2815c89b2f215e00b661df7d`.
Core-rlib: `0ce00a5b3895fc4e56a17826837d827119eca5b1c75b124cc3ec012f00014c1a`.
Ganze-Core-MSRV-Prüfung dieser vier neuen Methoden sowie Framework-Caller-/
Katalogstilllegung folgen getrennt. Die C-Fixture ist an diesem Checkpoint
weiter vorhanden. Daraus folgt kein neuer Host-/Profilnachweis; Vollabnahme
bleibt IN_PROGRESS, 0/9.

### Originalvektoren: MSRV-Qualifikation und Framework-Stilllegung

Parent-CI-Lauf `52811779793` besteht mit Stable und MSRV. Das tatsächliche
Rust-/Cargo-`1.90.0`-Log bestätigt alle565Coretests, null fehlgeschlagene,
ignorierte oder gefilterte Fälle und jede der vier Originalvektormethoden
genau einmal. Geprüfter PR-Merge:
`cc421f38caa0b1b27b1dcc7046aa24e4ae00982c`; Intervention-Quellhash:
`b95ddb6ef255ebafb2002d7fa37efb6f13da9df5db07143c9eb55d0050a23092`,
bytegleich mit Parent `5c513add`.

Das getrennt gelieferte Framework `9cdc6549c569cb7301a91a73051e5460dbb4a9a6`
entfernt danach genau die passende C-Fixture samt nativem Rezept und stellt
ihren Common-Aufrufer auf geprüfte Rust-Auswahl/-Ausführung mit vier Namen um.
Neun Verhaltensregressionen des Aufrufers bestehen nach RED. Die tatsächliche
Git-Index-Inventurgleichheit besteht nach Staging mit82Einträgen; ihre bestehende
Assertion bleibt erhalten. Offizielle Autoren behalten316Parent-Pfade und
124Framework-Bindungen; das Archiv enthält9.895verfügbare Definitionen/
744Quellen/86native Quellen. Alle fünf Framework-Dokumentationschecks bestehen.
Das sind Test-/Quellnachweise; ganzer alter Common-Pfad, neuer tatsächlicher
Cargo-Aufruf und vollständige Profilabnahme bleiben offen. Aufgezeichneter
Framework-Gitlink und produktive Revisionspins des Parent bleiben unverändert.

### Originale Event-/JSON-Bytevektoren erhalten

Das ursprüngliche Framework-`event_json_utf8_smoke.c` enthält 36 Einzelbedingungen.
Vier neue Rust-Methoden erhalten genaue Escape-Eingaben, Provenienzprojektion
und Hashgleichheit, JSONL-Zustandsfolge, Rückgabe-/Truncationflags und URI-Grenze.
Die Tests wurden vor der Produktionsänderung eingefroren; alte Methoden bleiben
bis auf eine nötige `as_bytes()`-Fixturezuweisung bytegleich.

`event::Protocol::requested_protocol` borgt jetzt `Option<&[u8]>`, damit die
ursprüngliche Nicht-UTF-8-Eingabe das vorhandene byteweise Escaping erreicht.
Der Writer prüft NUL-Bytes ausdrücklich; sämtliche Zielpuffergrenzen und
Validierungsschritte bleiben erhalten. Hashing behält Feldposition und den
bestehenden Helfer für erstes NUL plus Terminator. Die Core-Dokumentation auf
EN/DE erklärt die `as_bytes()`-Umstellung beim Aufrufer. Es entstehen weder
alternativer Eventtyp noch C-Shim, verlustbehaftete oder ungeprüfte Konvertierung.

Quellbeleg `d0325eaa0f30b3801c2e6d043fb7333eda8b54c7fa848f94464402b3b1fd1546`
und Rust-1.90-Format-/Parsechecks decken diesen Quellschritt ab. Tatsächliche
begrenzte statische Gegenprüfung `5e522ab5c220bf41943cd04364ce8b1d7f9201ee26b8cac9fcba5e31b2dc9872`
findet keinen konkreten Funktionsblocker. Tatsächliche
Compiler-, Typ-, neue Test-, ganze-Core- und Hostqualifikation sind an diesem
Checkpoint noch NOT_RUN; ein erwarteter alter API-Typkonflikt ist kein erfasster
RED. C-Fixture und ihre Aufrufer bleiben bis zur passenden Prüfung und Umstellung.

### Anschließender geprüfter Core- und Apache-Stand

Fünf unveränderte Apache-Framework-Originale bestehen jetzt über drei normale CLI-Läufe auf Parent `9ef44f6b` / Framework `7b048479`, physischem Rust `1.100.1`, Apache `2.4.72` Prefork/H1 und SDK `3.0.19`. Der erste Lauf umfasst Header403, alternativen429 und den26-Byte-P2-Body403-Fall. Buffered-P4 blockiert die27-Byte-Originalantwort200 vor Commit und gibt die24-Byte-Allow-Antwort genau einmal weiter.

Der tatsächliche Lauf dauert94,133Sekunden: fünf Originale plus drei Readiness-Transaktionen,36Events,8normaleP5-Cleanups und8Client-/Access-/Owner-Zuordnungen. Alle drei Läufe verwenden ABI `e66a15ee` und Modul `c3441547`. Vollständiges EOS und alle drei Precommit-Flags sind für P4 geprüft. Alle Hostgruppen/Backends/Projektionen sind beendet;23 unabhängig archivierte ausführbare/Projektartefakte behalten Hashes/Modi. Ergebnis `c2a3fb91` und unabhängiges Stored-Data-Review `0bb1b25c` bestehen. Der ursprüngliche Start-FAIL/STOP bleibt historisch erhalten und wird nicht umetikettiert.

Der Framework-Starthelfer erhält die bestehende8s-Frist, einen erfolgreichen Readiness-HTTP-Aufruf und unveränderte strenge Worker-/Reloadprüfungen. Vierzehn identische Regressionstests ergeben echtes RED und anschließend73-Test-GREEN; Ruff besteht. Der geprüfte Quellvertrag umfasst316Parent- und126Framework-Inputs in14vollständigen Zeilen; Quellzulassung `5429a1f6` besteht auf dem veröffentlichten9ef/7b-Entwicklungspaar. Der aufgezeichnete Produktionsgitlink bleibt unverändert. Framework7b besteht fünf gewöhnliche CI-Workflows; sein Sonar-Gate scheitert weiterhin. Parent9ef-CI besteht569Coretests mit tatsächlichem1.90.0 und1.101.0; die ursprüngliche Event-/JSON-C-Fixture wurde nach Qualifikation separat mit Framework5de8b419 retiriert.

Vollständige Profilabnahme bleibt0/9. Diese fünf Prefork/H1-Originale schließen weitere MPM-/MSRV-/Protokoll-/Lastanforderungen nicht. Die nächste private NGINX-Quellrevision behebt zwei beobachtete funktionale Entwurfsblocker: gültige Close-Statusweitergabe und ausstehende erzeugte Deny-Ausgabe. Vollständige Paket-/FFI- und NGINX-Hostqualifikation bleiben offen. Die gewählte volle Traefik-Native-UDS-Funktion/API-Zurückstellung und ausschließlich private lokale C-Befunde bleiben unverändert. Frühere Roh-/Quell-/Produktbelege erhalten; die vier teilweise freigegebenen Targets niemals wiederverwenden.

### Öffentlicher Testharness und dynamische Symbole (2027-01-01)

Root führte den integrierten `tests/host_test_link.rs` mit `rustc --test` und
`-D warnings` auf den physischen Compilern 1.100.1 und 1.90.0 aus: jeweils
11/11 bestanden, ohne ignorierte oder gefilterte Fälle. Alle sieben Compiler-,
Test- und NM-Prozesse endeten mit Exit0 und wurden gesammelt. Beleg `5e313705`
bestätigt zudem alle 33 dynamischen Rust-Exporte und 20 C-Aliasse im Host und
den Moduleinstieg `mod_msconnector_plugin_init`. Das echte Rust-Modul enthält
keinen gebündelten Host; eine unabhängige Kopie (`619c4a1d`) bleibt erhalten.
Der unabhängige Host-/DSO-Artefaktreview `81a8dcff` bestätigt Originalinputs,
Reihenfolge, Flags, ELF- und Symbolbindungen. Standalone-Harness und Symbolprüfung
sind keine Hostausführung oder vollständige native MSRV-/Profilabnahme.

### Workspace-Formatkorrektur nach CI (2027-01-01)

Die Stable-/MSRV-CI stoppte vor Kompilierung und Tests an der Importsortierung
des neuen Harness. Die vorherige lokale Formatprüfung verwendete Edition2024,
der Workspace verwendet Edition2021. Ausschließlich die Reihenfolge zweier
Importnamen wurde korrigiert; alle elf Methodentexte und Assertions bleiben
bytegleich. Der tatsächliche Workspace-Befehl `cargo fmt --all -- --check`
besteht mit physischem Cargo/rustfmt1.90. Frühere native Belege behalten ihre
ursprüngliche Quellidentität; dies beansprucht keinen weiteren nativen Lauf.

### Rust-Hostreader und Importadapter, 2027-01-01

Das öffentliche Framework enthält jetzt einen getrennten Rust-ABI-2-Reader für
Buildbelege, seinen SHA-gebundenen JSON-Vertrag und einen begrenzten Dispatcher
in der vorhandenen Patched-Lane. Alle 47 bisherigen Reader- und elf bisherigen
Lanemethoden bleiben erhalten. Der vollständige Lauf mit69Methoden besteht
ohne Fehler oder Skips. Acht neue Readermethoden prüfen den normalen Archivlink,
genau33undefinierte Exportwurzeln, tatsächliche eindeutige Textsymbole und die
Reihenfolge relativer Objektargumente; drei neue Lanemethoden prüfen die
explizite Auswahl. Legacy-Zweig und gemeinsame Compiler-/SDK-/Preflight-/
Konfigurationsprüfungen bleiben unverändert. Gemessene Zeilenabdeckung der
Originalquellen:724/726 (99,72%) über die zwei neuen Module, keine Branch- oder
Native-Abdeckung. Ruff und Formatprüfungen bestehen.

Parent tools/build-rust-host-abi2.py importiert ausschließlich einen ausdrücklich
per Digest ausgewählten vorhandenen vollständigen Nachweis. Es verwendet den
tatsächlichen Frameworkkontext und die Quellenbindung sowie zweimal den
vollständigen Reader, erhält exakte Nachweisbytes und historische
Produzentenreferenzen und veröffentlicht atomar ohne Überschreiben. Es erzeugt
keine Stufenbelege, kompiliert und startet keinen Host. Seine23synthetischen
Tests bestehen nach echtem RED; gemessene Zeilenabdeckung146/147 (99,32%), Ruff
und Formatprüfung bestanden. Dies qualifiziert Quelle und Tests, noch keinen
tatsächlichen Import des Produktbeleggraphen.

Die Quellenmitgliedschaft enthält nun ausdrücklich den Parentadapter und alle
drei konsumierten Framework-Reader-/Vertragsdateien:359Parent+130Framework=489
Inputs in jeder bisherigen Rust-Core-/Offline-Zeile. Die13Core-Fälle, der
getrennte Offline-Fall und die Defaultauswahl70Selektoren/92Fälle bleiben
unverändert. Die offiziellen Inventar- und Archivautoren aktualisieren die
zugehörigen Metadaten. Produktionsgitlink, Abhängigkeitspins und MRTS bleiben
unverändert.

Die getrennte tatsächliche Host-ABI-Bibliothek besteht normale Offline-Läufe
auf Rust1.90.0 mit33/33reinen und36/36nativen Tests sowie All-Target-Clippy mit
-D warnings. Ergebnis4a4591df und unabhängiger Review9c020be6 binden die Tests;
Clippy-Ergebnis345440c6, Rohlog682c468f und unabhängiger Review2dcea037 binden
den erfolgreichen Nachlauf. Frühere Ressourcenabbrüche bleiben erhalten. Diese
Belege qualifizieren weder MSRV-Parent15 noch ein MSRV-Archiv/einen MSRV-Host
oder ein vollständiges Profil.

Ein neuer tatsächlicher Host-/Zwei-DSO-Link erfasst echte Arbeitsverzeichnisse
und Zeitfenster der umschließenden Controlleraufrufe: drei GNU-Link- und drei
NM-Prozesse enden mitExit0 und werden gesammelt. Ergebnisfb2ebc56 und
unabhängiger Actualreview61c7a33c bestätigen exakt56/1/1Objekte,33Rust-Exporte,
20echte C-Aliase, originalesmain und zwei DSO-Ladereinstiege. Ursprüngliche
Inputs und frühere Artefakte bleiben unverändert. Das getrennte Rust-Modul
wurde bytegleich in das gemeinsame Modulverzeichnis kopiert (Staging118fe57f);
kein Host wurde ausgeführt.

Der tatsächliche typisierte Belegimport bleibt offen. Das alte Modul619c4a1d
hat dieselben105produktiven Rust-/Buildquellen; der neue öffentliche
Integrationstest ändert jedoch die vollständige aktuelle Rustquellenmenge.
Revieweda75f53 bestätigt diese Unterscheidung: Der strikte Consumer verlangt
einen frischen normalen --lib-Produzentenbeleg, statt die alte Gesamtquellen-
kennung umzuschreiben. Eine Frisch-Target-Prognose enthält bereits238,93MiB
tatsächliche Produktionsabhängigkeiten vor zusätzlichen Compiler-Zwischendaten.
Ein unterfinanzierter Build wird nicht gestartet; Speicher- und Qualitätsprüfungen
bleiben erhalten. Unabhängige Live-No-CRS-Herkunft sowie tatsächliche Host-/
Originalfall-/Profilabnahme bleiben getrennte Voraussetzungen. Vollständige
Abnahme weiterhin0/9.
