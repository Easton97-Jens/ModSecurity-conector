# Gemeinsamer Rust-Kern

**Sprache:** Deutsch | [English](README.md)

Die Crate besitzt connectorneutrale Typen, Validierung und gemeinsame Runtime.
RuntimeOps liefert den tatsächlichen Engine-Adapter. HTTP-Autorisierung verlangt
eine ausdrücklich gewählte P1-/P2-Route mit Companion-P3/P4 und begrenzter Registry.
Profil und vertrauenswürdige Provenienz werden vom Adapter gewählt.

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

Body-Reader und TCP-Dienst-API arbeiten derzeit synchron. Vorbereitete Ausgabe
allein implementiert keinen Controller, keine CLI, keinen inkrementellen Body-
Scheduler und keinen Mehrkern-Workerpool. Dies bleibt erforderliche E4-Arbeit
neben voller Profil-/Host-/Paritäts-/Protokoll-/Fehler-/Fuzz-/Mutations-/Lastabnahme.
Siehe [Übergabe](../docs/AI-HANDOFF.de.md).
