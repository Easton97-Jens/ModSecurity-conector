# Traefik-Rust-Komponenten

**Sprache:** Deutsch | [English](README.md)

Die Crate enthält den MSE1-Engine-Dienst und das private MTP1-ForwardAuth-Binding.
Der erhaltene C-/Go-Connector bleibt Paritätsreferenz. Dieses Paket ersetzt noch
nicht Traefiks Middleware und liefert noch keinen vollständigen ForwardAuth-
Controller, keine CLI und keinen begrenzten Mehrkern-Scheduler.

Mit `native-engine` implementiert `provenance::Provenance` Cores `TrustedBinding`.
Reale Runtime und CompanionRegistry erzeugen, einen eigenen unbenutzten privaten
Socket binden und das Binding an `http_authorization_service::Service::new`
übergeben. Der äußere Besitzer muss `poll()` regelmäßig neben Autorisierung und
MRC1-Arbeit aufrufen, die Registry ablaufen lassen, Annahme stoppen und vor dem
Engine-Abbau drainieren. Native Handles behalten ihre Nicht-Send-/Nicht-Sync-
Grenze. Das Binding erzeugt keinen Hintergrundthread und garantiert kein Scheduling.

Jeder Poll führt höchstens eine nicht blockierende Operation je 128 Sitzungen
aus und nimmt höchstens einen neuen Peer an. Unvollständige Eingaben blockieren
keine andere Sitzung. Reservierungen leben fünf Sekunden; jeder Frame-Transfer
hat eine absolute Frist von einer Sekunde. Die Annahme prüft Linux-SO_PEERCRED-
UID/GID vor der Eingabe. Der Socket benötigt ein kanonisches eigenes 0700-
Elternverzeichnis, geschützte Vorfahren und einen unbenutzten Pfad unter 108 Byte;
sein Modus ist 0600. Stop/Drop entfernt nur den ursprünglichen Socket-Inode und
schließt die Sitzungen des Bindings.

MTP1 v1 nutzt zwölf Header-Byte und höchstens 391 Byte Reservierungs-Payload:
drei validierte Kennungen mit je 1..128 Byte und eine falsche Reuse-Aussage. Eine
Reservierung liefert eine zufällige Capability mit 64 Zeichen. HTTP wählt sie
über genau einen `X-Msconnector-Trusted-Reservation`-Header aus. Claim und Reply-
Abschluss benötigen eine lebende inaktive private Sitzung und erfolgen einmal.
Core entfernt den Selektor vor P1; maßgebliche Metadaten stammen aus der privaten
Reservierung. Tokens, Eingabepuffer und Ausgabeframes werden bei Freigabe gelöscht;
Frame-Debug ist redigiert. Der standardmäßige zeitkonstante Vergleich verwendet
das bereits ausgewählte subtle 2.6.1.

Nach Abschluss liefert eine private Abfrage den bestätigten Autorisierungsstatus.
Ein erfolgreicher Response-Handle wird vor Ausgabe durch die reale Registry auf
ihrem Besitzerthread bestätigt; terminale Ergebnisse tragen 64 Null-Byte. Diese
Bestätigung verlängert einen ausstehenden Preclaim einmal. Sie ändert keine
bestehende MRC1-Authentifizierung und belegt keine physische HTTP-Zustellung.
Verfrühte/zweite Abfragen, EOF und Ablauf schließen die Reservierung. Der Besitzer
steuert weiterhin die zugehörige native Lease-Lebenszeit.

Mit ausdrücklich gewähltem libModSecurity-SDK `cargo test -p
modsecurity-connector-traefik --locked` und All-Target-Clippy mit abgewiesenen
Warnungen ausführen. Echte Socket-Tests prüfen Einmalnutzung, unabhängige
unvollständige Eingaben, Abfrage-/Lesefristen, Kapazität, Ablauf und Shutdown.
Ein realer Runtime-Test prüft private Header-Entfernung, P1-/P2-Ablehnungen,
Bestätigung des ursprünglichen Handles/P3/P4 und Widerruf ungeschriebener Replies.
Dies sind Komponententests. Framework814fd954 ergänzt die ausdrückliche Lane
`traefik-rust-mtp1-peer` mit unverändertem tatsächlichem Go-Observer gegen dieses
Binding, Loopback-HTTP-Autorisierung, privates MRC1 und ursprüngliche native
Runtime. Veröffentlichte Paar-Läufe389/390 gegen Parent6014ebb4 bestanden auf
Stable und Rust1.90: vier Autorisierungen, zwei MRC1-Sitzungen, sechzehn Common-
Event-Prüfungen und vier normale Cleanups. P1-/P2-Ablehnungen und committed
Safe-P4 stimmen mit echten Regeln und dreizehn inspizierten Byte überein.
Quellen-/Projektions-/Artefaktidentität und expliziter SDK-Loader werden bis zum
Abbau geprüft; aufgelöste Pakete entsprechen dem Parent-Lock. Siehe die
[versionierte Framework-Anleitung](https://github.com/Easton97-Jens/ModSecurity-test-Framework/blob/814fd9549c065d2a14fa4e47fa30893343788cbf/connector_native_tests/README.de.md).

Der äußere Go-Writer nutzt den httptest-Recorder. Echter Traefik-Host/physische
späte Client-Aktion, direkte erhaltene C-Interoperabilität, vollständiger
ForwardAuth-Controller/CLI, begrenztes Worker-Scheduling und All-Profil-Abnahme
bleiben offen. Die kleine Go-Kompatibilitätstestbrücke ist erhaltene Referenz und
muss bei voller Rust-Abnahme entfernt werden. Parent-Gitlink/Pins bleiben gleich;
Framework-Integration erfolgt über den eigenen Submodul-Update-Workflow.
