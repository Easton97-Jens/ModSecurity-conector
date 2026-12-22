# Gemeinsamer Rust-Kern

**Sprache:** Deutsch | [English](README.md)

Die Crate besitzt connectorneutrale Typen, Validierung und gemeinsame Runtime.
RuntimeOps liefert den tatsächlichen Engine-Adapter. HTTP-Autorisierung verlangt
eine ausdrücklich gewählte P1-/P2-Route mit Companion-P3/P4 und begrenzter Registry.
Profil und vertrauenswürdige Provenienz werden vom Adapter gewählt.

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
und `authorize_buffered` delegieren an denselben Pfad. Der aktuelle TCP-Adapter
treibt ihn weiterhin synchron; verschachtelte native Sitzungen erzeugen keinen
Netzwerk-Scheduler oder zusätzlichen CPU-Worker. Nativen Zustand auf seinem
Besitzer halten und Transportqueues/Fristen begrenzen.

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

## Validierung und offene Arbeit

Der native Integrationstest übergibt nur kodierte Daten und einen echten TCP-
Socket an einen I/O-Thread. Der Besitzer prüft verworfene/fehlgeschlagene Writes,
bestätigte Writes mit anschließendem P3/P4 der Originaltransaktion und Guard-
Freigabe nach bereits erfolgtem Observer-Claim. Bestehende Core-/Native-/HTTP-
und erhaltene Go-Peer-Tests prüfen Kompatibilität; exakte Befehle/Ergebnisse
stehen im gepaarten
[Change Record](../reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md).

Sechs Core-Fälle prüfen verschachtelte Bodies, Eingabegrenzen, unvollständige/
fehlgeschlagene/verworfene Eingabe, native Append-/EOS-Fehler, Body-none-Policy
und Abschluss jedes ursprünglichen privaten Heads. Der echte Engine-Fall
verschachtelt eine P2-Ablehnung mit einem erlaubten Request, der eigenes P3/P4
fortsetzt, und prüft vier Cleanup-Receipts mit besitzerkontrollierter Fixture-
Provenienz. Event-Hashlinks gehören zum gemeinsamen Ziel; Sequenzzähler gehören
jeweils einer Transaktion.

Body-Reader und TCP-Dienst-API arbeiten derzeit synchron. Inkrementelle Sitzungs-
und Ausgabe-APIs allein implementieren keinen Controller, keine CLI, keinen
Netzwerk-Scheduler und keinen Mehrkern-Workerpool. Dies bleibt erforderliche E4-Arbeit
neben voller Profil-/Host-/Paritäts-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastabnahme.
Siehe [Übergabe](../docs/AI-HANDOFF.de.md).
