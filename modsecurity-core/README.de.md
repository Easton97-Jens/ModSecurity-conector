# Gemeinsamer Rust-Kern

**Sprache:** Deutsch | [English](README.md)

Die Crate besitzt connectorneutrale Typen, Validierung und gemeinsame Runtime.
RuntimeOps liefert den tatsächlichen Engine-Adapter. HTTP-Autorisierung verlangt
eine ausdrücklich gewählte P1-/P2-Route mit Companion-P3/P4 und begrenzter Registry.
Profil und vertrauenswürdige Provenienz werden vom Adapter gewählt.

Das optionale Gate `phase_release::PhaseRelease` erfasst finale Allow-Urteile
für P1/P2/P3 in dieser Reihenfolge. `new()` oder `Default` beginnt bei P1. Nur
`record(phase, 1)` schaltet weiter; andere Urteile, Duplikate, falsche Reihenfolge
und P4-Records verriegeln einen endgültigen Stopp. `check(Phase::RequestBody)`
wird nach P2 zu `ReleaseStatus::Ready`, `check(Phase::ResponseHeaders)` nach P3.
Andere Prüfgrenzen liefern `ReleaseStatus::Stop`, ohne den Zustand zu verändern;
insbesondere verriegelt eine P4-Abfrage keinen Stopp. `stop()` ist idempotent.
`ReleaseStatus` erhält Stop=-1, Wait=0 und Ready=1 ohne öffentliche C-ABI.

```rust
use modsecurity_core::{
    phase::Phase,
    phase_release::{PhaseRelease, ReleaseStatus},
};

let mut gate = PhaseRelease::new();
assert!(gate.record(Phase::RequestHeaders, 1));
assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
assert!(gate.record(Phase::RequestBody, 1));
assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Ready);
assert!(gate.record(Phase::ResponseHeaders, 1));
assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Ready);
```

Das Gate empfängt keine Bodybytes und bestimmt keine native Finalität. Der Host
besitzt weiterhin Pufferung, Limits, Framing, Timeouts, Transport und
Transaktionslebensdauer; er darf `1` nur für ein tatsächlich finales,
nicht disruptives Ergebnis erfassen. Sichere Referenzen und privater Zustand
ersetzen nullable rohe Gatezeiger. Für eine andere Transaktion einen frischen
Wert erzeugen. Der passende C-Referenzheader/-test ist nach Qualifikation dieses
Rust-Vertrags stillgelegt.

## Protokollbytes in Events

`event::Protocol::requested_protocol` borgt `Option<&[u8]>` und erhält damit die
ursprünglichen Protokollbytes bei Eventvalidierung und JSON-Escaping. Textaufrufer
können `Some(protocol.as_bytes())` übergeben. Ungültige UTF-8-Bytes verwenden
das bestehende byteweise JSON-Escaping. Bisherige NUL-Ablehnung und 32-Byte-
Zielpuffergrenze gelten weiter; der Eventhash behält Feldposition und
C-Zeichenketten-Terminator bei.

## Controller-Fehler bei der Companion-Übergabe

`CompanionRegistry::handoff` erfasst den tatsächlichen Ablehnungsgrund vor
Konsumieren und Cleanup der Transaktion; erfolgreiche Übergabe verlangt weiter
abgeschlossene P1/P2. Zulassungszähler und native Ownership bleiben Aufgaben der
Registry. Ursprüngliche Host-Transaktions-ID und von Core erzeugte kanonische
Kontext-ID sind getrennt.

`revoke_handle_with_error` und `shutdown_with_error` akzeptieren nur Connector,
Protocol, EngineTimeout, EngineUnavailable oder InvalidEngineResponse. Ungültige
Gründe verändern ausstehende Zustände nicht; sie erfinden keinen HTTP-Peer-Cancel
oder natives Body-Limit. Revoke betrifft nur einen unbeanspruchten Kontext.
Shutdown schließt die Zulassung und wartet auf Freigabe aktiver Observer-Leases.
Native Bereinigung läuft außerhalb des Registry-Locks und hält die Gesamtkapazität
bis zum Free reserviert. Frühere native/technische Fehler bleiben erhalten.
Das bisherige Timeout-Verhalten von `revoke_handle` und die alte `shutdown`-API
bleiben unverändert verfügbar.

## Inkrementelle Autorisierungseingabe

`Service::begin(&request_head, declared_length)` startet den tatsächlichen
Runtime-Request ohne Body-Lesen. P1-Ablehnung oder Fehler liegt sofort vor;
`remaining()` ist null. Andernfalls kann der Besitzer die Autorisierung pausieren
und zwischen Stücken einen weiteren Request bearbeiten, einen privaten Peer
pollen oder Registry-Einträge ablaufen lassen. Der unveränderliche ursprüngliche
Head bleibt bis zum Abschluss geborgt, einschließlich privatem Selektor; natives
P1 erhält dieselben bereinigten Header wie bisher. Rohmetadaten einschließlich
nicht-UTF-8-URI-Bytes bleiben ohne zusätzliche Kopie erhalten.

`Authorization::append(&chunk)` akzeptiert 1..=16 KiB, höchstens die noch
ausstehende deklarierte Länge. Native Limits und Body-Policy gelten weiter;
die Sitzung ergänzt keinen Body-Puffer. Ungültiges oder fehlgeschlagenes Append
räumt nativen Zustand sofort auf und behält den ersten Fehler. Spätere Appends
ersetzen dieses Ergebnis nicht. Bei Restlänge null `finish()` aufrufen: Es
verbraucht die Sitzung, beendet P2 und bestätigt das ursprüngliche private Binding,
bevor es die Response-Lease derselben nativen Transaktion zurückgibt. Im Body-
Modus none beendet Runtime P2 bereits beim Request-Start; leere Entity ist
zulässig, eine deklarierte Entity wird abgelehnt.

Vorzeitiges `finish()` scheitert mit400. `abort(error)` erhält die Lesefehler-
Zuordnung (Timeout408, sonst400); Drop einer unfertigen Sitzung räumt ihre native
Transaktion auf, ohne einen HTTP-Reply zu bestätigen. Fehler beim privaten
Abschluss widerruft die unveröffentlichte Lease. Bestehende `authorize_stream`
und `authorize_buffered` delegieren an denselben Pfad. Synchroner TCP-Adapter und
unten beschriebener asynchroner Adapter nutzen ihn. Nativen Zustand auf seinem
Besitzer halten und Transportqueues/Fristen begrenzen; verschachteltes I/O erzeugt
keinen zusätzlichen CPU-Worker.

## Besitz der Autorisierungsausgabe

`runtime::http_authorization_service` trennt Antwortdaten von der nativen Lease.
I/O kann unabhängig arbeiten, während nativer Zustand auf seinem Besitzer bleibt.

| Typ | Verantwortung |
| --- | --- |
| `Reply` | Autorisierungsentscheidung und Besitz eines unveröffentlichten ausstehenden Handles |
| `EncodedReply` | Begrenzte besessene HTTP-Bytes, bei Drop gelöscht, ohne natives Handle |
| `WriteReceipt` | Besitzerseitiger Guard für den ursprünglichen Reply bis zur Transportbestätigung |

`Reply::prepare()` auf dem Runtime-Besitzer aufrufen. Es verbraucht den Reply und
liefert Guard plus kodierte Bytes. Nur die Bytes dürfen zu einem I/O-Worker
wechseln. Sie enthalten private Capability-Felder und dürfen nie geloggt werden.
Validierte Status-/Redirect-/Marker-/Größenregeln entsprechen dem synchronen
Writer; eine vollständige Antwort bleibt unter 2048 Byte. Debug fehlt absichtlich.

Der I/O-Adapter muss eine absolute Schreibfrist einhalten und Erfolg erst nach
vollständigem Schreiben der Autorisierungsantwort auf seinen Socket bestätigen.
Guard bis dahin auf dem Registry-Besitzer halten und `written()` genau einmal
aufrufen. Queueing, Kodierung und Teilschreiben liefern keine solche Bestätigung.
Bei Fehler, Cancel oder Aufgabe den Guard droppen. Kodierungsfehler droppen den
verbrauchten Reply ebenfalls. Beide Fälle widerrufen einen unbeanspruchten
ausstehenden Handle. Hat ein Observer die ursprüngliche Transaktion bereits
beansprucht, behält er alleinigen Besitz bis Release/TTL; fehlgeschlagenes
Schreiben kann sie ihm nicht wieder entziehen.

`Reply::write_with()` nutzt denselben Prepare-/Write-/Bestätigungsweg für den
bestehenden synchronen Adapter. Native Auto-Traits bleiben gleich: Runtime,
Registry, Transaktionen und native Guards behalten ihre tatsächliche Threadbindung.
Keine ungeprüften Send-/Sync-Zusagen kommen hinzu. Diese Bestätigung betrifft
die private Autorisierungsantwort; spätere Upstream-/Endclient-Zustellung ist
ein eigener Nachweis.

## Asynchrones Besitzer-I/O

`runtime::async_io::AsyncStream` liefert executorunabhängiges Lesen/Schreiben mit
absoluten monotonen Fristen. `AsyncFrameStream` ergänzt tatsächliche Kernel-UID/GID.
Keiner verlangt Send von einer nativen Future oder ergänzt eine Abhängigkeit.
Adapter müssen während I/O-Warten abgeben und nur vollständige Writes bestätigen.

HTTP-`tcp::Connection::into_async` konvertiert den ursprünglich geprüften Socket,
ohne Annahmefrist zu erneuern oder Kernel-Endpunkte zu ersetzen.
`AcceptedConnection::serve_async` hält Annahme bis nach I/O/nativem Cleanup.
Die Future borgt ihren eigenen, bei Drop gelöschten Head über Body-Awaits, nutzt dieselben
Parser/Mapper/Authorization-Pipeline, gibt zwischen Stücken ab und hält ihren
Schreibbeleg bis zum vollständigen HTTP-Reply. Drop/Cancel räumt diesen Zustand auf.

MRC1-`Connection::new_async` prüft dieselben ausdrücklichen Peers/Limits. Das
verbrauchende `serve_next_async(self)` liefert die Verbindung nach vollständigem
Frame/Result zurück. Cancel der Future droppt Verbindung, gelöschtes Teilframe
und ursprüngliche native Lease. Teilweise verbrauchte Eingabe kann nicht erneut
verwendet werden. Synchrone/asynchrone Pfade teilen Frameprüfung, native Folge
und Resultkodierung; Wire-v3 bleibt gleich. Die
[Traefik-Anleitung](../modsecurity-connectors/traefik/README.de.md) beschreibt echte
Tokio-Adapter, begrenzten lokalen Controller und CLI.

`profile_registry` bietet neun kanonische Setup-Identitäten mit den IDs
`1,2,3,5,6,7,8,9,10`; Wert `4` bleibt für den stillgelegten Transport reserviert.
Die separate Route `lighttpd-stock-native-translation` wird nur durch
`find_route("lighttpd", "stock-lighttpd")` aufgelöst, teilt die Stock-Profil-ID
und deklariert direktes P1/P3. Sie ist weder ein zehntes kanonisches Profil noch
ein kanonischer Namensalias. Unbekannte/gemischte Routen haben keinen Fallback.
Routenverträge belegen keine Hostqualifikation; vollständige Migrationsabnahme
bleibt bei `0/9` offen.

## Validierung und offene Arbeit

Das Phase-Release-Inkrement besteht einen tatsächlichen vollständigen Core-
All-Target-Build, 561 ungefilterte Librarytests (einschließlich 14 neuer
Phase-Release-Tests) und All-Target-Clippy mit `-D warnings` auf physischem
Rust `1.100.1`. Die früheren eigenständigen Gate-/Phase-Prüfungen bestehen
je 16 Tests auf `1.100.1` und `1.90.0`; das sind getrennte Ergebnisse.
Vollständige Core-MSRV- und Hostabnahme dieses Quellstands bleiben `NOT_RUN`.
Der aktuelle [Migrationsrecord](../reports/audits/change-records/CR-20261230-rust-profile-completion.de.md)
erhält genauen Umfang und Artefakte; ein bestandener Core-Check ist keine
vollständige Connector-/Profilabnahme.

Der native Integrationstest übergibt nur kodierte Daten und einen echten TCP-
Socket an einen I/O-Thread. Der Besitzer prüft verworfene/fehlgeschlagene Writes,
bestätigte Writes mit anschließendem P3/P4 der Originaltransaktion und Guard-
Freigabe nach bereits erfolgtem Observer-Claim. Bestehende Core-/Native-/HTTP-Prüfungen behalten ihren aufgezeichneten
Kompatibilitätsumfang; exakte Befehle/Ergebnisse stehen im gepaarten
[Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Sechs Core-Fälle prüfen verschachtelte Bodies, Eingabegrenzen, unvollständige/
fehlgeschlagene/verworfene Eingabe, native Append-/EOS-Fehler, Body-none-Policy
und Abschluss jedes ursprünglichen privaten Heads. Der echte Engine-Fall
verschachtelt eine P2-Ablehnung mit einem erlaubten Request, der eigenes P3/P4
fortsetzt, und prüft vier Cleanup-Receipts mit besitzerkontrollierter Fixture-
Provenienz. Event-Hashlinks gehören zum gemeinsamen Ziel; Sequenzzähler gehören
jeweils einer Transaktion.

Weitere Tests prüfen exakt fragmentierte Fristen, synchrone/asynchrone MRC1-
Resultparität, Wiederverwendung und Cancel während Teil-CLAIM/Result/Folgeframe.
Ein echter SDK-Test pausiert HTTP-/MRC1-Eingabe, während ein anderer Request
eigenes P1-P5/Safe-P4 auf demselben Besitzer abschließt. Framework führt separat
die echte Produkt-CLI mit dem Rust-MTP1-Komponenten-/Servicepeer, Annahme-Timeout
und Signal-Cleanup aus. Diese Rust-Fixture ersetzt den alten Go-Testpeer;
produktive Go-Middleware und echte Traefik-Hostabnahme bleiben eigene Arbeit.
Vollständige Mehrkern-/Prozess-Worker, Reload, Host-/Paritäts-/Protokoll-/Fehler-/
Fuzz-/Mutations-/Lastabnahme bleiben Pflicht. Siehe [Übergabe](../docs/AI-HANDOFF.de.md).
