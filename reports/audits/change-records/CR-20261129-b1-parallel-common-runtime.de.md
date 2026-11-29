# Change Record: CR-20261129-b1-parallel-common-runtime

**Sprache:** [English](CR-20261129-b1-parallel-common-runtime.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-b1-parallel-common-runtime |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Die Common-C-Laufzeit serialisierte jede native Transaktionsphase durch eine einzige `atomic_flag`-Spinsperre. Der Go-Adapter von Envoy und die nativen und HTTP-Autorisierungsdienste von Traefik hatten zusätzliche breite Sperren. Unter paralleler Last warteten dadurch unabhängige Anfragen aufeinander.

## Akzeptanzkriterien

Unabhängige Transaktionen können sich bei der nativen Auswertung überlappen; Phasen und Bereinigung einer einzelnen Transaktion bleiben geordnet. Gemeinsame Ereignisse behalten eine lückenlose Integritätskette, und Ersatz-Transaktions-IDs bleiben eindeutig. Native Builds und begrenzte Funktionstests bestehen. Die Änderung behauptet weder Host-Durchsatz noch CRS-Kapazität oder produktives Timeout-Verhalten.

## Implementierungsentscheidung und Begründung

Die Common-Operationssperre entfällt für native Phasen. Ein blockierender Mutex schützt nur die gemeinsame JSONL-Ereignissenke und ihre Hash-Kette; ein atomarer Zähler vergibt Ersatz-IDs. Adapter müssen jede Transaktion exklusiv besitzen und vor der Zerstörung der Laufzeit alle Transaktionen beenden. Envoy verwendet eine abbrechbare Sperre je Transaktion und einen kurzen Engine-Mutex für Registrierung und Lebensdauer. Bei Traefik besitzt jeder Engine-Worker seine Sitzung; der HTTP-Autorisierungspfad sperrt nur gemeinsame Trusted-Binding- und Companion-Callbacks. Das MRC1-Common-Backend lässt Callbacks unabhängiger Sitzungen parallel laufen.

Ein abgelaufener doppelter Response-Companion-CLAIM darf eine aktiv geleaste Transaktion nicht lösen. Daher wird Besitz vor Ablauf geprüft. Das Traefik-Bereitschaftsflag wird zwischen Threads atomar veröffentlicht.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`, `.h`, `http_authorization_service.c` sowie `response_companion_transport.c`, `.h`.
- `connectors/envoy/ext_proc/internal/processor/common_runtime_engine.go`.
- `connectors/traefik/src/traefik_engine_service.c` und `traefik_forwardauth_service_main.c`.
- Gekoppelte Dokumentation für Common, Envoy und Traefik sowie dieser Change Record.

Dauerhafte Regressionstests gehören in das getrennte Framework-Repository und seinen eigenen PR. Der Framework-Gitlink im Parent bleibt unverändert.

## Ausgeführte Befehle

Der kontrollierte Common-Probe baute die tatsächlichen C-Laufzeiten von Basis und Kandidat gegen die System-libModSecurity und prüfte Überlappung, Allow/Block, nativen Lebenszyklus und doppelten CLAIM. Auf 100 Warmläufe folgten zwei Wiederholungen mit je 400 vollständigen Transaktionen pro Workerzahl, 1.000 synthetischen Phase-1-URI-Regex-Passregeln und einer Blockregel. Die Builds von Envoy Composite, Traefik forwardAuth und Traefik Engine des Kandidaten bestanden. Die gepinnten Framework-Tests für Traefik Native und Protokoll bestanden. Die zweisprachige Parent-Dokumentation und Framework-Dokumentationsprüfungen bestanden. Die ausgewählte Framework-`common`-Gruppe bestand 7/7 Ausführungen gegen die saubere Parent-Basis und den B1-Kandidaten.

## Security-Auswirkung

Die globale Engine-Spinsperre macht eine teure Transaktion nicht mehr zu einem laufzeitweiten Stau. Exklusiver Besitz je Transaktion und registrierte Lebensdauer verhindern gleichzeitige Mutation oder Zerstörung einer aktiven Transaktion. Die Korrektur der Lease-Reihenfolge schließt einen Ablaufpfad, über den ein doppelter CLAIM nach Freigabe paralleler Callbacks eine verwendete Transaktion lösen konnte. Ereignisschreiben und Integritäts-Hashes bleiben serialisiert; Fehlerentscheidungen folgen weiterhin den vorhandenen Fail-Closed-Pfaden.

## Runtime-Evidence

Die Basis scheiterte bei den deterministischen Prüfungen auf Überlappung unabhängiger Phasen und auf einen abgelaufenen doppelten CLAIM während einer Lease; der Kandidat bestand beide sowie nativen Lebenszyklus und Allow/Block-Kontrollen. Im synthetischen Benchmark lagen die mittleren abgeschlossenen Transaktionen pro Sekunde bei 1/2/4 Workern bei 375,666/469,094/382,646 für die Basis und 328,615/669,202/1440,624 für den Kandidaten. Alle zwölf gemessenen Läufe schlossen 400 Transaktionen ohne Fehler ab. Probe und Rohmessungen liegen als aufgabenbezogene externe Evidence unter `/var/tmp/codex/ModSecurity-conector/runs/b1-parallel-runtime-20261129/common-probe/`.

## Bekannte Einschränkungen

Der Benchmark verwendet synthetische Regeln auf einem gemeinsam genutzten Build-Host; absolute Zeiten schwanken. Er ist kein CRS- oder echter Envoy-/Traefik-Hosttest. Der erste externe Probe prüft beim doppelten CLAIM Lease-Metadaten ohne nativen Transaktionszeiger; der Framework-Folgetest prüft den aktiven Zeiger. Im ersten Benchmark war die Ereignisdatei deaktiviert. Aussagen über Kapazität, Latenzperzentile oder weniger 5xx auf produktiven Hosts werden nicht getroffen. Der Parent pinnt noch eine ältere Framework-Revision, deren Ereignissenken-Fixture das entfernte `runtime_operation_lock` extrahiert. Der fokussierte Lauf gegen diesen Kandidaten scheiterte bereits beim Testaufbau. Der begleitende Framework-PR korrigiert das und bleibt mit dem alten Parent kompatibel. Vor einem Bestehen dieses ausgewählten Checks benötigt die Parent-CI eine autorisierte Framework-Integration und danach ein Gitlink-Update.

## Verbleibende Risiken

libModSecurity und die Adapter benötigen weiterhin CI-Prüfungen auf dem aktuellen Head und Lastqualifizierung auf echten Hosts, bevor operative Kapazitätsannahmen geändert werden. Der separate Framework-PR muss unabhängig geprüft werden; dieser Parent-PR aktualisiert seinen gepinnten Gitlink nicht. Bis zur Integration dieser Abhängigkeit bleibt er ein Entwurf mit bekanntem Fehler des gepinnten Tests.

## Nicht ausgeführte Prüfungen mit Begründung

Der Nutzer hat alle lokalen Sonar-Arbeiten für diese Aufgabe ausgesetzt; ein lokaler Sonar-Erfolg wird nicht behauptet. Envoy- und Traefik-Host-Binärdateien waren lokal nicht verfügbar. Daher wurden Latenz und Timeout-Verhalten auf diesen Hosts nicht gemessen. Der gepinnte Framework-Ereignissenken-Test wurde ausgeführt und scheiterte beim Testaufbau wie oben beschrieben; er wird nicht als bestanden gewertet. PR-CI-Ergebnisse werden nach Veröffentlichung getrennt berichtet.

## Finaler Diff- und Review-Status

Der Review umfasste die Common-Zustandszuordnung, jede entfernte Engine-Sperre, Envoy-Lebensdauer und -Bereinigung, Traefik-Worker und -Callbacks, die Lease-Reihenfolge sowie den abschließenden Diff. Der Aufgabenbranch und PR belassen den Parent-Framework-Gitlink auf der Basisrevision. Abschließende Validierung und PR-Head werden im PR und Aufgabenplan berichtet.
