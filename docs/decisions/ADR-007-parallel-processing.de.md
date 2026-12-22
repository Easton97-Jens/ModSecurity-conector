# ADR-007: Geordnete Transaktionen und begrenzte Parallelverarbeitung

**Sprache:** [English](ADR-007-parallel-processing.md) | Deutsch

## ID

ADR-007

## Status

accepted

## Date

2026-12-22

## Context

Unabhängige Transaktionen sollen mehrere CPU-Kerne nutzen, während P1–P5 je
Transaktion strikt geordnet bleiben. Native Host-Event-Loops und Worker-Modelle
bleiben maßgeblich. Externe Dienste benötigen begrenzte Zulassung, Warteschlangen,
Worker, Speicher und Lebenszeiten.

Der frühere Text vermischte ein SharedEngine-Zielmodell mit implementierten
Send/Sync-Garantien und beschrieb den RwLock als Serialisierung aller Aufrufe.
Er behauptete einen noch nicht implementierten konfigurierbaren Worker-Pool und
verwarf Rayon anhand einer unbelegten Aussage zur CPU-Last der Regelauswertung.

## Aktuelle Implementierung

- Engine, RuleSet und Transaction in `modsecurity-rs` sind `!Send`/`!Sync`.
  Anlegen, Ändern und Cleanup von Engine/Regeln nehmen die prozessweite Schreibsperre;
  Transaktionsaufrufe nehmen die Lesesperre. Diese serialisiert unabhängige
  Transaktionsaufrufe nicht grundsätzlich.
- Aktuelle externe Dienste halten native Handles auf einem Besitzerthread.
  Tokio übernimmt asynchrone Netzwerkverarbeitung; das liefert allein keine
  parallele native Engine-Auswertung auf mehreren CPU-Kernen.
- Die native Anbindung hält eine Prozessbesitz-Reservierung bis zum Ende des
  nativen Engine-Cleanup. Dies ist von der Transaktionssynchronisierung getrennt
  und zertifiziert keine fremde direkte Nutzung der unteren FFI.
- `LoadedEngine` besitzt keine ungeprüften Send/Sync-Zusicherungen mehr.
  Compile-fail-Doctests erhalten die Thread-Bindung. NativeOps teilt ein Rc-
  besessenes Exemplar nur auf dem Besitzerthread und hält die Prozessreservierung
  bis zum letzten Engine-Cleanup; Regelsätze bleiben getrennt besessen.
- Natives NGINX nutzt geforkte Host-Worker und deren Event-Loop. Rc/self_cell
  binden Requests an ihre Runtime; Weak-Referenzen unterstützen Reload-Generationen.
  Zwei echte Worker, parallele H1-Requests und Wechsel/Drain werden in der
  begrenzten Host-Lane geprüft; breite Last-/MPM-/All-Profil-Abnahme bleibt offen.
- Core-Runtime-Methoden verlangen exklusiven veränderlichen Transaktionszugriff
  und prüfen Phasenübergänge. Companion-Sitzungen besitzen lebende Transaktionen.
  Registry-Sperren schützen Zulassungs-/Besitzmetadaten; native Callbacks und
  Cleanup laufen außerhalb. Pending und aktive Reservierungen teilen ein
  begrenztes Gesamtbudget.

## Entscheidung

RwLock und expliziten Besitz erhalten. Schutz nicht für höheren Durchsatz
entfernen. Vor dem Teilen von Engine-Zustand zwischen Worker-Threads ist eine
geprüfte FFI-Abstraktion mit eingefrorenen Regeln, eindeutigen Lebenszeit-/Teardown-
Garantien und ohne ungeprüfte Send/Sync-Zusicherungen erforderlich. Jede Transaktion
behält einen Besitzer und sequenzielle Phasen. Tokio nicht in native Host-Module
erzwingen.

Für externe Dienste einen konfigurierbaren begrenzten Engine-Worker-Pool,
begrenzte Warteschlangen, Backpressure, Überlastverweigerung und deterministischen
Abbruch, Drain und Shutdown implementieren. Standards aus CPU-/Speicherangebot
und Messungen ableiten; diese ADR bewirbt keine unimplementierte Umgebungsoption.

Tokio für geeignete asynchrone I/O verwenden. Rayon einsetzen, wenn ein konkreter
unabhängiger CPU-Schritt davon profitiert. crossbeam, parking_lot, dashmap,
arc-swap und weitere Synchronisationsbibliotheken benötigen einen konkreten
Bedarf und Messungen. Eine dominierende Sperre ist bisher nicht nachgewiesen.

## Alternativen

Unbegrenzte Task-/Thread-Erzeugung, parallele Phasen derselben Transaktion,
geleakte `'static`-Engines, entfernte Synchronisation und ungeprüfte Thread-Traits
werden verworfen. Eine neue Abhängigkeit oder Pool-Dokumentation implementiert
keinen Worker-Pool.

## Konsequenzen

Der aktuelle Code erfüllt die projektweite Mehrkernarchitektur noch nicht
vollständig. Native MPM-/Worker-Kompatibilität, Audit-Verhalten, Collections,
Body-Parser, Reload-Generationen und Teardown unter Last bleiben zu prüfen.

## Sicherheitsauswirkung

Eine verwaltete native Engine über alle abhängigen Regeln/Transaktionen erhalten.
Ablauf, Abbruch und Besitzfreigabe dürfen nicht mit aktiven Callbacks konkurrieren.
Unbekannte Capability oder erschöpfte Kapazität dürfen kein Allow werden.
Payloadfreie Diagnosen und beobachtete Host-Ergebnisse bleiben von Regelabsichten
getrennt.

## Test- und Evidence-Auswirkung

Aktuelle gezielte Tests prüfen Runtime-Phasen, einmalige Leases, Pending-/Gesamtgrenzen,
Ablauf vor/nach einer Operation, Abbruch und Shutdown. Native Tests prüfen echte
P1–P4-Entscheidungen und Companion-Wiederverwendung. Das belegt weder Mehrkern-
Durchsatz noch sämtliche Host-Integrationen. Loom, gemessene Sperrkonkurrenz,
Worker-Benchmarks, p50/p95/p99, Überlast- und Langzeit-Speichertests bleiben
offene Anforderungen, keine bestehenden PASS-Ergebnisse.

## Betroffene Dokumentation

Lokaler Migrationsplan, Fortschrittsprotokoll und zweisprachige Architektur-/
Connector-Dokumentation verfolgen Implementierung und ausstehende Validierung.

Apache-Nachtrag: Der native Kandidat verwendet Preforks getrennte Prozesse,
jeweils mit threadgebundenem Rc-/self_cell-Zustand. Zwei echte unprivilegierte
Worker, parallele H1-Anfragen, Austausch/Drain und Cleanup wurden beobachtet.
Worker/Event werden noch ausdrücklich beim Start abgewiesen. Dieses begrenzte
Paket ist keine Thread-MPM-, Last- oder projektweite Mehrkern-Abnahme.

Directory-/Location-Policies verwenden dieselbe Engine im Besitzerthread über
vorbereitete Fragmente. Jeder wirksame Request besitzt sein gemergtes Ruleset bis
zum APR-Cleanup; die Weak-Scope-Registry entfernt abgelaufene Einträge und hält
keinen dynamischen Ruleset-Cache. Nur Event-Deskriptoren/-Mutexe werden über Arc
geteilt. Native Engine-, Ruleset- und Transaktionshandles erhalten ihre bisherigen
Nicht-Send-/Nicht-Sync-Grenzen.
