# Change Record: CR-20261222-rust-runtime-native-backends

**Sprache:** [English](CR-20261222-rust-runtime-native-backends.md) | Deutsch

Implementierungszwischenstand für Entwurfs-PR #580 mit Ziel rust. Die vollständige
Rust-Migration bleibt offen.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-rust-runtime-native-backends |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | `27fc0e59ffa14042a0fc8eac0930459797af3252` |

## Motivation und Problemstellung

Gemeinsamen Runtime-/Companion-Besitz und byteerhaltende Autorisierung vervollständigen,
gewünschtes aktuelles offizielles Engine-SDK auswählen und das NGINX-Sentinel-
Gerüst durch ein echtes natives Modul ersetzen. Referenzen erhalten und
implementierte Komponenten von vollständiger All-Profil-Abnahme unterscheiden.

## Akzeptanzkriterien

Geordnete Phasen/EOS und monotones Commitment, getrennte Engine-/beobachtete
Host-Ausgänge, begrenzte lebende Companion-Zulassung, einmaliger Cleanup und
explizite Backend-/SDK-Auswahl. NGINX muss einen echten Deskriptor laden, Host-
Konfiguration/Pools/Worker nutzen, asynchrone Bodies/echte Response-Filter ausführen
und quell-/artefaktgebundene H1-/Lifecycle-Nachweise halten. Gesamtmigration bleibt
ein eigenes Ziel.

## Implementierungsentscheidung und Begründung

Generische Core-Runtime/NativeOps für native Module und Dienstkomponenten verwenden.
Lebende RAII-Leases halten Kapazität bis zum nativen Cleanup; MRC1/Autorisierung
erhalten begrenzte I/O/Zulassung und byteerhaltende Metadaten. Besessene native
Konfiguration nutzt dieselben Parserprüfungen und denselben Startpfad.

Offizielles ngx 0.5.1 und nginx-sys-Commit
`1070e741708843c0b1c8fa740df7abf4e0c89e3f` liefern echte NGINX-ABI-Deklarationen.
Bindgen 0.73.2 bildet das kanonische 1.31.8-Bitfeldlayout ab. Getrennte ABI-Targets
verhindern Cache-Übernahme zwischen Host-Konfigurationen. Rc/Weak und self_cell
halten Engine/Transaktion auf dem Besitzerthread/-prozess; ungeprüfte LoadedEngine-
Send/Sync-Implementierungen werden entfernt und durch Compile-fail-Doctests geschützt.
NativeOps verbietet eigenen Unsafe-Code; Host-Pointer bleiben in der NGINX-FFI.

Der Master öffnet private Regeln/Ereignisse vor Fork und Rechtewechsel. Request-
Pool-Cleanup besitzt einen Kontext über interne Redirects hinweg; asynchrone
Body-Callbacks gleichen Host-Lebenszeiten aus. Filter führen P3/P4 mit EOS/Commit-
Beobachtung aus. Phase4Off erhält konfigurierte Engine-Body-Inspektion. Safe nutzt
die exakte Core-Prüfung und erfasst akzeptierte Host-Ausgabe ohne Wiederöffnung
terminaler Engine-Phasen. Strict-Trunkierung bleibt von unbeobachteten Transport-
Aktionen getrennt. Das synchrone Budget gilt nach Rückkehr einschließlich Core-
Verwaltung; exakte bisherige Timing-/Großbody-Parität bleibt offen.

## Geänderte Dateien

Core-Konfiguration/Runtime/Response/Registry und Autorisierungs-/Transportkomponenten;
NativeOps und echte Engine-Tests; NGINX-Deskriptor/Direktiven/Request/Filter/Pool-/
Worker-Lifecycle und zweisprachiger Crate-Leitfaden; echter Apache-Deskriptor mit APXS-/APR-Bindings, Server-/VHost-Policy,
Prefork-/Pool-Besitz, Body-Spool/Replay und progressiven Filtern; SDK-/Linkmetadaten, gebundene Abhängigkeiten und
Buildvoraussetzungen; zweisprachige Architektur/ADRs/Handoff/Roadmap und dieses
eine Change-Record-Paar. Historischer Root-Bericht wird eingeordnet/bereinigt,
fehlende deutsche Begleiter ergänzt. Framework-CLI/Receipts werden separat
geliefert; Parent-Gitlink/Revisionspins und MRTS bleiben unverändert.

## Ausgeführte Befehle

Exakte RTK-Befehle, Umgebungen und nummerierte Logs stehen im privaten Task-Ledger.
Aktuelles Stable-make-test-rust mit CLIPPY=require bestand (225): All-Target-
Build, fünf finale Service-Loader-Prüfungen, 592 Engine-Tests, zwei Compile-fail-
Doctests, warnungsfreie Docs/Fmt/Clippy, 18 Mock-Tests und beide negativen Backend-
Auswahlen. MSRV-1.90-Framework-make-rust-test bestand 592 Tests und beide Doctests
über alle neun gelisteten Pakete (223); vollständiges striktes All-Target-Clippy
auf MSRV bestand (228).

Elf aktuelle Native-Tests mit Vergleichsreceipts bestanden (229). Fünf echte
C-/Rust-Runtime-Fälle stimmten mit SDK 3.0.19 und exakter erhaltener C-Revision
überein (230), einschließlich Entscheidung/Status/Regel/Body-Zählern und Cleanup.
Früherer HTTP-Parser-/Metadatenvergleich bestand 290 Fälle (139); er liegt vor
diesem Host-Paket und qualifiziert nicht jedes Profil/jeden Fehlerpfad.

Neue Lockdatei bestand cargo-audit mit abgewiesenen Warnungen/frischer Datenbank
(215); 60 neue Pakete und Lizenz-/MSRV-Metadaten wurden geprüft. 42 gezielte
Framework-Tests bestanden (222), außerdem sechs bestehende Common-/lighttpd-
Nachweisregressionen (221). CI-Receipt-/Native-Guards bestanden ohne Parent-
Auswahl (231).

## Security-Auswirkung

FFI-RwLock, Versionsverweigerung, private IPC, begrenzte Zustände und sämtliche
CI-Kontrollen erhalten. Ungeprüfte Thread-Traits entfernen, native Handles nicht
zwischen Threads übertragen. C-Befunde bleiben in der ignorierten lokalen
0600-Datei; kein neuer C-Befundbericht in dieser Lieferung. Konkrete übernommene
Berichtsdetails werden aus aktueller Dokumentation entfernt; normale Git-Historie
wird nicht umgeschrieben. Rohe Logs/Payloads, lokale Pläne und Befunde bleiben
ausgeschlossen.

## Runtime-Evidence

Unverändertes offizielles GitHub-libModSecurity v3.0.19, Commit
`3e7c72a5da28805b9b39b1f08da86eebe4b48aa1`, Archiv-SHA-256
`4e8f62b55980e8fc922750878105be7720a8f3286faafa57a2bf8c3f5a68dc81`.
Wrapper meldet 3.0.19; alle 39 nativen Symbole sind vorhanden. API-Minimum bleibt
3.0.18; System-3.0.14 bleibt unverändert und wird abgewiesen.

Aktuelle native NGINX-Läufe mit 1.28.3 / 1.30.4 / 1.31.8 bestanden jeweils 27
H1-Fälle (226/224/227): Allow/P1-P4, Standard-Off-Inspektion, Safe/Strict, HEAD,
dateibasierter asynchroner Request, Keepalive, Off-Override, Redirect/interner
Redirect, parallele Requests und Reload. Jeweils 123 geprüfte Ereignisse, 26
Logging-/Cleanups, zwei echte unprivilegierte Worker vor/nach Reload, unveränderte
Quell-/Artefakt-/Eingabebindungen und sauberer Master-/Gruppen-/Projektionsabbau.
Common-Hashes/-Vorgänger prüfen lokale Konsistenz ohne Authentifizierungswirkung.

Apache-Nachtrag: Offizielles unverändertes httpd2.4.72, APR1.7.6, APR-util1.6.6,
PCRE2 10.50 und Expat2.11.0 extern aus digestgeprüften Archiven gebaut (248).
Bindgen0.73.2 liest gewählte APXS-/APR-Header, self_cell/Rc/Weak erhalten native
Besitzer. P1 startet passend zum Referenzpfad in Fixups; private APR-Dateien geben
inspizierte Bodies unverändert an Handler weiter. P4 erhält progressive Präfixe
und wertet an EOS aus. Absichtlicher Abbruch erhält seine Regelursache; explizit
unbekannter sichtbarer Status bleibt im Host-Ereignis null. Dafür wurde die
bestehende Rust-API-Regressionsprüfung ergänzt, ohne C-Code zu ändern.

Stable-Gesamtprüfung mit CLIPPY=require bestand594 Engine-Tests, zwei Doctests,
18 Mock-Tests sowie Build/Fmt/Docs/Loader und negative Backends (257). Apache-H1
bestand28 HTTP-Fälle und sechs Konfigurationsablehnungen (258), mit131 geprüften
Ereignissen/27Logging-/Cleanups, echten65534-Workern vor/nach Reload und sauberem
Abbau. Dateibasiertes Replay erhielt32.014 Bytes. Progressive Chunked-Safe-
Antworten endeten normal, Strict/Off fehlte der terminale Abschluss. Nachgezogene
zusätzliche Prüfungen erhalten eigene frische Laufnachweise vor Lieferung.

Der angeforderte Versionsabgleich erfasste20 Host-/SDK-Einträge,217 Rust-Namen,
6 Python-Namen,15 Go-Namen und33 CI-Einträge;31 ausgewählte Rust-Namen haben
neuere Releases. Das ist Verfügbarkeit, keine vollständige Upgrade-Abnahme.
MSRV1.90 bleibt, Expat-/Historien-/CI-Pins werden nicht blind ersetzt. MRTS-
Metadaten waren nicht abrufbar, Sonar war ausgenommen. Private strukturierte
Quellen und zweisprachiger Prüfstand liegen im Task-Run.

Vorbereiteter Scope-Besitz ergänzt wiederverwendbare NativeOps-Regelfragmente
und Core-Start mit einem vorab geöffneten Event-Ziel. Die Quelle behält ihre
geparsten Regeln; Request-Rulesets teilen die Engine im besitzenden Thread und
erhalten die Parent-zuerst-Mergereihenfolge. Event-Klone halten Deskriptor und
Vorgängerkette bis zum letzten Besitzer. Ziele müssen übereinstimmen; deaktivierte
Runtimes initialisieren weder Engine noch übernehmen sie einen Deskriptor.
Gewöhnlicher Start lädt weiterhin Regeln vor dem Öffnen der Event-Datei.
14 Core-Lebenszyklusfälle bestanden (285), zwölf echte Engine-Runtime-Fälle
bestanden (289), ebenso fokussiertes All-Target-Clippy mit abgewiesenen Warnungen
(288). Der native Test entfernt die private Regelquelle und rotiert die Event-
Datei vor wiederholtem Runtime-Start; Entscheidungen, Regelreihenfolge, Cleanup
und Hash-Links bleiben gültig. Diese Komponente integriert die Apache-Directory-/
Location-Hooks allein noch nicht; die folgende Scope-Fortsetzung ergänzt sie.

Aktuelle Komponentenvalidierung: Stable make test-rust mit CLIPPY=require bestand
(291), einschließlich598 Engine-Tests,zwei Doctests und18 Mock-Tests. Echte
MSRV1.90-Framework-Prüfung make rust-test bestand598 eindeutige Tests und zwei
Doctests (294); Core-/Native-All-Target-Clippy mit abgewiesenen Warnungen bestand
(298). Apache296 bestand28 HTTP-/sechs Ablehnungsfälle,131 Ereignisse/27Cleanup;
NGINX1.31.8 bestand27 HTTP-Fälle,123 Ereignisse/26Cleanup (297). Beide prüften
reale Identitäten, Mappings, Reload und vollständigen Abbau.290 scheiterte bei
zwei bestehenden chown-Tests im eingeschränkten UID-Namespace;291 nutzte den
autorisierten Host-Kontext.295 ließ das erforderliche native Profil aus und
stoppte vor Hoststart;296 setzte es ausdrücklich. Native Zwischenläufe286/287
erwarteten Provenienz-Cleanup ohne vertrauenswürdige Provenienz;289 korrigierte
den Testaufruf.

Directory-/Location-Fortsetzung: Echte Create-/Merge-Callbacks und kontextabhängige
Direktiven parsen Quellen im Master. Request-Policies erhalten explizites Off/On,
geordnete eindeutige Fragmente und gewählte Skalareinstellungen. Requesteigene
Runtime-Rulesets mergen vorbereitete Server-/Directory-/Location-Quellen mit
passenden vorab geöffneten Event-Handles. Die Weak-Registry hält keine toten
Scopes und keinen dynamischen Ruleset-Cache. Fehlende Host-Konfiguration/Merges
scheitern geschlossen. Generierte Apache-Kontextprüfungen weisen .htaccess auch
über AllowOverrideList ab. Prefork ist vor jedem Zugriff auf Besitzerthread-
Zustand durch Requests vorgeschrieben.

Echter Apache309 bestand47 HTTP-Fälle und acht Konfigurationsablehnungen,203
geprüfte Ereignisse/44 normale Cleanups über zwei private Ziele, reale initiale/
erneuerte unprivilegierte Worker und Modul-/Engine-Mappings. Directory-P1/P2/P4,
Parent-vor-Child-Reihenfolge, verschachteltes Off/On, Off-VHost/On-Directory,
Sibling-Isolation, scoped Parallelität, Reload und ausdrückliche .htaccess-
Ablehnung sind geprüft. Core-Validierung/private Dateischutzprüfungen bleiben
gleich; kein Request öffnet Regel-/Event-Pfade erneut. Scoped All-Target-Clippy
mit abgewiesenen Warnungen bestand (308), ebenso41 Framework-Guards (306).
305 bestand alle46 HTTP-Fälle, erwartete im neuen Verifier aber fälschlich URI-
Metadaten auf kanonischen Cleanup-Zeilen;307 korrigierte die Annahme und bestand.
Scope-Prüfung aller Phase-/Entscheidungsereignisse, Hashes und Cleanup bleibt aktiv.

Finale Scope-Prüfung: Stable make test-rust/CLIPPY=require bestand (310),598
Engine-Tests,zwei Doctests,18 Mocks und alle Loader-/Backend-/Fmt-/Doku-/Build-Gates.
Echtes MSRV1.90 make rust-test bestand598 eindeutige Tests und zwei Doctests (311);
vollständiges Workspace-/All-Target-MS‌RV-Clippy mit abgewiesenen Warnungen bestand
(315).41 finale Framework-Guards bestanden (316), Dokumentation (312) und
unveränderte Inventar-/Archivprüfungen (313/314). Parent-EN/DE-/Link- und
Change-Record-Prüfungen bestanden (317/318).

Die MTP1-Fortsetzung implementiert Traefiks tatsächliches privates TrustedBinding
auf dem Besitzerthread der nativen Registry. Gemeinsamer sicherer privater Unix-
Listener und payloadfreie MSG_PEEK-Bereitschaftsprüfung ermöglichen128 begrenzte
Sitzungen,1s Transferfristen,5s TTL, lokale UID/GID, einmaligen Claim/Abschluss/
Query und ursprünglichen Inode-Cleanup. Der Codec erhält exaktes MTP1-v1-Framing,
weist unbelegte positive Reuse-Aussagen ab, begrenzt Kennungen/Frames und löscht
geheimen Speicher. Der Standard-Tokenvergleich benennt das bereits gebundene
subtle2.6.1 direkt; keine aufgelöste Abhängigkeitsversion ändert sich.

341 bestand21 Traefik-Tests, darunter acht echte Socket-/Native-Fälle: partielle
Peers/Abfragefristen, Kapazität/Erholung, Ablauf, EOF, Einmal-Lifecycle,
P1-/P2-Ablehnungen, Selektorentfernung vor nativem P1, Original-Handle-Bestätigung
mit anschließendem nativem P3/P4 und Widerruf unveröffentlichter Replies.338/339
bestanden die vorherigen20 auf Stable/echtem MSRV1.90;340 strenges Core-/Traefik-
Clippy bestand.333 verglich io::Result ungültig, korrigiert334;335 übersah das
Result des Query-Encoders, korrigiert336. Fehlgeschlagene Logs bleiben erhalten.
Dies ist Bibliotheksintegration; erhaltene Go-/C-Interoperabilität, vollständiger
ForwardAuth-Controller/CLI und Worker bleiben offen. C-/Go-Referenzen und
Framework-Gitlink/Pins bleiben unverändert.

Finale MTP1-Prüfung:342 Stable-Gesamtprüfung bestand616 Engine-Tests,zwei
Compile-fail-Doctests,18 Mocks, fünf Loader, Build/Fmt/Docs/strenges Clippy und
Backend-Ablehnung.343 echtes MSRV1.90-Framework bestand616 eindeutige Engine-Tests
plus zwei Doctests ohne Fehler/ignorierte/gefilterte Fälle.346 All-Target-MSRV-
Clippy der geänderten Pakete bestand.344 EN/DE/Links und345 Change Record bestanden.

Echte Cross-Implementierungs-Fortsetzung ist separat in Framework814fd954
veröffentlicht. Veröffentlichtes Paar Stable389/echtes MSRV390 gegen Parent6014
bestand private Reservierung/Bestätigung und MRC1-Writer des unveränderten
Go-Observers:4 Autorisierungen,2 MRC1-Sitzungen,16 geprüfte Common-Ereignisse,
4 normale P5-Cleanups, echte P1-/P2-Regeln und Safe-P4-log_only/Body13. Keine
ausstehenden/privaten Leases, Endpunkte, Peers oder Runtime-Projektionen blieben.
Quellen-/Projektions-/Artefaktidentität und expliziter SDK-Loader wurden bis zum
Abbau geprüft;26 aufgelöste Paketidentitäten entsprechen dem Parent-Lock.
Framework49 Guards375, Fixture-Clippy379/380, Formatierung384, Dokumentation388,
Archiv383 und Python-/Workflow-Verträge387 bestanden.385 fehlte lokal yaml;
geprüfter Helfer386 installierte kanonisches reines Python6.0.3 ausschließlich
in die bestehende Framework-venv, ohne Quellpin-/Systemänderung.

Der äußere Go-Writer ist httptests Recorder; Autorisierungs-TCP/private UDS und
native Runtime sind real. Echter Traefik-Host/physische späte Client-Aktion,
direkte C-Interop, voller E4-Controller/CLI und begrenzte Worker bleiben nötig.
Die temporäre Go-Testbrücke ist erhaltene Referenz und muss bei voller Rust-
Abnahme entfernt werden; die datierte146-Framework-Basis erhält eine solche Datei.
Parent-Gitlink/Pins/MRTS bleiben gleich. Dieser Parent-Nachtrag ändert nur gepaarte
Anleitung/Übergabe/aktuellen Change Record und erhält die Rust-Identitäten der
Läufe389/390.

## Bekannte Einschränkungen

Apache ist im begrenzten Scoped-Prefork-H1 integriert. Vollständige Directory-/Regex-/VHost-Kombinationen, reine Directory-Regelkonfigurationen, .htaccess-Unterstützung und Worker/Event bleiben offen; Letztere werden abgewiesen. Vollständige Apache-Parität bleibt offen. Vollständiges HTX/lighttpd/WASM und alle externen
Dienstprofil-Abnahmen, E4-Controller/CLI/Übernahme/Worker, breite E3-Übernahme
und komplette Framework-C-/Go-Migration offen. NGINX benötigt alle unterstützten
Konfigurationen/Versionen, Subrequests, Kompression, H2/H3, Trailer, große Bodies/
Limits, Fehler-/Cancel-/Timeout-/Timing-Parität, vollständige Strict-Metadaten,
Differential-, Sanitizer-/Fuzz-/Last- und Langzeitspeicher-Abnahme.

## Verbleibende Risiken

Projektweite begrenzte Mehrkernarchitektur offen. Historische breite Response-/
Registry-Mutation hielt 39 Misses und 28 unviable Fälle (047); gezielte Deadline-
Mutation fing zehn viable Fälle mit einem unviable (132). Das ist kein projektweiter
Mutations-PASS. Begrenztes H1 belegt keine Produktionsreife. Erhaltene C-/Go-
Implementierungen werden in diesem Paket nicht entfernt.

## Nicht ausgeführte Prüfungen mit Begründung

Vollständige All-Profil-Host-/Protokoll-/Differential-/Fehler-/Fuzz-/Last-/Sanitizer-/
Release-Qualifikation bleibt erforderlich. Lokales Sonar wurde vom aktuellen
Nutzer ausgenommen; unabhängige CI-Gates bleiben aktiv. Aktuelle Dokumentation,
generierte Bindungen und Exact-Head-CI werden separat bei Lieferung geprüft;
vorherige CI-Ergebnisse qualifizieren diesen Commit nicht.

## Finaler Diff- und Review-Status

Normale Commits/Pushes auf codex/rust-migration-20261222 setzen Entwurfs-PR #580
mit Basis rust fort; Framework-PR #307 bleibt separat. Frühere Rewrite-Basis-
Entfernungen und Zielbranch-Divergenz müssen vor Integration abgeglichen werden.
Parent-Framework-Gitlink und Revisionspins bleiben gleich. Kein Merge oder
Produktionsrelease autorisiert. Der lokale Ausführungsvertrag hält alle offenen
Gesamtanforderungen fest; Apache-Scope-/MPM-Restarbeit und die übrigen nativen Profile folgen weiter.

Abschlussreview des Zwischenstands: Parent-EN/DE-/Pfad-/Link- und Change-Record-
Prüfungen bestanden (237/238). Framework-Dokumentation/Inventar/Archiv bestanden
(239/236/240); nur ein bestehender Inventar-Quelldigest änderte sich, Standard-
auswahl/Mitgliedschaft blieben gleich. Neue Archiveinträge sind On-Demand-Guards.
Der Folgeauftrag verlangt einen vollständigen frischen Versionsabgleich; neuere
verfügbare Hosts werden getrennt von diesem geprüften Zwischenstand bewertet.

Aktueller Apache-Abschlussstand: Stable-Gesamtprüfung269 und echte MSRV1.90-
Framework-Abnahme270 bestanden, jeweils594 eindeutige Engine-Tests und zwei
Doctests; Stable zusätzlich18 Mock-Tests. Apache268 bestand28 HTTP-/sechs
Ablehnungsfälle mit131Ereignissen/27Cleanup, echten Mappings und historischem
IfModule-Namen. NGINX263 bestand27 Fälle nach korrigiertem Helferimport.
41 eindeutige Framework-Regressionen265 bestanden. MSRV-Clippy266 bestand;
264 war ausschließlich im schreibgeschützten Buildroot blockiert.


**E4 vorbereitete Autorisierungsausgabe**

Core Reply::prepare liefert jetzt begrenzte, bei Drop gelöschte EncodedReply-Daten plus
separaten WriteReceipt, der ursprünglichen nativen Reply/Lease beim Registry-
Besitzer hält. Nur Daten wechseln zu I/O. Bestätigung einer vollständig auf den
echten Autorisierungs-Socket geschriebenen Antwort verbraucht den Guard; Drop bei
Teilschreiben/Fehler/Aufgabe widerruft nur unbeanspruchte unveröffentlichte Leases.
Ein bereits beanspruchender Observer behält alleinigen Besitz bis Release/TTL.
Bestehendes write_with nutzt denselben Encoder und Prepare-/Write-/Bestätigungsweg;
Status-/Redirect-/Marker-/Größen-/Wire-Regeln bleiben erhalten. Keine nativen
Trait-/Abhängigkeits-/Profil-/Protokolländerungen. Core-Anleitung ist gepaart.

395 echter SDK-Test besteht vier Szenarien: Aufgabe, lokaler TCP-Schreibfehler,
echter I/O-Thread-Erfolg mit Besitzerbestätigung und nativem P3/P4 der Original-
transaktion/Regel9004 sowie Guard-Drop nach bereits erfolgtem Observer-Claim.
Nur kodierte Bytes/Socket wechseln Threads.394 Test-Compile scheiterte am
bedingten Move; explizites Option::take modelliert den einen Besitzer ohne
Produktionsumgehung.396 Stable-Gesamtprüfung besteht617 Engine-Tests,zwei
Compile-fail-Doctests,18 Mocks, All-Target-Build/fünf Loader/Fmt/Docs/strengesClippy/
negative Backends.397 echte MSRV-Framework-Prüfung besteht617 eindeutige+zwei
Doctests ohne Fehler/ignorierte/gefilterte Fälle;398 strenges All-Target-MSRV-
Clippy geänderter Pakete besteht.399 echte Go-Peer-Regression besteht4HTTP/
2MRC1/16Common-Hashes/4normale Cleanups mit allen Identitäts-/SDK-/Lease-/Socket-/
Peer-/Projektionsprüfungen. Kein voller Controller/CLI, asynchroner Body oder
Mehrkern-Worker gilt durch diese API als abgenommen. Gesamtziel bleibt offen.

**E4 inkrementelle Autorisierungseingabe**

Service::begin liefert jetzt eine besitzergebundene Authorization, die den
unveränderlichen ursprünglichen Request-Head borgt. Nativer Start/privater Claim/
Headerbereinigung erfolgen ohne Body-Lesen. Begrenztes append akzeptiert1..=16KiB
innerhalb der exakten Entity und gibt zwischen Stücken Besitzerkontrolle zurück.
finish verbraucht die Sitzung, beendet P2 und dasselbe ursprüngliche Binding und
übergibt dieselbe native Transaktion. Body-none nutzt vorhandene Runtime-Start-/
EOS-Policy. Ungültiges/nativ fehlgeschlagenes Append räumt sofort auf und behält
den ersten Fehler; unvollständiges finish scheitert400, abort erhält408/400 und
Drop räumt ohne Bestätigung eines nicht existierenden HTTP-Replies auf. Buffered/
Streaming-Einstiege delegieren an diesen Pfad. Keine neue Abhängigkeit, Metadaten-/
Body-Kopie, Protokoll-/Profiländerung oder ungeprüfte Send-/Sync-Zusage.

411 besteht25 Core- und3 native Autorisierungsfälle. Sechs neue Core-Tests prüfen
verschachtelte Entities, begrenzte/exakte Eingabe, unvollständige/fehlgeschlagene/
verworfene Bodies, native Append-/EOS-Fehler, Body-none-Policy und Abschluss jedes
ursprünglichen privaten Heads einschließlich Roh-URI. Neuer echter SDK-Fall
verschachtelt echte P2-Ablehnung mit erlaubter Transaktion, die eigenes P3/P4
fortsetzt, und prüft vier native Cleanup-Receipts. Provenienz stammt vom Test-
Besitzer; kein Ersatz für HTTP-Authentifizierung. Event-Hashlinks gehören zum
gemeinsamen Ziel, Sequenzzähler jeweils einer Transaktion.

407/408 scheiterten an Cleanup-Fixture ohne vertrauenswürdige Provenienz;409 an
transitiver Crate-Referenz im Test, korrigiert über vorhandene Konvertierungs-API
ohne neue Abhängigkeit.410 zeigte Testannahmen zu globalen Sequenznummern und
Body-none-EOS; Fixtures folgen nun eingecheckten Verträgen. Fehlversuche bleiben
erhalten.412 Stable-Gesamtprüfung besteht624Engine+2Compile-fail-Docs+18Mocks,
All-Target/fünf Loader/Fmt/Docs/strengesClippy/negative Backends.413 echte MSRV-
Framework-Prüfung besteht624eindeutige+2Docs ohne Fehler/ignorierte/gefilterte
Fälle;414 strenges MSRV-Clippy geänderter Pakete besteht.415 echte erhaltene
Go-Regression besteht4HTTP/2MRC1/16Events/4normale Cleanups mit Quellen-/Projektions-/
Artefakt-/SDK- und Lease-/Endpunkt-/Prozess-Cleanup-Prüfungen. Natives SDK bleibt
unverändert3.0.19.

Ausgabeinkrement b6ff8929 hat grüne Exact-Head-CI51155825620 und veröffentlichten
Go-Paarnachweis404. Body-Inkrement benötigt eigene reguläre Lieferung/CI.
TCP-Adapter bleibt synchron; diese APIs implementieren noch keinen erforderlichen
asynchronen HTTP/MRC1-Controller/CLI, begrenzte Netzwerkplanung oder Mehrkern-
Worker. Gesamtmigration/Host-/Paritäts-/Fehler-/Fuzz-/Mutations-/Lastabnahme offen.


**E4 asynchroner HTTP/MRC1-Produktdienst**

Executorunabhängige AsyncStream/AsyncFrameStream erhalten absolute Fristen und
Kernel-Peer-Identität ohne Send-Forderung oder neue Abhängigkeit. HTTP konvertiert
ursprünglichen geprüften Socket mit Annahmezeit/Endpunkten/Annahmeslot; Head mit
Löschung bei Drop, Body-Sitzung und Schreibbeleg bleiben über Awaits auf nativem
Besitzer, mit expliziter Stückabgabe. MRC1v3 nutzt verbrauchende serve_next_async-
Futures, die Verbindung/Lease über Teileingabe/-ausgabe besitzen. Drop hinterlässt
keinen wiederverwendbaren teilweise gelesenen Stream. Synchrone/asynchrone Pfade
teilen native Verarbeitung/Kodierung. Core portiert auch zehn exakte Setup-
Profile plus Stock-Übersetzung; Deklarationen qualifizieren keine zehn Hosts.

Traefik ergänzt echte Tokio-Sockets, begrenzte lokale Future-Pools und echtes
Programm traefik_forwardauth_service. Config/Check/Serve/Listen/Max-Requests/
Max-Connections/Timeout, optionales privates MTP1, privates MRC1, Ablauf und
Kontingent-/Signaldrain sind an Original-Runtime angebunden. Strict-Postcommit-
Fähigkeit des klassischen Observers bleibt null wie in erhaltener Route. Sechs
finale Service-ELFs verlangen jetzt explizites natives SDK. MRC1 bindet vor
Bereitschaft; Parität zum erhaltenen verzögerten Start bleibt offen. Ein nativer
CPU-Besitzer ist kein Mehrkern; Callbacks behalten nicht präemptive Budgets.
Middleware/WASM und bestehende C-/Go-Build-/Referenzeinstiege bleiben erhalten.

420 Core539 bestand vor kanonischen Profiltests;421 strenges Core-Clippy und422
zwei echte Tokio-Socket-/Fristfälle bestanden.423 SDK+TCP/UDS besteht langsames
HTTP/Teil-MRC1 neben ursprünglichem nativem P1-P5/Safe-P4 eines anderen Requests.
425 strenges Clippy geänderter Pakete/426 Traefik-Tests/427 echter Binärbuild
bestanden.432 Stable und437 echtes MSRV-Produktprogramm/unveränderter Go-Peer
bestanden4HTTP/2MRC1/13Frame-Results/16Commonevents/4normaleP5 mit Live-Programm-/
SDK-Mappings, Quellen-/Projektions-/Lock-/Artefaktidentität und vollem Prozess-/
Endpunktabbau. Jeweils bestanden getrennte Ein-Slot-/Ein-Kontingent408/Wartepeer-
Ablehnung und echter MTP1/MRC1-Claim mit kontingentübersteuerndem SIGTERM: genau
ein ursprünglicher nativer lokaler Connectorfehler/Cleanup mit4 Common-Hashes,
ohne erfundene Client-/Upstream-Trennung. Äußerer Go-Writer bleibt httptest;
Service-/Komponentenreceipts belegen keinen Traefik-Host oder physische späte
Aktion.433 zehn Framework-Abweisungs-Guards bestehen; Forced-Events-JSON ist
ausdrücklich synthetische Validatoreingabe.435 alter Modus besteht.

430 zeigte Kontingent-Grace-Ende vor Schreiben der eigenen408-Lesefristantwort.
Kontingentdrain umfasst nun zwei bestehende HTTP-Budgets plus konfigurierte
Companion-TTL; absolute Lese-/Schreibfristen bleiben gleich. Signal-Grace bleibt
kürzer und übersteuert Kontingentdrain.431 scheiterte am MRC1v1-Fixtureheader,
korrigiert auf vorhandenes striktesv3.419 hatte zwei bekannte Sandbox-chown-
Fixturefehler;420 Hostkontext bestand danach. Fehlversuche bleiben erhalten.

436 Stable-Gesamtprüfung besteht640Engine+2Compile-failDocs+18Mocks,All-Target/
sechs Loader/Fmt/Docs/strengesClippy/negative Backends.434 echte MSRV-Framework-
Gesamtprüfung besteht640eindeutige+2Docs (keine Fehler/ignorierten/gefilterten
Fälle), Receipt rust-test-sjzpnwoy.439 strenges All-Target-MSRV-Clippy geänderter
Pakete besteht.438 aktueller nativer Socket-Test besteht nach Ableitung des
gültigen Teilheaders aus Protokollkonstanten; entsprechendes echtes MSRV440
besteht ebenfalls. Parent-/Framework-Dokumentation, generierte Verfügbarkeit
und Exact-Head-Lieferung/CI folgen. Volle Mehrkern-/Prozess-/Reload-, Startup-/
Config-/C-Differential-, sämtliche Host-/Protokoll-/Fehler-/Fuzz-/Mutations-/Last-/
Ressourcen- und Kein-eigenes-C/Go-Abnahme bleibt unerfüllt.


**Parität der nativen Interventionsbegründung**

Die echte native Bridge erhält nun die feste öffentliche Begründung der
Referenz: "ModSecurity rule requested an intervention" bei disruptiven Regel-/
Limitentscheidungen. Native Logs bleiben separate Eingaben für Regelidentität/
Klassifikation; ihre Inhalte ersetzen diesen Text nicht. Allow bleibt gleich.
Bestehende echte SDK-Runtime-Fälle prüfen den Text für P1-P4 und sein Fehlen
bei Allow.454 besteht,455 volles Stable besteht640 Tests mit Engine-Backend,
2 Compile-fail-Doctests und18 Mocks samt Build/Fmt/Clippy/Docs/sechs Loadern und
negativen Backend-Prüfungen.456 echtes MSRV besteht640 eindeutige Tests+2 Docs,
Receipt rust-test-rocp_i1r;459 strenges MSRV-Clippy des geänderten Pakets besteht.

457 Stable und463 echtes MSRV bestehen Produktprogramm/unveränderten Go-Peer/
Lifecycle;464 der bisherige Bibliotheksmodus besteht mit verstärktem Validator.
462 alle51 gezielten Framework-Guards bestehen. Fehlende, leere oder ersetzte
native Begründung wird jetzt in P1/P2/P4 abgewiesen; keine neue Testdefinition
oder Standardauswahl wurde ergänzt.461 erneuerte nur die Archiv-Quellidentität;
9285 On-Demand-Definitionen und100 Standardfälle bleiben gleich.

460 vergleicht vier echte HTTP-/Native-Lifecycle-Fälle mit unveränderter C-
Referenz f6804b6f. Beide ursprünglichen Common-Ereignisketten bestehen. Nach
Prüfung/Normalisierung flüchtiger Transaktions-/Korrelations-IDs, Zeiten und
geprüfter Kettenwerte stimmen sämtliche Ereignisfelder überein. Die native
Begründung wird vollständig verglichen. Dieser begrenzte Vergleich nutzt
externen C-Stop und Rust-Kontingentdrain; er qualifiziert keine CLI-/Startup-/
Kontingent-/Host-/Lastparität. Keine C-/Referenzimplementierung wurde geändert.

Framework446 führte die Lint-Rezeptur bis zur nur lesenden Response-Body-
Berichtsprüfung aus; diese wies den externen OUTPUT_ROOT des Tasks zurück.458
setzte diese Eingabe auf bestehende Framework-Berichte und bestand alle8
verbleibenden unveränderten Rezeptbefehle einschließlich Dokumentation.
Build-/Cache-/Laufdaten blieben extern. Keine Quelle oder Prüfkontrolle wurde
für ein Bestehen verändert. Dokumentiert wird Präfix plus korrigierter Rest,
kein einzelner erfolgreicher vollständiger lokaler Lauf. Vollständige CI des
aktuellen Commits bleibt eine separate Anforderung.

Veröffentlichter asynchroner Controller ab51d985 hat erfolgreiche Exact-Head-
CI51180502614. Folgende Begründungskorrektur und gepaarte Framework-Lieferung
haben eigene Quellbindungen und noch ausstehende Lieferung/CI des aktuellen
Commits. Gesamtmigration bleibt offen: Mehrkern-/Prozessworker, Reload, alle
Hosts/Protokolle, volle Differential-/Fehler-/Fuzz-/Mutations-/Lastabnahme und
Entfernung eigenen C/Go stehen weiterhin aus.


**Echte native Body-Limit-Kontrollen**

Zwei zusätzliche echte SDK-Runtime-Fälle prüfen Request-/Response-Reject-Limits
ausschließlich aus nativen Regeln. Geprüft werden Deny, native Limit-Markierung,
fehlende Regel-ID, feste öffentliche Begründung, Byte-Zähler und abgeschlossenes
Cleanup.474 nutzt den unveränderten C-Referenzprobe;476/477 bestehen jeweils16
native Runtime-Tests auf Stable/echtem MSRV.478 vergleicht beide Kontrollen auf
beiden Toolchains exakt: Request19/Response0 und Request15/Response12 Bytes,
HTTP403 und normales abgeschlossenes Cleanup.479/480 strenges All-Target-
NativeEngine-Clippy besteht. Eingaben/Regeln/Profil entsprechen den C-Kontrollen;
dieses Testinkrement ändert keinen Produkt-/C-/Go-Code oder Abhängigkeiten.

473 erwartete zunächst413 bei jeder Request-Limit-Ablehnung. Der erhaltene
Vertrag akzeptiert native403/413; ausgewähltes3.0.19-C-Kontrollartefakt liefert403.
Die Testannahme wurde anhand dieser unabhängigen Beobachtung korrigiert;
Byte-Zähler und strenge Limit-/Begründungs-/Cleanup-Prüfungen bleiben erhalten.
Die zwei gezielten Fälle ergänzen die zuvor dokumentierten vollständigen
Workspace-Prüfungen; aktuelle CI wird separat verfolgt. Vollständige Limit-/
Protokoll-/Fehler-/Fuzz-/Mutations-/Last- und All-Profil-Abnahme bleiben offen.


## MSE1-Stand mit gemeinsamer Runtime

Dieses Inkrement ersetzt MSE1s eigenen Low-Level-Transaktionslebenszyklus durch
Core Runtime/RuntimeTransaction. Hinzu kommen die erhaltene Konfigurations-/
Serve-CLI, begrenzte lokale Sitzungsannahme, ein Gesamtverbindungskontingent,
Operator-Run-ID und Receipt tatsächlich beobachteter Runtime-Skalarwerte. Der
argumentlose Legacy-Umgebungseinstieg bleibt verfügbar. Konfiguration, Body-
Policies, native P1-P5, Commit/Outcome, Eventklassifizierung und Cleanup nutzen
die gemeinsame Implementierung. MSE1v1 und UID-/Privatverzeichnis-/Inode-
Kontrollen bleiben wirksam.

SIGTERM/SIGINT bleibt nach kontingentbedingtem Annahmestopp aktiv. Drop eines
unfertigen Besitzers dokumentiert connector_error und genau ein transaction_error-
Cleanup; beobachteter EOF/Timeout/Protokollfehler behält seine Ursache. Eine
Frontend-/Upstream-Trennung wird nicht erfunden. Vollständige/teilweise Wire-
Payloads und kopierte Transaktions-ID werden gelöscht. Cargo.lock ergänzt nur
Traefiks direkte zeroize-Kante mit bereits ausgewählter Version1.9.2 ohne neues
aufgelöstes Paket oder Version. Kein C-/Go-Referenzcode oder Build-Einstieg
entfällt. Die Profilübersicht bildet nun bereits implementierte Apache-/NGINX-/
ForwardAuth-Komponenten samt verbleibenden Abnahmegrenzen ab.

Beobachtete Prüfung:502 besteht das Traefik-Paket samt zehn echten Programm-/
SDK-Fällen und Besitzer-Drop-Runtime-Fall.507 vollständiges Stable make test-rust
besteht655 Engine-Tests, zwei Compile-fail-Doctests,18 Mock-Tests, sechs finale
ELF-/Loaderprüfungen, All-Target-Build, fmt, Doku/Clippy ohne Warnungen und beide
ungültigen Backend-Auswahlen.506 echtes Rust1.90 Framework make rust-test besteht
655 eindeutige Tests und zwei Doctests (rust-test-_ko695q7), Quelle
244b8e25b7d6d15cd6f0ece4ea12eb595277ede95120306c17ed8a84f249ecc1.
509 All-Target-MSRV-Clippy des geänderten Pakets besteht.505 scheiterte zunächst
an zwei bestehenden Fremdbesitzer-Tests, weil die Sandbox-UID-Abbildung chown
zurückwies;507 besteht dieselben unveränderten Prüfungen im nötigen Host-Kontext.
Keine Assertion, Berechtigungskontrolle oder Testauswahl wurde abgeschwächt.

508 führt das unveränderte Framework-MSE1-Protokollskript gegen das finale Rust-
Programm aus: normale/terminale Wire-Lebenszyklen, Reset, Freigabe von64 nicht
lesenden Peers an der Produktionsfrist und abgewiesenes Cleanup eines ersetzten
Pfads bestehen.510/511 führen finale Stable-/echte MSRV-Programme mit unverändertem
Go-Client aus:18 native Reject-/ProcessPartial-Fälle, sieben Regel-/Commit-
Kontrollen und Signal am Kontingent bestehen. Jede Toolchain beobachtet26 native
Transaktionen/122 Originalevents, tatsächliche Programm-/SDK-Mappings und vollen
Prozess-/Socket-Abbau. Quellen-/Artefaktbindungen bleiben bis Ende geprüft gleich.

512/513 vergleichen die25 gemeinsamen Transaktionen/119 Events mit unverändertem
f6804b6f-C-Dienst und SDK3.0.19 nach Prüfung jeder ursprünglichen Eventkette.
Wire-Results, Runtime-Skalarwerte und sämtliche semantischen Eventfelder stimmen
überein; nur erzeugte Transaktions-IDs, Zeitstempel und geprüfte Ketten-Hashes
werden normalisiert. Signal am Kontingent ist ein zusätzlicher Rust-Lifecycle-
Test außerhalb dieses Vergleichs. Wire-OUTCOME ist lokale Koordination und kein
Nachweis echter Traefik-HTTP-Writes oder physischer später Abbrüche. Vollständige
Host-/CLI-/Konfigurations-/Fehler-/Fuzz-/Mutations-/Lastparität, echte Mehrkern-/
Prozess-Worker, harte native Unterbrechung, Reload und Go-Middleware-Ersatz
bleiben Pflicht. Dies ist I/O-Nebenläufigkeit mit einem nativen Besitzer.

Der vorher veröffentlichte Parent54e6c891 bestand CI51189476836; Framework213fa8bf
bestand test-common51184362789 und volle lint51184362764. Dieses MSE1-Inkrement
benötigt eigene CI des gepushten Commits. Parent-/Framework-Entwurfs-PR580/307
behalten Ziel rust; kein Merge, Framework-Gitlink-/Pin-Update oder MRTS-Eingriff
ist autorisiert. Private Pläne/Nachweise bleiben extern oder ignoriert. Die
vollständige Migration bleibt offen.

## Envoy-ext_proc-Stand mit gemeinsamer Runtime

Der tatsächliche native gRPC-Besitzer verwendet jetzt Core
Runtime/RuntimeTransaction statt eines eigenen LoadedEngine-/Low-Level-
Transaktionslebenszyklus. Genau ein nicht leerer Eingang
ENGVOYEXT_PROC_RUNTIME_CONFIG oder erhaltener ENGVOYEXT_PROC_RULES_FILE wählt
den Startup. Der alte Einstieg erhält Streaming-Bodies, phase4_mode=off und
x-request-id. Konfiguration wählt echte Core-Header-/Eventbudgets, Body-Policy
und Phase4-Modus. Kanonische Eventidentität ist envoy/ext_proc, Profil
envoy-ext-proc; optionale Operator-MSCONNECTOR_ENVOY_NATIVE_RUN_ID erreicht die
Trusted-API mit erhaltener Grenze von80 ASCII-Buchstaben/Ziffern/._-Byte.
Ein Request kann diese Run-ID nicht auswählen. Native Handles bleiben auf
einem Besitzerthread; begrenzte Kanäle/lokale Futures liefern I/O-
Nebenläufigkeit, keine CPU-Worker.

Der Zielbranch-Abgleich zeigte: rust unterstützt bereits Buffered- oder
Streaming-Request-Bodies, anders als die ausgewählte ältere Bridge. Die
Rust-Factory erhält beide Request-Modi und verlangt Streaming-Response-Bodies.
Ein echter SDK-Fall für gepuffertes P2 prüft diese vorhandene Fähigkeit.
Vorgemerkte native Append-Entscheidungen warten jetzt auf erklärtes EOS/Trailer.
Nativer Response-Reject bleibt auch unter Safe terminal; abgeschlossene späte
Regeln erlauben Continue unter Off/Safe und stoppen unter Strict den RPC mit
ABORTED. Dies sind RPC-Ausgänge, keine Beobachtung physischer Downstream-HTTP-
Schreibvorgänge, Abbrüche oder Aktionen.

Bekannte lokale Lesefristen erreichen die ursprüngliche native Transaktion als
Engine-Timeout. Ungültige Reihenfolge/EOF dokumentiert Protokollfehler; Drop
eines unfertigen Besitzers dokumentiert Connectorfehler ohne bekannte Ursachen
zu ersetzen. Core besitzt P5/Finalisierung/Cleanup. Die bestehende einmalige
gRPC-Composite-Zuordnung erhält dieselbe ursprüngliche Transaktion; ein echter
SDK-Fall prüft Identität und ein Cleanup. Kanonischer Core-ext_authz-Registry-/
Lease-Besitz und der separate HTTP-Dienst bleiben erforderlich. Kopierte
Transaktions-/Run-IDs verwenden bereits ausgewähltes zeroize1.9.2.
Klassifizierte Startup-/Eingangsfehler lassen rohen Regeltext, Operatorpfade
und Peer-Statusmeldungen weg.

Dreizehn echte Programm-/SDK-gRPC-Tests bestehen (533, finale Workspace-Gates):
erhaltene P1-P4/Audit, gepuffertes P2, konfigurierte Budgets/Annahmeerholung,
Operatoridentität, Request-Reject an EOS, committed Response-Reject,
Off/Safe/Strict, Observability, Idle-Timeout, Composite-Kontinuität,
Startup-Ablehnung und geordneter Shutdown. JSON-Assertions prüfen Identität,
Eventverkettung und Cleanup-Anzahl; unabhängige Hash-Neuberechnung/voller
C-Eventvergleich und echter Envoy-Host bleiben eigene erforderliche Nachweise.

Finales Stable make test-rust (537) besteht667 Engine-Tests, zwei Compile-Fail-
Doctests,18 Mock-Tests, sechs finale Dienst-ELF-/Loaderprüfungen, All-Target-
Build, fmt, warnungsfreie Docs/Clippy und beide ungültigen Backend-Auswahlen.
535 scheiterte zuerst an denselben zwei unveränderten Fremdbesitzer-chown-Tests
der Sandbox-UID-Abbildung;537 besteht sie im erforderlichen Host-Kontext.
Echtes Rust1.90 Framework make rust-test (536) besteht667 eindeutige Tests plus
zwei Doctests, Receipt rust-test-kyicodkb, Quelle
90ff51ebef4133b974b7663cded0a62785aa812ffbde72e739f568bc7b37ee98.
Strenges All-Target-MSRV-Clippy des geänderten Pakets (538) besteht.
cargo-audit --deny warnings mit frischer Advisory-Datenbank (526) meldet
null Schwachstellen/Warnungen.

Der tatsächliche JSON-Testleser ergänzt nur Dev-Pakete serde1.0.230,
serde_json1.0.157 und zmij1.0.23; jedes vorhandene gelockte Paket/Version bleibt
gleich. Offizielle Metadaten, Archivprüfsumme, tatsächliche Quellen und alle
fünf anwendbaren Lizenztexte wurden geprüft; deklarierte Rust1.71-Mindestversion
passt zu MSRV1.90. Kein System-Toolchain/-Paket oder externes SDK wird geändert.

Vorheriges Parent41c896eb test-rust51199336402 bestand; Framework213fa8bf
test-common51184362789 und volles lint51184362764 bestanden. Dieses Envoy-
Inkrement benötigt eigene CI des gepushten Heads. Parent-/Framework-Entwurfs-
PRs bleiben580/307 mit Ziel rust. Keine C-/Go-Referenz, Framework-Quelle/
Gitlink/Revisionspin oder MRTS wird geändert. Volle Envoy-Host-/physische
Aktions-, Konfigurations-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastparität,
Mehrkern-/harte native Unterbrechung und alle übrigen Profile bleiben
erforderlich. Die Gesamtmigration ist offen.

## Stock-lighttpd-Stand mit gemeinsamer Runtime (17a8ea62)

Historischer Stand; der Streaming-Abschnitt unten ersetzt seine Transportbeschreibung.

Der echte Rust-Sidecar verwendet jetzt Core Runtime/RuntimeTransaction,
kanonisch lighttpd/lighttpd-stock und Integration stock-lighttpd-sidecar.
Genau einen nicht leeren Eingang LIGHTTPD_STOCK_RUNTIME_CONFIG oder den
erhaltenen LIGHTTPD_STOCK_RULES_FILE wählen. Legacy nutzt native Streaming-
Body-APIs, phase4_mode=off und x-request-id; beide konfigurierten Body-Modi
müssen streaming sein. Der HTTP-Transport sammelt weiterhin jeden Body bis 1 MiB
und wertet P4 vor dem Senden der Antwort aus. Dies ist ein begrenzter Stand
der Runtime-Übernahme; kanonisches Streaming/Spool, physische Schreibparität
und die C-CLI bleiben erforderlich.

Konfigurierte Core-Header-/Event-Budgets und Transaktions-ID-Auswahl sind aktiv.
Die konfigurierte 128-Byte-Core-ID-Regel ersetzt den 64-Byte-Prototypselektor.
Die optionale Operator-Variable MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID nutzt die
vertrauenswürdige API mit 80 ASCII-alphanumerischen/._-Bytes und ist nicht per
Request wählbar. Native Handles bleiben nicht-Send auf einem current-thread
LocalSet/Rc-Besitzer, mit 16 lokalen I/O-Futures sowie 10 s Austausch-/20 s
Verbindungsfrist. Dies sind keine CPU-Worker oder harte native Unterbrechung.
Core besitzt P5/Finalisierung/Cleanup. Bekannte Protokoll-/Body-Limit-/Timeout-
Ursachen bleiben bei Drop erhalten. SIGTERM stoppt die Zulassung und bricht
laufende lokale Verbindungen als Connector-Fehler ab, ohne physische
Disconnects zu erfinden. Native Sperren bleiben bei Logging-Fehler erhalten.

Zwölf echte Programm-/SDK-Tests bestehen (583): P1-P4/Redirects, Legacy-Start,
konfigurierte Identität/Header-Budget und Erholung, natives Reject gegenüber
Host-Puffergrenzen, Chunked/Trailer/bodylose Antworten, fehlerhafte Upstream-
Daten, Timeout, SIGTERM und Startup-Verweigerung. Ursprüngliche Event-
Verknüpfungen werden global über Transaktionen mit je einem Cleanup geprüft;
keine unabhängige Hash-Neuberechnung behauptet. Neue Testharnessfehler bei
Readiness/globaler Kette bleiben in 580/581 protokolliert und sind behoben.
582 verlangte irrtümlich die optionale 304-Länge; RFC 9110 erlaubt Weglassen,
der erhaltene Hyper 1.13.1-Transport lässt sie weg. HEAD-Länge und bodylose
204/304 werden geprüft; bytegetreue 304-Parität bleibt offen. Der Lock ändert
nur Lighttpds direkte bereits ausgewählte zeroize 1.9.2- und reine Test-
serde_json 1.0.157-Kanten; alle vorhandenen Pakete/Pins bleiben identisch.

Finales Stable make test-rust (588) besteht679 Engine-Tests, zwei Compile-Fail-
Doctests,18 Mock-Tests, sechs finale Dienst-ELF-/Loaderprüfungen, All-Target-
Build, fmt, warnungsfreie Docs/Clippy sowie beide ungültigen Backend-Kontrollen.
Echtes Rust1.90 Framework make rust-test (589) besteht679 eindeutige Tests plus
zwei Doctests, Receipt rust-test-rvfgou08, Rust-Quelle
0f33a5933c7440fb0cf9d98cb9921cedf30964a59166636abe8b4dedf54b32dd.
Strenges Paket-MSRV-Clippy (587), gepaarte Docs/Links (590) und aktuelle
Change-Record-Prüfung (591) bestehen.585 beanstandete zuerst eine Allokation im
neuen Testvergleich; sie wurde ohne Lint-Unterdrückung korrigiert. Normale
reine Parent-Lieferung/CI des aktuellen Heads bleibt offen.
Aktuell finalisiert die Runtime vor Hypers Ausgabe der gepufferten Antwort;
normales Cleanup ist keine physische Antwortbestätigung. Echter lighttpd-Host,
Streaming/Spool, Schreib-/späte Aktionsparität, volle Differential-/Fault-/Fuzz-/
Mutations-/Lastprüfung, Reload und Mehrkernabnahme bleiben verbindlich.
Die vollständige Migration bleibt unfertig.

## Stock-lighttpd-Stand mit Streaming-Transport

Der echte Rust-Einstieg verbindet jetzt die bestehende gemeinsame Runtime mit
kanonischer CLI, privatem Spool/Wiedergabe, begrenztem rohem HTTP/1.1-I/O,
beobachteten Response-Schreibvorgängen und Receipts aus finalen Live-Snapshots.
Der [Crate-Leitfaden](../../../modsecurity-connectors/lighttpd/README.de.md) beschreibt
exakte Optionen, Standards und Grenzen. Die kanonische CLI verlangt verschiedene
wörtliche `127.0.0.1`-Endpunkte; die bisherige Umgebungswahl ohne Argumente bleibt.
Beide nativen Body-Modi müssen streaming sein.

Ein über Deskriptor gehaltenes privates 0700-Verzeichnis, exklusive
Lebensdauersperre, entlinkte 0600-Request-Dateien, echte Vorallokation und
Gesamt-/Freiplatzreservierungen kommen vor der nativen Übernahme. Nach
akzeptierter P2 folgt vollständige Wiedergabe, auch bei ProcessPartial.
Die frühere 1-MiB-Puffergrenze entfällt. Responses fließen in 2 KiB-Blöcken;
positive Teilschreibvorgänge setzen Commitment. P4 nutzt echtes EOS.
Gewöhnliche späte Regeln laufen unter Off/Safe weiter; Strict führt ein
beobachtetes eigenes Shutdown aus. Natives Reject bleibt auch in Safe terminal.
Erfolgreiches finales Chunk-Framing folgt akzeptierter P4. Ein später Stopp kann
nach Ankunft aller Fixture-Nutzbytes erfolgen; er beweist weder zurückgehaltene
Nutzdaten noch TCP-RST.

Core besitzt P1-P5/Finalisierung/ein Cleanup und erhält Frist-, Client-Cancel-,
Upstream-Disconnect-, Protokoll- und native Limitursachen. Eigenes Shutdown
erfindet keine Peer-Abbrüche. SIGTERM stoppt Aufnahme/bricht offene Austausche ab.
16 lokale Futures/Backlog 64 bleiben auf einem LocalSet/Rc-Besitzer; synchrone
native/Dateiaufrufe sind nicht hart unterbrechbar und belegen keine CPU-Worker.
Optionale atomare 0600-Receipts ohne Überschreiben nutzen Standard-SHA-256,
lassen Nutzdaten/opaque Handles weg und stammen nur aus finalen Live-Snapshots.

Der korrigierte gesperrte Graph 619 besteht 23 Komponententests; echte Programm-/
SDK-Prüfung 627 besteht 17 Tests mit libModSecurity 3.0.19, einschließlich echter
erster Client-Bytes vor Origin-EOS, Off/Safe/Strict/nativem Reject, vollständiger
Wiedergabe >1 MiB, ProcessPartial, gleichzeitiger Quote/Erholung, Zwischenantworten/
HEAD/204/304/Close/Chunked, kanonischer CLI/Receipts, Half-Close/Reset,
Fristen/Signalen und Startverweigerung. Originale Ereignisidentität/globale
Verknüpfungen/ein Cleanup werden geprüft; keine unabhängige Common-Hash-
Neuberechnung wird behauptet. Physische Aktionen stehen im ursprünglichen
Ereignistyp mit nicht leerem actual_action. Neue Harness-Erwartungen wurden an
bestehende Runtime-Ereignis-/Cleanup-Namen angepasst, ohne Kontrollen abzuschwächen.

Nur sieben geprüfte SHA-256-Abhängigkeitspakete kommen hinzu; alle bisherigen
Paketpins bleiben exakt. Bestehendes http 1.6.0 ersetzt alte Hyper-Transportkanten;
httparse/rustix/serde_json nutzen den gewählten Graph. Archiv-/Lizenz-/MSRV- und
frische Advisory-Prüfungen bestehen; striktes echtes Rust 1.90-Clippy 629 besteht.
Finales Stable make test-rust 633 besteht 707 Engine-Tests, zwei Compile-Fail-
Doctests, 18 Mock-Tests, sechs finale Dienst-ELF-/Loaderprüfungen, All-Target-Build,
Formatierung und Docs/Clippy mit Warnungen als Fehler plus beide ungültigen
Backend-Kontrollen. Echtes Rust 1.90 Framework make rust-test 634 besteht 707
eindeutige Tests plus zwei Doctests, Receipt rust-test-d406wl1s; Rust-Quelle
24ad82224983309e5412bd1308a8b37f65c0b256e1e92b75a73606d6358ea32b,
Lock eff4071b6847a54f924608b5196d1a0f4d705c74b750c7ccd0d16085c661ff6c.
Striktes echtes MSRV-Clippy 636 besteht; frische vollständige Root-Advisory-
Prüfung 635 meldet null bekannte Schwachstellen/Warnungen. Stables neue
Argument-Slicing-Lint wurde ohne Unterdrückung behoben. Abgelaufene
Spool-Fristen behalten Timeout als Ursache statt Ressourcen-/Connectorfehler.
Dieser Transport ist als Parenta78a66d4 mit grüner Exact-Head-CI
test-rust51246282854 veröffentlicht. Framework5f9bc337 qualifiziert separat die
echte Stock-Host-Interoperabilität; beide Exact-Head-Workflows bestehen. Früheres
17a8ea62/test-rust51230171543 qualifiziert nur den gepufferten Vorgänger.
Vollständige lighttpd-Host-/Versions-/Protokoll-/
Konfigurations-/C-Differenz-/Fehler-/Fuzz-/Mutations-/Lastabnahme, natives Plugin,
Reload und Mehrkernabnahme bleiben Pflicht. Keine C-/Go-Referenz, Framework-
Quelle/Gitlink/Revisionspins oder MRTS werden geändert. Gesamtmigration unfertig.

### HAProxy mit gemeinsamer Runtime und SPOP/MRC1

Der tatsächliche Eintrag `haproxy_modsecurity_spoa` nutzt kanonisches
haproxy-spoe-spop, gemeinsame Runtime/NativeOps-P1/P2 und private MRC1-v3-P3/P4
auf dem ursprünglichen nativen Kontext. Siehe die [HAProxy-Anleitung](../../../modsecurity-connectors/haproxy/README.de.md).
Zulassung vollständiger Samples, echte Endpunkte, ursprüngliche HTTP-Header und
HAProxy-Transaktions-/Event-ID bleiben erhalten. Cores separat erzeugte kanonische
Kontext-ID und opakes Handle bleiben gleich. Statische ID-Overrides scheitern.
Operator-Run-Identität bleibt separat und nicht per Request wählbar.

Ein nativer Owner führt begrenzte lokale Socket-Futures aus. Tatsächliche
Kernel-Peer-UID/GID, privater 0700-Parent/0600-Socket, Quoten/TTL und Fristen für
vollständige Frames gelten. Unbeanspruchte Kontexte bleiben bis zum ganzen
ACK-Write geschützt. Typisierte Rücknahme, ausstehendes Shutdown und konsumierte
Handoff-Ablehnung erhalten den Fehlergrund außerhalb des Registry-Locks mit einem
P5/Free; ein aktiver Claim behält Ownership. Alte Timeout-Revoke-/Shutdown-APIs
bleiben gleich. Ein ACK belegt keine physische HTTP-Aktion.

Neun Programm-/libModSecurity3.0.19-TCP-/UDS-Tests bestehen, einschließlich nativer
P1-Variablen bis P3/P4, Limits, ursprünglicher Header/IDs, Quoten/Erholung,
Teileingaben, typisiertem Cancel und Signal-Cleanup. Komponenten prüfen echte
Kernel-Credentials und vier deterministische Teil-ACK-/Fehler-/Deadline-/Cancel-
Pfade der produktiven Delivery-Future mit echtem SDK. Off/Safe behalten natives
Deny-RESULT und akzeptieren separat LogOnly-OUTCOME. Natives Reject besitzt das
erfolgreiche EOS-/Body-Limit-Flag und verbietet LogOnly. Die unveränderte
Strict-Postcommit-Fähigkeit des Profils ist null: Strict wird vor Bereitschaft
abgewiesen. Protokoll-Fixture-OUTCOMEs belegen keine physische HAProxy-Ausgabe.

Nur vier bereits gewählte direkte Abhängigkeitskanten kommen hinzu; keine
Paketpins, Quellen oder Checksummen ändern sich. Striktes Stable-Clippy der
geänderten Pakete besteht.
Vollständiges Stable make test-rust692 besteht726 Engine-Tests, zwei
Compile-Fail-Doctests,18 Mocks, sieben finale Dienst-ELF-/Loaderprüfungen,
All-Target-Build, Formatierung und Docs/Clippy mit Warnungen als Fehler plus
beide ungültigen Backend-Kontrollen. Echtes Rust1.90 Framework make rust-test693
besteht726 eindeutige Tests plus zwei Doctests ohne ignorierte/gefilterte Fälle;
Receipt rust-test-dl2y91jw, Rust-Quelle
59af69ac3bcff05b293daaff811d71a2603bfef472dbeb32ec0ea004b8c48df3,
Lock9cd23e2a98a8a583aaef2226ca997b7ddb0e254160df8c451d7ca024a064774f.
Striktes echtes MSRV-Clippy695 und echter MSRV-All-Target-Build697 bestehen.
Nextest hatte nicht jeden normalen Dienst erstellt: Zusätzliche Loaderprüfung
696 stoppte zuerst bei einem fehlenden Artefakt; nach697 bestehen alle sieben
finalen echten MSRV-ELF-/Loaderprüfungen699. Keine Prüfvorgabe wurde abgeschwächt.
Lock-Prüfung690 bestätigt159 unveränderte Pakete/Pins/Quellen/Checksummen und
nur vier direkte Kanten. Zweisprachige Docs/Links694 bestehen; finale Docs,
Staging, normale Veröffentlichung und aktuelle CI werden separat verfolgt.

Reine Request-Diagnose bleibt separat. Echtes Rust-HTX, Host-/C-Peer-Prüfung,
volle Betriebs-CLI-/
Standard-/Worker-Kompatibilität, Multicore/Isolation hängender nativer Aufrufe
und volle Protokoll-/Konfigurations-/Differential-/Fehler-/Fuzz-/Mutations-/Last-/
Reload-Abnahme bleiben Pflicht. Keine C-/Go-Referenz, Framework-Quelle/Gitlink/
Pins oder MRTS werden in diesem Inkrement geändert.

## Native HAProxy-HTX-Response-Companion-Callbacks

Das optionale Linux-Feature native-htx registriert echte Filter-Lifecycle-,
Header-/Data-/End-/Reset-/Reply-Callbacks über die ausgewählte HAProxy-ABI.
Der Buildhelfer prüft offizielles3.2.26/Archiv760ef35f, jedes Quellmitglied und
die materialisierte Kopie und generiert Bindings aus echten Build-Flags. Er
kopiert keinen Projekt-C-Filter, patcht keine Quelle und linkt den Rust-Client
statisch. Native Make-Pfade/ABI-Overrides scheitern sicher. Bereits ausgewählte
direkte bindgen-/libc-Kanten verwenden alle159 bisherigen Pakete/Pins/Quellen/
Checksummen unverändert; die Lock-Prüfung besteht.

Der Filter nutzt vorhandenen Core-MRC1-Client und ursprüngliche native Rust-SPOP-
Transaktion ohne zweite Engine/Codec/Tokio-Runtime in HAProxy. Besessene
Konfiguration bleibt durch Arc gültig; kein ungeprüftes Send/Sync kommt hinzu.
Vor reentranten Host-Reply-/Redirect-/Stop-Aufrufen verlässt Peer-Ownership den
Kontext; Detach leert vor Free den Zeiger. Leere Payload-Callbacks reichen null
weiter, ohne Daten/EOS zu erfinden. Header folgen nach Zwischenantworten aktivem
HTX.first; Body-Offsets bleiben relativ zu head. Resets vor P3 erhalten den
wartenden Owner; spätere Resets beenden ihn einmalig ohne Wiederholung. Literale
Redirect-Kopien/Handles werden gelöscht. Host-Operationen erfolgen vor MRC1-Outcome.

Stable752 und natives echtes Rust1.90-753 bestehen jeweils45 HTTP/45 ursprüngliche
Kontexte/220 unabhängig verifizierte originale Common-Events, sechs Konfigurations-
kontrollen und41 gebundene Eingaben. Geprüft werden tatsächliche Host-/Agent-Kind-
PIDs, geladene Maps/Version von SDK3.0.19, originale Host-IDs/Header/P1-Variablen,
P1/P2/P3-Sperre/-Redirect, progressives P4, Off/Safe/natives Reject, HEAD/204/304,
getrennte/gemeinsame100-Antworten, vier parallele Requests je gewöhnlichem Modus,
Signal-/IPC-Deadline-/Client-/Upstream-Fehler und Erholung. Typisierte Gründe,
Body-Zähler, fehlende erfundene EOS/Outcomes, genau ein Cleanup und vollständiger
Prozess-/Origin-/Relay-/Socket-Abbau bestehen. HTTP/1-Verkürzung belegt weder
TCP-RST noch multiplexierten Stream-Reset. Die erste Client-Reset-Fixture schloss
zusätzlich den Upstream; der beobachtete Upstream-Grund blieb erhalten. Die
Fixture hält ihn nun bis zur ursprünglichen nativen Client-Cancel-Bestätigung offen.

Erste private Native-Läufe fanden Fehler der neuen Rust-Verarbeitung bei leeren
Daten und verbliebenen Zwischenantwort-Headern; Guards und echte Host-Regressionen
bestehen jetzt. Kein C-/Referenzfinding oder -Fix wird aufgenommen. Elf Native-
Feature-Tests und Feature-Clippy mit Warnungen als Fehler bestehen unter Stable/
echtem MSRV. Vollständige Standard-Workspace-Gates Stable754 und echtesMSRV755
bestehen; optionale Host-/Quellnachweise bleiben davon getrennt. Quelle
32afbdb2e344b0b5072667f9d7f03501a03fa67a82b725108cccbbfba95410b5,
Lockae93ccf3b8087dc95030079a2817b3e478981aa35c5f709faf90fda628e90eb0.
Finale lokale Gates: Native-Feature-Dokumentation756 mit Warnungen als Fehler,
echter MSRV-All-Target-Build764/Clippy765 und alle sieben finalen Dienst-Loader766
bestehen. Parent-Zweisprachigkeit/Docs/Links760 und Change Record761,
Framework-Dokumentation763 und generiertes Archiv758 bestehen. Adapterlauf762
besteht168 von169 Tests; die unveränderte saubere Kombination Parent6461a5b7/
aufgezeichnetes Framework1fdfcf41 scheitert vor Ausführung, weil ihr altes Inventar
durch den Rust-Rewrite entfernte Pfade bindet. Der Fehler bleibt als aufgezeichnete
Pin-Kompatibilitätslücke erfasst; Tests und Pins werden nicht geändert.
Veröffentlichung/aktuelle CI und Host-Receipts des veröffentlichten Paars sind offen.

Die begrenzte Rolle ist der Response-Observer von haproxy-spoe-spop. Reine direkte
HTX-Engine, vollständige CLI-/Standard-/Konfigurations-/Worker-Kompatibilität,
TLS/H2/H3/Versions-/C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-/Multicore-/
Hard-Hang-Abnahme und alle anderen ursprünglichen Migrationsziele bleiben Pflicht.
Strict-Fähigkeit bleibt null/Start abgelehnt. Keine C-/Go-Referenz, Parent-Framework-
Gitlink/Revisionpins oder MRTS werden geändert.

### Nativer direkter HAProxy-HTX-Zwischenstand, 2026-12-23

Der direkte Filter führt P1-P4 jetzt auf der ursprünglichen Core-Runtime-
Transaktion über modsecurity-rs aus. Generierte ABI-Deklarationen des ausgewählten
Builds liefern echte HTX-Records, Frontend-Endpunkte, Stream-IDs und Lifecycle-
Callbacks. Sicherer self_cell-/Rc-Owner und verfallender threadlokaler schwacher
Engine-Seed halten getrennte Regelsätze bei überlappenden Konfigurations-/
Sitzungslebenszeiten. Core behält Entscheidungen, Limits, ursprüngliche Audit-
Events und genau einmalige P5-/Free-Ownership. Ungeprüftes Send/Sync oder
produktive Tokio-Runtime werden nicht eingeführt.

Explizites `--direct-engine` des nativen Builders wählt kombinierte native
Features und geschützte SDK-Bibliothek/Runpath; Build-Reviews binden den SDK-
Digest. Direkte Off-/Safe-Optionen und native Regeln laden vor Bereitschaft.
Strict bleibt gegen die unveränderte Profilfähigkeit null abgelehnt; echtes
nbthread1 bleibt bis zur weiter erforderlichen Worker-Architektur Pflicht.
Request-Prüfung streamt Bytes und verspricht kein allgemeines Zurückhalten vor P2.

| Prüfung | Beobachtung |
| --- | --- |
| Echter Direkt-Host Stable844 / echtes Rust1.90-MSRV845 | Je47 HTTP,47 ursprüngliche native Transaktionen,235 unabhängig nachgerechnete Common-Events;11 Konfigurationskontrollen,2 kontrollierte Regel-Startablehnungen,37 gebundene Eingaben; vollständiges Cleanup ohne Zwang |
| Companion-Regression850 /851 mit neuen Host-Builds kombinierter Features | Je45 HTTP,45 ursprüngliche Transaktionen,220 Originalevents; vollständiges Cleanup ohne Zwang |
| Kombinierte native SDK/ABI832 /833 und striktes Clippy835 /836 | Je20 Tests bestanden,0 ignoriert; Warnungen als Fehler |
| Vollständiger Stable-Workspace842 |748 bestanden:728 native,2 Compile-Fail-Doctests,18 Mock; Build/Docs/striktes Lint/finale Loader und ungültige Feature-Kontrollen bestehen |
| Echter MSRV-Workspace843, All-Target-Build847, finale Loader848 |730 native/Doc-Tests bestanden,0 ignoriert; alle sieben finalen Dienstartefakte wählen SDK3.0.19 |
| Reines optionales Client-Feature852 /853, echtesMSRV856 |13 ABI-Tests und striktes Stable-Clippy bestehen; echtesMSRV besteht13 ABI-Tests |
| Framework-Archiv839 |9333 erhaltene Definitionen,736 Quellen;80 Standardselektoren/100 eindeutige Standardfälle unverändert |

Direkte Fixtures prüfen P1/P2/P3-Sperre, Redirect, ursprüngliche P1-TX-Variablen
bis P3/P4, HEAD/204/304/100, Off/Safe, natives Request-/Response-Reject, spätes
Regel-Drop unter Safe, parallele Requests, echten Client-Reset/Upstream-Close,
Erholung und Leerlaufen bei aktiver Antwort. Native Limit-/Fehlergründe bleiben
von gewöhnlichen Regeln getrennt. Echte Client-Präfixbytes gehen kontrolliertem
Origin-EOS voraus. Ursprüngliche globale Common-Hashes, exakte Phasen,
Originalzähler/typisierte Gründe, Host-Aktionen und genau ein P5-Cleanup werden
unabhängig gegen Client-/Zugriffslog-Beobachtungen geprüft. Die drei begrenzten
P2-Fixtures beobachten null Anwendungsdispatches; das garantiert kein allgemeines
Zurückhalten des Requests.

Direkte Receipts: `haproxy-direct-native-j4wfg919` /
`haproxy-direct-native-s_fzkrwi`. Companion-Receipts:
`haproxy-native-0ws9lv6z` / `haproxy-native-njl2gztm`.
Sie binden Parent-Rust-Quelle
`c0a7617a0251d11c7b010915fc7945d58eda145b61d212138c6c48da7fa4bba5`,
Lock `6e9b649cf111fd40b46d5b95b0b5f8904b6dd208b33b0a2bc31cfcd902e54f5f`
und ausführbare Framework-Quelle
`2f98d4e7b2c4c5497d0dbca41f0d84828f9d7b597519803abe050a42afbd419c`.
Build-Reviews Stable837/MSRV838 haben Digests
`a926b8edcd49c6f78b443329de148c225453e15b3720894030e729f9c2ecd94a` /
`10293e2af1981c64373aec82e5a3655bf37fe8bf5ac679db13b89f204c0770b9`.
Echt ausgewählte Hosts sind HAProxy3.2.26 und unveränderte libModSecurity3.0.19.

Fehlgeschlagene Zwischenbeobachtungen zu Komponenten/Fixtures bleiben erhalten.
Isolierte native Tests teilen jetzt einen vorhandenen Future-fähigen cfg(test)-
Guard für die eine Prozess-SDK-Instanz; produktives Scheduling ist unverändert.
Die Drain-Fixture sendet ein echtes Stoppsignal bei aktiver Antwort und wartet
auf sauberes Ende; Null-Exit-/Gruppen-/P5-Kontrollen bleiben erhalten.
Reader-Leitfäden und ADR-005 liegen EN/DE vor. Alle159 bestehenden Paketversionen/
Quellen/Checksummen bleiben erhalten; Lock ergänzt nur eine direkte Kante zur
bereits ausgewählten self_cell1.3.0.

Das ist begrenzte Quellprüfung, getrennt von Prüfung des veröffentlichten Paars
und dessen CI. Vollständige Direktprofil-/CLI-/Standard-/Konfigurations-/Worker-/
Protokoll-/Versions-/C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-/Multicore-/
Hard-Hang-Abnahme, aufgezeichnete Pin-Kompatibilität und jedes weitere
ursprüngliche Migrationsziel bleiben Pflicht. Framework wird separat geliefert;
Parent-Gitlink/Revisionspins, MRTS und Referenzquellen bleiben außerhalb der
Änderungen dieses Zwischenstands.

Erweiterte On-Demand-Adaptertests855:173 von174 Tests bestehen; der eine erhaltene Fehler ist die saubere aufgezeichnete Parentfd6f17ed-/Framework1fdf-Inventar-Kompatibilitätslücke vor Ausführung. Tests und Pins werden nicht abgeschwächt. Zusätzliche Fixture-Fehler849 kamen von inkonsistenten deklarierten/Temp-Roots; konsistente Framework-eigene Roots854/855 beheben sie. Striktes reines Client-MSRV-Clippy857 besteht ebenfalls.

## Nativer Zwischenstand für gepatchtes lighttpd, 2026-12-23

Echtes optionales ABI-2-Rust-Plugin gegen das ausgewählte unveränderte externe
lighttpd-1.4.85-SDK implementiert. Generierte SDK-Bindings liefern nativen
Deskriptor, Konfiguration und typisierte Request-/Body-/Response-/Abort-/Reset-
Callbacks. Weder Projekt-C-Plugin noch C-Shim werden gebaut. Thread-eigene
Core-Runtime-/Session-Ownership ist in gemeinsame native-engine
HostRuntime/HostSession ausgelagert; der vorhandene direkte HAProxy-Owner
delegiert daran. Konfigurations-/Session-Lebenszeiten bleiben Rc/self_cell und
non-Send/Sync. Vorhandene Abhängigkeitsversionen bleiben ausgewählt.

Streaming-P2 verlangt das explizite Gate pre-upstream. Core behält Regeln,
P1-P5, native Limits, Phase4-Entscheidungen, Originalevents und Cleanup.
Geliehene Speicher-/Datei-Bodybereiche werden synchron verarbeitet; Datei-Scratch
ist begrenzt. Host-Aufrufe erfolgen ohne Rust-Borrow-Guards. Commitment der finalen
Response zählt vorherige und Informational-Ausgaben nicht mit. Vollständige
HEAD-/204-/304-Metadaten belegen eine leere Entity; gewöhnliches vorzeitiges
Upstream-EOF bleibt typisierter Abbruch ohne EOS. Echtes Strict-Abort und
Safe-Fortsetzung folgen dem kanonischen Profil; natives Reject bleibt unter Safe
terminal.

Der Parent-Builder prüft Archiv/freigegebenen Patch/gepatchte Release-Bytes,
exakte SDK-Konfiguration/Host/Hooks/Bibliothek, Rust-Quelle/Lock/Compiler und
kopiertes Modul. Seine abgeschlossene Bootstrap-Inputliste wird separat gehasht,
ausdrücklich nicht als unabhängig reproduziert bezeichnet. Wiederverwendbare
Cargo-Caches werden exklusiv gesperrt; geprüfte Modulkopien bleiben unveränderlich.
Dieses Build-Review qualifiziert selbst kein HTTP.

Erste echte Framework-Hostläufe989 Stable und990 echtesRust1.90 bestehen je22 HTTP/
22 ursprüngliche native Transaktionen/108 unabhängig neu berechnete Originalevents
und12 Startkontrollen mit libModSecurity3.0.19. Alle sechs Hosts leeren mit SIGINT/
Exit0; Prozess-/Thread-Cleanup kommt ohne Zwang aus. Receipts
lighttpd-patched-native-t4969nni / lighttpd-patched-native-itoj9dfu binden Rust-Quelle
f358fcf5fb52433e772071c4a0a2592fb85f06a4a52c761ca6946cb4afd453e4.
Sie prüfen frühe P1-/P2-/P3-/P4-Ergebnisse, TX-Zustand desselben Owners, Redirect,
HEAD/204/304/100, spätes Safe/Strict nach echtem Präfix, native Limits,
Upstream-Verkürzung und Erholung. Stable985/MSRV986 Komponenten-/Doc-Tests bestehen;
abschließendes striktesClippy994/995 besteht nach reiner Test-Initializer-Korrektur.
Framework996 besteht26 fokussierte Negativguards. Abschließende Quellprüfung,
veröffentlichtes Paar und CI bleiben getrennte Nachweise.

Alle fehlgeschlagenen Entwicklungsbeobachtungen bleiben erhalten: anfängliche
Archiv-/Patch-/Bootstrap-Bindungsannahmen, Receipt-Path-Serialisierung,
Informational-Commitment, HEAD-Abschluss und strikte Lint-Ablehnung wurden ohne
Abschwächung von Prüfungen korrigiert. Dieser Zwischenstand qualifiziert nur
begrenztes H1 in einem Prozess mit Identity-Encoding. Vollständige lighttpd-
Versions-/Protokoll-/Konfigurations-/Reload-/Worker-/Mehrkern-/Encoding-/
C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Hard-Hang-Abnahme und alle anderen
ursprünglichen Migrationsziele bleiben PFLICHT. Framework-Lieferung ist unabhängig;
Parent-Pins, MRTS und Referenzquellen bleiben unverändert. C-Findings bleiben lokal.

Breiter Stable-Lauf998 zeigte ein Test-Bereitschaftsrennen: Ein Unix-Socket-Pfad
kann vor abgeschlossenem listen existieren. Die Traefik-MSE1-Fixture wartet jetzt
auf den vorhandenen Post-Listen-Ready-Marker des Programms, ohne seine einzige
Verbindung zu verbrauchen. Alle zehn echten Diensttests1009 bestehen. Sandbox-
MSRV999 konnte eigene Fixtures nicht auf UID65534 setzen (nur UID0 abgebildet);
beide unveränderten Eigentümerkontrollen1010 bestehen außerhalb dieses Namespace.
Vollständige Wiederholungen1011/1012 bleiben getrennt. Erweiterte Framework1002
bestehen183/184; der erhaltene aufgezeichnete1fdf-Vertrag referenziert vor
Ausführung fehlendes all-connectors-no-crs.yml. Parent-Bilingual-/Pfad-/Link1013
besteht.

Gesamter Workspace Stable1011 und echtesRust1.90 MSRV1012 bestehen je752 Tests
(734 native/Doc,18 Mock), null ignoriert, All-Target-Build, sieben finale native
SDK-Loader, warning-denied Docs/Clippy/Fmt und ungültige Backend-Kontrollen. Beide
echten Eigentümertests laufen erfolgreich. Gemeinsame HAProxy-Owner-SDK-/ABI1005/
1006 bestehen je20; abschließende lighttpd/native-engine1007/1008 bestehen.
GitHub meldet beide bestehenden Draft-PRs mit Ziel rust derzeit als nicht
mergebar; Veröffentlichung, exaktes veröffentlichtes Paar und Auflösung der
Basiskonflikte bleiben getrennt. Es wird kein Merge durchgeführt.

Abschließende Quell-Build-Reviews1015/1016 binden Rust16ef9cbbb9be6fd7633a64204afc18a8b77ff7fe0a04c39874943d2557c1e956.
Stable1017 besteht22/22/108 mit expliziten ursprünglichen Response-Byte-Prüfungen.
MSRV1018 scheitert bei Host-Bereitschaft, weil eine gerade erzeugte PID-Datei noch
leer ist; sein Zwangs-Cleanup-Fehler bleibt erhalten. Die Framework-Fixture wartet
jetzt innerhalb unveränderter acht Sekunden auf PID-Veröffentlichung und behält
danach exakte Programm-/Gruppen-/Socket-Prüfungen. Guards1021 bestehen28; Archiv1022
hat9345 Definitionen/737 Quellen. Server-/Rust-Verhalten bleibt durch diese
Fixture-Korrektur unverändert.

Abschließende korrigierte Quelle1023 Stable/1024 echtesRust1.90 besteht je22 HTTP/
22 ursprüngliche TX/108 Originalevents,12 Startkontrollen und vollständiges
Cleanup ohne Zwang. Receipts lighttpd-patched-native-a5ugcxx0 /
lighttpd-patched-native-azy0u69h binden Rust16ef9cbbb9be und ausführbares
Framework112a7af8a617. Ursprüngliche Response-Zähler umfassen ausdrücklich null
bei HEAD/204/304 und exakte gewöhnliche/späte/verkürzte Entity-Bytes. Neue
HAProxy-Combined-Feature-Host-Builds1019/1020 binden dieselbe Rust-Quelle; ihre echte
Host-Regression und aktuelle Veröffentlichung/CI bleiben getrennt.

Gemeinsamer Owner im echten HAProxy direkt1025/1026 besteht je47/47/235;
Companion1027/1028 je45/45/220 mit vollständigem Cleanup ohne Zwang auf demselben
Rust16ef-/Framework112a-Paar. Client-only1029/1030 bestehen je13 ABI-Fälle.
Vollständiges Framework-Lint1001 erreicht nach erfolgreichen vorherigen Befehlen
die Report-Owner-Prüfung und SCHEITERT, weil OUTPUT_ROOT Evidenz statt des
Framework-Report-Owners wählt. Korrigiertes1033 wiederholt diesen und jeden
verbleibenden unveränderten Lint-Rezept-Befehl: alle BESTEHEN. Der ursprüngliche
Gesamtaufruf bleibt FAIL; sauberer Gesamtaufruf/aktuelle CI sind getrennt.
Abschließendes Archiv1031 und Framework-Dokumentation1032 BESTEHEN. Kein Gate,
Exception-Check, Quellmapping oder Pin wird abgeschwächt.

## Kanonisches Composite-ext_authz, 2026-12-23

Der vorherige native Zwischenstand ist auf Parent84dc17af/Frameworkaa5121a2 veröffentlicht. Alle exakten Paarprüfungen1042–1047 PASS: sechs Stable-/echte-MSRV-Receipts mit insgesamt228 HTTP-Transaktionen und1126 ursprünglichen Events. Unabhängiger Prüfer1049 kontrolliert alle gebundenen Artefakte und ursprünglichen Ketten erneut. Aktuelle Parent-test-rust51364651099 und Framework-test-common51364635211/vollständige-lint51364635080 jeweils SUCCESS. Daraus folgen weder Merge noch geschützte Pin-Änderung.

Das Rust-Composite wählt jetzt kanonisches envoy-ext-authz und Cores CompanionRegistry. Ein nativer Besitzer hält ursprüngliche P1/P2-Transaktionen, übergibt sie einmal an P3/P4-Beobachter desselben Kontexts und hält Transportplätze bis zum nativen Cleanup. Interne kanonische Identität und konfigurierte öffentliche Transaktions-ID bleiben getrennt. Core-Pending-/Gesamt-/TTL-Kontrollen und ursprüngliche Lebensdauer begrenzen ausstehenden/übernommenen Zustand; untätige übernommene Leases laufen ohne weitere Nachricht ab. Typisierte lokale Fehler erhalten ihre Ursache. Interne Übergabebestätigung behauptet weder Socket-Zustellung noch HTTP-Host-Aktion. Alle nativen Aufrufe bleiben hinter modsecurity-rs; kein ungeprüftes Send/Sync, natives Handle über IPC oder Paketversionswechsel kommt hinzu.

Stable1078/echtes Rust1.90 MSRV1079 jeweils PASS43 Komponententests, darunter19 Programm-/native-SDK-Fälle. Neue Kontrollen prüfen einmalige Übernahme, Kapazitätsbesitz, ungültige Metadaten, ausstehenden/übernommenen Ablauf samt Erholung, Beobachter-EOF und lokalen Idle-Timeout. Strenges Clippy1074/1075 besteht vor den letzten beiden reinen Testergänzungen; finale vollständige Prüfungen bleiben getrennt. Frühere kanonische/öffentliche-ID-Verwechslung, Fixture-Compilerfehler und falsche Einheiten-/Feldannahmen bleiben als fehlgeschlagene Entwicklungsläufe erhalten, ohne Prüfungen zu lockern. Framework1076 besteht21 Evidence-/Konfigurationsguards. Echte ausgewählte Envoy1.40.2-/libModSecurity3.0.19-Composite-Abnahme1080/1081 jeweils PASS17 HTTP/16 ursprüngliche Transaktionen/69 ursprüngliche Events. Zusätzliches Host413 erfindet keine native Transaktion. Direktes ext_proc1082/1083 jeweils PASS15/15/64. Unabhängiger Prüfer1089 kontrolliert alle vier Quell-/Artefakt-/Input-/Event-/Host-/Upstream-Abschlüsse erneut, insgesamt64 HTTP/62 ursprüngliche TX/266 ursprüngliche Events, mit leeren Upstreamfehlern und vollständig ungezwungenem Cleanup. Rust-Quelle a4a97e088e92cd1b42ab374dbea375a247fd2e6c946e486e1b7608d8c715f784 und Framework-Ausführungscode78871acee0f31ea092568f40ac491bb74a7cd8e2ad6b04a0015c9c6f8386be7e binden beide echten Toolchains. Archiv1087 besteht9350 Definitionen/737 Quellen; aktives Inventar bleibt bytegleich80 Selektoren/100 Fälle. Vollständiger Workspace1085/1086 jeweils PASS758 Tests (740 nativ/Doku,18 Mock), null ignoriert, All-Target-Build/sieben finale native Loader, warnungsfreie Doku/Clippy/fmt und Backend-Ablehnungen; Audit1093 bestätigt Summen. Parent-Zweisprachigkeit/Links1091 PASS. Framework1090 besteht190/191; einziger erhaltener Fehler bleibt der aufgezeichnete1fdf-Vertrag mit fehlendem all-connectors-no-crs.yml vor Ausführung. Vollständiges lint1088 behält zwei Zeitfehler während paralleler Builds (120s Kindprozessfrist und1s Linearitätsprüfung). Beide unveränderten Kontrollen1092 PASS nach Buildende; serielles Aggregat1094 behält einen1,0394s-gegen1,0s-Wandzeitfehler bei Canonical-Pin-Sync, obwohl dieselbe Kontrolle vorher in diesem Lauf bestand. Unverändertes vollständiges Ziel1105 besteht29 Tests; alle18 übrigen unveränderten Rezeptbefehle1106 PASS, einschließlich vollständiger Dokumentation, Verträge, Kataloge und Diff-Prüfung. Aggregat1094 bleibt FAIL, unabhängig von diesen Ergebnissen und künftiger aktueller CI. Keine Frist, Prüfung, Quellzuordnung oder Pin wird gelockert. Vollständige HTTP-Variante/PoC-Vereinheitlichung, native Dynamic-Module-Untersuchung, volle Protokoll-/Versions-/C-Differenz-/Fehler-/Fuzz-/Mutations-/Last-/Worker-/Mehrkern-/Hard-Hang-Abnahme und alle übrigen ursprünglichen Migrationsziele bleiben PFLICHT.

Zusätzliche Zustandsfixture1098–1101 setzt natives TX:rust_original_context während P1 und verkettet die bestehenden nativen P3/P4-Eingriffe mit diesem erhaltenen Wert. Beide echten Toolchains behalten sämtliche ursprünglichen Composite17/16/69- und direkten15/15/64-Ergebnisse bei unveränderten ursprünglichen Prüfungen. Unabhängiger Prüfer1102 kontrolliert Quell-/Artefakt-/Input-/Ketten-/Host-/Upstream-Abschluss, getrennt gebundenen Fixture-Treiber und tatsächliche erzeugte Regelprädikate erneut, mit leeren Upstreamfehlern und vollständig ungezwungenem Cleanup. Das ist natives SDK-Zustandsevidence über die Übergabe zusätzlich zur öffentlichen Event-ID-Kontinuität; kein Rust-Produkt-/Framework-Ausführungscode ändert sich. Aufnahme dieser zusätzlichen Fixture in gepflegte On-Demand-/CI-Auswahl bleibt Teil vollständiger Profilabnahme.

### Kanonische eigenständige Envoy-Anwendung, 2026-12-23

Das eigenständige Programm envoy-ext-authz delegiert an dieselbe native Anwendung
wie engvoyext_proc; die separate Rust-Prototyp-Engine entfällt. Request- und
Response-Dienste nutzen kanonisches Profil, nativen Owner und Core-Registry.
Programmname/Port50051 und Demoregeln nur bei fehlender Eingabe bleiben; der
Wildcard-Standard des Prototyps wird kanonisches Loopback. Leere/mehrdeutige
Operator-Eingaben und direkte Moduswahl scheitern vor Bereitschaft. Bisherige
engvoy-Standards und Grenzen bleiben. Native SDK-rpath-Metadaten werden durch die
Anwendungsbibliothek an das dünne finale Programm gereicht, ohne Dummy-/direkte
SDK-Abhängigkeit. Cargo ändert eine lokale Kante; alle159 Paketversions-/Quellen-/
Prüfsummenidentitäten bleiben erhalten.

Geänderte Pakete Stable1159/tatsächliche MSRV1160 bestehen je51 Tests,0ignoriert,
darunter acht neue echte CLI-/Startup-Prüfungen und19 bestehende Programm-/SDK-
Tests. Striktes Clippy1162/1163 besteht auf beiden; fmt1154 besteht. Anfängliche
Locked-Builds1156/1157 verweigerten die noch nicht aktualisierte lokale Kante.
Vollständige Offline-Metadaten1158 aktualisierten nur diese Kante und verweigerten
dann eine ungecachte serde-Quelle bei der Gesamtziel-Introspektion; unabhängige
TOML-Prüfung bestätigt unveränderte Identitäten, Locked-Native-Builds1159/1160
bestehen. Diese Aufruffehler bleiben erhalten. Vollständiger Workspace1164
Stable/1165 echtes Rust1.90 besteht jeweils766 Tests (748 Workspace-Tests
einschließlich Doctests,18 Mocks), null ignoriert, All-Target-Build/sieben finale
ELF-/ausgewählte-SDK-Loader, warnungsfreie Doku/Clippy/fmt und beide erwarteten
Ablehnungen ungültiger Backends. Echtes Envoy1.40.2/libModSecurity3.0.19 mit
eigenständigem Programm1169/1170 besteht jeweils17 HTTP/16 ursprüngliche TX/
69 ursprüngliche Events in sechs Konfigurationen. Dieselben zehn ursprünglichen
YAML-Fälle1171/1174 bestehen jeweils10/10/32 mit unveränderten IDs, Regeln,
Eingaben, Erwartungen und ursprünglichen Audit-Assertions. Bisheriger direkter
Start1173/1177 besteht jeweils15/15/64, Composite1178/1175 jeweils17/16/69:
alle drei Startmodi auf beiden tatsächlichen Compilern.

Unabhängige Prüfung1179 kontrolliert alle acht Quell-/Artefakt-/Input-/Native-/
Host-/Origin-/Client-/Cleanup-Abschlüsse:118 HTTP-Ausführungen/114 ursprüngliche
native Transaktionen/468 ursprüngliche Events. Ursprüngliche Fallbindungen,
Audit und Client-Body-Hashes bleiben gleich; keine erzwungene Beendigung oder
Origin-Fehler. Das qualifiziert die Hilfsquelle
Rust33706d9a5da47aec997e3cc848cc67c24598b1a5a2b26fc2c905da72a9a182eb
und Framework-Ausführungscodebf646560d31c84d05ae9dba391f1f7132b22580ccc65e2241c9ad3366fee3851.
Exakte Veröffentlichungspaar-Ausführung und aktuelle CI bleiben getrennt.
Framework ergänzt ausdrückliche Programmwahl bei erhaltenen Standards;
Parent-Pins/MRTS/C/C++/Go-Referenzen bleiben unverändert. Separates HTTP-
Autorisieren, experimentelle dynamische Module und alle übrigen
Gesamtmigrationskriterien bleiben erforderlich; gemeinsamer Start ist keine
vollständige Profil- oder Worker-/Multicore-Abnahme.

### Private HTTP-Autorisierung, 2026-12-23

Ausdrückliche HTTP-Autorisierung teilt kanonischen nativen Owner/Registry und
verpflichtenden gRPC-Response-Observer mit beiden öffentlichen Rust-Programmen.
Sie nutzt eigenen kanonischen0700-Ordner/0600-Unix-Socket, echte Linux-Kernel-
UID/GID-Selbstprüfung und Verbindungskontrolle, begrenztes Parsing/Zulassung/
Fristen und geordnetes Drainieren. Feste Operator-Formatter liefern Endpunkte/
Protokoll/TLS und ursprüngliches Content-Length-Vorhandensein; reservierte
Kontext-/Zuordnungsheader erreichen weder native Request-Regeln noch Client
oder Origin. Exakte HTTP-Stringversion und numerische gRPC-Version bleiben
getrennte Operatorauswahlen. Bewachte zeroisierte Übergabe lebt bis zum
vollständigen HTTP-Schreiben; Teilschreiben/Abbruch gibt nicht übernommene
ursprüngliche Kontexte frei, bereits übernehmende Observer behalten ihren Besitz.
Keine SDK-Handles wechseln Threads, lokales Schreiben gilt nicht als physische
Zustellung. SDK-Aufrufe bleiben ausschließlich hinter modsecurity-rs.

Native500–504-Blockierungen nutzen eine403-Autorisierungshülle mit privaten
terminalen Metadaten. Der verpflichtende Observer stellt erlaubten nativen Status
nur mit exakter Version/fehlender Lease und tatsächlichen403/ext_authz_denied-
Hostattributen wieder her; ursprüngliche Body-/Headerbytes bleiben erhalten.
Protokoll-/Zuordnungsfehler vor nativer Zulassung liefern operative503-Antworten;
Parserursachen400/408/413 sind getrennt geprüft. Vollständiger33-Byte-Hostpuffer
und bisherige RPC-Fristen bleiben gleich.

Erste Paketprüfungen1218/1219 bestehen je59. Echte Standalone-CLI1233/1234 besteht
je9: ungültige Konfiguration, fehlende/unsichere/belegte Socket-Pfade, kein gRPC-
Check unter HTTP, fehlerhafte/zu große/unvollständige/zeitüberschrittene Eingaben
ohne native Transaktion und geordneter Teilverbindungs-Shutdown/Socket-Entfernung.
Erweiterte Pakete1240/1241 bestehen je72, strenges Clippy1243/1244 beide PASS.
Framework1242 besteht49; Archiv1252 behält9378 Definitionen/738 Quellen und
unveränderte80 Standardselektoren/100 Fälle. Archivdefinitionen sind keine Lauf-PASS.

Erstes unabhängiges1231 prüft vier HTTP-/Original-YAML-Abschlüsse54 HTTP/52 native
TX/202 Originalereignisse. Rustc5480ed339faf6d0902241146c4c94cd86b809083524b150a3ee46c4a00e4716
und Frameworkafd54a06653819d79e0a2988f510f764192fd1f4d4b0098120ad64c30fd94fd9
binden den erhaltenen ersten Quellsnapshot. Frühere1224/1225 bleiben korrekt
FAIL: alle zehn ursprünglichen Assertions bestanden, doch die Katalog-Nachprozess-
Prüfung ließ den HTTP-Belegmodus aus. Korrigierter Aufruf und echter Originbeleg-
Mutationstest bestehen1226 ohne geänderte ursprüngliche YAML/Assertions.

Erweiterte echte Envoy1.40.2/libModSecurity3.0.19-Läufe1248/1249 Standalone und
1253/1254 bisheriger Einstieg bestehen auf Stable1.100.1/tatsächlichemRust1.90
je24 HTTP/23 ursprüngliche TX/84 Originalereignisse. Sieben Konfigurationen
enthalten nativesP1-500–504, P2-503, P1-Redirect307, exakte ursprüngliche
Blockierungsbytes/Hostursachen, keine Originzulassung blockierter Requests und
vollständig ungezwungenes Cleanup. Rust150dd6f7bb603bb86226a0af701cc137bbfdfe4b9fa6e6ccfcb37edbd5c744f8
und Frameworkc8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
binden jenen erhaltenen v2-Quellstand. Originalkatalog1251 MSRV besteht10/10/32.
Stable1250 bleibt FAIL: Originalregel1200/natives403 und normales Cleanup sind
vorhanden, Client/Host erhalten unter parallelen großen Builds jedoch503/
ext_authz_error. Exakte I/O-/Timeout-Ursache ist nicht abschließend gemessen.
Unveränderte isolierte Wiederholung bleibt nötig; keine Frist/Erwartung wird gelockert.

Gesamtworkspace1246/1247 ist ABORTED143: falsches Launcher-OUTPUT_ROOT ließ beide
Compiler Cargo-Verzeichnisse teilen. Das ist keine Qualifikation. Nur geprüfte
eigene Prozessbäume wurden beendet;252 Runtime-Belege referenzieren keinen der
verworfenen reproduzierbaren gemeinsamen Caches. Logs/qualifizierte Artefakte
bleiben erhalten. Korrigiertes1257/1258 nutzt getrennte Ausgabe-/Cargo-/Mock-/Temp-
Wurzeln. Vor Neustart entfiel zusätzlich eine ungenutzte einfache Protobuf-Lease-
Kopie im HTTP-Erfolg; der echte native Teilschreibtest prüft das Fehlen.
Finale Quellen benötigen frische Hosttargets/Regressionen/Gesamtprüfungen sowie
getrennte Veröffentlichung/CI. Volle Profil-/Protokoll-/Versions-/Streaming-/
Header-/Fehler-/Fuzz-/Mutations-/Last-/Worker-/Mehrkern-/Hard-Hang-Abnahme,
dynamische Module und Gesamtmigration bleiben offen. C/C++/Go-Referenzen,
Parent-Framework-Gitlink/Pins und MRTS bleiben unverändert.

Finale Quellqualifikation1282 PASS: alle20 Envoy-Läufe,294 HTTP-Ausführungen,
286 ursprüngliche native Transaktionen und1060 unabhängig geprüfte Originalevents.
Fünf Einstiegs-/Transportvarianten laufen auf Stable1.100.1 und tatsächlichem
Rust1.90: direktes gRPC, Composite-gRPC über beide öffentlichen Programme und
privates HTTP über beide Programme. Jede Variante führt außerdem dieselben zehn
unveränderten YAML-Definitionen aus:100 Katalogausführungen,10 eindeutige
Definitionen. HTTP-Nativläufe bleiben je24/23/84, gRPC direkt15/15/64 und Composite
17/16/69 bleiben gleich. Exakte Quell-/Input-/Artefakt-/Live-Mapping-/SDK-/Native-
Hash-/Host-/Origin-/Client-/Audit-Abschlüsse und vollständig ungezwungenes
Cleanup bestehen. Finales isoliertes Stable1264 besteht ursprüngliche Erwartungen
mit unveränderten200ms-Fristen; früheres1250 bleibt Fehler mit ungemessener I/O-Ursache.

Finales Rust280517549d347062094456b1691f2e28909cac27321b1a19ac01a399ba72f6a0
und Frameworkc8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
binden diese Hilfsqualifikation. Vollständiger272-Datei-Quellsnapshot und alle
drei Hostartefakt-Generationen bleiben erhalten. Korrigierter Gesamtworkspace
1257/1258 besteht je787 (769 Workspace/Doctests,18 Mocks),0 übersprungen, sieben
finale gewählteSDK-Loader, alle Targets, strenge Docs/Clippy/fmt und beide
ungültigen Backendgründe. Parent-Dokumentation1260, Framework1259 und erzeugtes
Archiv1261 bestehen. Scopeprüfung findet21 Parent-/9 Framework-Dateien,
byteidentisches Cargo.lock/alle159 Paketidentitäten, keine C/C++/Go-Änderung und
unveränderte Pins.

Lokales kanonisches Framework-make lint ist durch automatische Freigabe
BLOCKIERT: Der vorhandene reine Berichtsleser verlangt OUTPUT_ROOT gleich dem
Quellbesitzer, was die Freigabeprüfung verbietet. Dieser Befehl lief nicht;
keine indirekte Wiederholung oder Validierungsänderung folgt. Sicherer
Gesamtlauf1283 mit externer Ausgabe führt unveränderte ausführbare Prüfungen
gesondert aus; vorab wird kein vollständiges PASS behauptet. Getrennte Lieferung,
neue exakte Head-CI und Ausführung des veröffentlichten Paars sind zusätzliche
Schritte. Vollständige Gesamtprofilabnahme bleibt0/10; alle übrigen Migrations-
anforderungen und Bedingungen der Referenzablösung bleiben offen.


## Veröffentlichtes HTTP-Produktpaar und Envoy-SDK-Prüfung, 2026-12-23

Normale begrenzte Commits/Pushes1286–1289 veröffentlichen alle HTTP-Arbeit auf
Parent 2d4489f585c7bb8f515b62eacb10cba8aa3dd58b und Framework
f4faafaecd294fdf37e20f1904a06ce740d705ac in Draft PR #580/#307 mit Ziel rust.
Exakte Parent-CI test-rust 51454976493 (beide Compiler), Framework-CI
lint 51454898883 und test-common 51454898951 sind jeweils abgeschlossen SUCCESS.

Alle frischen exakten Paarläufe1293–1312 bestehen; unabhängiges 1313 bestätigt
294 HTTP/286 ursprüngliche native Transaktionen/1060 Originalereignisse über
fünf Einstiegs-/Transportvarianten auf Stable 1.100.1 und tatsächlichem Rust 1.90.
Dieselben zehn ursprünglichen YAML-Definitionen laufen 100-mal, keine 100
eindeutigen Definitionen. Inputs, IDs, Regeln, Erwartungen, Native-/Host-/Origin-/
Clientbodies/Audits, Quellen/SDK/Live-Mappings, Artefakthashes und vollständig
ungezwungenes Cleanup sind geprüft. Daraus folgen keine vollständige Katalog-,
H2/H3-, Last-, Native-Worker-/Mehrkern- oder Hard-Hang-Abnahme.1290 bestätigt
byteidentische veröffentlichte und qualifizierte Hilfs-Rustquellen; der andere
Gesamthash entsteht durch die ältere Gitbasis mit noch gelistetem entferntem
engine.rs. Qualifizierte Quellsnapshots/Artefakte und frühere Fehlläufe bleiben.

Sicheres externes Framework-Gesamt1283 besteht 771 Tests / 19 Gruppen und endet dann
mit 2, weil sein unveränderter Berichtsleser externes OUTPUT_ROOT abweist. Kein
Gesamt-PASS. Automatische Freigabe blockiert weiter den kanonischen
Quellbesitzerpfad; die abgelehnte Aktion lief nicht und wurde nicht indirekt
wiederholt. Unveränderte Remote-Lint-CI desselben veröffentlichten Frameworks
ist gesondert SUCCESS. Kein Berichtspfad-Vertrag, Assertion, Frist, Workflow
oder Sicherheitskontrolle wurde geändert.

Zweisprachiges ADR005/006 unterscheidet jetzt alle 14 geforderten Envoy-Kandidaten
nach exakter Version, angegebener MSRV/Lizenz, API-Rolle, normalen/Build-
Deklarationen, Wartung und tatsächlicher Aufruferentscheidung. Alle Archive sind
per Prüfsumme geprüft. Fehlende Lizenztexte/nicht verfügbare Metadaten und
ungebaute Vergleichskandidaten bleiben ausdrücklich ungeprüft statt vermutet
freigegeben. Die OSV-Abfrage der 14 exakten Versionen lieferte keine indizierten IDs;
das bestätigt nicht deren transitive Graphen oder Sicherheit. Ausgewähltes
envoy-types 0.8.0 bleibt; keine Produktabhängigkeit oder Lockidentität geändert.

Offizielles envoy-proxy-dynamic-modules-rust-sdk 0.1.0 am passenden Envoy 1.40.2-
Commit b2d89e0ae53916f28770771fbdd49c5c99c5c5a2 hat37 gegen Git-Blobs geprüfte
Quell-/Lizenz-/Symlink-Einträge und das tatsächliche Host-ABI. Unveränderte
Default-Feature-Bibliotheksprüfungen 1318/1319 bestehen mit tatsächlichem
Rust 1.100.1/1.90.0, Warnungen als Fehler, getrennten Targets und privater Lockdatei
9ddd21ed8d06d7554321dac5e237d9384d460d210afa3979bf56670e86d85a06.
Frisches RustSec 1320 über den 37-Paket-Graphen weist Warnungen ohne Ausnahmen ab
und besteht; Graph-/Quell-/Lockprüfung 1321 besteht. Das belegt Kompilierung und
erfasste Metadaten statt dlopen/Registrierung/Callbacks/nativemWAF/vollständiger
Lizenz-/Produktionsabnahme. Der native Versuch bleibt auf vertrauenswürdigen
kontrollierten Traffic beschränkt; externe gRPC-Produktionsziele bleiben
erforderlich. Host-/Thread-/Puffer-/Wiedereintritt-/Besitzer-/Queue-/Frist-/
Hard-Hang-Anforderungen bleiben offen.

Dieser Dokumentationsstand ändert nur acht bestehende zweisprachige ADR-/
Übergabe-/Change-Record-Dateien. Produkt-Rust/Manifeste/Cargo.lock/alle 159
Paketidentitäten, C/C++/Go, geschützter Framework-Gitlink/Pins und MRTS bleiben
unverändert. Beide gepflegten PR-Beschreibungen behalten Details aller10Profile,
abgeschlossene begrenzte Nachweise und Restkriterien bei; aktuelle Head-CI
und laufzeitqualifiziertes Produktpaar bleiben getrennt. Vollständige
Gesamtprofilabnahme bleibt 0/10. Dieser Stand erlaubt weder Merge/master
noch Referenzablösung.

Dokumentationsprüfung1322 PASS: unverändertes repository-eigenes make check-bilingual-docs check-doc-links einschließlich Repository-Pfadreferenzen; git diff --check PASS. Diese reine Dokumentationsänderung verwendet die oben gesondert gebundenen Produktnachweise und behauptet keine erneute Ausführung des787Test-Workspace oder der20Hostläufe.


## Zusätzliche offizielle native Envoy-SDK-Untersuchung, 2026-12-23

Die zusätzliche native SDK-Untersuchung ist jetzt unabhängig geprüft: unverändertes offizielles response_mutation-Rust besteht Build/Exporte 1330/1331, aktueller 33Paket-Audit 1332 ohne Ausnahmen mit Warnungen als Fehler besteht, echte Envoy-Läufe1333/1334 bestehen je 8 HTTP / 3Startablehnungen und unabhängiges 1335 bestätigt 16 HTTP / 6Ablehnungen mit exakter Quell-/SDK-/Compiler-/Artefakt-/Live-Mapping-Bindung, ursprünglichen Client-/Origin-/Accessbytes und vollständigem ungezwungenem Cleanup. Ursprüngliches Rust-SHA 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4 bleibt unverändert. Das SDK 726d7acb73934085cbbccc83ea47fdd78b583d7e des heruntergeladenen Manifests wird ausdrücklich nur in einem separaten tasklokalen Buildadapter durch gewähltes b2d89e0ae53916f28770771fbdd49c5c99c5c5a2 ersetzt. Adapter-Lock 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a bleibt getrennt von SDK 37-Paket- und Produkt 159-Paket-Lockdateien.

Das ist ein vertrauenswürdiges kontrolliertes Loopback-HTTP/1-SDK-Beispiel mit null nativen WAF-Transaktionen und ohne libModSecurity-Mapping. Nur tatsächliche Responseheader-/Body-Callbacks sind beobachtet; keine Behauptung über ursprüngliches Core P1-P5, nativen WAF, Hard-Hang, Mehrkern, TLS/H2/H3 oder Produktion. Der ursprüngliche Benutzerauftrag verlangt eine zusätzliche native Moduluntersuchung; einen vollständigen nativen WAF nicht stillschweigend als neuen Pflichtblocker hinzufügen. Das wäre optionale weitere Arbeit mit eigenem Vertrag. Externe gRPC-Produktionsziele erhalten. Verbindliche nächste Produktarbeit sind gemeinsame native Worker/Broker/Mehrkern/Hard-Hang sowie übrige bestehende Profilabnahme, vollständiger anwendbarer Altkatalog/C-Differenz/Konfiguration/Protokoll/Version/Fehler/Fuzz/Mutation/Last/Referenzablösung. Volle Abnahme bleibt 0/10.

| Compiler | Modul-SHA256 | HTTP | Startablehnungen | Native WAF-TX |
| --- | --- | --- | --- | --- |
| 1.100.1 | fb7e1d67b6a00e68936678bbc603eec650eb699e2c0b2e373ff27dbd51e92714 | 8 | 3 | 0 |
| 1.90.0 | 0b923aa6f88854347b7e081a003e664c74850566825eb478f154e8ccac75fcd1 | 8 | 3 | 0 |

Der ursprüngliche Benutzerauftrag wurde wortgetreu abgeglichen: zusätzliches natives Modul untersuchen, 14 Kandidaten bewerten, passendes offizielles SDK bevorzugen, externe gRPC-Profile und experimentelle Vertrauensgrenzen erhalten. Diese Untersuchung erfüllt jene begrenzte Anforderung; eine vollständige native WAF-Implementierung wird nicht stillschweigend Pflichtumfang. Acht bestehende zweisprachige Dokumentationsdateien halten das Ergebnis fest; Produkt-Rust/Manifeste/Cargo.lock/159 Identitäten, Framework/Pins/MRTS und Referenzcode bleiben unverändert. Aktueller Produkt-/Dokustand 2e506b41 CI 51464073281 ist auf beiden Compilern SUCCESS; der neue Dokumentationscommit hat eigene spätere CI. Kanonisches lokales Framework-Lint bleibt durch automatische Freigabe BLOCKIERT, sicheres externes1283 bleibt FAIL am Berichtspfad nach 771 Tests / 19 Gruppen; Remote-CI desselben Framework-Heads SUCCESS bleibt gesondert.

## Native Envoy-Prozess-Worker, 2026-12-24

[ADR-007](../../../docs/decisions/ADR-007-parallel-processing.de.md) dokumentiert den ausdrücklich
gewählten direkten ext_proc-Prozess-Piloten: ENGINE_WORKERS=auto|N, unbenutztes
privates Socket-Verzeichnis, exakte Kernel-PID/UID/GID, feste vollständige Streams,
konservative Zulassung und Relay-Reservierung von acht maximalen Nachrichten.
Das Frontend erzeugt keine native Runtime; jedes Kind desselben Programms nutzt
seinen ursprünglichen modsecurity-rs-Besitzer. Native Handles/RwLock/Prozessbesitz
bleiben unverändert. Core-Ereignisziele werden als
<event_path>.worker-<slot>-<pid> mit unabhängigen Integritätsketten partitioniert;
Betreiberkonfiguration/Basisdatei werden nicht umgeschrieben.

Sieben echte SDK3.0.19-Dienst-/Prozess-Tests bestehen auf beiden tatsächlichen
Compilern: zwei native PIDs über eine Frontend-HTTP/2-Verbindung, P1-/P2-Sperren,
P1-P4/Cleanup, Budget-/Fremdpeer-/Health-Spoof-Ablehnung, normaler Drain,
ausgefallenes/angehaltenes Kind und ungültiger Start. Live-Grace-Regression1372
belegte zuerst einen Rust-Shutdown-Fehler; nachverfolgter Relay-Abbruch/Wait lässt
gesunde Kinder jetzt echtes Cleanup vor ihrem Ende ausgeben. Fehlende ausdrückliche
Relay-Endbestätigung wird ein gRPC-Fehler; die Queue hält ihre Byte-Reservierung
bis zur Freigabe. Task-Zulassung/Schließen teilen eine kurze Sperre ohne Await,
nativen Callback oder Payload-Decoding. Abbruch unterbricht keine native FFI;
Besitzer-/Parent-Wächter und begrenztes abnormales Kill/Reap bleiben von normalem
P5 getrennt.

[ADR-006](../../../docs/decisions/ADR-006-rust-library-selection.de.md) hält alle neun
Parallelitätskandidaten mit genauer Quell-/Archiv-/API-/Lizenz-/MSRV-/Wartungs-/
OSV-Grenze fest. Ausgewähltes tokio-util0.7.20/rt liefert tatsächliche
TaskTracker-/CancellationToken-Aufrufstellen. Hinzu kommt ein
Buildzeit-futures-macro0.3.34 (MSRV1.71, MIT OR Apache-2.0); ursprüngliche159
Identitäten bleiben ausgewählt, insgesamt160. Frischer vollständiger
Lock-Audit1377 besteht ohne Ausnahmen mit Warnungen als Fehler. Daraus folgt
keine Drittanbieter-Unsafe-Zertifizierung oder CPU-Geschwindigkeitsmessung.

Vollständige Workspace-Validierung der aktuellen Quellen steht im bestehenden
Change Record. Frühere1369/1370 bestanden je784 native/Doctests, blieben aber
Gesamt-FAIL an neuer Modulkommentar-Formatierung vor Mock-Tests; keine Prüfung
wurde abgeschwächt. Diese Nicht-PASS und die jetzt behobene1372-Regression
erhalten. Aktueller eingefrorener Rust-/Cargo-Snapshot:209 Dateien, Digest
c1553cefe2b2764caa0d4dde1ac793638f18ecc02a0c06453c41ac0abf94f4c3.
Älteres qualifiziertes HTTP-Paar2d4489f5/f4faafae und seine Artefakte bleiben
getrennt.

Das belegt begrenztes natives Dienst-/Prozess-Verhalten, keinen echten
Envoy-Host-Worker-Benchmark, gleichzeitige native CPU-Skalierung, vollständige
Speicherbilanz oder Produktionsfreigabe. Composite-/ext_authz-Pool-Modus verweigert
bis zur Companion-/Token-Zuordnung den Start. Verbindlich als Nächstes:
Framework-Worker-/Host-Provenienz und unveränderte Altfälle,
1/2/4/CPU-Anzahl-Leistung und p50/p95/p99/RSS, native Heaps/Audit/Collections,
Reload-/Modell-/Fehlerabdeckung, andere externe Profile und alle ursprünglichen
Abnahme-/Ablösebedingungen. Volle Abnahme bleibt0/10. Beide Rust-Ziel-Entwurfs-PR-
Checklisten pflegen und zurücklesen.

Finale Validierung der aktuellen Quellen:1381 Stable und1384 tatsächliches
Rust1.90 bestehen je804 Tests (786 native/Doctests,18 Mock), All-Target-Build/sieben
ausgewählte SDK-Loader, Rustdoc/Clippy/Fmt mit Warnungen als Fehler und beide
ungültigen Backend-Gründe. MSRV1382 behält seinen unveränderten lighttpd-
Shutdown-Fehler an fünf Sekunden; genauer Fall1383 und vollständiger
unveränderter1384-Wiederholungslauf bestehen nach Ende des Stable-Builds.
Das belegt keine Ursache und entfernt den Nicht-PASS nicht. Keine Frist/
Assertion wurde abgeschwächt.

### Beobachtete Beschädigung nativer Worker-Startlogs, 2026-12-24

Framework-Kandidatc21599f2 besteht69 Envoy-Gegenproben und alle sieben für CI
ausgewählten Komponentenmodule. Gegen Parent24254ef2 bestehen ActualStable1395/
MSRV1396 je15 HTTP/15 nativeTX/64 Originalereignisse; MSRV1401 besteht dieselben
zehn unveränderten ursprünglichen YAML-Fälle. Stable1399 bleibt FAIL nach sieben
Fällen vor dem achten Hoststart: stderr-Formatierung zweier Kindprozesse
verschränkt sich im erforderlichen Versionstoken. Beide ausgewählten3.0.19-Werte
bleiben im Originallog sichtbar; keine Versions-/Artefaktprüfung wird gelockert.

Die Parent-Reparatur ändert nur `modsecurity-connectors/engvoyext_proc/src/application.rs`: Einen mit
Zeilenumbruch abgeschlossenen Datensatz vorformatieren, dann seinen vollständigen
Puffer an den Writer geben. Level/Ziel/Meldung und fatales Schreibfehlerverhalten
bleiben. Eine Regression an der Schreibgrenze weist fragmentierte Formatierung
ab. Das ist keine Prozesssperre oder Atomaritätsgarantie für beliebig große
Datensätze; beobachtete Startmeldungen sind kurz. Native Eigentümerschaft,
SDK/RwLock, Protokoll, Grenzen und Originalereignisketten bleiben unverändert.

Reparaturquellebc36454fd99b672bbff4235f0ceb1f1f2964c124f21675372f260c3151a8ca45
bleibt als209-Datei-Snapshote93cc789bd5e2137d20fb0e4dbc007d77aac39fb2ab876d136eadc1df3531307
erhalten, Cargo.lock/160 ausgewählte Paketidentitäten unverändert. Alte Quellen/
ELFs/Belege bleiben unverändert. Vollständiges Stable1404/tatsächlichesMSRV1409
besteht je805 (787 native/Doctests+18 Mock), null übersprungen, All-Target-Build/
sieben ausgewählte SDK-Loader, Rustdoc/Clippy/Fmt mit Warnungen als Fehler und
beide ungültigen Backend-Gründe. Echte Kandidaten-Host-/Katalogläufe1411–1414 und
unabhängiges1415 bestehen50 HTTP/50 nativeTX/192 Originalereignisse mit60
konfigurierten Kindern/38 tatsächlich nativ ausführenden Prozessen. Vier native
Szenarien mit mehreren Fällen pro Compiler nutzen beide Worker; ursprüngliche
Katalogszenarien mit einem Fall dürfen einen nutzen. Zehn unveränderte Definitionen
laufen20-mal auf beiden Compilern. Quellen/ELF/SDK/Kernel/Originalevents/Client/
Host/Ursprung/Audit und vollständiges ungezwungenes Cleanup bestehen. Normale
getrennte Lieferung, neue Head-CI und veröffentlichte Paarausführung bleiben nötig;
keine CPU-/Ressourcen-/Vollprofilfreigabe folgt. Frühere804-Test-Ergebnisse
behalten ihre Quellbindung.

Die bestehende zweisprachige Übergabe hält den Stand fest; kein neuer Bericht
kommt hinzu. Beide gepflegten Rust-Draft-PR-Beschreibungen wurden aktualisiert
und exakt zurückgelesen. Breites Framework1398 mit236/239 bleibt Nicht-PASS:
Zwei fehlende externe RUNNER_TEMP-Angaben bestehen unverändertes gezieltes1402;
ein aufgezeichneter Pin verlangt weiter eine fehlende alte Parent-Workflow-Datei.
Dieser separate Integrationsvertrag bleibt offen. Vollständige ursprüngliche
Profil-/CPU-/Ressourcen-/Hard-Hang-/Referenzablösung bleibt0/10.

### Gemessene Worker-Grenzen und Traefik-SDK-Pfad, 2026-12-24

Die veröffentlichte Worker-Basis Parenta7bef1f6/Framework61c86424 besteht exakte
Head-Parent-CI51498605445 auf Stable/MSRV und Framework-test-common51499949956/
lint51499950021. Echte veröffentlichte Paarläufe1432–1435 und unabhängiges1436
bestehen50 HTTP/50 nativeTX/192 Originalereignisse,60 konfigurierte Kinder/38 mit
nativen Transaktionen einschließlich20 Ausführungen zehn unveränderter alter
YAML-Definitionen. Frühere test-common51498307101-/1424-Fehler bleiben erhalten;
die isolierte Testkontext-Reparatur erhält ursprüngliche Ablehnungs-/Nichtausführungsprüfungen.

Private quell-/artefaktgebundene Messungen1444–1455 verwenden512 gewöhnliche
No-Match-Regeln,32KiB-Requests,8 Clients/8 Envoy-Threads, aggregiertes Aktivstream-
Limit8, Debug-Builds und eine neue TLS-Verbindung je Request. Jede bestandene
Zeile enthält drei Wiederholungen mit je200 Requests. Unabhängige Kontrollen
erhalten Originalereignisketten, tatsächliche Owner-PID/TID/Birth/CPU-Ticks,
physische Client-Bytes/Framing/Zeiten, Host-/Origin-Abschluss und vollständiges
normales Cleanup. Folgende Mediane wurden gemessen; CPU bezeichnet mittlere
native Owner-Kerne, RSS/PSS die Spitze der je Abtastung summierten Prozesse von Workern,
Frontend und Envoy in dezimalen MB.

| Compiler | Worker | Ergebnis | Requests/s | p50/p95/p99 ms | Native CPU | RSS/PSS MB |
| --- | ---: | --- | ---: | --- | ---: | --- |
| Stable1.100.1 | 1 | 600/600 PASS | 64.97 | 120.0/173.6/202.2 | 0.74 | 132.1/103.5 |
| Stable1.100.1 | 2 | 600/600 PASS | 70.41 | 108.5/170.7/187.7 | 0.90 | 159.3/108.7 |
| Stable1.100.1 | 4 | 600/600 PASS | 61.41 | 126.1/188.8/202.9 | 0.94 | 213.1/118.3 |
| Stable1.100.1 | 8 | 600/600 PASS | 59.80 | 123.2/213.0/278.1 | 1.04 | 321.4/137.8 |
| Rust1.90.0 | 1 | FAIL, weitere400 nicht ausgeführt | – | – | – | – |
| Rust1.90.0 | 2 | 600/600 PASS | 70.38 | 109.3/173.4/193.0 | 0.87 | 159.2/109.3 |
| Rust1.90.0 | 4 | 600/600 PASS | 64.28 | 117.7/181.8/207.5 | 0.86 | 212.6/118.4 |
| Rust1.90.0 | 8 | 600/600 PASS | 75.48 | 97.5/179.7/198.5 | 1.05 | 320.7/137.5 |

Die sieben bestandenen Zeilen ergeben4200 HTTP/nativeTX und21000 Originalereignisse.
Die ersten200 Requests der gescheiterten MSRV-Einworkerzeile liefern191 HTTP200,
sieben Host-Nachrichten-Timeout504 und zwei gRPC-Zulassungsfehler500; die weiteren
Wiederholungen laufen nicht. Damit gibt es weder gültige MSRV-Einworkerbasis noch
Beschleunigungsfaktor. Stable-Achtworker-Durchsatz reicht von39.40 bis71.49
Requests/s; allgemeine Mehrkernskalierung oder statistische Signifikanz ist nicht
belegt. RSS enthält geteilte Mappings; PSS ist getrennt, keines begrenzt nativen
Heap/Audit/Collections. Frühere Pilotfehler und das bei FAIL fehlende Abschlussfeld
des privaten Prüfers1453 bleiben erhalten;1454 ordnet diesen Fehler getrennt ein,
ohne PASS-Prüfungen zu ändern.

Aktuelles Traefik3.8.3, tatsächliches Programm und SDK-/WASI-Kandidatenquellen sind
an offiziellen Releases/Registries geprüft. ADR005/006 erfassen gewählte Versionen,
Lizenzen, deklarierte/fehlende MSRVs, exakte Archivprüfwerte, wirkliche ABI und
Pufferungsgrenzen. Preview2-wasi ersetzt Preview1 nicht. Parent-Produkt-Rust bleibt
bc36454f; Cargo.lock/160 gewählte Paketidentitäten bleiben gleich. Die neue
Framework-eigene Rust-Fixture ergänzt ihrem getrennten15-Paket-Registrygraphen
nur das geprüfte Gast-SDK; Engine-Zugriff bleibt modsecurity-rs.

Framework-strictClippy1481/1482, fokussierte25 Schutztests1485 und eigenständige
Achtmodul-Auswahl1486 mit130 Schutztests bestehen. Echtes Traefik1487/1488 plus
unabhängige kompilierte Wasm-ABI1491/Hostprüfung1492 bestehen40 HTTP/64 ausgehende
Callback-Versuche/16 beabsichtigte Peerfehler502 über Unix/TCP und gepufferte/
ungepufferte Antwortmodi. Private ursprüngliche1474–1476 haben getrennte Quellen/
Artefakte und dieselben begrenzten Anzahlen. Beide Untersuchungen führen null
native WAF-Transaktionen/Ereignisse aus. Die neue Framework-Parser-Gegenprobe
weist physisch zu kurze Content-Length-Nachrichten ab und erhält gültigen
Chunked-Abschluss. Alle Request-Fixture-Threads, Kernel-Peer-/TCP-FD-Identität,
Quell-/Input-Hashes vor/nach Ausführung, First-Prefix-Barrieren, feste Gastfristen
von500ms und ungezwungenes Host-Cleanup sind geprüft.

Ungepufferter Modus liest bewusst keinen Antwortbody. Quellvertrag und echte
gepufferte Beobachtung verlangen vollständige Antwortpufferung vor diesem
bodylesenden Callback. Native MSE1-Semantik, echter Rust-Ersatz für Go-Middleware/
Response-Observer, P3/P4/Late-Actions und physischer nativer Lebenszyklusabschluss
brauchen weiterhin Implementierung und passende echte Host-/Altfallbelege.
Der Framework-Change-Record erfasst getrennte Native-Worker-Regression und
aufbewahrte Nicht-PASS. Dieser Parent-Schritt ändert nur bestehende EN/DE-ADRs,
Übergabe und dieses CR-Paar. Weder C-Fund, Gitlink-/Revisionspin, MRTS noch
Referenzablösung oder vollständige Profilabnahme werden damit veröffentlicht;0/10 bleiben.

### Aktuelle Stock-NGINX-Native-Matrix, 2026-12-24

Frische offizielle Download-/Releasemetadaten nennen Mainline 1.31.11 und Stable
1.30.9, beide am 9. Dezember veröffentlicht. Getrennte Stock-Host-Builds1515/1516
stimmen in offizieller Assetgröße/SHA256 überein und erhalten alle519/504
ursprünglichen Quelldateien unverändert. Nur generierte Makefiles ergänzen diese
Dateien; Builds nutzen externe Verzeichnisse, acht erkannte CPUs, Compat-/SSL-/
H2-/Threadflags und weder Installation noch Host-Patch. Gepaarte Modul-/Versions-
Dokumentation nennt exakte Archividentitäten. Alle bestehenden Versionstupel,
Vendored-Fallbacks und geschützten Pins bleiben erhalten.

Vier frische Compiler-/ABI-Targets bestehen striktes Clippy1517/1518/1520/1522
und je drei vorhandene Modultest-Definitionen1519/1521/1523/1524:12 Ausführungen,
null ignoriert. Tatsächliche Compilerbelege1525/1526 und ELF-Producer jedes
geladenen Moduls passen zu Rust 1.90.0/Stable 1.100.1. Parent-Rustbc36454f,
alle209 Rust-/Cargo-Dateien, Cargo.lock/160 gewählte Pakete und Framework-
Runtimeb9e1cd70 bleiben unverändert. Frühere vollständige805-Test-Workspaces
behalten eigene Quell-/Artefaktbindungen; dieser Schritt ändert nur Dokumentation.

Echte aktuelle Host-Lanes1527–1530 am exakten veröffentlichten Paar6272f71b/
81c5dce5 bestehen je27 HTTP/26 native Transaktionen/123 Originalereignisse.
Unabhängiges1531 PASS ergibt108 HTTP/104 native Transaktionen/492 Ereignisse
und16 beobachtete anfängliche/neu geladene Nicht-Root-Worker, alle in vertrauens-
würdigen ursprünglichen Transaktions-IDs vertreten. Prüfungen erhalten echte
Modul-/SDK3.0.19-Mappings, ABI-/Header-/Konfigurations-/Regelhashes, frischen
Root-Master-/UID-GID65534-Lese-/Schreib-/Verweigerungs-Preflight im Startkontext,
P1/P2/P3/P4/Default/Off/Safe/Strict, Keepalive, geteilten dateibasierten Body,
internen Redirect,12 parallele Requests, Worker-Ersatz und vollständiges normales
Cleanup. Alle vier nativen Module und beide Stock-Host-/Quell-/Buildbäume bleiben
unveränderliche Belege.

Client-Body-Bytes werden vom eingefrorenen Runner live verglichen. Ursprüngliche
Belege behalten Längen/Status/Verkürzung statt Rohbodies/Body-Hashes; unabhängige
Prüfung kontrolliert gespeicherte Beobachtungen und kann Client-Rohbytes nicht
erneut lesen. Strict-Client-Verkürzung ist beobachtet, sein eigener Transport-
Abort-/Resetevent bleibt unbeobachtet. SSL-/H2-Buildflags belegen kein H2/H3.
Vollständige C-Parität, Konfigurations-/Protokoll-/Versions-/Fehler-/Fuzz-/Mutations-/
Langzeitlast-/Ressourcen-/Profilabnahme bleiben Pflicht; keine Referenz wird
abgelöst. Alle früheren Fehler/Blocker bleiben erhalten. Neue Dokumentations-
Head-CI/Veröffentlichung wird vom exakten historischen Runtime-Paar getrennt
verfolgt; vollständige Abnahme0/10.

### Nativer NGINX-TLS-HTTP/2-Stand, 2026-12-24

Die neue ausdrückliche Framework-Lane `nginx-rust-native-h2` verwendet die vier
geschützten Stock-Module Mainline1.31.11/Stable1.30.9 nur lesend, mit tatsächlichen
ELF-Erzeugern Rust1.90.0/Stable1.100.1 und nativem SDK3.0.19. Echte1548–1551 und
unabhängige1552 bestehen72 HTTP/68 native Transaktionen/324 Originalereignisse.
Je Lauf18/17/81, zwei anfängliche und zwei Ersatz-Worker mit UID/GID65534; acht
der16 beobachteten Worker führen native Transaktionen aus. Acht verifizierte
TLS1.3-/ALPNh2-Verbindungen liefern acht tatsächliche Strict-/Default-Off-
RST_STREAM-Code2-Frames. Unbeeinträchtigter gleichzeitiger Verkehr, Folgeanfrage
derselben Verbindung nach Strict-Reset, vollständige Safe-Antwort, P1/P2/P3-Deny,
HEAD, deaktivierter Bypass, vier offene Streams, Reload und ungezwungener Exit
samt Ressourcen-/Schlüssel-Cleanup bestehen.

Originale Wire-Belege enthalten Antwort-SHA256/-Länge/-Status und ursprüngliche
Stream-Abschlüsse. Vertrauenswürdige Host-URI-/Verbindungs-/Worker-Einträge ordnen
diese unveränderten Native-IDs, Common-Hashes/-Sequenzen/-Phasen und genau einem
normalen Cleanup zu. Frischer Preflight im tatsächlichen Root-Master-/Worker-/
Pfadkontext, echte DSO-/SDK-Maps, Host-/Compiler-/Artefakt-/Eingabe-Hashes und
Quellenbindung vor/nach Lauf bestehen. Der erste Native1546 führte18 Anfragen
physisch aus, scheiterte aber am abschließenden Query-Join, weil Native Query-
Strings korrekt schwärzt. Fehlbeleg und Kandidatenquellen bleiben erhalten.
Eindeutige synthetische Pfadkomponenten korrigieren die Fixture-Zuordnung;
native Schwärzung und strikte Prüfung bleiben erhalten. Aus dem physischen
Client-Reset wird kein natives Transport-Abbruchereignis abgeleitet.

Parent-Rust bleibtbc36454f mit209 eingefrorenen Quell-/Lock-Dateien und160
ausgewählten Paketen; Framework-Kandidat runtimeef51d8a8 plus ausdrücklich
gehashter gemeinsamer WireClient. Der Helfer ergänzt nur HEAD und ausdrücklichen
Request-Content-Type; Standard-Kodierung bleibt erhalten. Abschließende1553
besteht150 Schutztests in neun CI-Modulen, darunter20 neue H2- und25 bestehende
SDK-Kontrollen; bestehende H2-Helfer1545 bestehen27. Der benannte CI-Schutzschritt
setzt jetzt ON_DEMAND_TESTS=1, damit sein SDK-Loader läuft. Der erste gemeinsame
Legacy-Schutztestimport ohne Parent-Kontext scheiterte1543 und bleibt erhalten;
getrennte Läufe im korrekten Kontext bestehen. Generator1554 erfasst9444
verfügbare Definitionen/741 Quellen, keine9444 ausgeführten WAF-Fälle. Standard80
Selektoren/100 Fälle, alte YAML-Fälle/Regeln/Erwartungen, Release-Tupel, Fallback-
Host, Parent-Framework-Gitlink und MRTS-Pin bleiben erhalten.

Die begrenzte synthetische H2-Fixture belegt weder H3/QUIC, Client-Abbruch/
Upstream-Reset, große/langsame Bodies, allgemeines Streaming/Last/Speicher noch
vollständige Legacy-/C-Differenz-/Konfigurations-/Fehler-/Fuzz-/Mutations-/Versions-
oder Profilabnahme. Der quellenqualifizierte6d570be1/b61835bc-Kandidat bleibt von
späteren Veröffentlichungsständen und deren exakter CI getrennt. Normale
getrennte Framework-/Parent-Veröffentlichung, aktuelle CI und beide gepflegten
PR-Rücklesungen werden gesondert erfasst. Vollständige Abnahme0/10.

### Parallele Worker-Fixture-Identität, 2026-12-24

Parent864afcb6 Stable-CI51537650413/Job159278686466 scheiterte beim exklusiven
Anlegen eines Fixture-Verzeichnisses (`AlreadyExists`) vor dem nativen Start.
Rust1.90 und beide Framework043b67fe-CI-Jobs bestanden. Das ursprüngliche CI-Log
bleibt erhalten. PID plus Wallclock-Nanosekunden garantierten bei parallelen
Tests keine Eindeutigkeit. Die kontrollierte Vorher-Gegenprobe1566 erzeugt acht
Fixtures zum selben Uhrzeit-Tick und reproduziert sieben Exklusivanlage-Kollisionen.
Alle Threads werden gejoint; ursprüngliche Quellen, ELF und Fehlprotokoll bleiben
verfügbar.

Der Testhelfer ergänzt einen geprüften prozesslokalen atomaren Zähler im privaten
Verzeichnisnamen. Eine Compare-Exchange-Schleife unterstützt beide Compiler ohne
Zählerüberlauf. Exklusivanlage und0700 bleiben strikt; kein Retry, keine Wieder-
verwendung und kein Entfernen vorbestehender Pfade. Die Acht-Thread-Gegenprobe
prüft acht unterschiedliche private Verzeichnisse und entfernt nur ihre eigenen
Fixtures. Alle sieben bestehenden nativen Worker-Assertions/-Fristen bleiben
unverändert.

Korrigierte1568 besteht alle acht Worker-Tests auf tatsächlichem Stable1.100.1.
Vollständige Root1571/1573 auf tatsächlichem Stable1.100.1/Rust1.90.0 bestehen
je806 Tests, null ignoriert, All-Target-Builds, sieben echte SDK-/ELF-Loader,
strikte Format-/Rustdoc-/Clippy-Prüfungen und erwartete Backend-Ablehnungen.
SDK3.0.19 und alle160 gewählten Paketidentitäten bleiben unverändert. Verwendet
werden vorhandene installierte Formatter/Compiler; für diese Reparatur wird
weder eine Toolchain noch ein Paket installiert.

Der erste vollständige lokale1569 bleibt FAIL:545/547 Core-Tests bestanden;
zwei unveränderte Fremdeigentümer-Kontrollen konnten im eingeschränkten Kontext
nicht auf eine ungemappte UID chownen (`EINVAL`). Frische tatsächliche Root-/
chown-Preflights1570/1572 bestehen vor denselben vollständigen Läufen; keine
Eigentümer-Assertion wird übersprungen oder gelockert. Der alte Fehllauf bleibt
von den Ergebnissen im korrekten Kontext getrennt.

Im209-Datei-Rust-/Cargo-Snapshot unterscheidet sich nur die bestehende worker_pool.rs-Fixture;
alle208 übrigen Dateien sowie Produkt-/Abhängigkeitseingaben entsprechen dem
vorherigenbc36454f-Snapshot. Der vollständige Rust-Quellhash ändert sich dadurch
für die Testdatei. Frühere NGINX-H1-/H2-, Envoy- und SDK-Artefakte/-Belege behalten
ihre ursprüngliche Quellenidentität; sie werden weder überschrieben noch als
neues exaktes Head-Runtime-Paar umetikettiert. Framework043b67fe/runtimeef51d8a8,
Gitlink-/MRTS-Pins und lokale C-Befunde bleiben unverändert. Neue Head-CI und beide
gepflegten PR-Rücklesungen werden gesondert erfasst. Ursprüngliche Gesamtmigration,
sauberer Rust-Kombinationsvertrag und Profilabnahme bleiben unvollständig;0/10.

### Direkte Befehlsausführung auf Nutzerwunsch vom 27.12.2026

Der Nutzer hat den Befehlsausgabe-Proxy aus Projekt und aktiver Agentenkonfiguration
entfernt. Native Build-Helfer und gepflegte Beispiele rufen Git, Cargo und andere
Werkzeuge nun direkt auf. Argumente, Arbeitsverzeichnisse, isolierte Umgebungen,
Quellbindungen, Cache-Leases und Fehlerbehandlung bleiben erhalten. Projekthook
und Proxy-Pflichtprüfungen entfallen; unabhängige Authentifizierungs- und
Sicherheitskontrollen bleiben bei ihren jeweiligen Regelwerken.

Beide nativen Build-Helfer bestehen sechs echte Unterprozesskontrollen für
literale Argumente, Arbeitsverzeichnis, ausgewählte Umgebung, Exitcode 7 und
Git-basierte Rust-Quellbindungen. Dieselben Kontrollen scheiterten zuvor am
fehlenden Proxy. Auch die 22 Tests des Vererbungsaktualisierers und die
Parent-Strukturprüfung bestehen. Dies prüft Build-Helfer und Steuerregeln;
es wird keine neue native Hostabnahme behauptet. Bestehende Hostbelege behalten
ihre ursprünglichen Quellen, Befehle und Gültigkeitsgrenzen. Die vier begonnenen
Rust-Common-Dateien bleiben für den nächsten Migrationsschritt unverändert.

### Beide Rust-Branches am 27.12.2026 abgleichen

Der angeforderte Abgleich verwendet frisch geholtes Parent-`rust` bei
`4348834dbeb4deaf400981abe203be2010ee5fdd` und Framework-`rust` bei
`42f34b33aeec5751ebc6829edf23996f11f3d23f`. Normale Merges erhalten die
veröffentlichte Arbeitshistorie. Der Parent erbt Framework-Gitlink und passende
Workflow-/Lockverweise aus dieser Parent-Basis; sein abhängiger PR führt keine
zusätzliche Framework-Revision ein. MRTS bleibt bei
`488e75388d917615feecab91650c3278b9c78b1e`.

Der zusammengeführte Interpreter-Pin ist Python3.15.3, der Go-Referenzpin1.27.5;
das native Rust-CI-SDK bleibt libModSecurity3.0.19. Der Versionslock-Leser
akzeptiert genau die historische Vier-Feld-Struktur oder fünf Felder mit streng
geprüfter Go-Version und erhält dieses Feld bei der Projektion. Wartungsziele
entsprechen nun der aktuellen Rust-CI: vier erhaltene Komponentendatenverträge,
Projektlock und lint. Rekonstruktion aus vertrauenswürdiger Basis, exakte
Git-Identitäten, isolierte tokenlose Validierung sowie Datei-/Modusgrenzen
bleiben wirksam. Die entfernte C-Compiler-/Dokumenterzeugung erhält keine
Ersatz-Schreibbefugnis. Sechs bereits fehlende Lizenzköpfe sind ergänzt, ohne
Programmanweisungen zu ändern.

Mit tatsächlichem Python3.15.3 bestehen245 gezielte Framework-Kontrollen,
85 Wartungs-/Parserprüfungen und24 extrahierte Publisher-Zulassungsfälle;
dies sind getrennte Prüfumfänge. Auch Parent-Struktur, geerbte Regelidentitäten
und SPDX-Prüfung bestehen. Die zusammengeführte aktive Framework-Auswahl umfasst
77 Ausführungen/100 Fälle bei unveränderter80/100-Obergrenze. Frühere80/100-Belege
beschreiben ihre damalige Auswahl. Common-Rust-WIP bleibt bytegleich in einem
externen Task-Snapshot erhalten.

Eingehende Referenzänderungen am Request-Halten und Freigabeverhalten benötigen
eigene Rust-Paritätsbelege. CI für exakte endgültige Commits, der saubere
Rust-Kombinationsvertrag sowie echte Host-/Namespace-Abnahmen bleiben getrennte
Prüfungen. Frühere806-Test-/Compiler- und native Hostbelege behalten ihre
ursprüngliche Quellenidentität; dieser Merge qualifiziert sie nicht neu.
Vollständige Profilabnahme weiterhin0/10.

### Bestehende Archivindizes generierter Berichte wiederherstellen

Die Rust-Migration hatte die gepaarten historischen Indizes generierter Berichte
entfernt, die auf ihrer aktuellen rust-Basis bereits vorhanden sind. Beide Dateien
unter reports/testing werden bytegleich aus4348834d wiederhergestellt und zeigen
auf das unveränderliche Archiv0c8252d. Es entsteht kein generierter Runtimebericht.
Der unveränderte echte Governance-Checker besteht seinen vorhandenen Vertrag
für archivierte Ausgaben auf dem Dateisystem; ein fehlender Sprachindex oder
ein vorhandener generated-Baum verhindert diesen Vertrag weiterhin. Die volle
CI bleibt getrennt durch die alte C-Quellen-Inventarzulassung blockiert, bis das
Framework den echten Rust-Produktvertrag erhält. Dies prüft das Berichtslayout,
keine Runtime- oder vollständige Profilabnahme.

### Kompatibilität zum weitergelaufenen Stable-Clippy am 27.12.2026

Die ursprünglichen gehosteten Stable-Jobs von a88b5e03 scheiterten erst am
abschließenden strikten Clippy-Schritt nach nativen Builds, Workspace-Tests und
Dokumentation mit Warnungen als Fehler. Gehostetes Stable ist auf Rust1.101.0
weitergelaufen; dessen neuer Lint verlangt FromStr zusätzlich zum bestehenden
TryFrom<&str> von ResponseHandle. Die ergänzende FromStr-Implementierung
delegiert in den unveränderten Validierungspfad. Transportaufrufer, Fehlerwerte
und die geheimnisredigierende Debug-Ausgabe bleiben erhalten.

Die gezielte Vorabkompilierung reproduziert fehlendes FromStr (E0277). Der
korrigierte Paritätstest und alle547 Core-Tests bestehen auf dem vorhandenen
tatsächlichen Stable1.100.1, ebenso Workspace-Format und strenges All-Target-
Clippy; auch der gezielte tatsächliche Rust1.90-MSRV-Test besteht. Ursprüngliche
gehostete Logs bleiben privat aufbewahrt. Der nächste normale Push liefert den
tatsächlichen Clippy1.101-Nachweis; ältere Compilerbelege werden nicht als dieser
Nachweis umetikettiert. Cargo.lock, SDK3.0.19 und Paketidentitäten bleiben
unverändert. Diese API-Kompatibilitätsreparatur schließt keine Vollprofile ab.

### Traefik-Test-Pinning bei weiterlaufendem Stable-Clippy

Der nächste veröffentlichte Parent-Head
`71db408eb95061eb7b41a5acdb96853cd78fe67d` besteht beide gehosteten
Rust-1.90-Testjobs. Sein PR-Lauf `52123492210` (Stable-Job `161173540793`)
und Push-Lauf `52123486960` (Stable-Job `161173524724`) scheitern unter
strengem Clippy 1.101.0 nach den Workspace-Tests: `unnecessary_box_pin`
beanstandet zwei lokale Futures in den Traefik-Pool-Tests. Die ursprünglichen
Job-Logs bleiben privat aufbewahrt. Getrennte Jobs für Report-Governance und
Security-Workflows bleiben an der alten Inventarzulassung blockiert.

Nur die zwei gemeldeten lokalen Testvariablen verwenden nun Stack-Pinning mit
`std::pin::pin!`. Das dritte Box-Pinning bleibt erhalten, weil sein explizites
Drop die Ausleihe vor einer weiteren Pool-Operation beendet. Assertions,
Abbruch- und Eigentumsverhalten bleiben unverändert. Die vorhandenen
Traefik-Bibliothekstests bestehen 21/21 auf installiertem Stable 1.100.1;
die zwei Pool-Tests bestehen auf tatsächlichem Rust 1.90.0. Workspace-Format
und strenges All-Target-Clippy bestehen auf installiertem Stable 1.100.1.
Ein frischer gehosteter Stable-1.101.0-Lauf bleibt erforderlich; die lokalen
Prüfungen belegen weder dessen Ergebnis noch eine neue Host-/Profilabnahme.
Cargo.lock und SDK 3.0.19 bleiben unverändert.

### Sonar im Workflow und sinnvolle Rust-CI am 2026-12-27

Der Nutzer erlaubt `sonar-project.properties` und hebt repositoryeigene
Sonar-Secrets-Voraussetzungen sowie eigenständige Sonar-Helfer auf. Parent
besitzt jetzt einen Rust-Sonar-Workflow mit der geprüften offiziellen Action
`v8.5.1` bei `70bad232163b09d998ea0707ee80c0ec80798c16`, Scanner `8.5.0.16571`,
festem Parent-Projekt/Organisation/Cloud-Host, Signaturprüfung, Token-Grenze
für dasselbe Repository und 600 Sekunden Wartezeit auf das abschließende
Quality Gate. Sein Vertrag mit sieben Properties erfasst jede versionierte
Rust-Datei (196 an diesem Quellstand). Er führt keinen Cargo-/nativen Build aus
und importiert keinen erfundenen Clippy-/Coverage-Bericht. Striktes Clippy
bleibt im bestehenden Workspace-Gate. Gewöhnlicher Umgang mit Zugangsdaten
und unabhängige Sicherheitsprüfungen bleiben verpflichtend.

Das neue `test-rust-framework-contract.yml` prüft die Standard-Rust-Quell-/API-/
Katalogzulassung des geerbten Framework-Commits und die beiden ursprünglichen
Common-IDs, ohne Fälle auszuführen. Es hat Leseberechtigungen, eine Grenze von
15 Minuten, keinen Entwicklungs-Override, keinen MRTS-Fetch und keine Pin-
Schreibzugriffe. Der geerbten 42f34b33-Abhängigkeit fehlt die nötige API; sie
bleibt bis zur getrennten Submodul-Integration bewusst blockiert. OSV-, Gitleaks-
und Actions-/Rust-CodeQL-PR-Filter erfassen jetzt `rust` neben `master`. Der
offizielle Sonar-Lockeintrag, die gepaarte Guide-Tabelle und die exakte Publisher-
Allowlist erfassen beide neuen Workflows; andere Action-Pins bleiben unverändert.

Fokussierte Parent-Kontrollen bestehen 5/5 nach der Baseline ohne die Workflows;
der tatsächliche Inline-Properties-Parser besteht 13 Grenzkontrollen. Fünf
zusätzliche Quellvertragstests scheitern auf der unveränderlichen veröffentlichten
341b150f-Baseline und bestehen auf den Arbeitsquellen; dieser Vergleich erfolgte
nach dem Quellentwurf, ohne rückwirkende Test-first-Behauptung.
Actionlint 1.7.12 mit ShellCheck 0.11.0 und kanonisches Offline-Zizmor 1.33.1 bestehen
für alle 14 Parent-Workflows. Repositorylokale Policy-Bereinigung besteht 28
Kontrollen und beide Checkout-Strukturprüfungen; es erfolgen weder lokaler Scan
noch globale Einstellungs-, Zugangsdaten- oder MRTS-Schreibzugriffe. Die Doku
entfernt nicht unterstützte Coverage-/Go-Tool-Einstiege und beschreibt die
vorhandene Rust-/Actions-CodeQL-Quelle. EN/DE-Guides und dieser bestehende
Record werden gemeinsam aktualisiert.

Der Kandidaten-Produktvertrag ergänzt exakt die zwei Workflows und Properties:
Parent-Mitgliedschaft 284→287; das getrennt verantwortete Framework entfernt
seine veraltete Sonar-Diagnostikbindung 99→98. Die Rust-Auswahl bleibt bei sechs Core-Definitionen plus einem Overflow-Spezialisten. Offizielle Digest-/Archivprüfung und Hosted-CI
des neuen Heads bleiben getrennte Integrationsprüfungen. Die Prüfung der
Framework-Helferentfernung und gemeinsamer Vertragszuordnungen läuft an diesem
Parent-Zwischenstand noch. Nativer Vorbereitungs-Build, Live-Cloud-Scan, Tarif-/Main-Branch-Konfiguration und abschließendes
Quality Gate wurden für diese Änderung lokal nicht geprüft. Qualifizierte
Common-Runtime gehört weiter nur zu Parent 341b150f/Framework 73d17cfd,
Entwicklungsmodus, sechs Fällen/36 Stufen und null nativen WAF-Events/-
Transaktionen. Volle Profilabnahme bleibt 0/10. Framework-Gitlink/Revisions-Pins,
MRTS und private lokale C-Befunde bleiben unverändert; dieser Zwischenstand
erteilt keine Merge-Berechtigung.

### Nachtrag zu offiziellen Scanner-Eingaben, 2026-12-27

Der Sonar-Lauf `52155232268` für den veröffentlichten
Parent `88b529a6421072f95a25cc07099bc63e5553ae27` bindet die SCM-Revision des Scanners
an diesen Commit und meldet abschließend `QUALITY GATE STATUS: PASSED` sowie
`EXECUTION SUCCESS`. Dies belegt ausschließlich diese gehostete Analyse;
die gespeicherte Framework `42f34b33` API-/Inventarlücke und die vollständige
Connector-Laufzeitabnahme bleiben offen.

Die unabhängige Prüfung fand in der neuen Parent-Workflow-Regression eine
unbekannte Schreibweise der Signaturoption. Der veröffentlichte Workflow
verwendete den sicheren signierten Standard der offiziellen Action. Dieser
Nachtrag setzt ausdrücklich die echte Eingabe
`skipSignatureVerification: "false"` und korrigiert die Regression: Sie lehnt
das Überspringen der Signaturprüfung, eine geänderte Scanner-Downloadquelle und
unbekannte Eingaben ab. Diese tatsächlichen Negativfälle schlugen zunächst fehl
und bestanden nach der Korrektur. Scanner-URL, Secret-Geltungsbereich,
Quality Gate und Rust-Quellumfang werden nicht gelockert.

### Explizite Rust-Infrastrukturauswahl, lokaler Candidate 2026-12-27

Der dünne Parent-Make-Dispatcher übergibt jetzt beide festen Werte
`CONNECTOR_TEST_PRODUCT_CONTRACT=rust-product-v1` und
`CONNECTOR_TEST_EXPECTED_PRODUCT_CONTRACT=rust-product-v1`. Die beiden
bestehenden Sicherheitsworkflow-Aufrufe und die Validierung des Python-Updates
benennen ebenfalls ausdrücklich `--product-contract rust-product-v1` und
`--expected-product-contract rust-product-v1`. Der vorhandene gepinnte Checkout,
Provisionierung, Interpreter- und Sicherheitsprüfungen bleiben im normalen Pfad.

Die Framework-Seite lässt neben den unveränderten Common- und Workflowfällen
die drei bestehenden Installer-Supply-Kontrollen und vier bestehenden
Runtime-Pfadkontrollen zu. Ziel sind 13 Kernfälle plus separater Overflow und 11
nichtleere Infrastrukturergebnisse. Tatsächliche Ausführung, unveränderliche
Kombinationsidentität und normale Report-Governance durch alle vier
Runtime-Policy-Fallkörper bleiben separate ausstehende Belege; reine
Argumentaufzeichnung belegt sie nicht. Der generische Framework-Adapter behält
seinen ausdrücklichen Legacy-Standard, die feste Rust-Common-Probe ihre
geschlossene erfasste Entwicklungsidentität.

Die zwei fehlenden Go-Updater-Referenzen werden keine Rust-PASS-/Skip-Fälle.
Gespeicherter Parent-Framework-Gitlink und Revisionspins bleiben unverändert;
reguläre gehostete CI benötigt weiterhin die separat autorisierte
Submodul-Auslieferung, bevor sie die neue API im gespeicherten Paar verwenden
kann. Die vollständige Profilabnahme bleibt 0/10.


### Beobachteter Rust-Infrastrukturcheckpoint, 2026-12-27

Die tatsächliche Entwicklungskombination Parent
`54ddb8eafbcf7f30d3efbe58a69d77ff117246e5` / Framework
`4241f0a663eeba74ec99d8d4d646ee66891c127f` besteht alle elf ursprünglichen
Infrastrukturfälle: drei Installer-Supply-Kontrollen, vier Scanner-Workflow-
Fixtures und vier Runtime-Pfad-Policy-Fälle. Die Ergebnisse sind nichtleer;
Skips, erwartete Fehler oder unprotokollierte Auswahlen gibt es nicht. Der
normale Parent-Aufruf `make report-governance` besteht anschließend alle vier
Policy-Fallkörper und danach den vorhandenen Prüfer für archivierte Ausgaben.
Das sind fünfzehn bestandene finale Fallversuche mit elf eindeutigen
Infrastrukturfällen und null nativen WAF-Transaktionen/-Events.

Der erste isolierte Versuch bleibt erhalten: neun Fälle bestanden, zwei
Shellfälle scheiterten, weil der Aufrufer seinen vorhandenen `HOME`-Wert nicht
mitgab. Die Wiederholung aller Gruppen mit diesem unveränderten Hostwert
besteht; Quellen, Policy-Assertions und Deadlines werden nicht gelockert. Mit
diesem früheren Versuch umfasst die erhaltene Historie sechsundzwanzig
Fallversuche. Die exakte bestehende CI-Guardauswahl mit acht Modulen besteht
außerdem 155 Tests. Argumentaufzeichnungen und diese Guards bleiben von den
tatsächlichen Infrastrukturergebnissen sowie der historischen Common-Quelle
mit 6/36 getrennt.

Die Authentifizierung erhält die gespeicherten Framework-`42f34b33`- und
MRTS-`488e7538`-Pins. Es handelt sich um eine ausdrückliche Entwicklungskombination,
keinen Standardlauf des gespeicherten Paars. Die bekannten Quellbindungen
umfassen 120 Framework- und 287 Parent-Eingaben; bekannte Werkzeugidentitäten
sind vor/nach unverändert. Die vollständige Beobachtung externer Tool- und
Konfigurationszugriffe bleibt offen. Gehostete Prüfungen späterer Lieferheads
bleiben separat; die vollständige Profilabnahme steht weiterhin bei 0/10.

### Traefik-Requestclient für MSE1, 2026-12-28

Die Traefik-Bibliothek enthält jetzt einen synchronen MSE1-Requestclient,
der keinen bestimmten Transport auswählt. Er prüft und sendet begrenzte
BEGIN-Metadaten, Requestchunks mit höchstens 32768 Bytes und explizites
Request-EOS. Exaktes RESULT-Framing, Kommando, Phase, Flags, Status, begrenzte
Texte und gleichbleibende Transaktionsidentität werden vor typisierten
Allow-, LogOnly-, Deny- oder Redirect-Ergebnissen geprüft. Transport-,
Protokoll- und Remote-Fehler sperren weitere Kommandos und die Übergabe der
Transaktion dauerhaft. Peer-Authentisierung und Fristen bleiben Aufgabe des
Transportbesitzers.

Die erlaubte Requestübergabe erhält dieselbe Verbindung und native
Transaktion für die Responseverarbeitung. Nach einer Intervention bleibt das
tatsächliche Host-Ergebnis ausstehend; der Client erfindet weder OUTCOME
noch FINISH oder DESTROY. Kennzeichnet BEGIN die getestete native No-Body-
Konfiguration durch Phase 3, bleibt explizites Wire-EOS vor einer erlaubten
Übergabe nötig; Requestchunks werden in diesem erkannten Zustand lokal
abgewiesen. Andere BEGIN-Phasen kennzeichnen den nativen Body-Modus lokal
nicht; ungültige Chunks werden weiterhin vom Dienst abgewiesen. Debug legt keine sensiblen Metadaten offen, Fehlermeldungen
bleiben fest, eigene kodierte Metadaten und Redirecttexte werden beim
Freigeben genullt.

Stable 1.100.1 und Rust 1.90.0 bestehen jeweils 23 portable und 16 native
Diensttests, ohne ignorierte Tests. Das sind 20 neue portable Prüfungen plus
drei bestehende Framing-Prüfungen sowie sechs neue native Prüfungen plus
zehn bestehende Dienstprüfungen. Die neuen nativen Pfade umfassen Allow mit
dem ursprünglichen P3/P4- und Abschlussablauf, P1/P2-Deny, ein terminales
Laufzeitlimit und No-Body-Allow/Deny. Der ursprüngliche RED der fehlenden
API und die unabhängig reproduzierten No-Body-Protokollfehler bleiben
erhalten; Rule-ID-/Redirect-Grenztests isolieren ihre Grenzen nun mit
ansonsten gültigen Ergebnissen. Beide Compiler bestehen All-Target-Clippy
mit Warnungen als Fehler. Cargo-Manifeste/-Lockdatei und natives Server-/
Wire-Protokoll bleiben unverändert.

Die Prüfungen gelten für die Client-/Dienstschicht mit dem erhaltenen SDK
3.0.19. Der Dienstloader löst den ausgewählten SDK-Prefix auf; dessen
System-PCRE-Abhängigkeit bleibt außerhalb der Produktionsqualifikation mit
einem gemeinsamen Prefix. Echte Traefik-/Wasm-Hostintegration, ein
Rust-Responseclient und vollständige Profilabnahme bleiben offen. Die
Gesamtabnahme der Migration bleibt bei 0/10.

Passende LLVM-Werkzeuge messen ausschließlich die zwei neuen
Produktionsdateien: 213/224 Zeilen (95,0893%), 24/25 Funktionen und 268/284
Regionen. Das ist keine Branch-, Repository- oder Hostabdeckung. Format- und
Diffprüfung bestehen ebenfalls.

### Begrenzte adversariale MSE1-Prüfung, 2026-12-28

Private Kopien des veröffentlichten Requestclients bestehen weiterhin die
ursprünglichen 23/23 portablen Tests sowie einen endlichen deterministischen
Korpus mit 11857 Fällen und 19793 Operationen, Seed `4d53453120261228`, ohne
Panics oder Vertragsverletzungen. Darin enthalten sind 11004 Poison-Prüfungen
nach terminalen Fehlern und 7565 lokale Input-/State-Abweisungen ohne weiteren
Schreibvorgang. Sechs ausgewählte Einzelmutanten werden jeweils unabhängig
kompiliert und von einem unveränderten ursprünglichen Test erkannt: erwarteter
Befehl, Transaktionsidentität, Textgrenzen, Poison-Zustand, vorzeitiger Handoff
und erkannter No-Body-Modus. Dies sind sechs ausgewählte Mutanten, kein
projektweiter Mutationswert oder Coverage-gesteuerte Fuzz-Qualifikation.

Frühere Mutantenversuche mit gemeinsamem Target haben keine nachgewiesene
Zuordnung von Executable und Quelle und bleiben ausgeschlossen. Ein erster
Korpuslauf stoppte an seiner eigenen widersprüchlichen Transaktions-ID-Fixture;
nur diese private Fixture wurde korrigiert. Ursprüngliche Fehler, Quell-/
Compiler-/Executable-Identitäten und erfolgreiche begrenzte Läufe bleiben
erhalten. Produktionsquellen, Abhängigkeiten und native Hosts wurden nicht
geändert; ein neuer Produktionsfehler wurde nicht beobachtet. Vollständige
Fuzz-/Host-/Profilabnahme bleibt offen.

### Isolierter Envoy-Composite-gRPC-Besitzer, 2026-12-28

Ausdrückliches Composite-gRPC unterstützt jetzt genau einen Prozess-Worker.
Das Frontend leitet Autorisierung und den ausschließlich für Antworten
zuständigen ext_proc-Beobachter an dasselbe authentifizierte native Kind
weiter und erhält ursprüngliche Runtime, Transaktion und CompanionRegistry.
Beide öffentlichen Programme nutzen den gemeinsamen Bootstrap. Der vorhandene
native Platz bleibt ausstehend und nach Übernahme bis zum tatsächlichen Cleanup
oder Ablauf belegt; ein abgeschlossener Autorisierungs-RPC gibt ihn nicht frei.
Aufgelöste Worker-Anzahlen über eins und HTTP-Autorisierung mit Pool werden vor
Listener-/Native-Start abgewiesen. `auto` nutzt die normale CPU-/Streamauflösung;
es gibt keinen stillschweigenden Singleton-Rückfall.

Ein gemeinsames Gate lässt beide öffentlichen RPC-Dienste vor der Protobuf-
Decodierung zu. Composite reserviert je RPC
`8 * (max_message + 5 + 32 KiB + 1 MiB)` Drahtbytes einschließlich konservativer
Codec- und bestehender HTTP/2-Sendepufferanteile. Innere Bodies werden vor ihren
Plätzen freigegeben; ausgegebene Datenframes halten denselben Platz über das
Body-EOS hinaus. Auch die tatsächlich verwendeten generierten privaten Unary-/
Streaming-Clients halten diese Reservierung an ihrer HTTP-Service-/Body-Grenze
vor dem Besitz der Channel-Queue. Nachverfolgte Arbeit, Abbruch und endliches Verbindungsalter
mit Grace begrenzen Transportbesitz getrennt von der nativen Transaktion.
Reservierungen des direkten Pools und seine acht vorhandenen Tests bleiben
unverändert. Die Zähler messen keine decodierten Protobuf-Objektheaps, nativen
Speicher oder Gesamt-RSS.

Der erste Singleton-Starttest scheitert an der bisherigen Direct-only-Grenze
und besteht anschließend mit der Umsetzung. Erhaltene Zwischenfehler isolieren
Body-/Permit-Freigabereihenfolge und den Parent-Idle-Timer, der die native
Timeout-Ursache des Kindes überdeckte. Nach gezielten Korrekturen bestehen die
Gegenproben. Zehn echte Composite-Tests prüfen ausstehende/übernommene Kapazität,
einmaligen Besitz, Ablauf, P1-/P2-Sperren, Beobachter-EOF/Idle/Abbruch, frühe
Ablehnung ungültiger Modi, Kindfehler/-Stillstand, Unary-Abbruch und Shutdown
mit aktivem Beobachter. Eine stärkere native Kontrolle setzt in P1 eine
TX-Variable ausschließlich aus dem Autorisierungsrequest; P3 prüft ihre
Anwesenheit und P4 benötigt sowohl diese Variable als auch einen tatsächlichen
Response-Body. Das belegt native Kontinuität über übereinstimmende öffentliche
IDs hinaus.

Stable 1.100.1 und tatsächliches Rust 1.90.0 bestehen jeweils 100 Tests über
beide Envoy-Pakete, ohne ignorierte Tests. Darin enthalten sind 30 Bibliotheks-,
zehn Composite-, ein HTTP-Start-, 19 native gRPC-, acht unveränderte Direct- und
32 vorhandene Standalone-/Vertrags-/HTTP-Prüfungen. Die Läufe überlappen und
zählen keine unterschiedlichen Projektfälle. Beide Compiler bestehen finales
Clippy/Rustdoc mit Warnungen als Fehler sowie Formatprüfung. Frühere
67/17/99-Test-Quellgrenzen bleiben historisch.

Passende LLVM-23.1.5-Werkzeuge führen 100 instrumentierte Tests aus und messen
1267/1399 ausführbare Produktionszeilen (90,5647%) über die fünf geänderten
Rust-Produktionsdateien; jede Datei liegt über 80%. Inline-Testabschnitte,
Integrationstests, Abhängigkeiten, C und Hostcode sind ausgeschlossen. Dies
ist begrenzte Zeilenabdeckung, keine Branch-, Repository- oder Hostabnahme.
Unabhängiges Quell-/Security-Review prüft private IPC-, Besitz-, Gate- und
Abhängigkeitsgrenzen und findet in diesem Singleton-Umfang kein weiteres
validiertes Sicherheitsproblem. Alle 160 gelockten Paketidentitäten bleiben
gleich; nur die direkte Kante zu vorhandenem `http-body` wird ergänzt.
README und ADR-007 werden auf Englisch/Deutsch gepflegt.

Die Besitzregression mit generiertem Client zeigt zuerst vorzeitige Freigabe
nach Caller-Abbruch und besteht anschließend, während ein kontrollierter
Transport den codierten Body und zuletzt nur einen ausgeschnittenen
Ausgabeframe hält. Installierte Tonic-/Tower-/Hyper-Primärquellen belegen den
asynchronen Queue-/Abbruchbesitz; diese Kontrolle stellt kein Live-Hyper-
Scheduling nach. Abschließende reine Testdiagnostikkorrekturen verwenden feste
Meldungen und lassen Produktionscode unverändert. Beide Compiler wiederholen
die betroffene Kontrolle und strenge Prüfungen erfolgreich; der finale
instrumentierte 100-Test-Lauf nutzt diesen Stand. Zwischenzeitliche Clippy-
Fehler bleiben erhalten, ohne gelockerte Linter oder Assertions. Die geerbten
historischen Flags der ursprünglichen v5-Quellgrenze waren ungenau; ihr
korrigierter Beleg berechnet das tatsächliche Quelldelta und erhält das Original,
statt Produktionsgleichheit zu v2 zu behaupten.

Dies sind Prozess-/gRPC-Nachweise mit SDK 3.0.19. Das ausgewählte SDK löst
weiterhin eine System-PCRE-Abhängigkeit außerhalb der Produktionsqualifikation
mit gemeinsamem Prefix auf. Die Belege beweisen keine physische Envoy-
Zustellung/-Abbruchwirkung, Mehrkernleistung, gesamte native Speichergrenzen,
HTTP-/Mehrworker-Routing, Reload/Ersatz oder vollständige Profilabnahme. Der
abhängige Framework-Quellvertrag und seine getrennte Auslieferung behalten ihre
eigene Quellidentität; Parent-Gitlink/Pins und MRTS bleiben unverändert. Die
Gesamtabnahme der Migration bleibt bei 0/10.


### Traefik-Response- und Abschlussclient, 2026-12-28

Der MSE1-Rust-Client setzt jetzt einen geprüften RequestHandoff über
Responseheader, begrenzte Chunks, Response-EOS, explizites Commit, gemeldetes
Host-Ergebnis und verbrauchenden Abschluss fort. Private Übergabemetadaten
enthalten ausschließlich den bereits geprüften Requestverlauf und die
ausstehende Intervention. Derselbe Transport und dieselbe native
Transaktions-ID bleiben erhalten; kein nativer Kontext wird neu aufgebaut.
Bestehende Request-API und natives Dienst-/Wire-Protokoll bleiben erhalten.

Commit-Flags sind monoton, Body setzt Header voraus, und kein Schreibvorgang
der Ursprungsantwort wird abgeleitet. HostOutcome unterscheidet angewandtes
Deny/Redirect, späte Safe-Fortsetzung und einen vom Aufrufer beobachteten
Strict-HTTP/1-Abbruch. Die Safe-/Strict-Policy bleibt beim Dienst. MSE1 v1 kann
keinen HTTP/2-Reset bestätigen und committed nativen Body-Reject nicht von
anderen terminalen Runtime-Fehlern unterscheiden. Diese API-Grenzen bleiben
ausdrücklich erhalten. FINISH muss die ursprüngliche ID bestätigen, DESTROY
eine leere; nach fehlgeschlagenem FINISH wird kein DESTROY gesendet. Drop sendet
weder ein erfundenes Outcome noch einen erfolgreichen Abschluss.

Request-Body None behält explizites EOS, einschließlich einer getrennten
optionalen EOS-Bestätigung für eine geprüfte ausstehende Phase-2-Intervention
aus BEGIN. Response-Body None besitzt keinen Wire-Hinweis; der Aufrufer sendet
EOS ohne Chunks. Ein echter SDK-Test reproduzierte zunächst Protocol statt
Allow beim Request-EOS einer deaktivierten Engine. Die Korrektur akzeptiert
ausschließlich erfolgreiches EOS in der Verbindungsphase nach einem passenden
BEGIN in der Verbindungsphase. Andere Prüfungen von Phase, Aktion und Flags
bleiben erhalten. Die fehlgeschlagenen nativen und portablen Beobachtungen
bleiben neben ihren bestandenen Folgeprüfungen erhalten.

Finales v2 besteht auf tatsächlichem Stable 1.100.1 und Rust 1.90.0: jeweils
36 portable Tests (die bisherigen 23, eine Disabled-Engine-Regression und zwölf
Responsetests) sowie 29 SDK-Diensttests (16 unveränderte und 13 neue), ohne
ignorierte Tests. Native Fälle prüfen normalen Abschluss, P1-P4-Interventionen,
einen nur in P1 gesetzten nativen Marker als Voraussetzung von P3-/P4-Regeln,
ursprüngliche Identität und Cleanup, gemeldete Safe-/Strict-H1-Ergebnisse,
die nicht unterstützte H2-Bestätigung, None-/Disabled-Modi und terminalen
committed nativen Reject. Beide Compiler bestehen All-Target-Package-Clippy
und Rustdoc mit Warnungen als Fehler; alle neun Quell-/Testdateien bestehen
die Formatprüfung. Eine unabhängige rein lesende Funktionsprüfung fand in v1
keinen konkreten Fehler; eine getrennte v2-Deltaprüfung bestätigt äquivalente
Bool-Änderungen und unveränderte API.

Frühere Beobachtungen bleiben getrennte Fehlläufe: Neun der ersten 13 SDK-Fälle
erreichten nach erfolgreichen Clientoperationen eine falsche Erwartung der
Fixture zum Cleanup-Namen; ausschließlich diese Erwartung wechselte zum
kanonischen Eventwert. Strenges Clippy verlangte danach zwei äquivalente
Bool-Vereinfachungen und das Entfernen eines concat-Makros um ein einzelnes
Literal im neuen Test. Weder Warnungen noch Assertions, native Regelbytes oder
Protokollprüfungen wurden gelockert. Die bestandenen finalen Kommandos sind
neue, an v2 gebundene Ausführungen und keine umetikettierten v1-Ergebnisse.

Passendes LLVM 23.1.5 misst dieselben 65 instrumentierten Tests über genau vier
Produktionsdateien: 526/541 ausführbare Zeilen (97,2274%), 50/51 Funktionen und
644/681 Regionen. Die Zeilenzahlen je Datei sind Request 121/132,
Request-Payload 144/145, Response 165/165 und Response-Payload 96/99. Alle
48 Rohprofile der Abdeckungsmessung und vier exakten instrumentierten ELF-Dateien bleiben erhalten.
Tests, Abhängigkeiten, C, natives SDK und andere Connectoren sind von der
Messung ausgeschlossen; sie belegt keine Branch-, Gesamtprojekt- oder
Hostabdeckung. Für eine Abdeckungsquote wurden keine Fälle hinzugefügt.

Die bestehende Traefik-README in EN/DE beschreibt API und Aufgaben des Aufrufers.
Die Prüfungen gelten für die Client-/Dienstschicht mit SDK 3.0.19; dessen
System-PCRE-Abhängigkeit bleibt außerhalb der Produktionsqualifikation mit
einem gemeinsamen Prefix. Echte Rust-/Wasm-Anbindung an die Engine in Traefik,
physische Hostaktionen, Go-Ablösung und vollständige Profilabnahme bleiben
offen. Dienst, Wire, Manifeste/Lockdatei, C-/Go-Referenzen, geschützte
Abhängigkeitspins und MRTS ändern sich nicht. Die Gesamtabnahme der Migration
bleibt bei 0/10.

### Gepufferte WASI-MSE1-Handoff-Komponente, 2026-12-28

Der neue eigenständige Traefik-Gast verwendet die bestehende MSE1-Bibliothek
mit abgeschalteten nativen Features und exakt ausgewähltem http-wasm-guest
1.2.0. Seine zwölf Dateien enthalten erforderliche Listener-/Socketkonfiguration,
echte SDK-Requestmetadaten, begrenzte eigene Header-/Bodykopien, eine im
Requestkontext gehaltene Sitzung und den erlaubten Response-FINISH-/DESTROY-
Pfad. Für nicht unterstützte Interventionen oder Fehler werden weder COMMIT,
HostOutcome noch normaler Abschluss erfunden. Dieser erste gepufferte Adapter
liefert dafür Betriebsfehler 502; er ersetzt keine erhaltene Go-Middleware und
belegt keine vollständige Aktionsparität.

Das bestehende Verzeichnis-Marker-Cargo-Manifest blockiert geerbte Metadaten
beim Import der Traefik-Crate durch einen separaten Workspace. Ausschließlich
explizites `package.workspace = "../.."` behebt diese Suche. Die vollständige
Root-Ausgabe von `cargo metadata --no-deps` ist vorher/nachher für alle zehn
Mitglieder identisch, und die Root-Lockdatei bleibt byte-identisch. Der Guest-
Lock wählt sechzehn vorhandene Registry-Identitäten; es erfolgen weder
Paketdownloads noch Toolchain-Installation oder Änderungen gemeinsamer Caches.
Bestehender nativer Dienst/Wire, C-/Go-Referenzen und ABI bleiben unverändert.

Der erste Budget-RED führt drei Tests mit zwei Erfolgen und einem Fehler aus,
nachdem eine simulierte zweisekündige Origin-Pause die alte 500-ms-Verbindungsfrist
überschreitet. Das neue Austauschbudget besteht alle drei Kontrollen auf
beiden tatsächlichen Compilern. Der Handoff-RED führt elf Tests mit sechs
Erfolgen/fünf Fehlern aus; final bestehen elf Tests je Compiler. Ursprüngliche
Quellen und Log bleiben erhalten, aber sein temporärer ursprünglicher Test-ELF
wurde vor getrennter Aufbewahrung neu gebaut; dessen ursprüngliche
Artefaktidentität wird ausdrücklich nicht behauptet. Der Budget-RED erhält
ursprüngliche Quelle, Log und ELF. Ein Launcherfehler vor Compilerstart und ein
strikter Clippy-Type-Complexity-Fehler bleiben getrennt; Letzterer wird mit
äquivalentem benanntem Headertyp ohne Warnungslockerung behoben.

Tatsächliche private Rust-Versionen 1.100.1 und 1.90.0 mit bereits installierten
WASI-Zielen bestehen frische Guest-Builds, jeweils elf Adaptertests, strenges
natives/WASI-Clippy und natives/WASI-Rustdoc mit Warnungen als Fehler.
Vorhandenes globales rustfmt 1.11.0 und privates MSRV-rustfmt 1.8.0 werden für
Formatprüfung explizit gewählt; der private Stable-Compiler enthält kein
rustfmt. Beide finalen WASM-Dateien und Test-ELFs bleiben mit tatsächlichen
Compiler-/Cargo-/Rustdoc-/Clippy-Identitäten erhalten. Der eingefrorene v2-Digest
lautet `d53ada1730f7c6a6a9ba4f50034f5a3fdd10bec275a1ad597bf16ae0f55e4122`.
Unabhängige rein lesende Prüfung findet keinen konkreten Funktionsfehler.

Die bestehende Rust-CI-Matrix ergänzt Standalone-Hosttests sowie WASI-Build/
Clippy/Dokumentation nach allen unveränderten nativen Prüfungen. Ihr Stable-
Auswahlschritt exportiert die gewählte Toolchain vor der Versionsausgabe.
Actionlint mit ShellCheck und Diffprüfung bestehen lokal; Hosted-Checks
benötigen den nächsten Push. Zu diesem Komponentenstand beweisen die
Ergebnisse weder tatsächliche Traefik-VM-/FD-/Native-TX-Fortsetzung noch
physischen Host-Write. Guest-Limits betreffen eigene Kopien, nicht temporäre
SDK-Allokationen oder Hostpufferung.
Getrennte qualifizierte Host-Lane und tatsächliche Originalfall-Ausführung
bleiben zu diesem Stand offen. Neue Scanner, Master-/Merge-, geschützte
Abhängigkeitspin- oder MRTS-Änderungen erfolgen nicht. Die Gesamtabnahme bleibt
bei 0/10.

### Tatsächlicher gepufferter WASI/MSE1-Allow-Hoststand, 2026-12-28

Die getrennte Framework-Lane `traefik-wasm-mse1-handoff` besteht jetzt
wirkliche Läufe mit Traefik 3.8.3 / http-wasm-guest 1.2.0 / nativem SDK 3.0.19
auf frischen Artefakten beider physischen privaten Compiler 1.100.1 und 1.90.0.
Die Runtime-Produzenten binden Parent
`d11f3a927b4aeafd77dfa03d8460eb6e862cb5d5` und Framework
`0c3e6f07737d079a06fac1be83fbd7464eae85aa`; spätere Dokumentationsheads
übernehmen diese Runtime-Identität nicht.

Jeder Compiler schließt drei HTTP-Ausführungen, drei ursprüngliche native
Transaktionen, fünfzehn Originalevents und drei normale Cleanups ab: insgesamt
6/6/30/6. Eine unveränderte Originaldefinition,
`v3_request_headers_names_pass_no_match.yaml` (Regel 3362, GET /,
X-Smoke-Header: present, Status 200/pass), wird viermal ausgeführt, normal und
mit gemessenen Origin-Pausen von 750.285129 ms / 750.217218 ms. Ursprüngliche
Request-/Regel-/Erwartungsbytes und Assertions bleiben erhalten. Zwei getrennte
Zustandsmarker-Läufe setzen TX nur in P1 auf 47; P3-/P4-Regeln verlangen
sowohl Existenz als auch diesen Wert. Alle sechs tatsächlichen Antworten
behalten die exakt erwarteten 24 Bytes, Status 200 und ungekürztes Framing.

Markerbedingungen und geordnete ursprüngliche P1-P4-Events stützen die
Fortsetzung der ursprünglichen nativen Transaktion und ihres Zustands über
die Callbacks. Die Kardinalität ein FD/eine Verbindung/ein BEGIN ist
ausdrücklich eine Folgerung aus eingefrorener Guest-/Sitzungsquelle und Engine
mit Verbindungslimit eins plus tatsächlichem Lauf. Eine direkte Syscall-,
Peer-PID- oder VM-Identitätsbeobachtung wird nicht behauptet. Daraus folgt keine
COMMIT-/HostOutcome-Bestätigung oder Qualifikation physischer
Deny-/Redirect-/Abbruch- oder Late-Aktionen.

| Tatsächlicher Compiler | SHA256 des nativen Engine-Dienstes | SHA256 des Guest-WASM |
| --- | --- | --- |
| 1.100.1 | `39f09feb5a01b2aa8d2d5cb689e56285ca9b4624345ddd3bc2d08caff5a3f9d0` | `fd64acb055cdfd0d8a50a7cd319acaa1e14f033e88cbc4e4f4472f089c3cd2f9` |
| 1.90.0 | `aab19d8eccb345aed68a3b31ee31383195a1f64f1b0b86a38e159fbe61f1e09a` | `4c3439ff030e239613e36ec5715b166903ed340bc078c5aec456131d48a024ab` |

Dies sind die frischen Produzenten der Hostläufe; die früheren Standalone-
Komponentenartefakte behalten ihre eigenen Identitäten. Die wirkliche Engine
mappt die ausgewählte SDK-Bibliothek; Traefik selbst mappt keine native
WAF-Bibliothek.
Parent-Rust-Quelle
`a002d354f840ded899346accf4197ccf0514100ca6aa766491ebff854ac61714`
und Framework-Native-Python-Quelle
`7f0fd258ee4e71c744006af7c6e8ece7eadf1e68bbe1fd58f6195638c7290cd5`
bleiben vor/nach den Läufen unverändert.

Eine unabhängige rein lesende Verifikation bestätigt beide ursprünglichen
Belegsätze. Sie prüft alle dreißig Common-Hashes, exakte Antwortbytes/Originalassertions,
natives ELF .comment und WASM-producers sowie 145/146 ausgewählte
Inputdateihashes vor/nach erneut. Der SHA256 ihres Aggregatebelegs lautet
`5d3d4d1d25916176d90fd2ad4fe9f412e45ce9c98acb9b41c2b56f73e4572bc5`.
Alle zwölf Host-/Engine-Prozessgruppen enden ohne erzwungenen Abbruch mit
Exitcode null und sind verschwunden; Fixturethreads/-Sockets sind weg und
alle dreißig auftragseigenen Pluginverzeichnisse werden mit 0700 gemessen.
Dieser Reader-Nachtrag startet keinen neuen Build, Produkttest oder Hostlauf.

Die erhaltene Framework-Korrektur vor dem Hostlauf ändert ausschließlich das
eigene Validator-/Guard-Literal transaction_phase auf das tatsächliche
Produzentenliteral phase_complete, mit echtem RED 33, vierzehn bestandenen
Guards und getrennter v3-Deltaprüfung. Parent-Core war durchgehend korrekt und
unverändert; dies ist weder ein neuer Produkt-Runtime-Fix noch eine gelockerte
gemeinsame Validierung.

Die Runtime-Quellbindung hält `connector_worktree_dirty=true` für den erwarteten
Entwicklungscheckout des ausgewählten Frameworks fest. Aufgezeichnete
Framework-Revision und MRTS-Pin bleiben unverändert; dies ist keine Behauptung
eines sauberen Standardpaars oder verifizierten PR. Die System-PCRE-Abhängigkeit
des SDK bleibt außerhalb der
Produktionsqualifikation mit einem gemeinsamen Prefix. Dieser erste Hoststand
belegt nur gepuffertes Allow. Die Grenzen von 64 KiB je Body und 48 KiB/128
eigenen Headerkopien sind keine gesamten Guest-/Host-Heapgrenzen; die
Response-Pufferung liegt vor dem Callback und belegt keine Streaming-/First-
Byte-Semantik. Go-Middleware-Ablösung, vollständige Aktionsparität und
vollständige Profilabnahme bleiben offen. Die Gesamtabnahme der Migration
bleibt bei 0/10.

### Gepufferte native WASI-Aktionen als Komponente, 2026-12-28

Der ursprüngliche MSE1-Transport behält P1/P2-Deny/Redirect-Entscheidungen,
bis die tatsächliche SDK-Änderung der Antwort abgeschlossen ist. Gepufferte
P3/P4-Entscheidungen verwenden denselben Owner. Erst danach sendet der Gast
das getrennte Host-Ergebnis und prüft FINISH/DESTROY; er erfindet kein COMMIT
der ursprünglichen Antwort. Scheitert der native Abschluss nach der fertigen
SDK-Änderung, bleibt diese Antwort erhalten, ohne einen zweiten Fehlertext
anzuhängen. Allow bewahrt die ursprünglichen Bytes.

Beide physischen Compiler 1.100.1 und 1.90.0 bestehen die 26 portablen
Gasttests, WASI-Builds, natives/WASI-Clippy mit verweigerten Warnungen und
Rustdoc. Zwanzig funktionale Framework-Prüfungen bestehen. Die Zeilenabdeckung
der portablen Module beträgt 95,57 %; SDK-Callbacks und echte Host-Auslieferung
sind davon ausgenommen. Die isolierte Framework-Aktionslane bewahrt fünf
ursprüngliche Aktionsdefinitionen und ergänzt drei getrennte Redirect-Marker
neben den drei bestehenden Allow-Kontrollen. Die echte Hostprüfung folgt auf
diesen Quellenstand und wird hier noch nicht behauptet. Beide SDK-Puffer bleiben
erforderlich; Streaming, First-Byte-Verhalten, Go-Ablösung und vollständige
Profilabnahme bleiben offen. Shared Core, Abhängigkeiten und C bleiben unberührt.

### Echte Hostqualifikation gepufferter WASI/MSE1-Aktionen, 2026-12-28

Die vollständige `--actions`-Lane besteht getrennt mit physischem Rust 1.100.1
und 1.90.0, echtem Traefik 3.8.3, http-wasm-guest 1.2.0 und unverändertem
nativem SDK 3.0.19. Beide Läufe binden Parent
`90690b9b2b40c1e8f1623506081e7c8ecf4af65a` und Framework
`d8fcacc189195f6019a91b274e0b33f9c64038b1`. Spätere Readercommits übernehmen
diese Runtime-Identität nicht und sind kein weiterer Hostlauf. Die Quellbindungen
halten `connector_worktree_dirty=true` für die erwartete Entwicklungskombination
mit ausgewähltem Framework und einen sauberen Framework-Worktree fest; sie
qualifizieren kein sauberes Standardpaar und keinen verifizierten PR.

Jeder Compiler besteht elf HTTP-Ausführungen, elf ursprüngliche native
Transaktionen, 51 originale Common-Events und elf normale Cleanups. Aggregiert:
22 HTTP, 22 native Transaktionen, 102 Events und 22 normale Cleanups. Elf
Szenarien laufen zweimal: Sechs eindeutige Original-YAML-Definitionen ergeben
vierzehn Ausführungen, separate TX-/Redirect-Marker acht. Acht Aktionen je
Compiler decken Deny und Redirect in P1-P4 ab. Ursprüngliche IDs, Regeln, URIs,
Header, Auditvorgaben, Erwartungen und Fallfristen bleiben exakt.

Tatsächliche Clients beobachten alle vier Deny-Phasen als 403. Ursprüngliches
P1-Redirect liefert 302 nach `https://no-crs.invalid/redirect`; separate
P2/P3/P4-Redirects liefern 307 mit den exakten Locations
`https://example.test/mse1/p2?q=%2f#fragment`,
`https://example.test/mse1/p3?q=%2f#fragment` und
`https://example.test/mse1/p4?q=%2f#fragment`. Jede Aktion hat den exakten
17-Byte-Body `request rejected\n`; alle Allow-Antworten behalten die erwarteten
24 Bytes. P1/P2-Aktionen lösen null Origin-Aufrufe aus, P3/P4 einen;
ursprüngliche Anfrage- und Auditassertionen bestehen.

Ursprüngliches natives `engine_decision` bleibt vom zusätzlichen phasenrichtigen
Bericht `phase1_intervention` bis `phase4_intervention` getrennt, bei Deny und
Redirect gleichermaßen. Der Gast sendet OUTCOME erst nach der tatsächlichen
abgeschlossenen SDK-Änderung der Antwort und prüft dann FINISH/DESTROY am
ursprünglichen Owner. Dieser API-Abschluss und die separat beobachteten
Clientbytes, Status und Location sind unterschiedliche Belege. Ein COMMIT der
ursprünglichen Antwort wird nicht eingeführt. In P2-Aktionsereignissen steht
`body_bytes_inspected=0` neben positivem `body_bytes_seen`; ursprüngliche
inhaltsprüfende Regel-IDs und tatsächliche Aktionen bestehen, ohne den Zähler
als exakte Messung inspizierter Bytes auszulegen.

| Tatsächlicher Compiler | SHA256 des nativen Engine-Dienstes | SHA256 des Guest-WASM |
| --- | --- | --- |
| 1.100.1 | `0d14e3bb6a6179d8be1e64718fa85a5fe1b5e959ba8c0ea7d9d09901bc185676` | `eb3c352192a584450d7d4f6021b75a56a0aeac156e268e4358646aa4ab7f3a3e` |
| 1.90.0 | `aff4201b44a6a4d50f82c111447d135f1aebfc1abe9caf0c6181385eb25f961a` | `0db812974cfc0f3f970e63e25dbdf33bd842332e9002f71e44b84bec5bdf092e` |

Alle vier tatsächlichen Cargo-Compiler-Artefaktbelege enthalten `fresh=false`:
neue Native- und WASM-Kompilierungen in unabhängigen frischen Targets mit dem
vorhandenen gesperrten Paketcache. Dies sind die Produzenten der Hostläufe,
getrennt von Komponentenartefakten und früheren fehlgeschlagenen Läufen. Alle
44 Engine-/Hostprozessgruppen enden ohne erzwungenen Abbruch mit Exitcode null;
Fixturethreads und eigene Sockets sind entfernt. Die gewählte Bibliothek bleibt
unverändertes SDK 3.0.19 mit SHA256
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.
Die Quelldigests bleiben für Parent-Rust
`8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`
und Framework-Native-Python
`bb7fd461ec89928f52dd58bd74ea53febcee509127702e523c97cf1c09ce60c9`.

Der SHA256 des privaten finalen Belegmanifests lautet
`ae12bee8175153147f288aab0e026bcce93d9aa54aa86b284894cd91ca59b5c9`;
die unabhängige rein lesende Ergebnisverifikation besteht mit Beleg-SHA256
`383295ffacc660ec679516c5257c2895c1aceacef66b18831df01c289c64dca0`
und Cutoff 2026-12-28T19:25:57.741632Z. Sie prüft ursprüngliche Clientbytes,
alle 102 Common-Integritätshashes, Produzentenbindungen, normale Bereinigung
und Abwesenheit erfasster Prozesse/Sockets erneut. Beide früheren aggregierten
FAIL-Bundles bleiben gleich: Das erste zeigte nach einer echten 403 einen
Frameworkfehler bei der Klassifikation des Hostbericht-Events; das zweite nach
acht bestandenen Fällen die SDK-Parserablehnung der synthetischen
Redirect-Materialisierung. Ihre getrennten Korrekturen und ursprünglichen
Fehlergebnisse bleiben im Framework-Change-Record erhalten; die neuen
Ausführungen qualifizieren den korrigierten Kandidaten.

Verbindungs-/BEGIN-Kardinalität und ursprünglicher Owner über beide Callbacks
bleiben Quell-plus-Lauf-Folgerungen, keine direkten FD-/Syscall-, Peer-PID- oder
VM-Identitätsmessungen. BufferRequest und BufferResponse bleiben Pflicht;
64 KiB je eigenem Body und 48 KiB/128 kopierte Header sind keine gesamten
Heapgrenzen. System-PCRE-Abhängigkeitshülle, Streaming-/First-Byte-Semantik,
späte Aktionen, vollständiger Go-Ersatz und vollständige Profilabnahme bleiben
offen. Die Gesamtabnahme der Migration bleibt 0/10. Dieser Reader-Nachtrag
ändert nur Dokumentation und startet keinen neuen Host-, Build- oder
kanonischen Lauf.

### HAProxy 3.2.28: zwei unveränderte Original-P1-Fälle mit beiden Compilern (2026-12-29)

Der abgeschlossene begrenzte Meilenstein gehört zu Runtime-Produzent Parent
`cbc0a6c23f6420417ed8f365f8f37ba7cba81e3c` und Framework
`8d2c8b241aab4b48babb9c9ed51b935878fd9a55`. Seine Quellfingerprints lauten
Parent Rust
`8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`
und Framework Native
`d195019801e5a6f629648cc1a31386bbb173ab814d5722e661d810c6b9543b57`.
Die aufgezeichnete Entwicklungskombination enthält
`connector_worktree_dirty=true` für den ausgewählten Framework-Gitlink und
`framework_worktree_dirty=false`. Spätere Readercommits sind weder neue
Hostqualifikation noch Behauptung eines sauberen Standardpaars. Dieser
Dokumentationsnachtrag startet keinen neuen Build-, Host- oder Testlauf.

Die vorhandenen Original-YAMLs bleiben
`tests/cases/no-crs-baseline/deny_header_marker_403.yaml` und
`tests/cases/no-crs-baseline/deny_with_alternative_status.yaml`. Ihre Regeln,
Anfragen, Erwartungen und Dateibytes sind unverändert, ebenso
`tests/rules/no-crs-baseline.conf`; nur ihre beiden vorhandenen Auditmakros
werden gerendert. Das originale GET `/no-crs/deny` mit
`X-Modsec-Smoke: block` liefert HTTP 403, Regel 1100001 und Auditmeldung
`no-crs phase-1 deny`. Das originale GET `/no-crs/alternative-status` mit
`X-Modsec-Smoke: alternative-status` liefert HTTP 429, Regel 1100002 und
`no-crs phase-1 alternative status`. Der Caller ergänzt nur den erforderlichen
Standard `Host: example.test` bei Fehlen; ein Korrelationsheader kommt nicht
hinzu. Die Identität der Originalanfragen ist eine Quellserialisierungs-plus-
Lauf-Aussage, verbunden über tatsächliche Methoden-/URI-/Stream-ID-Accessrecords
mit `haproxy-htx-1` und `haproxy-htx-2`, ursprünglichen nativen Transaktionen
und Auditregeln. Ein Paket- oder Syscalltrace wird nicht behauptet.

Für physisches Rust 1.100.1 und 1.90.0 gibt es jeweils neue Stock-HAProxy-
3.2.28-Host- und Rust-Staticlib-Builds mit exakt ausgewählten ABI-/Headerflags
und ohne Wiederverwendung alter nativer Targets. Tatsächliche ELF-Produzenten-
metadaten, beide Preflights im selben Kontext und beide nativen SDK-
Identitätsproben bestehen mit unverändertem libModSecurity 3.0.19 über
modsecurity-rs. Beide Stock-Quellkopien entsprechen den originalen Archivbytes
und internen Symlinks; weder Stock-Quellpatch noch kopiertes C-Plugin kommen hinzu.

| Physisches Rust | HTTP-Requests | Ursprüngliche native Transaktionen | Common-Events | Normale P5-Cleanups | Origin-Dispatches | Summary-SHA256 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 1.100.1 | 2 | 2 | 6 | 2 | 0 | `d98cdde4b7ebcd8307e1ff70fec2371c8a0888ab9aaac4b40091edbb33fdd82c` |
| 1.90.0 | 2 | 2 | 6 | 2 | 0 | `7a0a3742487abbf0e7d289a2656db434a4adb89c9be8d58c526ac106c5cf3739` |
| Gesamt | 4 | 4 | 12 | 4 | 0 | Zwei Definitionen, vier Ausführungen |

Die vollständigen Clientbodys sind ungekürzt und haben unter beiden Compilern
identische SHA256: HTTP 403 umfasst 93 Bytes,
`0d3e98ca727fc1201b436170af5a63f23348aaf146a3ac6234f6c4da283e8b34`;
HTTP 429 umfasst 117 Bytes,
`ae138caf8767f7be2fe6f47f1663b0e2e28d903264707aa9b6f73bb7b223902c`.
Alle Originalassertionen und Auditbeobachtungen bestehen. Unabhängige
Neuberechnung prüft die 12 ursprünglichen Common-Eventhashes mit tatsächlicher
Kette je Lauf und nativer Transaktionspartition. Jede ursprüngliche Transaktion
hat genau einen normalen P5-Cleanup und keinen Origin-Dispatch.

Beide Hostprozessgruppen enden ohne erzwungene Terminierung mit Exit null.
Erfasste Host-/Controller-/Build-PIDs und Prozessgruppenmitglieder,
Originthreads, alle vier TCP-Listener und die aktuelle private UDS-Wurzel sind
abwesend. Ein früherer Setupaufruf bleibt separat mit Exit 2, null Hosts und
null HTTP erhalten: Ihm fehlte `CONNECTOR_TEST_OUTPUT_ROOT`; vor den
bestandenen Lanes wurde nur diese Umgebungsauswahl ergänzt. Dafür gab es keine
Guard- oder Produktänderung. Die zehn Runtime-Quellen, drei Original-YAML-
Eingaben und 17 historischen pausierten Records behalten ihre geprüften Bytes
und Modi.

Der SHA256 des finalen Produzentenbelegs lautet
`f15723c83d9d1aa3538573697bac118cba2890630aa17c9079ca609f445a5086`.
Der SHA256 seines Runtime-Belegmanifests lautet
`132cb99c6af1953477b475e1cef27157a2f888521c05dfeffc9fb74032d6599c`
mit 67 Dateien und 152027 Bytes. Die unabhängige rein lesende Prüfung besteht
ohne Findings mit Beleg-SHA256
`daf365827c9a6d0824e3142f64f8e63aade35b417c87ece30e9dab8320e3f9e5`
und Cutoff 2026-12-29T05:26:57.416879Z. Sie liest tatsächliche Quell-, Artefakt-,
ABI-, Compiler-/ELF-, SDK-, originale HTTP-/Audit-/Event- und Bereinigungsbindungen,
statt nur ein Summarylabel anzunehmen. Der Reader startet keinen neuen Host-,
Build-, Test-, Scanner- oder Tracelauf und hinterlässt null eigene Prozesse.

Dieses Ergebnis qualifiziert nur die beiden Original-P1-Definitionen unter
HTTP/1 mit `nbthread 1`. Originales gepuffertes P2 bleibt vor nativer Vorbereitung
verweigert; Strict, Multithreading, Reload, SPOP, andere Hostversionen und
vollständige Profilabnahme bleiben unqualifiziert. Native Heapgrenzen,
Produktionsreife und Coverage sind nicht belegt. Die ältere Legacy-Beobachtung
mit 47 Fällen unter 3.2.26 und weitere frühere versionsgebundene Beobachtungen
qualifizieren nicht automatisch 3.2.28. Die Gesamtabnahme der Migration bleibt
0/10; alle anderen offenen Kriterien bleiben bestehen.

### Kandidat zur HTTP/3-Precommit-Antwortkorrektur, 2026-12-28

Der erste echte HTTP/3-Lauf mit Stock-NGINX 1.31.11 und physischem Rust 1.100.1
bestand Build, Loader, Preflight und TLS/h3-Handshake, blieb insgesamt jedoch
FAIL. Elf Clientbeobachtungen und zehn ursprüngliche native Transaktionen sind
mit den 28 ursprünglichen Belegdateien und unverändertem Fehlertarget erhalten.
Eine gültige HEAD-Antwort zeigte eine Content-Length-Annahme des optionalen
Clients; eine P3-Ablehnung lieferte 403 und alle 17 Ersatzbytes, danach jedoch
einen unerwünschten Streamreset. Das ist keine vollständige H3-Abnahme.

Das Rust-Modul verwendet nach dem Headerbereinigen einen positiven HTTP-Status
für noch nicht gesendete HTTP/3-Interventionen. Status und Location werden danach
über den unveränderten Entscheidungshelfer gesetzt. Der Filter-Finalizer, der
diese erfolgreiche Ersatzantwort als fehlerhaft markiert, entfällt dort. H1/H2
und die bestehende Behandlung von committed Strict/späten Bodyfehlern bleiben
erhalten. Nur die vorhandene Antwortquelle und die zweisprachige Komponentendoku
ändern sich; C, SDK und Bibliotheksdateien bleiben unverändert.

Der Framework-Client merkt sich die tatsächliche Requestmethode und akzeptiert
bei HEAD exakt null Bodybytes; Headerprüfung und Content-Length-Regeln aller
anderen Methoden bleiben beim Originalparser. Echte QPACK/FIN-Tests reproduzierten
zuerst den Fehler; negative GET-, nichtleere HEAD-DATA- und fehlerhafte Längenfälle
bleiben erhalten. Ein getrennter P3-Redirectfall prüft 307, Location und sauberes
FIN. Seine 164 erwarteten Bytes stammen fest aus beiden ausgewählten Stockquellen
mit abgeschalteten Servertokens, niemals aus beobachtetem Output. Die bisherigen
19 geplanten Requests bewahren Eingaben und Erwartungen.

Beide physischen Compiler bestehen Builds, drei Bibliothekstests und striktes
Clippy. 26 H3-Guards sowie ein fokussierter 72er-Lauf für H3/H2/H1/Katalog bestehen;
die Umfänge überlappen. Warnungs-/Format- und native EN/DE-Dokumentationsprüfungen
bestehen. Alle vier korrigierten Stock-/Compiler-Hosttuples sind hier NOT_RUN.
Der unveränderte optionale Clientlock bleibt Framework-eigen. Gesamtmigration
und vollständige Protokoll-/Profilabnahme bleiben offen.

### Vier native NGINX-H3-Kohorten (2026-12-29)

Das begrenzte Ergebnis von `nginx-rust-native-h3` gehört zu Runtime-Produzent
Parent `be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`, mit unverändertem nativem SDK
3.0.19 über modsecurity-rs. Alle vier gewählten Kohorten aus Stockhost und
physischem Compiler bestehen die synthetische H3-Fixture einschließlich ihres
separaten P3-Redirectrequests.

| Stock-NGINX | Physisches Rust | HTTP-Requests | Ursprüngliche native Transaktionen | Common-Events | Normale Cleanups |
| --- | --- | ---: | ---: | ---: | ---: |
| 1.31.11 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.31.11 | 1.90.0 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.100.1 | 20 | 19 | 91 | 19 |
| 1.30.9 | 1.90.0 | 20 | 19 | 91 | 19 |
| Gesamt | Vier Kohorten | 80 | 76 | 364 | 76 |

Acht verifizierte TLS-1.3-/ALPN-h3-Verbindungen nutzen tatsächliches UDP und
erhalten acht originale `StreamReset`-Ereignisse mit Code `0x102` bei
Strict/Default-Off. Sechzehn anfängliche/neu geladene Worker haben erfasste
Kernel-UID/GID 65534; acht verschiedene Worker besitzen tatsächlich native
Transaktionen. Diese Zahlen trennen beobachtete Worker von ausführenden
Ownern. Jede ursprüngliche Transaktion hat genau einen normalen Cleanup.
Common-Hashvorgänger laufen je Worker weiter, während Transaktionssequenzen
getrennt bleiben; alle 364 ursprünglichen Eventhashes werden unabhängig
neu berechnet.

Alle vier Kohorten beobachten P3-Deny HTTP 403 mit vollständigem 17-Byte-Body
und FIN, HEAD HTTP 200 mit null Bodybytes und FIN sowie P3-Redirect HTTP 307
mit fester 164-Byte-Stockentity, FIN und exakter Location
`https://redirect.invalid/keep%2Fbytes`. Safe liefert den vollständigen
13-Byte-Body; Strict/Default-Off setzen ihre Requeststreams zurück, während
unbeeinträchtigter Stream, Folgeanfrage nach Reset und Verkehr nach Reload
bestehen. Vertrauenswürdige URI-/Stream-/Worker-Accessrecords erhalten die
Zuordnung zu ursprünglichen nativen Transaktions-IDs. Der Clientreset ist eine
getrennte Wire-Beobachtung, kein neues natives Resetereignis.

Die vier Rustmodul-Produktionen enthalten `fresh=false` in ihren tatsächlichen
Cargo-Records. Vier Root-Buildreviews binden physische Compiler-/ELF-Metadaten,
gewählte HTTP/3-ABI-Eingaben, Host-/Modul-/SDK-Artefakte und aufgezeichnete
Live-Mappings. Der vorhandene Mainline-Stockhost wird ausdrücklich nur lesend
wiederverwendet. Originale Stockquelldateien bleiben byteidentisch zu ihren
Archiven: 519 für 1.31.11 und 504 für 1.30.9. Dieses Ergebnis führt historische
H1-/H2-Receipts nicht erneut aus und qualifiziert sie nicht neu.

Die unabhängige rein lesende Prüfung besteht mit Cutoff
2026-12-29T05:49:12.488446Z und Beleg-SHA256
`8f6d068a9c28a1cdef2ce2a975202ecbd777b45835e8f47a508393fd30eb7978`.
Sie liest alle 128 Runtime-Dateien mit 774431 Bytes aus dem Belegmanifest mit
SHA256 `82c3b21e1a02608bbef9b4ca490c55b9d563caf14252a7b04b76e4c6c7514c71`.
An diesem Review-Cutoff stimmen alle 17 gebundenen Quelleingaben überein.
Der ältere Runtime-FAIL mit 28 Dateien und 6034 versiegelte Targetdateien
behalten ihre exakten Pfade, Hashes, Größen und Modi. Drei separate
Setupverweigerungen behalten Exits 2, 1 und 77, jeweils mit null nativen Hosts
und null HTTP-Requests. Alle 20 erfassten Host-PIDs, vier Prozessgruppen und
12 UDP-Ports sind abwesend; Master enden ohne erzwungene Terminierung mit Exit
null, private Schlüssel und Worker-Projektionen sind entfernt.

Gespeicherte Antwortlängen und SHA256 werden gegen feste Quellfixtures geprüft;
separate rohe Responsebody-Dateien und Pakettraces liegen nicht vor. Dies ist
ein begrenztes synthetisches H3-Ergebnis. Vollständige Protokoll-/Versions-/
Konfigurations-/Fehler-/Last-, Legacy-/C-Differenz- und Profilabnahme bleiben
erforderlich; die Gesamtabnahme der Migration bleibt 0/10. VM-Identität,
gesamte Heapgrenzen oder ein Coverage-Prozentsatz sind nicht belegt. Spätere
Readercommits sind keine neuen Hostqualifikationen.

Details der Runtime-Bindung: Parent-Rust-Quellfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`;
Framework-Native-Quellfingerprint
`fdfa3cabc43f392ff7fa183c9b0fd04a2109a8c761787f4e42d5b780dc4d8160`.
Die aufgezeichnete Entwicklungskombination mit ausgewähltem Framework enthält
`connector_worktree_dirty=true` und `framework_worktree_dirty=false`; sie ist
keine Behauptung eines sauberen kanonischen Paars. Vier positive Root-Master-/
Worker-/Pfadpreflights im selben Kontext liegen vor nativem Hostverkehr.

| Stock-NGINX | Physisches Rust | Runtime-Summary-SHA256 | Root-Buildreview-SHA256 |
| --- | --- | --- | --- |
| 1.31.11 | 1.100.1 | `1801b67ff791b2bda121705c89f57a721b4831700067c4ea1e75147f29444f99` | `d785665a791caff7efa9c14f3083302e875c1655f63b7c6a335d2e5a24cdc282` |
| 1.31.11 | 1.90.0 | `22356ea51f6006d977d0e82b18306d1b8ae9c5176d7ba042d0f64e3aebec6465` | `9848c9bea93ed773618460fb97ec8d7b5f74eadf1490169285b654637bf7c2c0` |
| 1.30.9 | 1.100.1 | `107033047b96a6cb15621a7dc27ef9847988c799b23ef272dd343be9eb1ff392` | `d9bea36e2d2cd6d085232b06996e26f06645812f93e3ae62f67d1252ada8cc7e` |
| 1.30.9 | 1.90.0 | `0eb76e9b224064b48b30eefbf28eef532f324b08261667f3444d28bc885a5ebf` | `62d13ff841cd80e0049ae67aad8cd7b6507b092d1a2136a78aa61ad1489a5132` |

Der SHA256 des finalen Produzentenbelegs lautet
`06364d93b2671e525b73b6f21b2a8b2caf7b33cbeaa13457378fde137549c39b`
mit Produzenten-Cutoff 2026-12-29T05:36:53.886779Z. Der SHA256 des unabhängigen
Reviewmanifests lautet
`172863b8d0bb8278af29410893cacce73072bd7d8d56ef1aeb989d7b89529021`.
Es prüft 60 Artefakt-/Compiler-/SDK-/ABI-/Inputhash-Bindungen und tatsächliche
Compiler-, Cargo-, Modulerzeuger- und Loaderlogs. Die 6034 historischen
Targetdateien umfassen 2247, 2121 und 1666 Dateien in den drei ursprünglichen
versiegelten Wurzeln; keine wird als neu erzeugtes Modul wiederverwendet.

Die erste Setupverweigerung ist Exit 2 wegen fehlendem `ON_DEMAND_TESTS=1`;
die zweite Exit 1 wegen fehlendem `CONNECTOR_TEST_OUTPUT_ROOT`; die dritte ist
ein separater Preflight-Exit 77 vor dem Host. Der private Launcher setzt vor
den vier bestandenen Hostläufen die vorgeschriebene Umgebung und `umask 0022`.
Ursprüngliche Verweigerungsausgaben und alter Runtime-FAIL bleiben unverändert.
Die frühere falsche Annahme des Root-Readers eines Nullvorgängers je Transaktion
wurde auf den vorhandenen Common-Vertrag je Worker korrigiert, ohne Produktänderung.

Der Runtime-Quellvergleich mit 17 Eingaben gehört zum obigen unabhängigen
Review-Cutoff einschließlich damaliger Readerdokumente. Dieser Nachtrag ändert
exakt die acht genehmigten Readerdateien; Runtimecode, Quellfingerprints, SDK,
Clientlock, Katalog, Archiv und geschützte Pins bleiben unverändert. Er startet
keinen neuen Rustbuild, Host-, Unittest-, Scanner- oder Tracelauf. Alle anderen
Abnahmekriterien und bisherigen H1-/H2-/Quell-/Fehllaufhistorien bleiben gültig.


### Begrenzte Apache-H1-Ergebnisse, 2026-12-29

- [x] Alle 24 ausgewählten Kohorten bestehen: Prefork, Worker und Event jeweils
  mit den physischen Rust-Compilern 1.100.1 und 1.90.0 sowie dem gewählten SDK
  aus httpd 2.4.72 / libModSecurity 3.0.19.
- [x] Fünf unveränderte ursprüngliche YAML-Definitionen haben 30 ausgewählte
  Ausführungen; 18 Readiness-HTTP-Anfragen des Katalogcallers sind separat.
  Die 47 synthetischen nativen legacy47-Definitionen haben 282 Ausführungen.
- [x] Die ausgewählten Läufe umfassen 330 HTTP-Anfragen, 312 native Transaktionen,
  1.428 verifizierte Common-Events und 312 normale P5-Cleanups. Das unabhängige
  Review prüft alle 24 tatsächlichen Summaries und alle 1.506 erhaltenen nativen
  Rohdateien.
- [ ] Vollständige Protokoll-, Konfigurations-/Versions-, Last-, Heap-/Ressourcen-,
  Hard-Hang- und C-Differentialabnahme sowie die übrigen alten YAML-Fälle bleiben
  offen. Die Vollprofilabnahme der Migration bleibt bei 0/10.

Jede erfolgreiche Kohorte verwendet Parent
`567686a62c49b58a8b84fe9508cebfb316c9a64d`. Die tatsächlichen Framework-Stände
sind `c33159394ed352fb766f98c53a30d24b193f8eeb` für Kohorten 1–16,
`6f3db1501da4057a90a67a785b00bf8c8a24d91f` für 17–20 und
`75778f3d5e606c0ad0cc532d3156e7b6258b6006` für 21–24: 16/4/4 erfolgreiche
Aufrufe. Spätere Reader-Heads übernehmen diese Runtime-Identitäten nicht.

| MPM | Physisches Rust | Ausgewählte Kohorten | Tatsächliches Framework | Ergebnis |
| --- | --- | --- | --- | --- |
| Prefork | 1.100.1 | 13–16 | c3315939 | 4 PASS |
| Prefork | 1.90.0 | 17–20 | 6f3db150 | 4 PASS |
| Worker | 1.100.1 | 1–3, 21 | c3315939 / 75778f3d | 4 PASS |
| Worker | 1.90.0 | 4–6, 22 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.100.1 | 7–9, 23 | c3315939 / 75778f3d | 4 PASS |
| Event | 1.90.0 | 10–12, 24 | c3315939 / 75778f3d | 4 PASS |

Jedes MPM-/Compilerpaar wählt das Baseline-Trio, die ursprünglichen Einzeltests
für Body-Pass und Headernamen-Pass sowie einen synthetischen legacy47-Lauf.
Das sind genau fünf ursprüngliche YAML-Definitionen:
`deny_header_marker_403.yaml`, `deny_with_alternative_status.yaml`,
`deny_request_body_marker_403.yaml`, `response_body_pass.yaml` und
`v3_request_headers_names_pass_no_match.yaml`. Ihre ursprünglichen Eingaben,
Regeln, Header und Erwartungen bleiben unverändert. Die 30 Originalausführungen,
18 Readiness-Anfragen und 282 synthetischen Ausführungen sind keine zusätzlichen
Originaldefinitionen und kein vollständiger alter Katalog.

Die synthetischen Läufe qualifizieren nur ihre konkrete H1-Fixture:
Server-/VHost- und Directory-/Location-Vererbung, verschachteltes Off/On und
geordnete Scope-Regeln, Keepalive, P1–P4 einschließlich Safe/Strict/Off-Ausgängen,
32.014-Byte-Spool/Replay, parallele Anfragen und Graceful-Reload. Die sechs
ungültigen Kontrollen und zwei reinen Syntaxkontrollen bleiben von Runtime-
Belegen getrennt. Preflight im selben Kontext, exakte Quellen-/Artefakt-/SDK-
Bindungen, beobachtete Owner-/Frontend-Ausführung, Worker-UID/GID/PGID/TIDs,
reale Modul-/Engine-Mappings und normaler Abbau bleiben Pflicht. Legacy-Reloads
behalten zwei disjunkte Generationen mit je zwei Workern; beobachtete Threadzahlen
allein sind keine Zahlen tatsächlich ausgeführter Owner.

| Letzte synthetische Kohorte | MPM / Rust | Ausgeführte Frontend-TIDs | Ausgeführte Owner-TIDs |
| --- | --- | --- | --- |
| 22 | Worker / 1.90.0 | 7 | 4 |
| 23 | Event / 1.100.1 | 6 | 4 |
| 24 | Event / 1.90.0 | 6 | 3 |

Die letzten drei Läufe prüfen 141 HTTP-Anfragen, 132 Transaktionen, 609 Events
und 132 normale Cleanups. Alle 66 erfassten Prozess-/Threadidentitäten und sechs
Listener-Ports sind nach dem Abbau verschwunden; das Worker-Projektionsverzeichnis
ist leer und kein auftragseigener Prozess bleibt übrig.

Der frühere Fehler der anfänglichen Beobachtung in Kohorte 17 auf `c3315939`
und der Reloadfehler auf `197b44d3` behalten ihre Originalbelege und
unklassifizierten Ursachen. Der separate Worker-Kohorte-21-Fehler auf `6f3db150`
behält seine 44 bestandenen Prüfungen, `worker_reload_drain_timeout` und den
bereits gelesenen Snapshot mit einem neuen Worker mit korrekten Credentials.
Die späteren positiven Kohorten klassifizieren diese fehlgeschlagenen Aufrufe
nicht um. Nur die Worker-/Event-Fixture-Kapazität änderte sich auf
`MinSpareThreads 3` / `MaxSpareThreads 5` für den unveränderten Zwei-Worker-Guard;
Prefork, Rust, Core, SDK und Originalfälle änderten sich nicht. Dies ist ein
Fixture-Kapazitätsabgleich, kein nativer Rust- oder C-Fix.

Für synthetische legacy47-Antworten vergleichen unveränderte Prüfungen die
wirklichen Bodies während des Laufs; erhaltene Metadaten enthalten Länge/Framing,
keine gespeicherten Rohbodies oder Body-Hashes. Die ursprünglichen YAML-Body-
Assertions und das Audit-Readback der Baseline behalten ihre separaten Belege.
Breitere Body-/Differentialaussagen folgen nicht aus den synthetischen Metadaten.

Die eingefrorenen Belege gehören zum privaten Lauf
`finish-apache-mpm-20261228`, Phase `two-worker-spare-fixture-native`, Fortsetzung
`remaining3-20261229`. Der SHA256 der Tabelle `cohort-table.json` mit 24 Zeilen
lautet `b9b75f2dcf51fba98d4be0730e9899fb51141f3b4ec92e812b038a13bf314d39`;
CSV- und Markdown-Begleiter erhalten dieselben Zeilen. Der SHA256 des finalen
`final-manifest.json` lautet
`cee68eaddb185776e7cb13684322aacb7dc470c7d41722787f5f14811d05c7ef`.
Der unabhängige Beleg `result.json` aus `remaining3-independent-review` hat SHA256
`222cffba9aa6be7582dbf2d184f0da691bfbcce8f7199960eb41a37bdbb9a13a`
und meldet keine Befunde. Die ausgewählten Quellenzahlen bleiben bei 316
Parentpfaden, 123 Framework-Bindings und 14 Rust-Zeilen × 439 Quellindizes.
Defaultauswahl, Inventar, Archiv, Revisionspins und MRTS bleiben durch diesen
Reader-Nachtrag unverändert. Die vollständige Apache-/Profilabnahme bleibt offen.


#### Main-Quellintegration, 2026-12-29

Die vorherigen Hostbelege bleiben dem isolierten Parent `567686a6` mit
16 Framework-Kohorten auf `c3315939`, vier auf `6f3db150` und vier auf `75778f3d`
zugeordnet. Seine Projektion umfasst 316 Parentpfade, 123 Framework-Bindings und
439 Quellindizes in jeder der 14 Rust-Zeilen (13 core plus eine offline). Die
kombinierte aktuelle Main-Projektion umfasst 316 Parentpfade, 126 Framework-
Bindings und 442 Quellindizes in jeder dieser 14 Rust-Zeilen. Der Default mit
75 Selektoren / 98 Fällen bleibt unverändert. Die gemeinsame Main-Readerhistorie
für HAProxy, Traefik und NGINX bleibt erhalten.

Die bereits aufgezeichneten Main-Quellprüfungen umfassen 55 Apache-/Infrastruktur-
Unitprüfungen, Ruff, offizielle Metadaten und Formatierung. Diese Quellintegration
liefert keine neue Main-Hostqualifikation: Native Main-Hostausführung ist NOT_RUN.
Die obigen 330 HTTP-Anfragen / 312 Transaktionen / 1.428 Events / 312 normalen
P5-Cleanups behalten ihre tatsächlichen isolierten Runtime-Quellenpaare. Die
vollständige Profilabnahme bleibt bei 0/10. Frühere Absätze über ausschließlich
Prefork oder abgewiesene Thread-MPMs in der erhaltenen Historie beschreiben ihre
aufgezeichneten Stände, nicht den integrierten Caller-Vertrag.


### NGINX: Quellintegration des ursprünglichen P1-Katalogs (2026-12-29)

Der kombinierte Main-Quellbaum enthält jetzt `connector_native_tests/nginx_catalog.py` und dessen geprüfte
Produzententests. Die Integration erhält sämtlichen bisherigen Main-Code,
Readertext und offene Anforderungen für Apache/MPM, HAProxy, gepufferte
Traefik-Aktionen und NGINX H3. Die beiden lighttpd-Vorbereitungshooks erhalten
alle bisherigen Ausführungsanweisungen in Reihenfolge; Prüfungen und
Runtime-Guards bleiben unverändert. Main behält seine 126 bisherigen
Framework-Quellen und 316 Parentpfade, ergänzt die beiden tatsächlichen
Katalogaufrufer und deklariert damit 128 Framework- plus 316 Parenteingaben in
allen 14 unveränderten Rust-Zeilen: je 444 Referenzen, 13 Core und 1 Offline.
Standard 75 Selektoren/98 Fälle sowie aufgezeichnete Framework-/MRTS-/Versionspins
bleiben unverändert. Das offizielle Archiv erhält jetzt 10259 gespeicherte
Definitionen in 769 Quellen.

Die kombinierte Quellintegration besteht 97 gezielte Quellmethoden, Ruff für 7
betroffene Pythondateien, Syntax/Import, offizielle Rust-/Standard-
Bindungsprüfungen und den offiziellen Archivautor/-check. Das sind
Quellprüfungen. Native-/HTTP-/Cargo-Läufe gehören nicht zu dieser Integration;
Main-Canonical wartet auf Roots neuen Checkpoint, die gemeinsame
Rust-Kompilation bleibt separat geplant.

Die folgenden Kapseln erhalten ihre exakten ursprünglichen datierten Quell-,
Fehler- und Runtimeabschnitte aus den eingefrorenen Readerbytes der Komponenten.
Ihre kleineren historischen Quellgraphzahlen und Quellprüfungssummen gehören
zu diesen aufgezeichneten Ständen. Die qualifizierten Hostläufe behalten die
in den Kapseln genannten isolierten Produzentenpaare; spätere Readerköpfe und
dieser kombinierte Main erben keine neue Hostqualifikation. Die vollständige
Profilabnahme bleibt bei 0/10.

#### Originaler NGINX-H1-P1-Katalog (Quellenstand, 2026-12-29)

[Der Framework-H1-Katalog](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/45026f1319eb6585a6207ce26cecb7d04bbba04c/connector_native_tests/nginx_catalog.py) wählt genau die bestehenden YAMLs `deny_header_marker_403` und
`deny_with_alternative_status`. Originale GET-Ziele, `X-Modsec-Smoke`-Werte,
kanonische No-CRS-Präambel, Regeln, Normalizer und Erwartungen bleiben
unverändert: HTTP403/Audit1100001 und HTTP429/Audit1100002. Es wird kein
Korrelationsheader ergänzt. Die vorgesehene originale native ID bleibt
`ngx-workerPID-sequence`; vertrauenswürdige Access-Methoden-/URI-/PID-Daten
ordnen sie dem tatsächlich beobachteten Nonroot-Worker zu. Bei429 fordert die
Engine `rate_limit`, während die tatsächliche NGINX-Hostaktion `deny` lautet.
Gepuffertes P2 und jede andere Auswahl werden vor Artefakt- oder Lanevorbereitung
abgelehnt.

Dieser ausdrückliche H1-Consumer liest unveränderte
`PASS_NGINX_H3_BUILD_REVIEW`-Provenienz für Stock1.31.11/1.30.9 und physisches
Rust1.100.1/1.90.0. Geschlossene Host-/Modul-/libModSecurity3.0.19-Hashes,
gewählte ABI-Eingaben, Compilerhash und tatsächliche Compiler-/ELF-/Loader-/
Produktionslogs müssen übereinstimmen. Originale Buildproduzenten bleiben
Parent `be9a4b144c297ddb9baaf6a9e0305df4d6934b61` und Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`. Deren H3-Profil und historischer
Framework-Fingerprint bleiben erhalten. Der aktuelle H1-Caller erfasst und
prüft seine eigene getrennte Framework-Quellenbindung. Der Root-Rust-Fingerprint
muss weiterhin
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`
sein; der abweichende Main-Fingerprint darf diese Buildreviews nicht übernehmen.

Der ausdrückliche Einstieg `python -m connector_native_tests.nginx_catalog`
verlangt `ON_DEMAND_TESTS=1`, Profil `nginx-rust-native-h1`, beide wiederholten
`--case`-Argumente, `--build-review`, dessen exakten `--build-review-sha256`,
ausdrückliches `--nginx-version`, `--rust-version` und ein externes
`--worker-parent`. Drei historische Reviews enthalten den SHA des originalen
Buildreceipts ohne dessen Pfad: `--original-build-receipt` muss diesen Pfad
liefern und zum authentischen SHA passen. Ein vorhandener eingebetteter Pfad
muss zusätzlich exakt übereinstimmen. Kein altes Review und kein fehlender Hash
wird erfunden. Dieser Consumer ruft nie Cargo auf und baut keinen Host neu.

Die Quelle erzwingt Root-Master-/Nonroot-Worker-/Pfad-Preflight, private
Originalaudit-Ausgabe, reine TCP-Readiness mit null HTTP-Requests, vollständige
Clientbody-/Framingprüfungen, null P1-Origin-Aufrufe, originale Common-Hashketten
und genau ein normales P5-Cleanup je Transaktion. Zusätzliche native
Transaktionen schlagen fehl; ein leerer Nicht-HTTP-TCP-Accessdatensatz wird
getrennt gezählt. Jeder Host-/Controller- oder Cleanupfehler liefert1;
erzwungener Abbau kann nicht bestehen.

- [x] Neuer Caller mit32 reinen Quellunittests;17 unveränderte Infrastrukturunits
  bestehen zusätzlich (insgesamt49). Erste RED-Assertions und GREEN mit
  unveränderten Testmethoden sind erhalten.
- [x] Vier authentische Buildtupel bestehen die rein lesende Zulassung. Eine
  tatsächliche neue Producer-Quellenbindung wird über den unveränderten offiziellen
  Autor registriert:126 Framework- plus311 Root-Eingaben,437 Verweise für jede
  von14 Ausführungen. Default75-Selektoren/98-Fälle, Identitäten/Gruppen und
  geschützte Pins bleiben unverändert. Das offizielle Archiv erhält jetzt10206
  Definitionen in767 Quellen.
- [ ] Neue H1-Hostläufe der Originalfälle und unabhängiger Runtimereview. Host-/
  HTTP-Evidenz dieses Callers ist `NOT_RUN`; bestehende H3-Runtimebelege
  qualifizieren ihn nicht.
- [ ] Vollständige H1-/Profil-/Migrationsabnahme mit restlichem Korpus,
  gepuffertem P2, Worker/Reload, Differenzial-, Fehler- und Lastanforderungen.
  Vollprofilabnahme bleibt insgesamt0/10; Coverage ist wegen des fehlenden
  eigenen Werkzeugs `NOT_RUN`.

Dieser Quellenstand führt keinen nativen Build, Host, H1-/H2-/H3-Wiederholungslauf
oder Vollprofilaufstieg aus. Sämtliche Historie und offenen Kriterien bleiben
erhalten; spätere Readercommits sind keine neue Runtimequalifikation.



#### Erhaltener H1-Preflightblocker und Fixture-Pfadrechtefix (2026-12-29)

Der erste öffentliche Originalfall-CLI-Aufruf auf Parent
`bb9ad70d9ea4b1885654b0455a562bcedcbb738f` und Framework
`aa535c7c1458bb5b581a79aa49f313b9a70a1c45` mit NGINX1.31.11 und Rust1.100.1
liefert1, nachdem der frische Ausführungskontext-Preflight77 liefert:
`worker_read_denied` für die harmlose `allow`-Fixture. Root-Identität, gemappte
UID/GID65534, Identitätswechsel, Capabilities, chown, State-Schreiben, alle vier
Deny-Prüfungen privater Pfade und Portprobe bestehen. Hostversions-,
ELF-Producer- und SDK-Loader-Metadatenschritte bestehen ebenfalls. Kein
NGINX-Master/-Worker, originaler HTTP-Request oder native Transaktion startet.
Origin-Fixturethread und Workerprojektion werden entfernt, die CLI-Prozessgruppe
ist beendet und beide beobachteten Ports haben keinen Listener. Die restlichen
drei Kohorten sind `NOT_RUN`; es gibt keine Wiederholung. Der erhaltene
öffentliche Fehlerbeleg hat SHA256
`0d600b0de2fbbfbbd12018c4ef1b6f3b54aa4d8214babe5a0a65da0dd4702c33`.

Die Quelle behält `umask0077`, aber `mkdir0755` allein erzeugt darunter
`www0700`. Die entfernte Runtimeprojektion kann nach dem Cleanup nicht mehr
gemessen werden; diese Ursache folgt aus Quelle und tatsächlicher Launchermaske.
Ein neuer Quelltest führt die echte Dateisystemvorbereitung von `execute` unter
0077 und0022 aus und fängt den unveränderten Preflight vor jedem Hoststart ab.
Seine echte0077-Assertion vor dem Fix beobachtet0700 statt0755. Genau eine
Anweisung, `docroot.chmod(0o755)`, setzt jetzt nach mkdir den vereinbarten
öffentlichen statischen Verzeichnismodus. Es enthält nur `allow` mit den Bytes
`ordinary-response\n` und Modus0444. State bleibt0700 mit Eigentümer65534:65534;
Runtime-/Auditverzeichnisse bleiben0700, Regeln/Konfiguration/Audit/Events0600.
Globale Maske und jede Preflight-/Isolationsprüfung bleiben exakt erhalten.
Externe Befehlsmetadaten, Netzwerk, Originthread und Hoststart sind in diesem
reinen Quelltest abgefangen; die Projektionsvorbereitung ist echt.

Identische RED-/GREEN-Testbytes bestehen mit beiden Masken. Alle32 bisherigen
Katalog- und17 Infrastrukturmethoden bleiben byteidentisch; die vollständige
gezielte Suite besteht jetzt50 Methoden. Der offizielle Autor aktualisiert nur
den tatsächlichen Callerdigest:126 Framework- plus311 Root-Eingaben ergeben
weiter437 Verweise in allen14 unveränderten Ausführungen mit13 Core/1 Offline
und unveränderten Default75-Selektoren/98-Fällen. Das offizielle Archiv erhält
jetzt10207 Definitionen in767 Quellen.

Historische13-Dateien-Quellsnapshots, erster Preflightblocker, früherer privater
Modusvergleichsfehler,128 alte H3-Rawdateien,28 alte H3-Fehlerdateien,6034
versiegelte Targetdateien und519/504 originale Stockquellmitglieder bleiben
erhalten. Rust-Quellenfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098`
und originale ELF-/Compiler-/SDK-Identitäten bleiben unverändert. Neuer Caller
und12-Dateien-Quellenstand erhalten frische Quellhashes; ältere Snapshots bleiben
historische Provenienz und ersetzen keine aktuellen Quellen.

- [x] Einzeiliger Fixture-Pfadrechtefix und reiner RED-/GREEN-Quellregressionstest.
- [ ] Unabhängiger Quellreview, Sourcecheckpoint/Canonical und getrennt
  freigegebener einzelner Wiederholungstest. Dieser Quellenfix führt keinen
  nativen oder HTTP-Lauf aus.
- [ ] Originalfallmatrix und vollständige H1-/Profilabnahme; die Gesamtmigration
  bleibt0/10. Daraus folgen kein Rust-/SDK- oder C-Fix, Produktionsnachweis oder
  Coverageprozentsatz; Coverage bleibt wegen des fehlenden eigenen Werkzeugs
  `NOT_RUN`.




#### Originale NGINX-HTTP/1-Fälle: Korrektur der angeforderten Deny-Aktion (2026-12-29)

Die frühere Katalogaussage, die originale429-Regel müsse `rate_limit` anfordern,
wird durch diese Korrektur ersetzt. Der tatsächliche Rust-Emitter erhält
`DecisionKind::Deny`: Sowohl `engine_decision` als auch `phase1_intervention`
fordern `deny` an, auch bei HTTP429; das Hostereignis behält
`actual_action=deny`. Die getrennte Host-Dispatch-Klassifikation von Status429
ändert diese originale Engine-Aktion nicht. Die unveränderte originale
YAML-Intervention und Regel1100002 lauten deny. Ausschließlich die beiden
erwarteten `requested_action`-Felder dieses ausdrücklich auf zwei Fälle
begrenzten Callers werden korrigiert; generischer RateLimit-, Rust-, Core- und
SDK-Code bleibt unverändert. Originale403/429-Eingaben, Header, Regeln, Präambel,
Audit-IDs1100001/2, Phase, Status, PID/Owner-Zuordnung, FNV-Ketten, Ereigniszahlen
und normale P5-Prüfungen bleiben streng. Die vorherige explizite chmod-Korrektur
des öffentlichen Verzeichnisses bleibt erhalten.

Die erhaltene Ausführungshistorie enthält drei getrennte Ergebnisse:

- Der erste öffentliche Aufruf war bei der Worker-Lesevorprüfung `BLOCKED77`,
  mit null NGINX-Mastern, originalen HTTP-Anfragen und nativen Transaktionen.
- Der erste Root-Canonical-Aufruf scheiterte, weil die Kind-Umask0077 geklonte
  öffentliche Fixturedateien auf0600 setzte. Ein kleiner realer Clone belegte
 0077/0600 und0022/0644 bei identischen Bytes; der anschließende Canonical v2
  unter0022 bestand ohne Änderung an Produkt oder Testprüfung. Beide Ergebnisse
  bleiben erhalten.
- Der separat freigegebene Wiederholungslauf1.31.11/Rust1.100.1 bestand die
  Vorprüfung und sendete beide originalen Anfragen. Er erhielt vollständige
 403/154-Byte- und429/170-Byte-Bodys, beide originalen Body-/Auditprüfungen, sechs
  FNV-gültige Ereignisse und zwei normale P5-Bereinigungen. Er endete trotzdem
  wegen der falschen Caller-Erwartung mit `FAIL`. In dieser Fehlerzusammenfassung
  wurde kein Origin-Zähler erhalten; `Origin0` und ein Lane-`PASS` sind deshalb
  unbelegt. Die anderen drei Kohorten bleiben `NOT_RUN`.

Die tatsächlichen Produzenten dieses Wiederholungslaufs bleiben Parent
`38f93835b7ebf167b64beaf0a78b402f2693831b` / Framework
`c6cc483a7daaa454d7333c72d6df1535a070c643`; diese späteren reinen Quelländerungen
qualifizieren keinen neuen Hostlauf. Das Rohmanifest mit43 Dateien hat SHA256
`40db5cdbadde1889fd3ab1359b768d53c9d5a238cc692a2712984b6e8af190d0`;
die unabhängige Diagnose hat SHA256
`b70a91f7bfba84cf838b42e4bdd5d973f5f40f47da9e618f2922e29eb701a301`.
Master-Ende und Bereinigung eigener Prozesse, Projektionen und Ports bestanden
im erhaltenen fehlgeschlagenen Lauf. Daraus folgen weder ein nativer
Produktfehler noch eine erfolgreiche Lane.

Zwei neue Quelltests scheitern zuerst am unveränderten Caller: Echte originale
429-Deny-Ereignisse werden verworfen, während die Änderung beider Aktionsfelder
auf `rate_limit` mit gültig neu berechneter FNV-Kette fälschlich akzeptiert wird.
Identische neue Testmethoden-Bytes bestehen nach dem Zweifeldfix, einschließlich
Negativprüfungen jedes Ereignisses und beider Ereignisse zusammen. Der
synthetische Helfer nutzt jetzt die originale deny-Intervention; zwei bestehende
Assertions folgen dieser Korrektur, während48 andere alte Testmethoden
byteidentisch bleiben. Alle52 gezielten Quellmethoden, Ruff, Syntax/Import sowie
offizielle Inventar-/Archivprüfungen bestehen. Der offizielle Autor aktualisiert
ausschließlich den tatsächlichen Caller-Digest.126 Framework- plus311
Root-Eingaben ergeben weiterhin437 Referenzen je14 unveränderter Rust-Zeilen:
13 Core und1 Offline. Standard75 Selektoren/98 Fälle bleiben unverändert. Das
offizielle Archiv erhält jetzt10209 Definitionen in767 Quellen.

Alle acht Reader behalten ihre vorherigen Bytes als Historie. Historische
Quellsnapshots, beide öffentlichen Fehlerläufe, frühere private Fehler, beide
Canonical-Ergebnisse,128 alte H3-Rohdateien,28 alte H3-Fehlerdateien,6034
versiegelte Targets und519/504 originale Stock-Quellmitglieder bleiben erhalten.
Rust-Quellfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` und die
originalen ELF-/Compiler-/SDK-Identitäten bleiben unverändert. Dieser reine
Quellschritt führt keine Native-/öffentliche CLI-/HTTP-, Cargo-/Build- oder
Canonical-Ausführung durch.

- [x] Zweifeldkorrektur des Callers mit echtem RED/GREEN-Nachweis identischer
  neuer Tests und strengen Negativprüfungen neu gehashter Aktionen.
- [ ] Unabhängiger Quellreview, neuer Quellcheckpoint und echter Canonical-Lauf,
  danach ein separat freigegebener einzelner Wiederholungslauf.
- [ ] Originalfallmatrix und vollständige H1-/Profilabnahme; die vollständige
  Migration bleibt bei0/10. Daraus folgen keine Produktions-, Heap- oder
  Coverage-Qualifikation; Coverage bleibt wegen des fehlenden eigenen Werkzeugs
  `NOT_RUN`.




#### Bestätigte originale P1-HTTP/1-Fälle: vier NGINX-/Compiler-Kohorten (2026-12-29)

Alle vier begrenzten H1-Kohorten bestehen unabhängig: NGINX 1.31.11 und 1.30.9,
jeweils mit physischem Rust 1.100.1 und 1.90.0. Zwei unveränderte originale
YAML-Definitionen ergeben acht originale Fallausführungen:8 HTTP-Anfragen,
8 native Transaktionen,24 Common-Ereignisse und8 normale P5-Bereinigungen. Jeder
Lauf speichert ausdrücklich `backend_requests=0`, `origin_observations=[]` und
`origin_errors=[]`. Über alle vier Läufe nutzt Readiness 4 TCP-Verbindungen und
0 HTTP-Anfragen/0 native Transaktionen. Damit ist die hier beschriebene begrenzte
originale P1-H1-Matrix abgeschlossen.

Das tatsächliche H1-Runtime-Produzentenpaar lautet Parent
`8d948212dbf70b5ef9314fb3c86cbba02948747f` / Framework
`32bca75a6332eced7afbf480b2e6c8e04f557b93`, mit Rust-Quellfingerprint
`13d404008b8c63cacbb929d60170abf32d2518a7d64dd8ec68bd0983a3074098` und
Caller-Fingerprint
`47349ebeec6ec2b484448dadbca06e959acc008a5f6f31166394598d1a20e4c4`. Die vier
originalen H3-Builds bleiben bei Parent
`be9a4b144c297ddb9baaf6a9e0305df4d6934b61` / Framework
`693762adbee28d6df357afccbd3c3d0a6917fcad`; deren Framework-Fingerprint lautet
`fdfa3cabc43f392ff7fa183c9b0fd04a2109a8c761787f4e42d5b780dc4d8160`. Die
unveränderten originalen Buildbelege und unveränderlichen ELFs werden getrennt
von der aktuellen H1-Caller-Quellbindung zugelassen. Sie behalten das Profil
`nginx-rust-native-h3`; die H1-Hostqualifikation folgt aus den tatsächlichen
neuen Läufen. Originalreceipts erhalten Cargo `fresh=false`; diese H1-Läufe
führen weder einen Modulneubau noch Cargo aus.

Tatsächliche physische Identitäten und H1-Summaries aus dem Vierzeilenaggregat:

| NGINX / physisches Rust | Compiler-SHA256 | Host-SHA256 | Modul-SHA256 | H1-Summary-SHA256 | Originaler H3-Buildreview-SHA256 | Originaler Buildreceipt-SHA256 |
| --- | --- | --- | --- | --- | --- | --- |
| `1.31.11 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `f294fd5ee00f347ce4dd99bedcefedd4bba404620ec02aa7a469b7e8749bf997` | `5fef9ee1d72c2004ad584781b79996eff91be8922a5652524bf19376646d5843` | `d785665a791caff7efa9c14f3083302e875c1655f63b7c6a335d2e5a24cdc282` | `dbc34d0624901a1d2f7a307a9649fd97c885b8cf0ef3641fc9bb83eaf6fc2f91` |
| `1.31.11 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `24873f5a82f630fa8bd29319aca2fc6926846e84b306a9bfab74d7827097c044` | `76ea2917b1b7a3c5ad132c8cff4509ec25112578145509be0eb1db054090fca1` | `58a404be085c72d76b788e2e9ae6ff726f5d33eaa8592b599cfc3db6a282fa4a` | `9848c9bea93ed773618460fb97ec8d7b5f74eadf1490169285b654637bf7c2c0` | `8cc0634e534575b1b7f2ad029b67dab154d8d292ac10fab7bf2a23e8599a624d` |
| `1.30.9 / 1.100.1` | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `55a2eda2249758f6c884deca4dbc4eb34944d085aaf4003f317d083e24e18783` | `fe6c5098c658534bc848b76274a7a357e245780f354d2b04362d39bdc63b2d79` | `d9bea36e2d2cd6d085232b06996e26f06645812f93e3ae62f67d1252ada8cc7e` | `dc88f68a8b7211e05fb3a8a0bf2a5c0a3616a90e99632a2034bb9093e382ed1c` |
| `1.30.9 / 1.90.0` | `e6abf55ab1859e7c990be77fd593f51661ea99fb2fde626ae9f4108aaa34e7fa` | `cd5e3032d61514f193a19ce873f0ca5443817757e1ac07013f5572ae040fe57c` | `5b14c35b81cf168e161677446b6dfef994aa0bf490a6d5702f68980783b581f7` | `74453262ab681e35e73e2edb988e15ef4994205d8a92c079e122ebd3baef2558` | `62d13ff841cd80e0049ae67aad8cd7b6507b092d1a2136a78aa61ad1489a5132` | `53ddbc0dba119e8fb57d31e5e1f0ea8fd26fb6b902e98b816727a5aefb0d0588` |

Alle vier Tupel nutzen libModSecurity3.0.19, SHA256
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`. Der erste
d785-Buildreview enthält `root_review.build_receipt` und dessen authentischen
Receipthash. Die anderen drei Originalreviews enthalten ausschließlich
`root_review.build_receipt_sha256`. Ihre Zulassung verlangt den expliziten Pfad
`--original-build-receipt` und prüft ihn gegen diesen Originalhash; ein
eingebetteter Pfad muss mit dem expliziten Pfad übereinstimmen. Historische
Reviews und Receipts werden weder umgeschrieben noch umetikettiert oder um
erfundene fehlende Eigenschaften ergänzt.

Sowohl `deny_header_marker_403` als auch `deny_with_alternative_status` behalten
originale Methode, URI, Header, Regeln, Präambel, Erwartungen und Normalisierer.
Es wird kein Korrelations-Anfrageheader ergänzt. Die Audit-Regel-IDs bleiben
1100001/2, die tatsächlichen Status 403/429. Beide originalen Body-/Auditprüfungen
und der unveränderte Common-FNV-/Originalereignisprüfer bestehen in jedem
Tupel, einschließlich `requested_action=deny`, `actual_action=deny`, echter
PID-/Native-Owner-Zuordnung und einer normalen P5 je Originaltransaktion.
Vollständige Clientbodys werden erhalten und getrennt nach Hostversion
aufgeführt; beide Compiler stimmen innerhalb jeder Version überein:

| NGINX | 403-Bodybytes | Vollständiger 403-Body-SHA256 | 429-Bodybytes | Vollständiger 429-Body-SHA256 |
| --- | --- | --- | --- | --- |
| `1.31.11` | `154` | `a2ca9c630b7725f33a632bf563da396cddbb1f8648721b238113eba2e4504769` | `170` | `b9c46004d604647f8b496fe6cd93c83e3e1d55fae9d62e7b601f98a2c8e558d2` |
| `1.30.9` | `153` | `206c2f0b4ecdda6c36ff9efabe0f84440f887763a7d8d52ad9554551a28a890a` | `169` | `5c82cd249b6095493c8dbdf5b8dcbf79c09f392f76ea086f62ca691129bf11e6` |

Jedes Tupel besteht 14 unveränderte Vorprüfungen im tatsächlichen Laufkontext.
Vier tatsächliche Root-Master und acht beobachtete, ausführende Worker mit
UID/GID65534 sind an die Läufe gebunden. Load-Maps wurden ausschließlich auf
Masterseite erhalten, zweimal je Tupel, passend zu ausgewähltem Modul und SDK;
separate Worker-Speichermaps wurden nicht erhoben. Alle vier Master enden
normal mit Code0 ohne erzwungenen Abbau. Die 12 nativen PIDs, eigenen
CLI-Prozessgruppen, Origin-Threads und Worker-Projektionen sind beendet bzw.
entfernt; alle 8 beobachteten Listenerports haben zum unabhängigen
Review-Stichtag keinen LISTEN-Eintrag.

SHA256 des unabhängigen Reviews des ersten Laufs:
`6e15bebf733b7b62ee0abb3e186265dc7d66ffeca00cddb239ecaf9badc70175`.
SHA256 des unabhängigen Reviews der verbleibenden drei Läufe:
`b55ae7bd61776cd3b65425a9d577e872500c2bd98edb659204f910de7477cd40`.
Das tatsächliche `aggregate-four.json` hat SHA256
`cb30d601d722069590f601aa6b3e7ce4a855d5417b3d97fbe74277bcbbef80ff`.
Das erste Paket erhält 40 Rohdateien; das getrennte Drei-Lauf-Paket erhält 94.

Der Quellcheckpoint erhält 52 bestandene gezielte Quellmethoden und echte
RED/GREEN-Belege. Der unabhängige Quellreview mit SHA256
`d589716bccc79fd2c0350bbd058b98926752501f504691a478163dec7c42b1c7` bestätigt
die Zweifeldkorrektur der Caller-Erwartung und erhaltene Prüfungen; Rust-,
Core- und SDK-Verhalten bleiben unverändert. Der tatsächliche Canonical für die
aktuellen Köpfe bestand, Log-SHA256
`e4634ceb4c0fcd5d2e98ccebece206a4e1ed94661c5086fb4ed4b6e9118b4a94`.
Die normale Fast-Forward-Quellpublikation beider exakter 8d/32b-Checkpoints ist
mit SHA256
`bb460a2074f9f660544b9052b5db1d29e8167d00d05b70ee852457c95ad6def7` erhalten.
Dies sind erhaltene Quell-/Canonical-/Publikationsergebnisse, keine für diesen
reinen Reader-Nachtrag wiederholten Tests.

Frühere Ergebnisse behalten ihren ursprünglichen Status: Die Vorprüfung
`BLOCKED77` mit37Dateien startete0Master/0originaleHTTP/0 nativeTX; die
angeforderte-Aktion-Lane mit 43 Dateien und `FAIL` erhält ihre partiellen
HTTP-/Body-/Audit-/FNV-/Normal-P5-Belege, enthält aber keinen Origin-Zähler und
wird weder zu einem `Origin0` noch einem Lane-`PASS`. Der frühere
Canonical-Clone-Fixturefehler unter 0077 bleibt `FAIL`, neben dem anschließenden
echten 0022-PASS. Historische 13/12/12-Quellsnapshots, 128 H3-Rohdateien,28 H3-
Fehlerdateien,6034 versiegelte Targetdateien und 519/504 Stock-Quellmitglieder
bleiben mit ihren ursprünglichen Produzentengrenzen erhalten. Alle bisherigen
Readerbytes und offenen Anforderungen bleiben als Historie erhalten; dieser
Abschnitt aktualisiert den aktuellen Stand ausschließlich für die beiden
originalen H1-P1-Fälle.

- [x] Vier Versions-/Compiler-Tupel unabhängig PASS für die beiden unveränderten
  originalen H1-P1-Definitionen und acht Ausführungen.
- [x] Originalprüfungen, Quell-/Artefakt-/Receiptidentitäten, native Ownership,
  FNV-Ketten, normale P5, Origin0, Readiness0HTTP und Bereinigung sind erhalten.
- [x] 52 Quellmethoden, tatsächlicher Canonical, unabhängiger Quellreview und normale
  Quellpublikation sind erhalten.
- [ ] Vollständige H1-/Profilabnahme, P2, vollständige effektive Konfigurations-/
  Abhängigkeitsclosure, Last/Reload und Heapanalyse bleiben offen. Dieser
  Meilenstein führt keine H2-/H3-Wiederholung aus. Die vollständige Profilabnahme bleibt bei 0/10; Coverage bleibt
  wegen des fehlenden eigenen Werkzeugs `NOT_RUN`. Dieser Meilenstein
  qualifiziert Combined Main nicht. Spätere Reader-/Integrationsköpfe brauchen
  ihre eigene zulässige Quellbindung und belegen keinen neuen Hostlauf. Dieser
  Dokumentationsschritt ändert ausschließlich acht Reader, führt keine
  Native-/Cargo-/Quelltests aus und lässt Prüfungen, Standardinventar/-archiv
  und Versionspins unverändert.


### lighttpd: Quellintegration des ursprünglichen P1-Katalogs (2026-12-29)

Der kombinierte Main-Quellbaum enthält jetzt `connector_native_tests/lighttpd_catalog.py` und dessen geprüfte
Produzententests. Die Integration erhält sämtlichen bisherigen Main-Code,
Readertext und offene Anforderungen für Apache/MPM, HAProxy, gepufferte
Traefik-Aktionen und NGINX H3. Die beiden lighttpd-Vorbereitungshooks erhalten
alle bisherigen Ausführungsanweisungen in Reihenfolge; Prüfungen und
Runtime-Guards bleiben unverändert. Main behält seine 126 bisherigen
Framework-Quellen und 316 Parentpfade, ergänzt die beiden tatsächlichen
Katalogaufrufer und deklariert damit 128 Framework- plus 316 Parenteingaben in
allen 14 unveränderten Rust-Zeilen: je 444 Referenzen, 13 Core und 1 Offline.
Standard 75 Selektoren/98 Fälle sowie aufgezeichnete Framework-/MRTS-/Versionspins
bleiben unverändert. Das offizielle Archiv erhält jetzt 10259 gespeicherte
Definitionen in 769 Quellen.

Die kombinierte Quellintegration besteht 97 gezielte Quellmethoden, Ruff für 7
betroffene Pythondateien, Syntax/Import, offizielle Rust-/Standard-
Bindungsprüfungen und den offiziellen Archivautor/-check. Das sind
Quellprüfungen. Native-/HTTP-/Cargo-Läufe gehören nicht zu dieser Integration;
Main-Canonical wartet auf Roots neuen Checkpoint, die gemeinsame
Rust-Kompilation bleibt separat geplant.

Die folgenden Kapseln erhalten ihre exakten ursprünglichen datierten Quell-,
Fehler- und Runtimeabschnitte aus den eingefrorenen Readerbytes der Komponenten.
Ihre kleineren historischen Quellgraphzahlen und Quellprüfungssummen gehören
zu diesen aufgezeichneten Ständen. Die qualifizierten Hostläufe behalten die
in den Kapseln genannten isolierten Produzentenpaare; spätere Readerköpfe und
dieser kombinierte Main erben keine neue Hostqualifikation. Die vollständige
Profilabnahme bleibt bei 0/10.

#### Quellkandidat für ursprüngliche P1-Katalogfälle (2026-12-29)

Das Framework bietet jetzt einen ausdrücklichen Aufrufer
`connector_native_tests.lighttpd_catalog` für getrennte Originalfallläufe mit
`--route stock` und `--route patched`. Beide ursprünglichen No-CRS-P1-YAML-
Definitionen, Regeln/Präambel, Eingabebytes, HTTP-403/429-Erwartungen sowie
Audit-IDs 1100001/1100002/Meldungen bleiben erhalten. Kein Korrelationsheader
wird zum Request ergänzt. Stock verwendet je Fall einen frischen One-Shot-
Service und bindet Core-Fallback `lighttpd-1` über eigenen Prozess/Eventdatei/
Snapshot; Patched verknüpft native Antwort-ID und Host-PID. Vorhandene Stock-
Hostaktion `rate_limit` bei429 und Patched-Hostaktion `deny` bleiben getrennt.

Die minimalen bestehenden Hostvorbereitungs-Extracts erhalten alle bisherigen
Anweisungsfolgen und Prüfungen, einschließlich 12 Patched-Konfigurationskontrollen.
Beide Routen behalten Streaming-Bodymodi und verweigern gepufferte P2-Fälle vor
nativer Arbeit. Die [Framework-Dokumentation nativer Aufrufer](../../../modules/ModSecurity-test-Framework/connector_native_tests/README.de.md)
beschreibt ausdrückliche Profile, Originalpfade, Buildreview-/SDK-/Quellen-
voraussetzungen und Befehl. Default75 Selektoren/98 Fälle bleiben unverändert.

Dieses Inkrement ändert Framework-Aufrufer und gepaarte Leserdokumentation;
Parent-Rust, SDK, Abhängigkeiten sowie Versions-/Pointerverträge bleiben erhalten.
Die 43 gezielten Methoden (16 neu/27 vorhanden) bestehen einschließlich
Originalrequest-Serialisierung, Auditfehler, Eventbesitz/normalem Cleanup und
One-Shot-Prozessfolge. Native/Compiler-Builds, tatsächliche Originalfall-
Hostausführung, kanonische Abnahme, unabhängiger Review und Veröffentlichung
wurden für diesen Kandidaten nicht ausgeführt. Frühere Hostbelege behalten ihr
ursprüngliches Quellpaar. Coverage ist NOT_RUN, da `coverage.py` in den bereits
eigenen Umgebungen fehlt; kein Werkzeug wird installiert. Vollständige
Profilabnahme bleibt 0/10; geschützte Stock-Attestierung, gepufferte P2-, Strict-/
Spätaktions-, Thread-, Reload- und Whole-Heap-Aussagen bleiben offen.

Die zwei betroffenen echten Metadatenguards bestehen ebenfalls: insgesamt
45 gezielte Methoden. Offizielle Rust-/Defaultbindings und Archiverzeugung/-
prüfung bestehen mit 125 Frameworkquellen, 311 Parentquellen und allen 14 Zeilen
im exakten Graph aus 436 Quellen. Das Archiv verzeichnet 10181 verfügbare
Definitionen/767 Quellen, keine ausgeführten WAF-Fälle.




#### Nachtrag zur Stock-Snapshot-Erwartung (2026-12-29)

Historische native Belege bleiben bei Parent `a25c0906` / Framework `0ef8a501`.
Der Patched-Originalfalllauf mit Stable Rust 1.100.1 bestand mit zwei HTTP-
Requests, zwei nativen Transaktionen, sechs Events, zwei normalen P5-Cleanups
und null Originanfragen. Der erste Stable-Stocklauf bestand alle sieben
Vorbereitungsstufen, beide ursprünglichen HTTP-403/429- und Audit-1100001/1100002-
Assertions, sechs Events und zwei normale P5-Cleanups in getrennten Sidecar-
Prozessen. Sein Gesamtergebnis bleibt FAIL: Der abschließende 429-Snapshot meldet
`engine_decision=rate_limit`, während der neue Aufrufer `block` verlangte. Beide
ursprünglichen Fehlerpakete einschließlich des früheren privaten Fehlers der
Annahme `nlink == 1` bleiben ohne Umdeklaration erhalten.

Diese reine Quellkorrektur ändert das eine Aufruferargument beim ursprünglichen
Status 429 auf `rate_limit`, sonst auf `block`. Gemeinsamer strikter Snapshot-
Verifier, ursprüngliche YAML/Regeln/Requests/Audits/Statuserwartungen, Stocks
`contract_action=rate_limit` und Patched-Hostaktion `deny` bleiben unverändert.
Zwei echte RED-Regressionen durchlaufen tatsächliche Stock-Steuerung und
Snapshotreader mit unverändertem striktem Verifier; identische Testbytes
bestehen danach GREEN. Ein falscher 429-Block-Snapshot bleibt verweigert.
Diese zwei Quellprüfungen ergänzen die unveränderten 45 Methoden. Der Quellgraph
bleibt bei 125 Framework- plus 311 Parenteingaben über alle 14 Zeilen, mit
75 Defaultselektoren/98 Fällen und 13 Core- plus einer Offlinezeile. Kein
nativer/Cargo-/Retry- oder kanonischer Lauf gehört zu dieser Quellkorrektur;
historisches Patched-PASS qualifiziert ihre neue Quellrevision nicht.
Unabhängiger Root-Review, Checkpoint/kanonische Prüfung und ein separat
freigegebener Stock-Retry bleiben ausstehend. Vollständige Profilabnahme bleibt
0/10.




#### Ergebnisse der ursprünglichen Lighttpd-P1-YAMLs mit beiden physischen Compilern (2026-12-29)

Dieser datierte Ergebnisnachtrag schließt den oben beschriebenen nativen
Meilenstein mit zwei Fällen ab. Wiederverwendet werden unverändert
`deny_header_marker_403.yaml` und `deny_with_alternative_status.yaml`, mit
ursprünglichen Regeln, Requests, Headern, Erwartungen, Normalizern und Audit-
Regel-IDs `1100001` / `1100002`. Vier bestandene HTTP/1.1-Tupel führen diese
**2 Definitionen 8-mal** aus: **8 HTTP, 8 ursprüngliche native Transaktionen,
24 ursprüngliche Events, 8 normale P5-Cleanups und 0 Originanfragen**. Es kommt
kein Korrelationsrequestheader und kein HTTP-Readinessrequest hinzu.

Alle Zeilen verwenden externes lighttpd **1.4.85** und libModSecurity **3.0.19**.
Die physischen Compiler sind Rust **1.100.1 (20ddd0171 2026-11-25)** und
**1.90.0 (1159e78c4 2025-09-14)**. Zähler und PIDs gehören zum jeweiligen
gespeicherten Runtimebeleg; frühere fehlgeschlagene Versuche zählen nicht mit.

| ID | Route | Physisches Rust | Runtime Parent / Framework | HTTP / TX / Events / normales P5 / Origin | Bodybytes 403 / 429 | Native PID 403 / 429 |
| --- | --- | --- | --- | --- | --- | --- |
| P-S | patched | 1.100.1 | a25c0906 / 0ef8a501 | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 3763738 / 3764007 |
| S-S | stock | 1.100.1 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 4122931 / 4123046 |
| P-M | patched | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 158 / 174 | 435859 / 436113 |
| S-M | stock | 1.90.0 | aa461499 / d5027f5b | 2 / 2 / 6 / 2 / 0 | 0 / 0 | 684098 / 684190 |

`P-S` behält den historischen Parent
`a25c0906c2a6f3364c68b92a06cfd589e794a68e` / Framework
`0ef8a50196ae4429f529649d1ca7ee84160f97ec`. Die übrigen drei Runtimezeilen
binden Parent `aa461499b14e5b8c7e8fd3271985f55b9f864637` / Framework
`d5027f5b50d5215bb7958563667c3584e37ea74c`. Ihre gemeinsame Parent-Rustquelle
ist `8f7a86ff89853afa153a3ec6b0cbda1dcd2d2f5f7de03f77608a2d76ffbf8a13`;
`P-S` hat den nativen Framework-Quelldigest
`94c602513205a940d6938d186020a75f8b3f49dc309a1f9df31b8be928618096`, die
drei späteren Runtimeaufrufer binden dagegen
`9ecdb75afe8e872f88ef6c36f4e0f819c88dd210dd9ee502fb579555396b0d8d`.
Das Stable-Stock-ELF wurde physisch vor der Aufruferkorrektur am historischen
Paar mit denselben Rustbytes produziert; sein späterer Runtimebeleg behält die
eigene Aufrufer-/Quellidentität. Daraus entsteht keine neue Viererqualifikation
des aktuellen Main oder eines späteren Dokumentationscommits.

| ID | Gewähltes ELF SHA256 | Build-/Produktionsbeleg SHA256 | Unabhängiger Artefaktreview SHA256 |
| --- | --- | --- | --- |
| P-S | `1b155d7c6dd623bfc6cc84926f011b9c0bab0bfd21b3af0259b9a4aae50b4757` | `f726030c40177a0309924c31b4c8f18859fbf01196acba47f6f551177f54d4c7` | `81b5f69006c1f18af0b6f56531d1ffe8e9fcad784f75e3fa266f3cf1bb31db0c` |
| S-S | `5585359729bce8b8016452feac5032ae88fc20ef7f916d88cb7390d69a038b44` | `9bbe05930b040757f0bc6fa3e1a99c83eb03225dbcc70501922afc638cac2804` | `ee9a6df538782acf756863d81a1c232c6977ac6c76385902f6ed672a23577641` |
| P-M | `7e23b49ca180059d1bc51fd5e1dca58e771e5c22a16e61294c83923804c09011` | `68c13346aca8252c667b19c6c975fd0bd77070f0d0dc41bc70086dba405d9ff5` | `f351a36b6105668162ff225c16d66ed11541e862805c0212d9c0d9b70a59802d` |
| S-M | `fb7f834aba7b27bd65b48a417c1d080410d8f891f277109e755b805c84742e1a` | `eea0e4ac1a3604e236a675ca9ff13564640a9e2c4efba17ac356dfd4e140b515` | `0a1aa4abb2b0410bafef9d131e3de974075ae69c53ba8f84cfbe71dd7d6f3ed9` |

Die Patched-Buildbelege sind die tatsächlichen ABI-2-Buildreviews. `S-S`
bezeichnet den rein lesenden Metadatennachtrag zur ursprünglichen
Cargoproduktion; `S-M` bezeichnet das eine neue Stock-Produktionsergebnis. Ihre
unabhängigen Artefaktreviews sind getrennt vom unveränderten Stock-C-Hostreview
`4311a9dd704881736d671f39935db836c676fba28a96503746d4034e336cafbb`.
Alle gewählten SDK-Bibliotheken binden
`57ac2eae5b21603213cd853d141287410847b4e114e6fda3004bbba8671da298`.

| ID | Rawsummary SHA256 | Unabhängiger Rawreview SHA256 |
| --- | --- | --- |
| P-S | `4f6823842174b7f10ef2bf5af959c52ba18217fb1270a3c56df569ee53c3bb77` | `4a1a6b6eea0eafcdeb09a7b9dfd67972c3d4d404a53f9473599b76b38433a7cb` |
| S-S | `e4c94a82f3e127fcc643eaada3da7eef2a4406eb88a9fc024d47df921e547851` | `dd8feb74dc32220c09e3b95f053e77748fa9bf9448639266bebfe3456d618980` |
| P-M | `b33e46e2caab6dd0b9d81dea684626415310a936cde8373accf042b5966f10b5` | `7c7d62bef2a0a2f57ffb262bf3834975ea7147c5d21f4e666d308e8fc904bebd` |
| S-M | `b505e146d3e4f3714110db53eb3be540706e144868f273723c40836b8e6fecbf` | `46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2` |

Patched-Belege behalten die vollständigen **158 / 174 Byte** langen Bodys;
Stock behält beide vollständigen **0-Byte**-Bodys. Ursprüngliche Body-/Framing-/
Statusassertions, Auditmeldungen/Regel-IDs, exakt materialisierte Regeln und
native FNV-Ketten bestehen. Bei Stock gilt `lighttpd-1` nur innerhalb des
jeweils getrennten einmaligen Sidecarprozesses: ursprüngliche Methode/URI und
Fall über tatsächliche PID, Eventdatei, Receiptbindung und einzelnen
Schema-2-Snapshot zuordnen. Wiederholte IDs niemals über diese PIDs verbinden.

| ID | Ursprünglicher Status | Native Owner PID | Native TX | Einzelner Snapshot SHA256 |
| --- | --- | --- | --- | --- |
| S-S | 403 | 4122931 | `lighttpd-1` | `79b8583eb23a981ad24b0b36104bfb6ac13423bb18b77360509b5fb0f8f70098` |
| S-S | 429 | 4123046 | `lighttpd-1` | `269fc069eb253375f5a55f04d7a45f5601741050ddd98c2fbfddf83f6d4b5f3f` |
| S-M | 403 | 684098 | `lighttpd-1` | `9101fb5e0dca9e87b8e91530189402ae75662c41e67f920c90310a76d859a067` |
| S-M | 429 | 684190 | `lighttpd-1` | `7143b02c0df2e41c61ba7124e06253b8432301908f98b61602f7085a9c8485c5` |

Der Stock-403-Snapshot hat `engine_decision=block`, `contract_action=deny`; der
429-Snapshot hat `engine_decision=rate_limit`, `contract_action=rate_limit`.
Die nativen Patched-Hostaktionen bleiben für beide Originalstatus `deny`.

Das unabhängige Viereraggregat
`3cc61e107fa132a220827bb0278532db6fcaf292824e74583957696867ffc343`
verzeichnet **404 physische Vergleiche / 337 Dateien**, einschließlich aller
vier Rawmanifeste und vorhandenen Originalassertions-/FNV-/Audit-/Rules-/
Snapshotreader. Der primäre Stock-MSRV-Review
`46d76339540633cd8c18b0ab9c6adef47098ac9574a98eaef0bdc11cb3d6d4c2`
behält den Quellleseschluss **2026-12-29T11:45:54.904735Z**. Das Aggregat ist
ein rein lesender Review gespeicherter Austausche, kein weiterer nativer Lauf.

Die Stock-MSRV-Produktion dauerte **17.517s** mit **4** tatsächlichen Compile-
Zeilen. Die folgende öffentliche CLI führte beide unveränderten Cargo-
Pflichtaktionen aus: Service-`build --locked` und den exakten
`engine_lifecycle`-SDK-Identitätstest. Beide meldeten tatsächlich **0** neue
Compile-Zeilen. Die Patched-MSRV-Produktion behält **54** Compile-Zeilen /
**30.44s** Cargozeit; ihr späterer SDK-Pflichtguard kompilierte **1** Einheit und
bestand **1** Test bei **17** herausgefilterten Tests. Wiederverwendungszähler
sind beobachtete Logfakten, kein vorausgesetztes Cacheergebnis.

Die erhaltene Quellkorrektur bestand **47** gezielte Methoden und den
unabhängigen Quellreview
`83e8a76db784dadd821ea20091cbbf0ae2c1d4fb1e19cacdfd06edf73082f640`.
Ihr echter kanonischer PASS-Log ist
`e23d64d468c3936303d3c092bd1d4452b4ba1c6d2b48650d8a5b1e53ed924aee`
(**74.957s**); normale Komponentenveröffentlichung ist in
`a846edceaf8dfb774faaa5c2d9615287a2e2caf6cc13d27ed6a3824dbb64dfcd`
belegt. Diese Quell-/kanonischen/Veröffentlichungsprüfungen sind historisch
und werden durch diesen reinen Readernachtrag nicht wiederholt. Coverage bleibt
NOT_RUN ohne installiertes `coverage.py`; es gibt keine Prozentbehauptung.

Der ursprüngliche Snapshot-Erwartungs-FAIL, der private `nlink == 1`-STOP, der
erste MSRV-`PRIVATE_MONITOR_ABORT` durch das Readerrennen an der kurzlebigen
`.global-cache-journal` und private Readerpfad-/Schemafehler bleiben erhalten.
Die **684** partiellen Dateien liegen weiter im unveränderten Archiv
`f97feab5fca108bb7d80040a57fdd25b23f0faa7d953c3a5b5b9e30fc9652cd3`.
Kein Fehlerbeleg wird als PASS umbenannt; aus diesen Aufrufer-/Beobachterfehlern
wird kein C-/Rust-/SDK-Defekt abgeleitet.

Root schloss das native Fenster mit
`69e6d9ea0f5416564a3ece97301d77e6450e736f1e3f7c7c5f6793760df90697`: eigene
native/Host-/Cargo-/CLI-Prozesse und Sitzungen sind **0**, tatsächliche eigene
Ports sind weg und kein weiterer Lighttpd-Start ist eingeplant. Root übergab
die serielle Cargo-Home-Schreibberechtigung an Envoy. Nur einzelne Rawdateien
und gewählte Artefaktrecords sind eingefroren; **das vollständige Home und die
Targets bleiben unversiegelt**. Gespeicherte Live-Mappings qualifizieren nur
den belegten Ausführungskontext **UID0** und die jeweiligen PIDs, ohne Nonroot-
oder allgemeine Prozessisolationsbehauptung.

Alle **38** gespeicherten SDK-Bootstrapeingaben behalten ihre Hashes, unabhängige
Bootstrapreproduktion bleibt aber unbelegt. Das SDK mappt weiterhin System-
PCRE außerhalb seines vollständigen Präfixes; eine vollständige SDK-
Abhängigkeitshülle ist damit nicht belegt. Zu diesem Ergebnisnachtrag gehören
keine Code-, Guard-, Originalfall-, Defaultauswahl-, Inventar-/Archiv- oder
Revisionspinänderungen. Daraus folgen keine neue Whole-Main-, P2-, Thread-,
Reload-, Last- oder vollständige Profilqualifikation. **Vollständige
Profilabnahme bleibt 0/10**; die gesamte Migration bleibt unvollständig.


### Nachtrag zu Dokumentationslinks mit gepinntem Framework (2026-12-29)

Die tatsächliche Parent-CI an `7fb2b3da` lehnte einen lokalen Link auf den neuen Framework-Katalog ab, weil der aufgezeichnete Framework-Gitlink weiterhin `42f34b33` auswählt. Die vier Readerlinks nennen jetzt die unveränderliche, bereits veröffentlichte Framework-Quelle an `45026f1319eb6585a6207ce26cecb7d04bbba04c`. Der aufgezeichnete Gitlink und sämtliche Prüfungen bleiben unverändert. Die früheren 97 Quelltests, sechs Dokuziele und der kanonische PASS mit 83.096s bleiben an den Integrationscheckpoint `7fb2b3da` / `45026f13` gebunden; dieser Nachtrag ändert ausschließlich Dokumentationslinks.


### Finanzierter Envoy-Composite-gRPC-Pool, 2026-12-29

Diese datierte Fortsetzung erhält jedes vorherige CR-Byte und historische N=1-
Ergebnis unverändert. Der geprüfte Source-v3-Snapshot ist
`ec1e0982bb5618f1eecb3ceda6a8c4c096073167f888c85f91bf91798d651a59`,
auf Basis `e3f7becb7230a2779f449b011cd9de7c96fa1b6d` plus zehn deklarierter Quell-/
Testdateien. Dies ist ein privater Quellsnapshot, kein erfundener veröffentlichter
Featurecommit.

#### Implementierter Vertrag

Finanzierte Composite-gRPC-Pools erhalten konservative Pi/Ti/Ai/Bi-Summen und
weisen unfinanzierte aufgelöste Anzahlen vor dem Start ab. Erfolgreiche
Autorisierung und ihr Beobachter verwenden denselben tatsächlichen bereiten
Slot und dieselbe `mark_ready`-Generation. Kanonische Dezimalstrings
`pool_slot`/`pool_generation` begleiten den unveränderten opaken `lease` und den
numerischen Protobuf-`version`-Wert `1` in `envoy.filters.http.ext_authz`.
Der erste Beobachterframe bleibt innerhalb nachverfolgter Registrierung/globaler
IO-Reservierung und ursprünglicher/Idle-Deadline, bindet den Workeranteil und
wird einmal weitergeleitet. Weder Token-Besitzersuche/Retry/Broadcast noch eine
native Parent-TX wird eingeführt. Native Einmalübernahme-/TTL-/P5-Ownership bleibt
im Kind, getrennt von globalen/Worker-Drahtplätzen für Bodies/Frames; IO-Gewichte
messen keine nativen Heaps/RSS. Ausdrückliches N=1 und der Pfad ohne Workeranzahl
bleiben erhalten. HTTP-Pools bleiben abgewiesen. `auto` verwendet die tatsächliche
Finanzierungsprüfung der aufgelösten Anzahl; finanziertes auto>1 ist implementiert,
durch die N=2-Belege aber nicht runtimequalifiziert.

#### Beobachtete Validierung und erhaltene Fehler

- [x] Echtes Baseline-Guard-RED bleibt erhalten. Auch das spätere tatsächliche
  Protobuf-Value-Literal-Compile-FAIL `E0639` bleibt; bestehende APIs
  `crate::string_value` und `Struct::default` korrigieren die Konstruktion ohne
  Änderung an Routing/Ownership.
- [x] Green4 erhält 38 Rohbelege und drei exakte Stable-1.100.1-/SDK-3.0.19-Pool-
  PASSes: 8 ursprüngliche native TX, 39 unabhängig verifizierte FNV-Events,
  8 normale P5, sechs konkrete native Kind-PIDs. Unabhängiges Review: 0 Befunde.
- [x] Stable-Regression und Fortsetzung bestehen 36 verschiedene ausgewählte
  Tests: 18 Library, 10 Singleton, 8 Direct. Mit den drei neuen Poolfällen sind
  das 39 verschiedene gewählte Stable-Tests; keine vollständige Workspace-
  Behauptung folgt daraus.
- [x] Ausgewähltes Clippy `-D warnings` besteht in 73.970 s.
- [x] Physisches Rust 1.90.0 besteht dieselben 39 exakten gewählten Fälle auf
  Source-v3: 18 Library, 3 SDK-Pool, 10 Singleton und 8 Direct. Compile PASS in
  108.490 s (0 fresh/101 rebuilt); anschließendes Clippy `-D warnings` PASS
  in 80.626 s ohne Diagnose. Stable39 plus MSRV39 sind 78 Ausführungen derselben
  39 Definitionen; drei SDK-Poolfälle je Compiler bleiben von den 36
  Regressionsdefinitionen getrennt. Das folgende Result bindet nur Source-v3/
  ec1e0982 am E3-plus-zehn-Dateien-Snapshot, ohne erfundenen Featurecommit oder
  Proxyhost.
- [ ] Coverage ist **NOT_RUN**; kein Prozentwert wird behauptet. Neue physische
  Envoy-Proxyhost-, Last-/Mehrkern- und Vollprofilabnahme bleiben offen (0/10).

| Privater Beleg | SHA256 |
| --- | --- |
| `native-baseline-20261229/result.json` | `3da7d3d72aaee4452ce9c3bdc3fbc918b7556e9b96ae843bd5bcc6af71bc0599` |
| `green-run-3/result.json` | `a4e983ddb76c4b2b6df0b0729bd5e74d89acabb3c1cc7ccfd58e210f38b08d31` |
| `green-run-4/result.json` | `9139e03f77078dc4ef868f49cf6c096f15308293d2a47300ff1e886d4a4f85d5` |
| `green-run-4/raw-manifest.json` | `72c4abbfc19f38f7b00e5861b14a38fc277021c3b25647d377cd0619e740c4e1` |
| `native-result-review/result.json` | `72c6eddad611828427fef35aaa52a766db3d8f92c0cb8c62f404bb24a33410d1` |
| `stable-regression-1/result.json` | `25a0937a7d36e9b9071673c4f12acd441abb51367a1bb7b844be7cd28e3ab05f` |
| `stable-direct-continuation-1/result.json` | `6adef3c3d8b12e29cecb33a974654933601e452cd6eec6ab4393ac554bf59c67` |
| `stable-clippy-1/result.json` | `eec630e2e44ea8e335fe3ae4658fc0b83213f4a67459f2059ab2ce0bf61268f9` |
| Root-Result für physisches Rust 1.90.0, Source-v3 | `7be51b8c173122cf3073ff6991fdb21e866274bdcda5cc18fc56f8d05e0556ef` |

Native Kindidentitäten sind durch bestandene Fixture-Assertions für Exe/SDK/
Sockets und gespeicherte Start-/Cleanupmarker belegt. Der langsame Sampler ist
kein vollständiger OS-Census. Unabhängige `0500`-/nlink1-ELFkopien erhalten die
geprüften Images; das aktuelle MSRV-Target und Home bleiben nach der unten belegten
Stable-Freigabe unversiegelt.
Historische Envoy-1.40.2-Hostbelege behalten ihr Quellen-/Artefaktpaar und
qualifizieren diesen neuen Quellenstand nicht.

#### Finale Testrunner-, Artefakt- und Metadatenbindung

Der bestehende `ci/tools/run-rust-tests.sh` exportiert jetzt nur bei leerem
`${TMPDIR+x}` den bereits validierten `OUTPUT_ROOT` als `TMPDIR`; gesetzte
Callerwerte bleiben erhalten. `sh -n` besteht. ShellCheck hat vorher/nachher
nur dieselben zwei vorhandenen SC2016-Informationen, keine neue Diagnose;
kein uneingeschränkter ShellCheck-PASS und keine deaktivierte Warnung.

Die SDK-Tests liefen am Source-v3-Snapshot ohne initialisiertes Framework/MRTS.
Nach MSRV-/Clippy-Abschluss verschob Root den vorbereiteten Framework-Worktree
mit sechs unveränderten Metadatendateien in das tatsächliche Nestedlayout.
MRTS bleibt uninitialisiert. Vier Rustpfade sind lokal registriert:
320 Parent + 128 Framework, 14 Zeilen mit je 448 Referenzen. Dies ist
Metadatenintegration, keine zusätzliche Host-/Callerqualifikation.
Ohne `--product-contract` wählt die Legacy-CLI den C-Vertrag und scheitert im
Rustprodukt an 154 fehlenden von 234 alten Parentpfaden. Defaultbytes und
75/98 bleiben erhalten; die explizite Rust-Volladmission folgt nach Checkpoint.

Neun unabhängige `0500`-/nlink1-Kopien erhalten sieben Stable- und zwei MSRV-ELFs.
Root gab nur den eigenen neuen, unversiegelten Stable-Cargotarget nach geprüften
Kopien und einem vollständigen Manifest mit 2093 Einträgen frei; Beleg
`5e3fa7237e778c8ab056d644ad1309eafafd6da87a636c78d58ed22d65c7ff0e`.
MSRV-Target und Home bleiben unversiegelt. Retained-Test-ELFs benötigen zum
Replay den ursprünglichen `CARGO_BIN_EXE`-Pfad aus dem passenden Produktimage
und die gespeicherte SDK-Umgebung.

| Rust | Product ELF SHA256 | Pool-test ELF SHA256 |
| --- | --- | --- |
| 1.100.1 | `255ef711cf20e0ef931e2890413b23a52f17d0357e24d14d9859fab6675e82cf` | `9549bb9d5145e93395d63339a6d2c28d6aa07d710b45a0a007dbb04e533b00ac` |
| 1.90.0 | `c2d8c9bacbd4e24d1b228e1d37c9c2cecc210ac08b1bbeea7d46b0caf6753b27` | `bc6b2a3960be204aa73358d244e24a5accbbf67fc55068bba245394d32738564` |

Das MSRV-Rawmanifest `257ab4cb22e0e79e962777619e1430d53351899fe24defcd399526485e59ffae`
mit 285 physisch geprüften Belegen und Root-Artefaktbindung
`2b5b23635e93cbb983ac197c728e23e98b7a4c39ed79a27ead9fba9070285c99`
bleiben vom früheren Stable-Review getrennt. Docs, Commit und Source-Checkpoint
sind keine neue Envoy-Proxy- oder vollständige Profilabnahme; 0/10 bleiben offen.


### Begrenzte Envoy-Composite-gRPC/H1-Hostbelege (2026-12-29)

Das tatsächliche Runtime-Quellpaar ist Parent `028f61494071637d7862c1df55f1aebba7a83b51`
und Framework `dceec0249dc9c973864efd9d230f79a6c1435eea`, mit SDK 3.0.19,
Envoy 1.40.2 sowie physischem Rust 1.100.1 und 1.90.0. Je Compiler liefen die
beiden bestehenden öffentlichen CLIs mit ausdrücklich `engvoyext_proc` /
`ext_authz` / gRPC / `--engine-workers 2`, mit HTTP/1.1 TLS für Downstream
und Upstream.

| Auswahl je Compiler | HTTP | Pools | Native TX | Common-Ereignisse | P5-Cleanup |
| --- | ---: | ---: | ---: | ---: | --- |
| Native kontrollierte Szenarien | 17 | 6 | 16 | 69 | 15 normal + 1 erwartetes `transaction_error` / `error` |
| Zehn unveränderte Original-YAMLs | 10 | 10 | 10 | 32 | 10 normal |

Über beide Compiler: 54 HTTP-Prüfungen, 52 Native TX, 202 Common-Ereignisse,
50 normale P5-Cleanups und zwei erwartete Native-Limit-Fehlercleanups.
Die Host-Body-Aufnahmekohorte hat zwei HTTP-Beobachtungen, aber nur eine
Native TX. EOS-Flags behalten ihre tatsächlich beobachteten Werte je Transaktion.

Je Compiler wurden 32 konkrete Kinder beobachtet/konfiguriert; 20 führten
Transaktionen in Originaljournalen aus. Beide Kinder führten tatsächlich in
vier normalen Mehrrequest-Kohorten aus: `streaming-off` (8 HTTP),
`streaming-safe` (2), `streaming-strict` (2) und `buffered-off` (2).
Jedes Original-YAML startet einen neuen Pool; seine einzelne Transaktion
belegt nicht die Ausführung beider Kinder. Originaljournale bleiben getrennt,
jede TX gehört genau einem Kind mit ihrer originalen FNV-Kette. Quellen und
die gebundenen Artefaktmanifeste mit 32 Belegen blieben unverändert; der
Shutdown war ungezwungen und ließ keinen eigenen Prozess oder Port zurück.

Beide Compiler-Producer und beide öffentlichen CLI-Auswahlen bestanden.
Die unabhängigen Stable- und MSRV-Reviews ihrer jeweils 273 Rawdateien
bestanden ohne Findings. Native17 erhält tatsächliche Originalvalidator-/
Clientbeobachtungen ohne gespeicherte Raw-HTTP-Bodybytes. Die zehn Katalog-
Bodies und Audits wurden aus ihren Originaldateien erneut geprüft. Prüfungen
eigener Prozesse/Ports gelten für die aufgezeichneten Identitäten; sie sind
kein vollständiger OS-Census.

Die getrennte Quell-/SDK-Evidenz bleibt bei 39 Fällen je Compiler und beiden
Clippy-Prüfungen; der Caller bei Framework `dceec024` hat 23 Unitmethoden.
Apaches Komponentencheckpoint `3342d1bb8293c433705aaa6ebb01c840e0cebf7b`
enthält 49 Quellunit-Definitionen: V1 führte die vollständige Auswahl mit
48 Methoden aus; V2 führte danach 27 Apache-Methoden aus, während Shared22
bytegleich blieb und nicht erneut lief. Produktaufnahme, 17 Infrastruktur-
Methoden und echter Canonical dieses Checkpoints bestanden. Dessen früherer
Exit2 vor dem Checkpoint bleibt historisch. Der originale Apache-P3-Hostfall
bleibt `NOT_RUN` / `NO_GO`; erforderlicher Origin-Request und separate Readiness
wurden nicht neu ausgeführt.

Dies qualifiziert nur die aufgezeichnete ausdrückliche Auswahl mit zwei
Kindern über gRPC/H1. Die früheren reinen Quellenaussagen mit `NOT_RUN` und
offenem Checkpoint behalten ihren historischen Cutoff. Integrierte Main-
Quellen/Reader sind kein neuer Main-Hostlauf. Auto größer eins, HTTP-Pools,
H2/H3, Reload- und Lastabnahme bleiben offen; Main-/Vollprofilabnahme bleibt 0/10.

| Erhaltene Evidenz | SHA256 / status |
| --- | --- |
| Stable-Rawmanifest mit 273 Dateien | `5676d5b2207ca846313b97c1aaeda4997b246eab2e8aff64fe3011952cb1900e` |
| Unabhängiges Stable-Hostreview | `40ca509846fdc317b7cc423cb8491d73c5213ae526993584e7efe67ddc8529e0` |
| MSRV-Host-Producer-Ergebnis | `1ed1324880dc22f50e8e182201e418dbbf9a4269e0d7965c41c5cd8ac640e185` |
| MSRV-Rawmanifest mit 273 Dateien | `6f6d6b27df5515d0ceb64a73e5072abe6fd74b7b81e96f54ab6145e88a2202da` |
| Unabhängiges MSRV-Rawreview | `c13633fd53aed3c0f44fd0e16da4237fa5522aadd7692994dbd2e82c49393b4f` |
| Apache3342-Produktaufnahme-Log | `e2da4fb743347c9286b00f54a822c8d19ea2a8e2a457de111f6eb7f3fdf1eb06` |
| Apache3342-Canonical-Log | `3711a0f64871b1504684030d6bbecf462e362750c0d4364f28c27212aa209bab` |

Das unabhängige MSRV-Review bestätigte 116 PID-/Birth-Identitäten, 32 Gruppen und 50 anschließend geschlossene Ports. Zwei private Replayreader-Korrekturen (pauschales EOS und Renderer vor dem Start) bleiben getrennt vom tatsächlichen Native-PASS erhalten; sie zählen weder als Native-FAIL noch als neue Produkttests.


### Nachfolgender Apache-Original-P3-Abnahmestand, 2026-12-29

Das spätere Komponenten-Quellpaar028f6149/fe22adf1 bestand die echte
Rust-Produktaufnahme, 17 Infrastrukturmethoden und Canonical. Die gezielte
Proxy-Regression reproduzierte zuerst die ursprüngliche URI-Verdopplung;
danach bestanden alle28 Apache-Unitmethoden mit korrigierter Capture und
Rückreferenz. Original-YAML, Regeln, Erwartungen und alter404-Beleg bleiben.

Der zweite tatsächliche Prefork-/Stable-Lauf lieferte die verlangte
Client403 und genau einen ursprünglichen Backend-GET; die ursprünglichen
Fallassertions bestanden. Der öffentliche native Caller meldete weiterhin
**FAIL**: Das Accesslog zählt263 Bodybytes, die vollständig aufbewahrte
Clientantwort enthält239. Original-FNV-, Gruppierungs- und Fallprüfungen
bestanden im Replay; der strenge Host-/Client-Byteabgleich jedoch nicht.
Daraus folgt kein zusätzlicher Apache-Host-PASS und keine Vollabnahme. Beide
Fehlläufe und Targets bleiben erhalten, mit ungezwungenem Cleanup und ohne
eigenen Restprozess. Kein neuer Lauf und keine gelockerte Byteassertion
werden hieraus abgeleitet.


### HAProxy SPOP entfernt; HTX erhalten, 2026-12-29

Der Nutzer hat HAProxy SPOP/SPOA aus aktivem Produkt und Framework ausdrücklich
entfernt. Der Migrationsumfang sinkt von zehn auf neun Profile; die vollständige
Abnahme bleibt **0/9**. Frühere SPOP-Arbeit gilt dadurch nicht als abgeschlossen.
Historische quellengestützte Nachweise und alte Ergebnisse bleiben unverändert.

Parent entfernt die beiden SPOP-Binaries, deren Rust-Codec-/Agent-/Diagnosemodule
und die exklusiven bisherigen C-Agent-/Runtime-/Backend-/Konfigurations-/Testdateien.
Nativer HTX-Filter, Mapper, Binding und gemeinsame Core-/MRC1-Verträge bleiben.
Der HTX-Builder linkt nun immer die echte direkte Engine mit ausdrücklich
ausgewähltem nativem SDK; `--direct-engine` bleibt ein kompatibler Alias. Build-
und Smoke-Einstiege wählen diesen HTX-Pfad. C-/Rust-Registries enthalten neun
Profile: HTX behält id3, die entfernte id4 bleibt reserviert, spätere IDs bleiben
unverändert. Aktuelle EN/DE-Anleitungen beschreiben ausschließlich HTX; datierte
Stände sind ausdrücklich historisch. Abhängigkeiten und Root-Cargo.lock bleiben
unverändert.

Beobachtete Prüfungen mit physischem Rust1.100.1, offline/locked:

- Registry-Regression: echtes RED mit zwei Fehlschlägen, danach zwei bestandene
  Tests für neun Einträge, stabile IDs und Ablehnung von entferntem Namen/Adapter.
- Alle547 Core-Bibliothekstests bestehen. Der erste Lauf scheiterte bei acht
  Unix-Socket-Startprüfungen am überlangen Task-Temppfad;539/547 bleibt erhalten.
  Der Wiederholungslauf nutzt ein frisches kurzes privates externes Tempverzeichnis
  und verändert keine Produktprüfung.
- HAProxy-Standardbibliothek:3/3 Tests einschließlich beider echten nativen
  SDK-Lifecycle-Tests bestehen. Mock-Auswahl:3/3 bestehen. Strenges HAProxy-Clippy
  über alle Targets besteht.
- Cargo-Metadaten enthalten keine HAProxy-Binärtargets. Der erste HAProxy-Bau
  wurde an der erklärten Cachegrenze gestoppt; ein neuer bestandener Speicher-
  Preflight erlaubte die begrenzte Fortsetzung. Fehl-/Teilläufe zählen nicht als PASS.
- Formatierung geänderter Rust-Quellen, Python-Builder-Syntax/-Stil und Source-
  Verdrahtungsprüfungen bestehen. Diese Bibliotheks-/Quellprüfungen sind kein
  frischer nativer HTX-Hostbeleg.

Framework-Inventarremapping, aktuelle Quellaufnahme und getrennte Auslieferung
laufen an diesem Stand noch. Echter HTX-Host-Neubau/-Lauf, native Featuretests,
MSRV-Prüfung, breitere Protokoll-/Worker-/Betriebsabnahme und Current-Head-CI
bleiben eigene Anforderungen. Keine manuelle Scannerkampagne, Sicherheits-
vertiefung, Abhängigkeitsaktualisierung, Produktpinänderung, Gitlinkaktualisierung,
MRTS-Schreibaktion oder Merge gehört zu diesem Quellzwischenstand.


### HTX-only-Buildprüfung und erhaltener CI-Recoverytest, 2026-12-29

Die publizierte Parentf677-HTX-only-Komponente besteht nun einen echten frischen
Stock-HAProxy3.2.28-Build mit physischem Rust1.100.1 gegen unverändertes3.0.19-SDK.
Der Builder wurde bewusst ohne `--direct-engine` aufgerufen: Sein Receipt nennt
`native_engine_feature=true` und den echten ausgewählten SDK-Digest. Alle13
nativen HTX-/Engine-Featuretests sowie strenges Feature-Clippy über alle Targets
bestehen. Nur Development-/Test-Debugsymbole entfielen zur Cachebegrenzung;
Debugassertions, Überlaufprüfungen, Compilerwarnungen und Produktvalidierung
bleiben erhalten. Dies sind Build-/Bibliotheksbelege ohne neuen Host-HTTP-Beleg
oder MSRV-/Vollprofilabnahme. SHA256 des Buildreviews:
`40f65644756b2b070e91c1ab0dc7e4ed591f12baede48c5360fe42ae1386dc49`.

Main erhält zusätzlich die zuvor unabhängig geprüfte reine Envoy-Testkorrektur:
`composite_expired_pending_lease_cleans_original_state_and_recovers_capacity`
wartet auf nativen Owner-Abbau und freigegebene Kapazität innerhalb der bisherigen
Fünf-Sekunden-Frist. Nur ResourceExhausted wird bei Slotfreigabe erneut versucht;
jeder andere Fehler scheitert weiterhin. Original-TTL, Worker-/Kapazitätsgrenzen,
exakte Transaktions-/Cleanupassertions und Produktquellen bleiben unverändert.
Der alte Stable-CI-Fehler bleibt erhalten. Der vollständige lokale/CI-Lauf aller19
Methoden wartet auf frische Quell-/Budgetbindung; die Änderung zählt nicht als
Current-Head-Test-PASS. Parentf677-Host-/Buildbelege qualifizieren Mains zusätzliche
Envoy-Testquelle nicht. Bestehende CI-Gates gelten unabhängig weiterhin. Die
vollständige Migration bleibt0/9.

### Beobachteter HTX-Build und Originalfall-Stand nach SPOP-Entfernung

Der neue Stable-Build auf physischem Rust1.100.1 verwendet unverändertes
HAProxy3.2.28 und das vorhandene libModSecurity3.0.19-SDK. Der Builder wird
bewusst ohne `--direct-engine` aufgerufen: Die Buildprüfung verzeichnet das
native Enginefeature und die tatsächlichen SDK-, Host- und Rust-Staticlib-
Digests. Alle13 verbliebenen nativen Feature-Bibliothekstests und striktes
All-Target-Clippy bestehen. Das neu eingecheckte direkte HTX-Beispiel wird von
diesem Host erfolgreich geladen. Das belegt den verbliebenen standardmäßigen
Build-/Konfigurationspfad.

Ein getrenntes Entwicklungspaar mit unveränderten Quellen, Parent
`ee4b14d4cf24c88e77db7bf98bdde952d56c8255` und Framework
`6173eb194dd13cbad202819822109989d310e6a1`, besteht echte Quellaufnahme und
Canonical. Sein tatsächlicher Originalfall-Caller besteht anschließend beide
bestehenden P1-Fälle: Der Client erhält403 und429 mit den zugehörigen alten
Audit-Regel-IDs. Der erste Versuch endet vor dem Hoststart wegen einer fehlenden
SDK-Pfadvariablen; dieses fehlgeschlagene Ergebnis bleibt erhalten. Die
korrigierte Umgebung belegt SDK-Version3.0.19 durch den bestehenden Lifecycle-
Test und führt den bestehenden Caller ohne Änderung von Anfragen, Regeln oder
Erwartungen aus. Der Caller liefert0 nach25.459 Sekunden; die Nachprüfung von
Rohdaten, Quellen, Artefakten und Cleanup ist ein eigener Schritt. Das belegt
diese zwei Fälle und das genaue Quellpaar, keine vollständige HTX-Profilabnahme
oder Qualifikation des neuesten Main-Stands. Der geprüfte Builddigest lautet
`40f65644756b2b070e91c1ab0dc7e4ed591f12baede48c5360fe42ae1386dc49`.

Die verbliebenen14 gemischten Framework-Testmodule und Quellinventare sind
jetzt abgeglichen. Das portable Vertragsziel besteht29/29 Tests und erhält die
ausdrücklich nicht verfügbare HAProxy-Zelle des alten Fünf-Connector-Aggregats.
Default bleibt bei70 Ausführungen/92 Fällen; die echte direkte HTX-Konfiguration
ergänzt eine Rust-Produktquelle auf312 Parentpfade plus124 Frameworkbindungen,
436 Indizes. Offizielle Autoren/Archiv sowie17 Infrastruktur-/5 Setup-/9
Retirementtests bestehen. Die unabhängige finale Quellprüfung hat keine Befunde.
Die exakte aktuelle HTX-Actionergänzung erhält unveränderliche Actionanker und
Gates. Es gibt keine neuen pauschalen Skips oder übertragenen SPOP-Ergebnisse.
Vollständige Abnahme bleibt0/9; breitere Host-/MSRV-/Protokoll-/Betriebsarbeit
und unabhängige aktuelle CI-Gates bleiben offen.

Bei der Integration in den Rust-Branch erfasst die NGINX-Body-ready-Grenze jetzt
ihre Eintrittsphase vor der Callbackarbeit. Wird der synchrone Starting-Callback
durch Unwinding beendet, speichert er failed/status500/Ready am ursprünglichen
Requestkontext und überlässt die Finalisierung dem aufrufenden Access-Handler.
Die bestehende asynchrone Finalisierung und Bodyreader-Referenz-/Resume-Logik
bleiben erhalten. Kein Rustborrow überquert den Callback. Begrenztes Quellreview
und Rustfmt1.90-Fragmentprüfung bestehen; Kompilierung und reguläre CI am neuen
Stand sind bei diesem Commit noch offen. Es laufen weder Host-Fehlerinjektion
noch eine neue Sicherheitsbewertung. Vollständige Profilabnahme bleibt0/9.

Die freigegebene Rust-Integration übernimmt jetzt die normal gemergte
Updater-Route aus Parent628. Der Merge erhält ihre offizielle Master-/Rust-
Auswahl, unveränderliche Parent-SHA und ausschließlich frische Rust-
Veröffentlichung sowie das bereits vorhandene enge Produktions-Staging mit
sechs Pfaden und die Entfernung des Compiler-Guide-Aufrufs. Die gepaarten
CI-Anleitungen bewahren Rust-Build-/Test-/Belegabschnitte und ergänzen die
exakten Updater-Routen. Workflow-Actionlint/ShellCheck besteht. Rust-
Produktquellen bleiben identisch zu659f7956 mit bestandener Stable-/MSRV-CI;
der separate offizielle Framework-Pin-/Gitlinkwechsel bleibt offen. Retirierte
C-/Go-/SPOP-Quellen und Caller werden nicht wieder eingeführt. Vollständige
Abnahme bleibt0/9.
