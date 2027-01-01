# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch


## Lighttpd-Rust-Buildnachweis: Quellencheckpoint, 2027-01-01

Aktuell werden öffentlicher Rust-Hostreader/Vertrag/Dispatcher und ausdrücklich
bytegleicher Importadapter ergänzt.69Reader-/Lane- und23Importtests bestehen,
gemessene Zeilenabdeckung99,72%/99,32%; ursprüngliche47+11Methoden sowie Legacy-/
gemeinsame Prüfungen bleiben erhalten. Quellenabschluss359Parent+130Framework
=489, Core13+1offline und Default70/92; Produktionsgitlink/Pins/MRTS unverändert.
Getrennte native Rust1.90-Pakettests33/36 und All-Target-Clippy-Dwarnings bestehen.
Gemessener neuer Linkfb2ebc56/unabhängig61c7a33c belegt Host+zweiDSOs, keinen
Hoststart.

Tatsächlicher typisierter Produktimport bleibt offen: strikten Gesamt-
Rustquellenvertrag beibehalten. Altes Modul619c4a1d hat gleiche105Produktions-
quellen, der neue öffentliche Integrationstest gehört jedoch nicht zu seiner
historischen Gesamtquellenkennung (eda75f53). Frischer normaler Parent---lib-
Modulbuild benötigt einen finanzierten Target; tatsächlicher Produktionsabschluss
allein238,93MiB vor zusätzlichen Compiler-Zwischendaten. Nicht mit alter Prognose
176MiBTarget/208MiBPhase starten. Die verbrauchte39-Datei-Freigabe autorisiert
keine weitere Cachelöschung. Live-No-CRS-Herkunft sowie tatsächliche Originalfall-/
Host-/Profilabnahme bleiben offen. Vollabnahme0/9, volle Traefik-Funktion mit
externem API-Hold und ausschließlich lokale private C-Befunde bleiben erhalten.
Historische CI-Belege unten qualifizieren keinen späteren Quellenstand.


## Laufender NGINX-Qualifikationsstand, 31.12.2026

NGINX-Pufferung ist in zehn Rustdateien integriert. Der originale Framework-
P2/P3/P4-Adapter und vollständige vorherige Phasen-Eventketten sind integriert.
Der private 27-Test-Checkpoint und die Formatprüfung mit physischem 1.90 behalten
ihren Umfang.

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

## Neuester geprüfter Stand, 30.12.2026

Fünf unveränderte Apache-Framework-Originale bestehen jetzt über drei normale CLI-Läufe auf Parent `9ef44f6b` / Framework `7b048479`, physischem Rust `1.100.1`, Apache `2.4.72` Prefork/H1 und SDK `3.0.19`. Der erste Lauf umfasst Header403, alternativen429 und den26-Byte-P2-Body403-Fall. Buffered-P4 blockiert die27-Byte-Originalantwort200 vor Commit und gibt die24-Byte-Allow-Antwort genau einmal weiter.

Der tatsächliche Lauf dauert94,133Sekunden: fünf Originale plus drei Readiness-Transaktionen,36Events,8normaleP5-Cleanups und8Client-/Access-/Owner-Zuordnungen. Alle drei Läufe verwenden ABI `e66a15ee` und Modul `c3441547`. Vollständiges EOS und alle drei Precommit-Flags sind für P4 geprüft. Alle Hostgruppen/Backends/Projektionen sind beendet;23 unabhängig archivierte ausführbare/Projektartefakte behalten Hashes/Modi. Ergebnis `c2a3fb91` und unabhängiges Stored-Data-Review `0bb1b25c` bestehen. Der ursprüngliche Start-FAIL/STOP bleibt historisch erhalten und wird nicht umetikettiert.

Der Framework-Starthelfer erhält die bestehende8s-Frist, einen erfolgreichen Readiness-HTTP-Aufruf und unveränderte strenge Worker-/Reloadprüfungen. Vierzehn identische Regressionstests ergeben echtes RED und anschließend73-Test-GREEN; Ruff besteht. Der geprüfte Quellvertrag umfasst316Parent- und126Framework-Inputs in14vollständigen Zeilen; Quellzulassung `5429a1f6` besteht auf dem veröffentlichten9ef/7b-Entwicklungspaar. Der aufgezeichnete Produktionsgitlink bleibt unverändert. Framework7b besteht fünf gewöhnliche CI-Workflows; sein Sonar-Gate scheitert weiterhin. Parent9ef-CI besteht569Coretests mit tatsächlichem1.90.0 und1.101.0; die ursprüngliche Event-/JSON-C-Fixture wurde nach Qualifikation separat mit Framework5de8b419 retiriert.

Vollständige Profilabnahme bleibt0/9. Diese fünf Prefork/H1-Originale schließen weitere MPM-/MSRV-/Protokoll-/Lastanforderungen nicht. Die nächste private NGINX-Quellrevision behebt zwei beobachtete funktionale Entwurfsblocker: gültige Close-Statusweitergabe und ausstehende erzeugte Deny-Ausgabe. Vollständige Paket-/FFI- und NGINX-Hostqualifikation bleiben offen. Die gewählte volle Traefik-Native-UDS-Funktion/API-Zurückstellung und ausschließlich private lokale C-Befunde bleiben unverändert. Frühere Roh-/Quell-/Produktbelege erhalten; die vier teilweise freigegebenen Targets niemals wiederverwenden.

## Aktueller Rust-Migrationsstand, 2026-12-30

Das laufende Ziel ersetzt alle projekteigenen C/C++/Go-Implementierungen durch
gleichwertiges Rust und schließt die neun beibehaltenen Profile ab. Vollständige
Abnahme bleibt `0/9`; HAProxy SPOP/SPOA ist stillgelegt, HTX bleibt erhalten.
Normale Zwischencommits/Pushes, Draft-PRs und gewöhnliche Merges nach `rust` in
Parent/Framework sind autorisiert. Kein master-/Force-/History-Eingriff oder
MRTS-Schreibzugriff ist autorisiert. C-Befunde vertraulich und lokal halten;
keine vertiefte Sicherheitsarbeit beginnen.

Apaches begrenztes Stable-/Prefork-/H1-Ergebnis gehört zu Parent `ab813205` und
Framework `df38935a`: Native48/45TX/209Events/45normaleP5, Original-P3 zuzüglich
Readiness2TX/10Events/2normaleP5, Rust10 und Clippy PASS. Andere MPM-/Compiler-
und originale vollständige Body-P4-Anforderungen bleiben offen.

Die Rust-MTP1-Peer-Prüfung gehört zu Parent `02034754` / Framework `09af377d`,
SDK `3.0.19`, tatsächlichem Stable `1.100.1` und Rust `1.90.0`. Jeder Compiler
besteht Komponenten- und Produktservice-Lane, vier Rust-Tests und Fixture-
All-Target-Clippy mit `-D warnings`. Jede Lane hat4TX/16Events/4normaleP5;
der Service erhält13Frames/2erwarteteEOF-Fehler und getrennte Aufnahme-/Signal-
Kontrollen. Beide Gegenprüfungen gespeicherter Daten bestehen. Die originale
Go-Fixture ist im separaten Framework-Entwicklungsstand `fbe3aa8f` stillgelegt;
ihre genaue Referenz bleibt bei Framework
`09af377d`. Quellstilllegung und Dokumentationscommits sind von diesem Runtime-
Paar getrennt. Produktive Go-Middleware und echte Traefik-Hostabnahme bleiben offen.

Der Nutzer hat volle Traefik-Native-UDS-Funktion gewählt. Der private externe
Host-API-Vorschlag mit35 unausgeführten Regressionstestvektoren ist vorbereitet;
die Abnahme bleibt bis zur nötigen API und vollständigen Implementierung offen.
Keine Herabstufung auf ausschließlich gepuffertes Verhalten. Private NGINX-
Pufferung und lighttpd-Rust-Host-ABI sind noch nicht kompiliert oder hostgeprüft.

Gepufferte Apache-Ausgabe ist jetzt in diesem Migrationsworktree integriert. Die
exakten v4-Rustdateien bestehen den echten vollständigen Paketbuild,30Libtests
(einschließlich vier Transportstatus-Regressionen) und All-Target-Clippy mit
-D warnings auf physischem Rust1.100.1, Apache2.4.72 und externem SDK3.0.19.
Die private Quellqualifikation ist Parent473098e2/Framework2a906c39 plus
Patch6c498b96, Ergebnis0eea5b21; Modul334bb974 und TestELF8e8480a2. V3 bestand
Build/Tests, scheiterte aber an zwei APR-Listen-While-Diagnosen; v4 liest den
Listenanfang ausdrücklich neu, Tests und Warnungspolitik bleiben erhalten.
Diese Typ-/Link-/Unitprüfung ersetzt keine echte Buffered-Original-P4-, MPM-,
MSRV-, Last- oder Hostabnahme. Alle eigenen Prozesse sind beendet. Die beiden
Apache-READMEs beschreiben Opt-in-Direktiven und Grenzen.

Parent-Draft-PR635 zielt auf `rust`. Framework-PR345 hat bestandene gewöhnliche
Prüfungen, aber ein fehlgeschlagenes Sonar-Gate und bleibt offen; der zusätzliche
Apache-/MTP1-Retirement-/Archiv-/Autorstand `2a906c39` ist auf seinem separaten
Entwicklungsbranch hochgeladen. Sein nativer Peer-Nachweis behält die frühere
Quellenidentität `09af377d`. Parent473098e2 besteht Sonar und Rust-CI; drei andere
Abhängigkeits-/Workflowgates bleiben offen.
Aufgezeichnete Framework-Gitlinks/Pins im abhängigen Parent-PR unverändert halten;
nach separater Framework-Zusammenführung den offiziellen Update-submodules-
Workflow verwenden. Der unabhängige Policykonflikt im ursprünglichen Checkout
bleibt erhalten. Die lokale deutsche Entscheidungsübersicht und der Traefik-
API-Entwurf liegen dort im Hauptordner und werden getrennt von öffentlichen
Records gepflegt.

Der ungenutzte Parent-Treiber `tests/cargo-test.rs` mit eingebettetem C-Mock
ist bei7c0970a1 stillgelegt. Aktiver Rust-Mock/Aufrufer behalten den ursprünglichen
Stable-/MSRV-Nachweis mit zehn Tests. Der ausdrückliche Framework-Autor
--refresh-rust-membership besteht22echte RED/GREEN-Tests,93,617% gemessene
Zeilenabdeckung und funktionale Gegenprüfung. Die bisherige Bindung311Parent+
124Framework besteht auf473098e2/2a906c39, mit47fokussierten Tests und offiziellen
Autoren. Der leere Root-Testbereich ist entfernt; Zusatzquellen-/Verzeichnisguards
bleiben erhalten. Apache ergänzt jetzt genau drei Rustpfade:314Parent+124Framework,
14x438. Der offizielle Autor ist angewendet; neues committed Quellpaar und dessen
CI benötigen eigene abschließende Prüfungen. Standard70Selektoren/92Fälle sowie
13Core-+1Offline-Definition bleiben erhalten.

Das Rust-Gate `phase_release` ist integriert; passender C-Referenzheader und
Test sind nach dem tatsächlichen vollständigen Core-Check stillgelegt. Physisches
Rust `1.100.1` besteht All-Target-Build,561ungefilterte Librarytests (14neue
Gatetests) und All-Target-Clippy mit `-D warnings`, mit0fehlgeschlagenen/
ignorierten/gefilterten Tests. Ergebnis e0016876 und unabhängiger Datenreview
752ecfa8 behalten diesen Umfang. Frühere eigenständige16Tests auf
`1.100.1`/`1.90.0` bleiben getrennt; vollständige Core-MSRV- und Hostabnahme
des neuen Quellstands sind `NOT_RUN`. Kein ganzes Connectorprofil ist abgenommen.

Offizielle Default-/Rust-/Archivchecks bestehen für316Parent+124Framework-
Bindings,14x440; verfügbar sind9886Definitionen/744Quellen,87native Quellen.
Das sind Quell-/Katalogchecks; neues committetes Paar und CI benötigen ihre
eigene Zulassung. Der separat integrierte Framework-Original-P2/P4-Caller aus
drei Dateien besteht36Units und Ruff; der tatsächliche Apache-Original-P4-
Hostlauf bleibt `NOT_RUN`.

Vier neue reine Interventions-Testmethoden erhalten jetzt41alte Framework-
Vektoren; Produktion und zehn alte Tests bleiben gleich. Tatsächlicher Stable-
All-Target-Build,565ganze Coretests und Clippy bestehen. Der Supervisor bleibt
wegen der Zeitstempelprüfung einer bytegleichen Cargo-Depinfo insgesamt STOP;
unabhängiger Datenreview b56bc70c bestätigt die Codequalifikation. Parent-
CI52811779793 besteht jetzt mit beiden Compilern; der tatsächliche1.90.0-Job
besteht565Tests und alle vier neuen Methoden auf Mergecc421f38 mit bytegleicher
Intervention-Quelle. Framework9cdc6549 entfernt die einzelne C-Fixture samt
Rezept und ersetzt genau ihren alten Kompilier-/Ausführungsblock durch den
strikten Rust-Aufruf mit vier Namen; beide allgemeinen Make-Aufrufer bleiben.
Neun echte Shellblock-Stubtests bestehen nach Verhaltens-RED; tatsächliche
Git-Index-/Kataloggleichheit besteht nach Staging mit82Einheiten. Offizielle
Autoren, Archiv9895/744/86native und alle fünf Dokumentationschecks bestehen.
Der ganze alte Common-Pfad und neue echte Cargo-/Hostaufrufe bleiben NOT_RUN.
Framework-PR-Konsolidierung und genaue veröffentlichte Paarzulassung folgen;
Gitlink42 bleibt unverändert.

Der nächste Event-/JSON-Quellschritt erhält36Original-C-Assertions in vier
eingefrorenen Rust-Methoden. Angefordertes Protokoll wird als rohe Bytes geborgt;
Validierung, NUL-/Escapegrenzen und Hashposition bleiben. Quelle d0325eaa und
1.90-Formatchecks bestehen; tatsächliche Kompilierung/Tests bleiben an diesem
Checkpoint NOT_RUN. C-Fixture/-Aufrufer bleiben. Vorbereitung ist keine Abnahme.

## Historischer SPOP-Entfernungsumfang, 2026-12-29

Der Nutzer hat HAProxy SPOP/SPOA ausdrücklich entfernt. Die aktuelle Migration
umfasst neun Profile mit erhaltenem HAProxy HTX; vollständige Profilabnahme
bleibt 0/9. Aktiven SPOP-Code, Werkzeuge, Selektoren und Anleitungen in Parent
und Framework entfernen. Gemeinsam genutztes HTX-/Core-/MRC1-Verhalten und alle
anderen Profilanforderungen erhalten. Die folgenden datierten Integrationsstände
beschreiben frühere Quellenstände; ihre SPOP-Befehle und ihr Zehn-Profil-Umfang
sind historisch und gelten weder als aktuelle Einstiegspunkte noch als HTX-
Nachweise. Die Entfernungsprüfung steht im bestehenden Rust-Migrations-Change-Record.

## Historischer Befugnisstand, 2026-12-27

Integrationsstand27.12.2026 UTC. Vollständige Migration des projekteigenen C/C++/Go-Codes
auf Rust über alle zehn Profile und das separate Framework. **Gesamtziel offen.**
Externe libModSecurity bleibt unverändert und ausschließlich über modsecurity-rs
angebunden. Referenzen erst nach vollständiger passender Abnahme entfernen.
Normale Zwischencommits/Pushes und Entwurfs-PRs mit Ziel rust sind autorisiert,
einschließlich der Integration der aktuellen `rust`-Basis in bestehende PR-
Branches. Kein PR-Merge in master, Force-Push oder master-Eingriff. C-Befunde gehören nur in die
ignorierte lokale0600-Datei. Lokales Sonar ist ausgenommen, unabhängige CI bleibt.
Die eingehende `rust`-Basis wählt Go1.27.5 und einen bisherigen HAProxy-Overlay
3.2.28 und ergänzt Request-Hold-, Phase-Release- und NGINX-Upstream-Änderungen.
Jedes anwendbare Verhalten vor einer Paritätsaussage auf Rust-Pfaden portieren
oder nachweisen. Vollständige Profilabnahme bleibt0/10. Die datierten Stände
unten gehören zu ihren aufgezeichneten Quellpaaren; keiner qualifiziert allein
den laufend integrierten Head.

## Parallele Worker-Fixture-Identität, 2026-12-24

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

## Nativer NGINX-TLS-HTTP/2-Stand, 2026-12-24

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

## NGINX-Kompatibilitätsstand, 2026-12-24 (historisches Quellpaar)

Das exakte veröffentlichte Paar Parent6272f71b/Framework81c5dce5 besteht nun
aktuelle offizielle Stock-NGINX1.31.11 Mainline und1.30.9 Stable mit beiden echten
Compilern. Stock-Builds1515/1516 erhalten519/504 ursprüngliche Quelldateien und
exakte offizielle Assetprüfwerte. Vier strikte Clippy- und vier bestehende
Dreitest-Modulprüfungen bestehen; Compilerbelege/ELF-Producer bestätigen
Rust1.90.0/Stable1.100.1. Echte Native1527–1530 und unabhängiges1531 bestehen108
HTTP/104 nativeTX/492 Originalereignisse. Alle16 anfänglichen/neu geladenen Worker
haben Kernel-UID/GID65534 und ursprüngliche native Transaktions-IDs; tatsächliche
SDK3.0.19-/Modul-Mappings, frischer Root-Master-/Pfad-Preflight im Startkontext,
P1–P4/Default/Off/Safe/Strict, Keepalive, asynchroner Dateibody, interner Redirect,
12 parallele Requests, Reload und normales Cleanup bestehen.

Der Runner prüft Client-Bytes live, Belege behalten aber Längen/Status/Verkürzung
statt Rohbodies oder Body-Hashes. Unabhängige Prüfung kontrolliert gespeicherte
Beobachtungen und kann Rohbytes nicht erneut lesen. Strict-Client-Verkürzung ist
beobachtet, sein eigener Transport-Abortevent nicht. H2/H3, vollständige C-Parität,
alte Produktfallabdeckung, Konfigurations-/Fehler-/Fuzz-/Mutations-/Last-/
Ressourcen-/Profilabnahme bleiben offen. Neue Läufe verwenden die bestehende
NGINX-Fixture, nicht den gesamten archivierten YAML-Korpus.

Der aktuelle reine Dokumentationsnachtrag besitzt acht bisherige Parent- und
vier Framework-EN/DE-Dateien. Rust-/Cargo209 Dateien/Quellebc36454f/160 gewählte
Pakete und Framework-Runtimeb9e1cd70 bleiben unverändert; kanonisches Versionstupel
und geschützte Gitlink-/MRTS-Pins bleiben gleich. Beide Stock-Host-/Quell-/Buildbäume
und alle vier geprüften nginx-current-ABI-Targets erhalten und niemals neu
kompilieren. Spätere Dokumentations-Heads samt CI bleiben vom exakten6272/81-
Runtime-Paar getrennt. Beide DraftPR580/307 behalten Profilchecklisten; volle
Abnahme0/10. Früherer SDK-/Worker-Stand unten behält eigene Quell-/Artefakthistorie.

## Veröffentlichter Stand und geprüfte Quellen, 2026-12-24 (historisches Quellpaar)

Die veröffentlichte Worker-Basis Parenta7bef1f6/Framework61c86424 hat erfolgreiche
exakte Head-Parent-CI51498605445 (Stable/MSRV) und Framework-test-common51499949956/
lint51499950021. Echte veröffentlichte Paarläufe1432–1436 bestehen unabhängig50
HTTP/50 nativeTX/192 Originalereignisse,60 konfigurierte Kinder/38 mit nativen
Transaktionen und20 Ausführungen zehn unveränderter alter YAML-Definitionen.
Parent-Rustbc36454f bleibt die805-Test-Quelle (1404/1409); alle160 gewählten
Paketidentitäten und209 Rust-/Cargo-Dateien bleiben bei diesem Dokuschritt gleich.

Framework81c5dce5 ist separat im bestehenden DraftPR307, Basis rust, committed/gepusht.
Seine neue ausdrückliche Rust-/Wasm-SDK-Test-Fixture/Lane ist an eingefrorenem
Frameworkb9e1cd70,82-Datei-Snapshotf156aff8 quellgeprüft. Beide Compiler bestehen
striktes Fixture-Clippy,25 neue Schutztests und eigenständige130-Test-CI-Auswahl.
Echtes Traefik3.8.3/SDK1.2.0 plus unabhängige1491/1492 bestehen40 HTTP/64 ausgehende
Callbacks/16 erwartete Peerfehler-Kontrollen, null native Transaktionen/Ereignisse.
Private ursprüngliche1474–1476 bleiben getrennt. Unix-/TCP-Kernel-/FD-Identität,
exaktes Binär-/Framing-/First-Prefix-Verhalten,500ms absolute Frist und begrenzte
Request-Threads/normales Host-Cleanup sind geprüft. Der gewählte Host puffert die
ganze Antwort vor seinem bodylesenden Callback; ungepufferter Modus liest bewusst
keinen Antwortbody. Rust-Native-/MSE1-Middleware und Antwortbeobachter, Go-Ersatz,
gestreamte P3/P4/Late-Actions und physischer nativer Abschluss bleiben offen.

Envoy-Regression der neuen Framework-Quelle1490/1494/1497/1498 plus unabhängiges1499
bestehen50/50/192 und dieselben ursprünglichen zehn Definitionen mit beiden Compilern.
MSRV1493 bleibt tatsächlicher Host-Nachrichten-Timeout504 statt erwartetem403;
vollständiges unverändertes serielles1497 besteht ohne bewiesene Ursache oder
gelockerte Frist/Assertion. Bisherige1399,51498307101/1424 und weitere Fehler
bleiben aufbewahrt. Neue Belege binden ihre eingefrorene Quelle vor Veröffentlichung;
passender veröffentlichter Byteinhalt macht daraus kein neues exaktes Head-Runtime-Paar.
Neue Framework81-Head-CI-test-common51521434516/lint51521434403 wird getrennt geprüft.

Native Messung1444–1455 qualifiziert unabhängig4200 erfolgreiche HTTP/nativeTX/
21000 Originalereignisse aus sieben bestandenen Zeilen. Stable1/2/4/8 undMSRV2/4/8
laufen je3x200 Requests; MSRV1 scheitert mit191 HTTP200/sieben504/zwei500 und lässt
weitere400 aus. Weder gültige MSRV1-Basis noch allgemeiner CPU-Gewinn oder native
Speicherobergrenze folgt. Der bestehende Change Record nennt p50/p95/p99/CPU/RSS/PSS
und Grenzen.9424 verfügbare Framework-Definitionen/740 Quellen sind keine ausgeführte
WAF-Abdeckung;80 Standardselektoren/100 Fälle bleiben gleich.

Beide gepflegten DraftPR580/307 behalten zehn ausdrückliche Profilchecklisten,
geprüfte Teilschritte, CI-Links, aufbewahrte Fehler und Restarbeit; volle Abnahme0/10.
Das frühere geprüfte HTTP-Paar mit fünf Varianten unten bleibt getrennt. Alte
aufgezeichnete Pin-Integration erwartet weiter einen entfernten Parent-Workflow;
lokales Gesamtlint mit kanonischer Quell-Output-Wurzel bleibt durch automatische
Freigabeprüfung blockiert und wird weder wiederholt noch umgangen. Ursprüngliche
Host-/Protokoll-/Konfigurations-/Versions-/Fehler-/Fuzz-/Mutations-/Last-/Worker-/
Native-Speicher-/Reload-/Hard-Hang-/Referenzablösung bleibt Pflicht. Geschützter
Gitlink/Pins/MRTS und lokale C-Befunde bleiben unverändert.

## Zuletzt vollständig geprüfter HTTP-Stand mit fünf Varianten, 2026-12-23

Parent 2d4489f585c7bb8f515b62eacb10cba8aa3dd58b und Framework
f4faafaecd294fdf37e20f1904a06ce740d705ac sind in Draft PR #580/#307 mit Ziel rust
veröffentlicht und ungemergt. Exakte Parent-CI test-rust 51454976493 (Stable/MSRV)
und Framework-CI lint 51454898883/test-common 51454898951 bestehen. Live-Heads vor
Nutzung prüfen: Ein späterer reiner Dokumentationscommit ändert diesen festen
Laufzeitnachweis nicht und belegt keinen frischen Produktcodelauf.

Alle 20 frischen veröffentlichten Envoy 1.40.2/libModSecurity 3.0.19-Hostläufe1293–1312
und unabhängiges 1313 bestehen:294 HTTP/286 native TX/1060 Originalereignisse.
Fünf Einstiegs-/Transportvarianten laufen jeweils auf Stable 1.100.1 und
tatsächlichem Rust 1.90; dieselben zehn unveränderten ursprünglichen YAML-Definitionen
laufen 100-mal, keine 100 eindeutigen Definitionen. Tatsächliche Artefakte/SDK/Live-
Mappings, Quell-/Input-/Erwartungsidentitäten, Originalevents/Audits, Clientbodies,
Host-/Origin-Abschluss und vollständiges ungezwungenes Cleanup sind geprüft.
Veröffentlichtes Rust 68b99fd520707530089b6017a5e09a73b5ec5790507c677cda81a0f04d824286
und Framework c8907df934ff44ff5627547c334ea309412cad9a765326179448ada99387f1b5
binden den Nachweis. Das Hilfs-Rust 280517549d347062094456b1691f2e28909cac27321b1a19ac01a399ba72f6a0
unterscheidet sich nur, weil die ältere Gitbasis noch das entfernte engine.rs
auflistet;1290 prüft byteidentische tatsächliche Rustquellen/Manifeste/Lockdatei.
Sein272-Datei-Snapshot, drei ältere Hostgenerationen und alle Nicht-PASS bleiben.
Finales Gesamtworkspace1257/1258 besteht je787 (769 Workspace/Docs+18 Mocks),
null übersprungen, alle Targets, sieben finale SDK-Loader, strenge Docs/Clippy/
fmt/Guardprüfungen.

Ausdrückliches privates HTTP nutzt ursprünglichen nativen Besitzer und
verpflichtenden gRPC-Response-Observer, festen reservierten Hostkontext,
Linux-UID/GID, eigenen 0700/0600-UDS-Lebenszyklus und bewachtes Lease-Schreiben.
Natives 500–504 nutzt eine blockierende 403-Hülle mit geprüfter Observer-
Wiederherstellung; Protokollfehler vor Zulassung bleiben operative 503.
gRPC behält seine eigene Metadatendarstellung. Keine nativen Handles wechseln Threads.

Kanonisches lokales Framework-Lint bleibt durch automatische Freigabe BLOCKIERT,
weil der unveränderte Berichtsleser OUTPUT_ROOT gleich Quellbesitzer verlangt.
Ohne ausdrückliche Freigabe weder jene Auswahl wiederholen noch indirekt umgehen.
Sicheres externes Gesamt1283 besteht 771 Tests / 19 Gruppen und endet dann mit 2 am
bestehenden Berichtseigentümer-Vertrag; kein Gesamt-PASS. Unveränderte GitHub-
Lint/test-common-CI desselben veröffentlichten Frameworks ist gesondert SUCCESS.
Früheres1250-Katalog503,1246/1247 mit143 wegen gemeinsamer Ausgabe abgebrochen
und andere Nicht-PASS bleiben im Change Record; unveränderte finale isolierte
und veröffentlichte Katalogläufe bestehen. Keine Frist, Assertion, Workflow-
oder Pfadeigentümerregel wurde abgeschwächt.

## Envoy-Bibliotheken/offizielles SDK und nächste Arbeit

[ADR-006](decisions/ADR-006-rust-library-selection.de.md) hält alle 14 exakten
geforderten Kandidaten mit aktuellen Registry-/Archiv-/API-/Lizenz-/MSRV-/
Abhängigkeits-/Wartungsbelegen und Entscheidungen für aktuelle Aufrufer fest.
Fehlender/nicht verfügbarer Lizenztext, ungebaute Kandidaten und leere
exakte OSV-Versionsabfrage bleiben begrenzte Nachweise. Ausgewähltes
envoy-types 0.8.0 erhalten; das historische archivierte SDK ist ein anderes
Paket als offizielles envoy-proxy-dynamic-modules-rust-sdk 0.1.0.
MSRV 1.93/1.94-Kandidaten passen nicht zu 1.90.

Offizieller SDK-Tag v1.40.2 verweist auf die tatsächliche Envoy-Quellrevision
b2d89e0ae53916f28770771fbdd49c5c99c5c5a2. Alle 37 Quell-/Lizenz-/Symlink-Einträge
sind gegen Git-Blobs geprüft. Unveränderte Default-Feature-Bibliotheksprüfungen
1318/1319 bestehen auf tatsächlichem Stable 1.100.1 und Rust 1.90 mit identischer
privater 37-Paket-Lockdatei, Warnungen als Fehler und getrennten Targets.
Frisches RustSec 1320 weist Warnungen ohne Ausnahmen ab und besteht;
Graph-/Quell-/Lockprüfung 1321 besteht. Produkt-Cargo.lock/alle 159 Paketidentitäten
bleiben unverändert. Diese Prüfungen belegen SDK-Kompilierung; zusätzliche ABI-/Ladenachweise des Beispiels folgen unten.

Die zusätzliche native SDK-Untersuchung ist jetzt unabhängig geprüft: unverändertes offizielles response_mutation-Rust besteht Build/Exporte 1330/1331, aktueller 33Paket-Audit 1332 ohne Ausnahmen mit Warnungen als Fehler besteht, echte Envoy-Läufe1333/1334 bestehen je 8 HTTP / 3Startablehnungen und unabhängiges 1335 bestätigt 16 HTTP / 6Ablehnungen mit exakter Quell-/SDK-/Compiler-/Artefakt-/Live-Mapping-Bindung, ursprünglichen Client-/Origin-/Accessbytes und vollständigem ungezwungenem Cleanup. Ursprüngliches Rust-SHA 001d0645be8f0099af5ec2cf10777238fc3bc267f7900bf64c4c5a0a1f3d82f4 bleibt unverändert. Das SDK 726d7acb73934085cbbccc83ea47fdd78b583d7e des heruntergeladenen Manifests wird ausdrücklich nur in einem separaten tasklokalen Buildadapter durch gewähltes b2d89e0ae53916f28770771fbdd49c5c99c5c5a2 ersetzt. Adapter-Lock 59a4e07aad3aff0365f7dbe86d919f60ced0602cb55a241de523bdbb56b6d52a bleibt getrennt von SDK 37-Paket- und Produkt 159-Paket-Lockdateien.

Das ist ein vertrauenswürdiges kontrolliertes Loopback-HTTP/1-SDK-Beispiel mit null nativen WAF-Transaktionen und ohne libModSecurity-Mapping. Nur tatsächliche Responseheader-/Body-Callbacks sind beobachtet; keine Behauptung über ursprüngliches Core P1-P5, nativen WAF, Hard-Hang, Mehrkern, TLS/H2/H3 oder Produktion. Der ursprüngliche Benutzerauftrag verlangt eine zusätzliche native Moduluntersuchung; einen vollständigen nativen WAF nicht stillschweigend als neuen Pflichtblocker hinzufügen. Das wäre optionale weitere Arbeit mit eigenem Vertrag. Externe gRPC-Produktionsziele erhalten. Verbindliche nächste Produktarbeit sind gemeinsame native Worker/Broker/Mehrkern/Hard-Hang sowie übrige bestehende Profilabnahme, vollständiger anwendbarer Altkatalog/C-Differenz/Konfiguration/Protokoll/Version/Fehler/Fuzz/Mutation/Last/Referenzablösung. Volle Abnahme bleibt 0/10.

Der Benutzer verlangt gepflegte Connector-Checklisten in beiden Entwurfs-PRs.
Nach Meilensteinen private migration-progress.json und Renderer aktualisieren,
dann beide Beschreibungen ändern und zurücklesen. Aktuelle Liefer-Heads/CI bleiben
getrennt vom exakt laufzeitqualifizierten Produktpaar und Quellnachweisen.
Bedingungen der Referenzablösung erhalten; dieser Dokumentationsstand ist kein
Abschluss der Gesamtmigration.

## Native Envoy-Prozess-Worker, 2026-12-24

[ADR-007](decisions/ADR-007-parallel-processing.de.md) dokumentiert den ausdrücklich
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

[ADR-006](decisions/ADR-006-rust-library-selection.de.md) hält alle neun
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

## Checkouts und Lieferung

Originalcheckout bleibt mit Benutzeränderungen auf rust. Isolierter Worktree:
`/var/tmp/codex/ModSecurity-conector/worktrees/rust-migration-20261222`, Branch
`codex/rust-migration-20261222`, Rewrite-Basis
`27fc0e59ffa14042a0fc8eac0930459797af3252`.
[Parent-Entwurfs-PR580](https://github.com/Easton97-Jens/ModSecurity-conector/pull/580)
hat Ziel rust. Früherer Parentfd6f17ed (nativer Rust-HAProxy-Response-Observer) hat grüne
Exact-Head-Stable-/MSRV-CI test-rust51293198179. Frameworkb07ae5d1 hat grüne
test-common51297400141/lint51297400239. Frische echte Host-Läufe Stable797/MSRV798
qualifizieren jenes veröffentlichte Response-Paar; der direkte HTX-Stand folgt unten.
Tatsächliche Git-/PR-Heads und privaten Lieferledger vor Fortsetzung abgleichen.

Framework ist ein eigenes Repository unter modules/ModSecurity-test-Framework,
Branch codex/rust-workspace-support-20261222, Basis
`1fdfcf412bb6bbedf88e423876d75ff4a1e1e5a3`.
[Framework-Entwurfs-PR307](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/307)
hat ebenfalls Ziel rust. Stand5f9bc337: test-common51252105248 und volles
lint51252105256 bestanden. Veröffentlichte Parenta78/FW5f9-stock-lighttpd1.4.85-
Läufe mit Stable667 und echtem Rust1.90-MSRV668 bestehen jeweils22 HTTP-Fälle/
22 Transaktionen/112 ursprüngliche Events mit unabhängiger Common-Integrität
und vollständiger Prozessbereinigung. Das ist normale Loopback-Host-
Interoperabilität, nicht das geschützte Stock-Attestierungsprofil.
Historische veröffentlichte Parent0e/FW8eb Envoy1.40.2-TLS/H1-
Läufe mit Stable574 und echtem Rust1.90-MSRV575 bestehen jeweils15 HTTP-Fälle/
15 Transaktionen/64 ursprüngliche Events mit unabhängiger Event-Integrität und
vollständigem Prozess-/Schlüssel-Cleanup. Strict/natives Reject belegen nach
ersten Client-Bytes unvollständiges HTTP-Framing; die volle Fixture-Nutzlast
kann schon angekommen sein. Das belegt weder Zurückhalten der Nutzlast noch
physischen TCP-Reset. Volle Protokoll-/C-Differential-/Lastparität bleibt
erforderlich. Framework-Quelle ddb6e507 und Root-Rust-Quelle90ff51eb bezeichnen
dieses historische Envoy-Paar. Aktuelle stock-Rust-Quelle24ad8222 und
Framework34820453 bezeichnen das separat qualifizierte Lighttpd-Paar.
Parent-Gitlink und Revisionspins bleiben gleich; schmutziges Submodul nicht
stagen. Spätere Einbindung ausschließlich über Update-submodules. MRTS bleibt
uninitialisiert und schreibgeschützt. Zielbranch-Abgleich bleibt vor Integration
nötig; Veröffentlichung erteilt keine Merge-Befugnis.

## HAProxy mit gemeinsamer Runtime und SPOP/MRC1

Der tatsächliche Eintrag `haproxy_modsecurity_spoa` nutzt kanonisches
haproxy-spoe-spop, gemeinsame Runtime/NativeOps-P1/P2 und private MRC1-v3-P3/P4
auf dem ursprünglichen nativen Kontext. Siehe die [HAProxy-Anleitung](../modsecurity-connectors/haproxy/README.de.md).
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

Reine Request-Diagnose bleibt separat. Reine native HTX-Engine-Verarbeitung und
vollständige Host-/C-Peer-Prüfung,
volle Betriebs-CLI-/
Standard-/Worker-Kompatibilität, Multicore/Isolation hängender nativer Aufrufe
und volle Protokoll-/Konfigurations-/Differential-/Fehler-/Fuzz-/Mutations-/Last-/
Reload-Abnahme bleiben Pflicht. Keine C-/Go-Referenz, Framework-Quelle/Gitlink/
Pins oder MRTS werden in diesem Inkrement geändert.

## Stock-lighttpd-Stand mit Streaming-Transport

Der echte Rust-Einstieg verbindet jetzt die bestehende gemeinsame Runtime mit
kanonischer CLI, privatem Spool/Wiedergabe, begrenztem rohem HTTP/1.1-I/O,
beobachteten Response-Schreibvorgängen und Receipts aus finalen Live-Snapshots.
Der [Crate-Leitfaden](../modsecurity-connectors/lighttpd/README.de.md) beschreibt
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
Eventverkettung und Cleanup-Anzahl. Die später veröffentlichte Framework8eb-
Host-Lane prüft zusätzlich ursprüngliche Event-Integrität und begrenztes echtes
Envoy-TLS/H1-Verhalten. Voller C-Eventvergleich sowie umfassende Host-/
Protokollparität bleiben erforderlich.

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

Veröffentlichtes Envoy-Parent0e5b33b0 test-rust51211861833 und Framework8eb98e66
test-common51223268189/volles lint51223268246 bestanden. Echte Stable-/MSRV-
TLS/H1-Nachweise des veröffentlichten Paars stehen oben. Parent-/Framework-
Entwurfs-PRs bleiben580/307 mit Ziel rust. Parent-Gitlink/Revisionspins und
MRTS bleiben unverändert. Volle Envoy-Host-/physische
Aktions-, Konfigurations-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastparität,
Mehrkern-/harte native Unterbrechung und alle übrigen Profile bleiben
erforderlich. Die Gesamtmigration ist offen.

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

## Rust-Implementierungsstand vor der Integration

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
  sind implementiert. Traefik-MTP1 liefert ein echtes besitzergetriebenes privates
  TrustedBinding mit128 Sitzungen,1s I/O,5s TTL, Peer-Prüfung und ausschließlich
  abfragegesteuerter Bestätigung des Original-Handles. Echte Go-Peer-Interoperabilität
  über Framework814fd954 bestand auf Stable/echtem MSRV. Dieses Inkrement ergänzt
  echten begrenzten asynchronen Ein-Besitzer-Controller/CLI und Drei-Prozess-
  Service-/Lifecycle-Receipts. Vollständige Startup-/Config-/C-Parität, Host-
  Übernahme, CPU-Worker und Fehler-/Differentialabnahme bleiben offen.
  Sechs Service-ELFs sind kein All-Host-PASS; Traefik-Go bleibt vorhanden.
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
  P1 beginnt wie der Referenzpfad in Fixups. Directory/Location mergt nun im Master
  vorbereitete Fragmente. Worker/Event und dynamisches .htaccess bleiben
  ausdrücklich abgewiesen. Vollständige Parität offen.
- Apache-SDK: unverändertes offizielles httpd 2.4.72, APR 1.7.6, APR-util 1.6.6,
  PCRE2 10.50 und Expat 2.11.0, vor externem Build digestgeprüft (248).
  Rein transportbezogene Host-Ausgänge erhalten ausdrücklich Status0; ein
  vorbereiteter Status beweist keine übertragene Statuszeile.
- Core kann ein validiertes, vorab geöffnetes Event-Ziel mit seiner Vorgänger-
  kette für ein separat besessenes Ruleset verwenden. NativeOps bereitet lokale
  Regeln im besitzenden Thread vor und mergt wiederverwendbare Fragmente ohne
  erneutes Dateiöffnen. Deaktivierte Runtimes starten keine Engine und übernehmen
  keinen Event-Deskriptor. Apache-Directory-/Location-Hooks verwenden diese API
  nun für requesteigene Merges.
- Framework: Root-/Legacy-Erkennung, nextest0.9.154-Schema2-Receipts,
  Inventar-/Quellen-/Testidentitäten, getrennte Streams, bekannte Doctest-
  Annotationen und Prozessaufsicht. Gemeinsame native Source-/HTTP-/Lifecycle-
  Helfer erhalten NGINX-Defaults. Beide Host-Lanes prüfen reale Master-Mappings.
  Common-FNV-Prüfung mit lighttpd prüft lokale Konsistenz, keine Authentifizierung.

## Frühere Prüfstände

Dies sind historische quellgebundene Prüfungen einschließlich alter C-/Rust-
Vergleiche. Sie belegen weder den aktuellen Merge-Head noch vollständige
Profilabnahme.

| Prüfung | Ergebnis und Grenze |
| --- | --- |
| Stable make test-rust mit strengem Clippy | Exit0 (455):640 Engine-Tests, zwei Compile-fail-Doctests,18 Mock-Tests, sechs Loader, Build/Fmt/Docs/Clippy und negative Backend-Auswahl. |
| MSRV1.90 Framework make rust-test | Exit0 (456):640 eindeutige Tests und zwei Doctests; alle neun Doctest-Pakete gelistet/ausgeführt. |
| MSRV-All-Target-Clippy | Kompletter Workspace bestanden (315).264 war im schreibgeschützten externen Target blockiert. |
| Native Runtime | Vierzehn echte Tests (436), einschließlich vorbereiteter Fragmente, Shared-/Weak-Besitz, P1–P5/Safe, echter I/O-Thread-Schreibbestätigung und verschachteltem Request-Body-/P3-P4-Besitz. |
| Vorbereiteter Scope-Besitz |14 Core-Lebenszyklusfälle (285) und zwölf echte Runtime-Fälle (289) bestanden: entfernte Regelquelle, Event-Dateirotation, Parent-zuerst-Merge, gemeinsame Hash-Vorgänger und Freigabe des letzten Besitzers. |
| MTP1-Komponente |341 besteht21 Traefik-Tests, darunter acht echte private Socket-/Runtime-Fälle. Finales Stable342/echtes MSRV343 und strenges MSRV-Clippy der geänderten Pakete346 bestanden. Keine ForwardAuth-Host-Abnahme. |
| Echter Go-/Rust-MTP1-Peer | Veröffentlichtes Paar Parent6014/Framework814 bestand389/390 Stable/echtes MSRV:4 Autorisierungen,2 MRC1-Sitzungen,16 Common-Ereignisse,4 normale Cleanups, echte Regeln/Safe-Body13, keine Leases/Endpunkte/Peers/Projektion.49 Framework-Guards375 und Fixture-Clippy379/380 bestanden. Äußerer Writer ist httptest; volle Traefik-Host-Abnahme bleibt offen. |
| Direkter C-/Rust-Vergleich | Fünf gleiche SDK3.0.19-Fälle (230), vor Apache-Paket; keine vollständige Profil-/Fehlerabnahme. |
| NGINX-H1 | Veröffentlichter Stand auf1.28.3/1.30.4/1.31.8 bestanden (281/282/283); neuer Core auf1.31.8 bestanden (297):27 Fälle/123 Ereignisse/26Cleanups, echte Worker/Reload und sauberer Abbau. Nur begrenztes H1. |
| Apache2.4.72 Prefork H1 | Scope-Kandidat bestanden (309):47 HTTP-Fälle, acht Konfigurationsablehnungen,203 Ereignisse/44Cleanup über zwei private Ziele; echte unprivilegierte Worker/Reload, Mappings, IfModule und ausdrücklicher .htaccess-Guard. Sauberer Abbau. |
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
Inventare erhalten133 Parent-/146 Framework-C/C++/Go-Pfade. Die neue Framework-
Go-Kompatibilitätsfixture ergänzt diese datierte Basis um eine erhaltene
Referenzdatei und muss bei Endabnahme entfernt werden; keine Zielausnahme.
Vollständige Klassifikation und Parität bleiben offen. Private Runroots:
`/var/tmp/codex/ModSecurity-conector/runs/rust-migration-20261222` und entsprechender
externer Framework-Run. Exakte Wurzeln/Revisionen, Framework-Python und externe
Outputs setzen; globale Checkout-Exporte können veraltet sein. Shellbefehle direkt ausführen.
Gebundene Host-/Framework-Läufe erst nach Abschluss relevanter Quellenänderungen
starten; Source-Bindings werden vor/nach Kindern geprüft.

Apache-Scope ist veröffentlicht, Exact-Head-CI grün; veröffentlichte Host-
Receipts322/323 bestanden. MTP1-Code6014 und Framework-Interoperabilität814 sind
veröffentlicht. Ausgabeinkrement b6ff8929 hat grüne Exact-Head-CI51155825620 und
veröffentlichten Peer-Paarnachweis404. Die inkrementelle Body-API ist in diesem
Inkrement implementiert; folgendes Update ergänzt echten asynchronen Controller/
CLI. Als Nächstes Startup-/Config-Parität, Prozess-Worker und volle Host-Übernahme.
Apaches offene MPM-/Filtermodus-/Lifecycle-/Konfigurationsparität fortsetzen.
Alle übrigen Native-/External-Profile, E3/E4-Verwaltung und
Dienstübernahme, begrenzte Mehrkernarchitektur, restliches Framework-C/Go,
Host-/Protokoll-/Differential-/Fehler-/Fuzz-/Mutations-/Last-/Ressourcenabnahme
sowie vollständige CI/Dokumentation bleiben erforderlich. Nicht beim kompilierten
Modul oder begrenzten NGINX-/Apache-Paket aufhören und Gesamtziel nicht vorzeitig
als abgeschlossen melden.


E4-Ausgabeinkrement: Reply::prepare liefert begrenzte EncodedReply-Daten mit
Löschung bei Drop und separaten nativen WriteReceipt. Nur Daten wechseln zu I/O; der Besitzer
hält den Guard bis zur vollständigen Socket-Schreibbestätigung. Drop widerruft
unbeanspruchte unveröffentlichte Handles, bereits beanspruchende Observer behalten
die Originaltransaktion. Bestehendes write_with nutzt denselben Weg. Keine neuen
Abhängigkeiten, ungeprüften Send-/Sync-Zusagen, Wire-/Profiländerungen.395 echter
Native-Test besteht Aufgabe/Fehler/bestätigtes TCP-I/O und Observer-Besitz.
396 Stable-Gesamtprüfung PASS617Engine+2Doctests+18Mocks,397 echtes MSRV PASS617+2,
398 strenges MSRV-Clippy geänderter Pakete PASS,399 echter Go-Peer PASS4/2/16/4.
Am Ausgabecheckpoint blieben Body-Lesen/TCP-Dienst noch synchron. Das folgende
Inkrement ergänzt Body-Sitzungen; realer begrenzter asynchroner Controller/CLI/
Worker-Übernahme bleibt Pflicht. Siehe gepaarte Core-Crate-Anleitung. Gesamtziel bleibt offen.

E4-Eingabeinkrement: Service::begin liefert eine besitzergebundene Authorization,
die den unveränderlichen ursprünglichen Request-Head borgt. append akzeptiert
1..=16KiB innerhalb der exakten deklarierten Entity; finish verbraucht die Sitzung,
führt P2 aus und bestätigt vor nativem Handoff dasselbe private Binding. Runtime-
Body-none-Start-/EOS-Policy bleibt erhalten. Ungültiges/fehlgeschlagenes Append
räumt nativen Zustand sofort auf und behält den ersten Fehler. Vorzeitiges finish
scheitert400; abort erhält408/400; Drop räumt ohne HTTP-Reply-Bestätigung auf.
Bestehende Buffered-/Streaming-APIs nutzen diese eine Pipeline. Keine Metadaten-/
Body-Kopie, Abhängigkeit, Protokoll- oder ungeprüfte Thread-Zusage kommt hinzu.

411 besteht25 Core- und3 native Autorisierungsfälle; sechs neue Core-Fälle und
ein echter SDK-Fall prüfen kooperative Bodies, ursprüngliche private Selektoren/
Roh-URI, native Append-/EOS-Fehler, Eingabegrenzen, Timeout/Aufgabe und vier
Cleanup-Receipts.407/408 fehlte Fixture-Provenienz für Cleanup;409 benannte eine
transitive Crate;410 nahm globale Event-Sequenz/andere Body-none-EOS-Regeln an.
Fixtures folgen nun aktuellen Verträgen; Fehler bleiben dokumentiert.412 volle
Stable-Prüfung PASS624Engine+2Docs+18Mocks;413 echtes MSRV PASS624+2Docs, Receipt
rust-test-7u7fdzgc;414 strenges MSRV-Clippy geänderter Pakete PASS;415 echter Go-
Peer PASS4HTTP/2MRC1/16Events/4normale Cleanups mit allen Identitäts-/Artefakt-/
SDK-Prüfungen. Am Eingabecheckpoint blieb TCP-I/O synchron. Folgendes Update
ergänzt begrenzte asynchrone Netzwerkplanung/Controller/CLI/Shutdown; Mehrkern
bleibt offen. Vollständiger ursprünglicher Auftrag bleibt offen.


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

## Nativer Rust-HAProxy-Response-Companion

Das optionale Linux-Feature `native-htx` registriert echte HAProxy-Callbacks gegen
generierte Deklarationen der ausgewählten Build-ABI. Parents aktuelles Tupel ist
offizielles HAProxy3.2.26 mit Archiv760ef35fafc1e05844e73ad07e138e9e96fddbf5de02f606249c027f754827da.
Der Build prüft jedes Quellmitglied und die materialisierte Kopie, verweigert
nicht unterstützte Make-/ABI-/Target-Overrides und unsichere Make-Pfade, kopiert
keinen Projekt-C-Filter und linkt Rust statisch. SDK-Hinweise bleiben bei dessen
Quellen. Der Host ist Core-MRC1-Client; derselbe ursprüngliche Rust-SPOP-/NativeOps-
Kontext besitzt libModSecurity3.0.19. HAProxy startet weder zweite Engine noch Tokio.

Veröffentlichte Response-Observer-Rust-Quelle32afbdb2e344b0b5072667f9d7f03501a03fa67a82b725108cccbbfba95410b5
und Lockae93ccf3b8087dc95030079a2817b3e478981aa35c5f709faf90fda628e90eb0
bestehen11 Native-Feature-Tests und Feature-Clippy mit Warnungen als Fehler unter
Stable und echtem Rust1.90. Native Stable752 und echtes MSRV753 bestehen jeweils
45 HTTP/45 ursprüngliche Kontexte/220 unabhängig verifizierte originale Common-
Events, sechs Konfigurationskontrollen (eine gültig/fünf Ablehnungen),41 gebundene
Eingaben sowie vollständiges Prozess-/Thread-/Socket-Cleanup ohne Zwangsbeendigung.
Receipts haproxy-native-pckuffrm und haproxy-native-acshys89 binden Framework-Quelle
6cc1c1a0668fa32d33f75e31717ebd034b8d9913584b686bc2bf32ea246dee4f.
Dies qualifiziert geänderte Quellen; finale Commit-Paar-Veröffentlichung/-Laufzeit/
CI werden separat verfolgt. HTTP/1-Verkürzung belegt weder TCP-RST noch H2/H3.

Der Observer erhält P1-Variablen bis P3/P4, trennt originale SPOP-/HTTP-IDs,
verarbeitet leere Daten-Callbacks und aktuelles HTX.first nach getrennten oder
gemeinsamen100-Antworten und beendet nach P3-Reset einmalig. Vor reentranten
Host-Aktionen verlässt Peer-Ownership den Kontext; Detach leert vor Free den Zeiger.
Späte Off-/Safe-Regeln laufen weiter; natives Reject stoppt den eigenen Stream.
Echte IPC-Deadline, Dienst-SIGTERM bei aktivem Owner, Client-Reset und vorzeitiges
Upstream-Ende behalten ursprüngliche typisierte Gründe ohne erfundenes EOS/Outcome.
Beim Client-Reset bleibt der Upstream bis zur Bestätigung des ursprünglichen
nativen Owners offen. Vollständige und abgebrochene Body-Zähler werden mit den
Fixture-Bytes geprüft. Private UID/GID und Frame-Budgets bleiben Core-Aufgaben.

Nur bereits ausgewählte direkte bindgen-/libc-Kanten kommen hinzu; sämtliche159
Paketobjekte, Versionen, Checksummen und Quellen bleiben exakt. Keine C-/Go-Referenz,
Parent-Gitlink/Pins oder MRTS werden geändert. Native Lane/Guards/Docs/Archiv des
Frameworks sind ein separates PR307-Inkrement. Vollständige Standard-Workspace-
Gates Stable754/echtesMSRV755, Native-Feature-Dokumentation756 mit Warnungen als
Fehler, echter MSRV-All-Target-Build764/Clippy765 und alle sieben finalen Dienst-
Loader766 bestehen. Parent-Docs760/Change Record761, Framework-Docs763 und
generiertes Archiv758 bestehen. Veröffentlichung/aktuelle CI bleiben offen.
Framework-Adapterlauf762 besteht168 von169 Tests: Das unveränderte saubere Paar
Parent6461a5b7/aufgezeichnetes Framework1fdfcf41 scheitert vor Ausführung, weil sein
altes Inventar durch den Rust-Rewrite entfernte Pfade bindet. Diese aufgezeichnete
Pin-Kompatibilitätslücke bleibt erfasst; Tests, Gitlink und Revisionpins werden
nicht abgeschwächt. Reine direkte HTX-Engine, vollständige
Betriebs-CLI-/Standard-/Konfigurations-/Worker-Gleichheit sowie H2/H3/TLS/Versions-/
C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-/Multicore-/Hard-Hang-Abnahme
und alle übrigen ursprünglichen Migrationsziele bleiben PFLICHT.

## Nativer direkter HTX-Zwischenstand

Das frühere veröffentlichte Response-Observer-Paar Parentfd6f17ed/Frameworkb07ae5d1
besteht Stable797/echtesMSRV798 und dessen Exact-Head-CI. Dieser Zwischenstand
implementiert zusätzlich direktes `haproxy-htx`-P1-P4 auf der ursprünglichen
Core-Transaktion. Generierte ABI-Deklarationen des ausgewählten Builds liefern
echte Endpunkte/Stream-IDs und alle Request-/Response-Callbacks. Core behält
Policy, Audit und P5-/Free-Ownership. Threadlokaler schwacher nativer Seed und
self_cell sichern überlappende Konfigurations-/Sitzungslebenszeiten ohne ungeprüftes
Send/Sync oder produktive Tokio-Runtime.

Direktes HAProxy3.2.26/libModSecurity3.0.19 besteht unter Stable844 und echtem
Rust1.90-MSRV845 jeweils47 HTTP/47 ursprüngliche native Transaktionen/235 unabhängig
nachgerechnete Common-Events,11 Konfigurationskontrollen und2 kontrollierte
Startablehnungen nativer Regeln. Receipts haproxy-direct-native-j4wfg919 /
haproxy-direct-native-s_fzkrwi binden Parent-Rust-Quelle
c0a7617a0251d11c7b010915fc7945d58eda145b61d212138c6c48da7fa4bba5,
Lock6e9b649cf111fd40b46d5b95b0b5f8904b6dd208b33b0a2bc31cfcd902e54f5f
und ausführbare Framework-Quelle
2f98d4e7b2c4c5497d0dbca41f0d84828f9d7b597519803abe050a42afbd419c.
Jeder Lauf prüft37 gebundene Eingaben, tatsächliche Host-/SDK-Mappings und
vollständiges Cleanup ohne Zwang. Fälle umfassen P1/P2/P3-Sperre, Redirect,
P1-TX-Variablen desselben Owners bis P3/P4, HEAD/204/304/100, Off/Safe, natives
Request-/Response-Reject, spätes Regel-Drop unter Safe, parallele Requests,
typisierte Client-/Upstream-Fehler, Erholung und Leerlaufen bei aktiver Antwort.
Ein echtes Sechs-Byte-Client-Präfix geht kontrolliertem Upstream-EOS voraus.
Die Request-Fixture beobachtet hier null Anwendungsdispatches; streamendes
direktes P2 verspricht dennoch kein allgemeines Zurückhalten des Requests.

Companion-Regressionen850/851 mit denselben neuen Host-Builds kombinierter Features
bestehen jeweils45 HTTP/45 ursprüngliche Transaktionen/220 Originalevents.
Receipts haproxy-native-0ws9lv6z / haproxy-native-njl2gztm binden dasselbe Quellpaar.
Kombinierte SDK-/ABI-Features832/833 bestehen jeweils20 Tests; Warnungen als Fehler
835/836 bestehen. Stable-Workspace842 besteht748 Tests (728 native,2 Compile-Fail-
Doctests,18 Mock); echtesMSRV843 besteht730 native/Doc-Tests ohne ignorierte Fälle.
Echter MSRV-All-Target-Build847 und alle sieben finalen Dienst-Loader848 bestehen.
Das reine Client-Feature852/853 besteht13 ABI-Fälle/striktes Clippy. Root-Lock
erhält alle159 Paketversionen/Quellen/Checksummen; nur die bereits ausgewählte
direkte self_cell1.3.0-Kante kam hinzu. Framework-Archiv839 erhält9333 Definitionen
in736 Quellen, ohne80 Standardselektoren/100 eindeutige Standardfälle zu ändern.

Frühere fehlgeschlagene Beobachtungen bleiben erhalten: fehlende vertrauenswürdige
Komponentenprovenienz, um eine Prozess-Engine konkurrierende SDK-Tests, Annahmen der
Fixture zu Request-Zählern/Fehlerphase und ein doppeltes Stoppsignal beim Leerlaufen.
Drei SDK-Komponentenfälle teilen jetzt einen vorhandenen Future-fähigen cfg(test)-
Guard; produktive Ownership ist unverändert. Drain sendet ein echtes SIGUSR1 bei
aktiver Antwort und wartet dann auf sauberes Ende; Null-Exit/Prozessgruppen-/P5-
Prüfungen bleiben erhalten.

Der direkte Owner lässt derzeit nur tatsächliches nbthread1 und Off/Safe zu;
Strict-Fähigkeit bleibt null. Dies ist ein begrenzter Implementierungsstand.
Vollständige Direktprofil-/CLI-/Standard-/Konfigurations-/Worker-/Protokoll-/
Versions-/C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Reload-/Multicore-/Hard-Hang-
Abnahme bleibt PFLICHT. Die aufgezeichnete1fdf-Inventar-Kompatibilitätslücke
bleibt; Parent-Gitlink/Revisionspins und MRTS bleiben unverändert. Lokale
Quellprüfung, Prüfung des veröffentlichten Paars und aktuelle CI sind getrennte
Liefernachweise.

Der direkte Zwischenstand ist in Draft-PR580/307 mit Basis rust geliefert. Exaktes
veröffentlichtes Parenta2a034a7/Framework41eeb271 besteht direkt938/939 (47/47/235)
und Companion940/941 (45/45/220) mit sauberer aktueller Parent-/Framework-CI. Native
Arbeit an gepatchtem lighttpd folgt unten. Alle übrigen ursprünglichen
Migrationsziele einschließlich Go-/Framework-Ablösung und Worker-Architektur
bleiben erforderlich; Gesamtmigration bleibt IN_PROGRESS.

Erweiterte On-Demand-Adaptertests855:173 von174 Tests bestehen; der eine erhaltene Fehler ist die saubere aufgezeichnete Parentfd6f17ed-/Framework1fdf-Inventar-Kompatibilitätslücke vor Ausführung. Tests und Pins werden nicht abgeschwächt. Zusätzliche Fixture-Fehler849 kamen von inkonsistenten deklarierten/Temp-Roots; konsistente Framework-eigene Roots854/855 beheben sie. Striktes reines Client-MSRV-Clippy857 besteht ebenfalls.

## Nativer Zwischenstand für gepatchtes lighttpd

Das optionale Feature native-patched implementiert jetzt echten ABI-2-Loader und
typisierte Konfigurations-/Request-/Response-/Body-/Abort-/Reset-Callbacks gegen
das ausgewählte unveränderte externe lighttpd-1.4.85-SDK. Es baut weder Projekt-
C-Plugin noch C-Shim. Gemeinsame native-engine HostRuntime/HostSession behalten
eine ursprüngliche Core-Transaktion und thread-eigene Rc/self_cell-Lebenszeit;
HAProxy direkt delegiert an denselben Owner. Keine ungeprüften Send/Sync oder
Produktions-Tokio-Runtime ergänzt.

Der Parent-Build-Review-Producer prüft Release-/Patch-Quelle, exakte SDK-
Konfiguration/Host/Hooks/Bibliothek, Quelle/Lock/Compiler und unveränderliches
Rust-Modul. Eine abgeschlossene Bootstrap-Ausgabeliste wird separat gehasht,
nicht als unabhängig reproduziert bezeichnet. Streaming-P2 sperrt ausdrücklich
vor Upstream-Dispatch. Core besitzt Policy/Limits/Events/P5; finales Commitment
zählt vorherige/1xx-Writes nicht mit. Vollständige HEAD-/204-/304-Metadaten belegen
eine leere Entity; gewöhnliches vorzeitiges Upstream-EOF behält typisierten
Fehler ohne erfundenes EOS. Native Limits bleiben getrennt von gewöhnlicher
Safe-Fortsetzung und echtem Strict-Abort.

Erste echte Framework-Hostläufe989 Stable/990 echtesRust1.90 bestehen je22 HTTP/
22 ursprüngliche TX/108 unabhängig geprüfte Originalevents und12 Startkontrollen
mit libModSecurity3.0.19. Alle sechs Host-Szenarien leeren mit SIGINT/Exit0 ohne
Zwangs-Cleanup. Stable985/MSRV986 Komponenten-/Doc-Tests und striktesClippy994/995
bestehen; Framework996 besteht26 fokussierte Evidenzguards. Archiv997 behält9343
Definitionen/737 Quellen bei unveränderten80 Standardselektoren/100 eindeutigen
Fällen. Das sind begrenzte Quellbeobachtungen, keine abschließende Prüfung des
veröffentlichten Paars.

Veröffentlicht auf Parent84dc17af/Frameworkaa5121a2 über bestehende Rust-Draft-
PR580/307. Exakte Paarprüfungen1042–1047 jeweils PASS (228 HTTP/1126 ursprüngliche
Events), unabhängiger Artefakt-/Kettenprüfer1049 PASS. Aktuelle CI51364651099/
51364635211/51364635080 jeweils SUCCESS. Ursprüngliche vollständige Migration
fortsetzen.
Vollständige lighttpd-Protokoll-/Versions-/Konfigurations-/Reload-/Worker-/Mehrkern-/
Encoding-/C-Differential-/Fehler-/Fuzz-/Mutation-/Last-/Hard-Hang-Abnahme bleibt
PFLICHT. Parent-Gitlink/Revisionspins, MRTS und Referenzen bleiben unverändert.
C-Findings bleiben ausschließlich in der ignorierten privaten lokalen Datei.

Gesamter Workspace Stable1011/echtesMSRV1012 besteht je752 Tests, null ignoriert,
All-Target-/Final-Loader-/Doc-/Strict-Clippy-/Fmt-/Mock-/Backend-Ablehnungskontrollen.
Die vorherige Sandbox-Abbildung nur von UID0 verursachte Eigentümer-Fixture-
Fehler999; unveränderte Kontrollen bestehen außerhalb dieses Namespace1010.
Stable998 zeigte ein Traefik-Test-Pfad-vor-Listen-Rennen; die Fixture beobachtet
jetzt den vorhandenen Programm-Ready-Marker ohne Admission zu verbrauchen, alle
zehn Dienstfälle1009 bestehen. Gemeinsame HAProxy-SDK-/ABI1005/1006 bestehen je20;
abschließende native lighttpd/native-engine1007/1008 bestehen. Parent-Bilingual-/
Pfad-/Link1013 besteht. Erweiterte Framework1002:183/184; aufgezeichnetes1fdf
referenziert fehlendes all-connectors-no-crs.yml vor Ausführung. Beide bestehenden
Draft-PRs melden aktuell nicht mergebar; kein Merge oder History-Rewrite ist
autorisiert/durchgeführt. Lieferung/aktuelle Laufzeitprüfung bleiben ausstehend;
spätere lokale Ergebnisse folgen unten.

Abschließende Quelle: Rust16ef9cbbb9be6fd7633a64204afc18a8b77ff7fe0a04c39874943d2557c1e956,
Framework112a7af8a6176d69d063861fb11e936ea2b9baaa49e46b4e6f03ecbda1025e66.
Lighttpd1023/1024 bestehen je22/22/108 und12 Startkontrollen mit exakten Response-
Bytes einschließlich leerer HEAD/204/304; alle sechs Hosts Exit0 ohne Zwangs-Cleanup.
Gemeinsamer Owner im echten HAProxy direkt1025/1026 je47/47/235; Companion1027/1028
je45/45/220; Client-only1029/1030 je13BESTANDEN. Framework-fokussierte1021 bestehen28;
Archiv1022/1031:9345 Definitionen/737 Quellen, Standard80/100 unverändert; Docs1032
BESTANDEN. Lint1001-Präfixbefehle bestehen, Report-Owner-Prüfung SCHEITERT an falsch
gewähltem OUTPUT_ROOT=evidence. Korrigiertes1033 wiederholt fehlgeschlagenen und
jeden verbleibenden unveränderten Rezept-Befehl, alle BESTEHEN; Gesamtaufruf1001
bleibt FAIL, sauberer Gesamtaufruf/aktuelle CI bleiben getrennt. Kein Gate geändert.
PID-Dateiveröffentlichungsrennen1018 nur in Fixture korrigiert,8s-Grenze und echte
Programm-/Gruppen-/Socket-Prüfungen bleiben. Alle Fehlbeobachtungen bleiben erhalten.

## Kanonischer Composite-ext_authz-Zwischenstand, 2026-12-23

Das produktive Rust-Composite wählt jetzt kanonisches envoy-ext-authz und Cores
CompanionRegistry. Ein nativer Besitzer hält ursprüngliche P1/P2-Transaktionen
und einmalige P3/P4-Beobachter, Transportplätze bis zum nativen Cleanup,
Core-Pending-/Gesamt-/TTL-Kontrollen und ursprüngliche Lebensdauer. Kanonische
und öffentliche Transaktions-ID bleiben getrennt. Ausstehender/übernommener
Ablauf gibt nativen Besitz frei; bekannte lokale Timeout-/Protokollursachen
bleiben typisiert. Native Handles bleiben beim Besitzer, sämtliche SDK-Aufrufe
hinter modsecurity-rs. Interne Übergabebestätigung behauptet weder physische
gRPC-Zustellung noch HTTP-Aktion.

Stable1078/echtes Rust1.90 MSRV1079 jeweils PASS43 Komponententests, darunter19
Programm-/SDK-Fälle. Strenges Clippy1074/1075 PASS vor den letzten beiden reinen
Testergänzungen. Framework1076 besteht21 Guards; Archiv1087 erhält9350 Definitionen/
737 Quellen und bytegleiche80 Standardselektoren/100 Fälle. Bestehende EN/DE-
Komponentendokumentation und Change Records halten diesen quellgeprüften Stand fest.

Echtes Envoy1.40.2/libModSecurity3.0.19-Composite1080/1081 jeweils PASS17 HTTP/
16 ursprüngliche native TX/69 ursprüngliche Events in6 Konfigurationen. Host-
Ablehnung von34 Byte vor Autorisierung behält ursprüngliches413 ohne erfundene
native TX;33-Byte-Grenze passiert. Echte Upstream-Prüfungen bestätigen vollständige
Request-Bytes, P1/P2-Zulassung und Entfernung reservierter HTTP-Korrelation;
Response-Header enthalten keine interne Lease. Echte First-Byte-/Off-/Safe-/Strict-/
Native-Reject-/Redirect-/HEAD-Prüfungen trennen native, Host- und Client-Evidence.
Direkt1082/1083 jeweils15/15/64 PASS. Unabhängiger Prüfer1089 kontrolliert alle vier
Quell-/Artefakt-/Input-/Event-/Host-/Upstream-Abschlüsse erneut,64 HTTP/62 TX/
266 Events, leere Upstreamfehler und vollständig ungezwungenes Cleanup.
Rust a4a97e088e92cd1b42ab374dbea375a247fd2e6c946e486e1b7608d8c715f784;
Framework-Ausführungscode78871acee0f31ea092568f40ac491bb74a7cd8e2ad6b04a0015c9c6f8386be7e.

Vollständiger Workspace1085/1086 jeweils PASS758 Tests (740 nativ/Doku,18 Mock),
null ignoriert, All-Target-Build/sieben finale native Loader, warnungsfreie Doku/
Clippy/fmt und Backend-Ablehnungen; Summen1093 bestätigt. Parent-Zweisprachigkeit/
Links1091 PASS. Erweiterte Adapter1090 bestehen190/191, einziger erhaltener Fehler
bleibt der aufgezeichnete1fdf-Vertrag/Pfad vor Ausführung. Vollständiges Framework-
lint1088 behält zwei Zeitfehler unter parallelen Builds; beide unveränderten
Kontrollen1092 PASS nach Buildende. Serielles Aggregat1094 behält einen1,0394s-/
1,0s-Wandzeitfehler bei Canonical-Pin-Sync, obwohl dieselbe Kontrolle vorher in
diesem Lauf bestand. Unverändertes vollständiges Ziel1105 PASS29; alle18 übrigen
unveränderten Rezeptbefehle1106 PASS einschließlich vollständiger Dokumentations-/
Vertrags-/Katalog-/Diff-Prüfung. Aggregat1094 bleibt FAIL. Kein Tool/Test/Timeout
wurde gelockert; privates Profiling1104 fing den Tool-Exitstatus ab und bleibt
Diagnosefehler statt Funktionsnachweis.

Als Nächstes explizite geprüfte Dateien über bestehende Draft-PR580/307 mit Basis
rust liefern, neue Heads/CI/Paar prüfen und ursprüngliche Gesamtmigration
fortsetzen. Separates HTTP-ext_authz, Vereinheitlichung des alten eigenständigen
PoC, experimentelle offizielle Native-Dynamic-Module-Untersuchung sowie volle
Protokoll-/Versions-/C-Differenz-/Fehler-/Fuzz-/Mutations-/Last-/Worker-/Mehrkern-/
Hard-Hang-Abnahme bleiben PFLICHT. Frühere Entwicklungsfehler bleiben erhalten.
Keine C-/Go-Referenz, geschützter Gitlink/Pin oder schreibgeschütztes MRTS wird
geändert; C-Findings bleiben ausschließlich lokal.

Zusätzliche Originalzustandsproben1098–1101 setzen TX:rust_original_context in
P1 und verlangen den Wert in bestehenden nativen P3/P4-Regelketten. Composite17/
16/69 und direkt15/15/64 bleiben auf beiden echten Toolchains mit allen
ursprünglichen Prüfungen PASS. Unabhängiges1102 prüft tatsächliche Regelprädikate,
getrennt gebundenen privaten Treiber, Quell-/Artefakt-/Input-/Event-/Host-/Upstream-
Abschluss und vollständig ungezwungenes Cleanup. Kein Ausführungscode-Digest
ändert sich; das ergänzt echten nativen Zustandsnachweis. Gepflegte Fixture-/
CI-Integration bleibt Folgearbeit vollständiger Profilabnahme.

## Aktuelle Befehlsausführung (27.12.2026)

Der aktuelle Nutzer hat RTK aus Projekt und aktiver Agentenkonfiguration entfernt.
Autorisierte native Befehle direkt ausführen; unabhängig erforderliche
Authentifizierung und Isolation erhalten. Alte Belege mit vorgeschaltetem
Befehlsproxy bleiben historisch. Die vollständige Rust-Migration läuft wieder;
nach der Prüfung direkter Ausführung folgt die begonnene Rust-Common-Testanbindung.
Kein vollständiges Profil wurde neu abgenommen.
